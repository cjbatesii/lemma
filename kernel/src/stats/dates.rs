//! Dates and time series: DateObject and friends, moving averages, DateListPlot.
//!
//! A date is DateObject[{y, m, d, h, min, s}], cut to its granularity: {y} is a
//! year, {y, m} a month, {y, m, d} a day, and so on down to seconds. Times are
//! local and have no time zone.

use crate::builtins::{argr, c};
use crate::eval::{Kernel, R};
use crate::expr::Expr;
use crate::num;

pub const NAMES: &[&str] = &[
    "DateObject", "Now", "Today", "DateList", "AbsoluteTime", "FromAbsoluteTime", "UnixTime", "FromUnixTime",
    "DateString", "DateValue", "DayName", "DatePlus", "DateDifference", "DateRange", "LeapYearQ", "DateObjectQ",
    "MovingAverage", "MovingMedian", "ExponentialMovingAverage", "Ratios", "DateListPlot",
    "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday",
];

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const UNITS: [&str; 6] = ["Year", "Month", "Day", "Hour", "Minute", "Second"];

// ---------------------------------------------------------------------------
// calendar arithmetic (proleptic Gregorian)
// ---------------------------------------------------------------------------

/// Days from 1970-01-01 to y-m-d (Howard Hinnant's algorithm).
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// The date that is `z` days after 1970-01-01.
pub fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

pub fn leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn month_len(y: i64, m: i64) -> i64 {
    match m {
        2 if leap(y) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// A date's parts: year, month, day, hour, minute, second, and how many of them
/// were given (1 = year ... 6 = second).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct D {
    pub y: i64,
    pub mo: i64,
    pub d: i64,
    pub h: i64,
    pub mi: i64,
    pub s: f64,
    pub n: usize,
}

const DAYS_1900: i64 = -25567; // days_from_civil(1900, 1, 1)

/// Dates run from 100 million years before 1900 to 100 million after: far
/// beyond any real use, and safely inside 64-bit day arithmetic.
const MAX_YEARS: f64 = 1e8;
const MAX_SECONDS: f64 = MAX_YEARS * 366.0 * 86400.0;

impl D {
    /// Carry overflowing months, days, hours... into the larger units.
    fn normalized(mut self) -> D {
        // seconds, minutes, hours into days
        let mut secs = self.h as f64 * 3600.0 + self.mi as f64 * 60.0 + self.s;
        let extra_days = (secs / 86400.0).floor();
        secs -= extra_days * 86400.0;
        // months into years, then days by counting
        let m0 = self.mo - 1;
        self.y += m0.div_euclid(12);
        self.mo = m0.rem_euclid(12) + 1;
        let days = days_from_civil(self.y, self.mo, 1) + self.d - 1 + extra_days as i64;
        let (y, mo, d) = civil_from_days(days);
        self.y = y;
        self.mo = mo;
        self.d = d;
        self.h = (secs / 3600.0).floor() as i64;
        self.mi = ((secs - self.h as f64 * 3600.0) / 60.0).floor() as i64;
        self.s = secs - self.h as f64 * 3600.0 - self.mi as f64 * 60.0;
        if (self.s - self.s.round()).abs() < 1e-9 {
            self.s = self.s.round();
        }
        self
    }

    /// Seconds since 1 January 1900 (AbsoluteTime).
    pub fn abs(&self) -> f64 {
        let days = days_from_civil(self.y, self.mo, self.d) - DAYS_1900;
        days as f64 * 86400.0 + self.h as f64 * 3600.0 + self.mi as f64 * 60.0 + self.s
    }

    fn from_abs(t: f64, n: usize) -> Option<D> {
        if t.is_nan() || t.abs() >= MAX_SECONDS {
            return None;
        }
        let days = (t / 86400.0).floor();
        let rest = t - days * 86400.0;
        let (y, mo, d) = civil_from_days(days as i64 + DAYS_1900);
        Some(D { y, mo, d, h: 0, mi: 0, s: rest, n }.normalized())
    }

    /// Cut or extend to `n` parts (the missing parts become their first value).
    fn with_granularity(mut self, n: usize) -> D {
        if n < 2 {
            self.mo = 1;
        }
        if n < 3 {
            self.d = 1;
        }
        if n < 4 {
            self.h = 0;
        }
        if n < 5 {
            self.mi = 0;
        }
        if n < 6 {
            self.s = 0.0;
        }
        self.n = n;
        self
    }

    /// Monday = 0 ... Sunday = 6
    fn weekday(&self) -> usize {
        // 1970-01-01 was a Thursday
        ((days_from_civil(self.y, self.mo, self.d) + 3).rem_euclid(7)) as usize
    }

    fn day_of_year(&self) -> i64 {
        days_from_civil(self.y, self.mo, self.d) - days_from_civil(self.y, 1, 1) + 1
    }

    /// ISO 8601 week number.
    fn iso_week(&self) -> i64 {
        let wd = self.weekday() as i64; // Monday = 0
        let thursday = days_from_civil(self.y, self.mo, self.d) - wd + 3;
        let (ty, _, _) = civil_from_days(thursday);
        (thursday - days_from_civil(ty, 1, 1)) / 7 + 1
    }

    pub fn to_expr(&self) -> Expr {
        let mut parts = vec![Expr::int(self.y), Expr::int(self.mo), Expr::int(self.d), Expr::int(self.h), Expr::int(self.mi)];
        parts.truncate(self.n.min(5));
        if self.n == 6 {
            parts.push(if self.s.fract() == 0.0 { Expr::int(self.s as i64) } else { Expr::Real(self.s) });
        }
        c("DateObject", vec![Expr::list(parts)])
    }
}

/// Is this DateObject already in the form evaluation gives it, {y, m, d, h, mi, s}
/// with every part in range? Such a date evaluates to itself.
pub fn is_normal(e: &Expr) -> bool {
    let parts = match e.args() {
        [l] if l.is_list() && !l.args().is_empty() && l.args().len() <= 6 => l.args(),
        _ => return false,
    };
    let mut v = [0i64; 5];
    for (i, x) in parts.iter().enumerate() {
        if i == 5 {
            // seconds: whole, or a real in [0, 60)
            return match x {
                Expr::Int(_) => x.as_i64().is_some_and(|s| (0..60).contains(&s)),
                Expr::Real(s) => (0.0..60.0).contains(s) && s.fract() != 0.0,
                _ => false,
            };
        }
        match x.as_i64() {
            Some(n) if matches!(x, Expr::Int(_)) => v[i] = n,
            _ => return false,
        }
    }
    let n = parts.len();
    (v[0] as f64).abs() < MAX_YEARS
        && (n < 2 || (1..=12).contains(&v[1]))
        && (n < 3 || (1..=month_len(v[0], v[1])).contains(&v[2]))
        && (n < 4 || (0..24).contains(&v[3]))
        && (n < 5 || (0..60).contains(&v[4]))
}

/// The date an expression stands for: DateObject[...], {y, m, d, ...}, a date
/// string, or an absolute time in seconds.
pub fn date_of(e: &Expr) -> Option<D> {
    if e.has_head("DateObject") {
        let inner = e.args().first()?;
        if inner.has_head("DateObject") {
            return date_of(inner);
        }
        let mut d = date_of(inner)?;
        if let Some(g) = e.args().get(1).and_then(|g| g.as_str()) {
            d = d.with_granularity(granularity(g)?);
        }
        return Some(d);
    }
    if e.is_list() {
        let a = e.args();
        if a.is_empty() || a.len() > 6 {
            return None;
        }
        let mut v = [0.0f64; 6];
        for (i, x) in a.iter().enumerate() {
            v[i] = num::num_f64(x)?;
        }
        // each part within the range, so carrying it into years stays in range
        let limits = [MAX_YEARS, MAX_YEARS * 12.0, MAX_YEARS * 365.0, MAX_YEARS * 8760.0, MAX_YEARS * 525600.0, MAX_SECONDS];
        if v.iter().zip(limits).any(|(x, l)| x.is_nan() || x.abs() >= l) {
            return None;
        }
        let whole = |i: usize| v[i].floor() as i64;
        let d = D { y: whole(0), mo: if a.len() > 1 { whole(1) } else { 1 }, d: if a.len() > 2 { whole(2) } else { 1 }, h: whole(3), mi: whole(4), s: v[5], n: a.len() };
        return Some(d.normalized());
    }
    if let Some(s) = e.as_str() {
        return parse_date(s);
    }
    if e.is_number() {
        return D::from_abs(num::num_f64(e)?, 6);
    }
    None
}

fn granularity(g: &str) -> Option<usize> {
    let g = g.trim_end_matches('s');
    match g {
        "Instant" => Some(6),
        "Quarter" => Some(2),
        _ => UNITS.iter().position(|u| *u == g).map(|i| i + 1),
    }
}

fn month_from_name(s: &str) -> Option<i64> {
    let s = s.to_ascii_lowercase();
    if s.len() < 3 {
        return None;
    }
    MONTHS.iter().position(|m| m.to_ascii_lowercase().starts_with(&s[..3]) && m.to_ascii_lowercase().starts_with(&s)).map(|i| i as i64 + 1)
}

/// Read a date from text: 2024-03-01, 2024-03-01 13:45:00 (or with T), 2024-03,
/// 2024, 3/1/2024, 1 Mar 2024, March 1, 2024 (a weekday name in front is ignored).
pub fn parse_date(s: &str) -> Option<D> {
    let t = s.trim();
    let num = |x: &str| -> Option<i64> {
        if !x.is_empty() && x.len() <= 4 && x.bytes().all(|b| b.is_ascii_digit()) {
            x.parse().ok()
        } else {
            None
        }
    };
    let ok = |y: i64, m: i64, d: i64| (1..=12).contains(&m) && d >= 1 && d <= month_len(y, m);
    // ISO forms
    let (date_part, time_part) = match t.find(['T', ' ']) {
        Some(i) if t.as_bytes().get(4) == Some(&b'-') => (&t[..i], Some(t[i + 1..].trim())),
        _ => (t, None),
    };
    let iso: Vec<&str> = date_part.split('-').collect();
    if iso.len() <= 3 && iso[0].len() == 4 && iso.iter().all(|p| num(p).is_some()) {
        let y = num(iso[0])?;
        let m = iso.get(1).map(|x| num(x)).unwrap_or(Some(1))?;
        let d = iso.get(2).map(|x| num(x)).unwrap_or(Some(1))?;
        if !ok(y, m, d) {
            return None;
        }
        let mut out = D { y, mo: m, d, h: 0, mi: 0, s: 0.0, n: iso.len() };
        if let Some(tp) = time_part {
            let tp = tp.trim_end_matches('Z');
            let hms: Vec<&str> = tp.split(':').collect();
            if hms.len() < 2 || hms.len() > 3 || iso.len() != 3 {
                return None;
            }
            out.h = num(hms[0]).filter(|h| *h < 24)?;
            out.mi = num(hms[1]).filter(|m| *m < 60)?;
            out.n = 5;
            if let Some(sec) = hms.get(2) {
                out.s = sec.parse::<f64>().ok().filter(|s| (0.0..61.0).contains(s))?;
                out.n = 6;
            }
        }
        return Some(out);
    }
    if time_part.is_some() && iso.len() > 1 {
        return None;
    }
    // month/day/year
    let us: Vec<&str> = t.split('/').collect();
    if us.len() == 3 {
        let (m, d, y) = (num(us[0])?, num(us[1])?, num(us[2])?);
        let y = if us[2].len() == 2 { 2000 + y } else { y };
        return if ok(y, m, d) { Some(D { y, mo: m, d, h: 0, mi: 0, s: 0.0, n: 3 }) } else { None };
    }
    // words: "1 Mar 2024", "March 1, 2024", "Fri 1 Mar 2024", "Mar 2024"
    let words: Vec<&str> = t.split([' ', ',']).filter(|w| !w.is_empty()).collect();
    let words: Vec<&str> = words.into_iter().filter(|w| !DAYS.iter().any(|d| d.to_ascii_lowercase().starts_with(&w.to_ascii_lowercase()) && w.len() >= 3)).collect();
    match words.as_slice() {
        [a, b, y] => {
            let y = num(y)?;
            let (m, d) = match (month_from_name(a), month_from_name(b)) {
                (Some(m), None) => (m, num(b)?),
                (None, Some(m)) => (m, num(a)?),
                _ => return None,
            };
            if ok(y, m, d) {
                Some(D { y, mo: m, d, h: 0, mi: 0, s: 0.0, n: 3 })
            } else {
                None
            }
        }
        [a, y] => {
            let (m, y) = (month_from_name(a)?, num(y)?);
            Some(D { y, mo: m, d: 1, h: 0, mi: 0, s: 0.0, n: 2 })
        }
        _ => None,
    }
}

/// True for text that is clearly an ISO date (used when importing CSV files).
pub fn looks_like_iso_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 10 && b[4] == b'-' && b[7] == b'-' && b[..4].iter().all(u8::is_ascii_digit) && parse_date(s).is_some_and(|d| d.n >= 3)
}

/// The local date and time now.
fn now() -> D {
    #[cfg(not(target_arch = "wasm32"))]
    {
        // the system time zone's local time
        let t = jiff::ZonedDateTime::now();
        D { y: t.year() as i64, mo: t.month() as i64, d: t.day() as i64, h: t.hour() as i64, mi: t.minute() as i64, s: t.second() as f64 + t.subsec_nanosecond() as f64 / 1e9, n: 6 }
    }
    #[cfg(target_arch = "wasm32")]
    {
        let t = js_sys::Date::new_0();
        D {
            y: t.get_full_year() as i64,
            mo: t.get_month() as i64 + 1,
            d: t.get_date() as i64,
            h: t.get_hours() as i64,
            mi: t.get_minutes() as i64,
            s: t.get_seconds() as f64 + t.get_milliseconds() as f64 / 1000.0,
            n: 6,
        }
    }
}

// ---------------------------------------------------------------------------
// text
// ---------------------------------------------------------------------------

/// ISO 8601 text for a date, to its granularity: 2024, 2024-03, 2024-03-01, 2024-03-01T13:45:00.
pub fn iso(d: &D) -> String {
    match d.n {
        1 => format!("{:04}", d.y),
        2 => format!("{:04}-{:02}", d.y, d.mo),
        3 => format!("{:04}-{:02}-{:02}", d.y, d.mo, d.d),
        4 | 5 => format!("{:04}-{:02}-{:02}T{:02}:{:02}", d.y, d.mo, d.d, d.h, d.mi),
        _ => format!("{:04}-{:02}-{:02}T{:02}:{:02}:{}", d.y, d.mo, d.d, d.h, d.mi, two_digit_secs(d.s)),
    }
}

/// How a date is shown: Fri 1 Mar 2024, Mar 2024, 2024, Fri 1 Mar 2024 13:45:00.
pub fn show(d: &D) -> String {
    let mon = &MONTHS[(d.mo - 1) as usize][..3];
    let day = &DAYS[d.weekday()][..3];
    match d.n {
        1 => format!("{}", d.y),
        2 => format!("{} {}", mon, d.y),
        3 => format!("{} {} {} {}", day, d.d, mon, d.y),
        4 => format!("{} {} {} {} {:02}h", day, d.d, mon, d.y, d.h),
        5 => format!("{} {} {} {} {:02}:{:02}", day, d.d, mon, d.y, d.h, d.mi),
        _ => format!("{} {} {} {} {:02}:{:02}:{}", day, d.d, mon, d.y, d.h, d.mi, two_digit_secs(d.s)),
    }
}

fn two_digit_secs(s: f64) -> String {
    if s.fract() == 0.0 {
        format!("{:02}", s as i64)
    } else {
        let t = format!("{:06.3}", s);
        t.trim_end_matches('0').to_string()
    }
}

fn element(d: &D, el: &str) -> Option<String> {
    let mon = MONTHS[(d.mo - 1) as usize];
    let day = DAYS[d.weekday()];
    Some(match el {
        "Year" => format!("{}", d.y),
        "YearShort" => format!("{:02}", d.y.rem_euclid(100)),
        "ISOYear" => format!("{}", civil_from_days(days_from_civil(d.y, d.mo, d.d) - d.weekday() as i64 + 3).0),
        "Quarter" => format!("{}", (d.mo - 1) / 3 + 1),
        "Month" => format!("{:02}", d.mo),
        "MonthShort" => format!("{}", d.mo),
        "MonthName" => mon.to_string(),
        "MonthNameShort" => mon[..3].to_string(),
        "MonthNameInitial" => mon[..1].to_string(),
        "Week" => format!("{:02}", d.iso_week()),
        "WeekShort" => format!("{}", d.iso_week()),
        "Day" => format!("{:02}", d.d),
        "DayShort" => format!("{}", d.d),
        "DayName" => day.to_string(),
        "DayNameShort" => day[..3].to_string(),
        "DayNameInitial" => day[..1].to_string(),
        "DayOfYear" | "ISOYearDay" => format!("{:03}", d.day_of_year()),
        "Hour" | "Hour24" => format!("{:02}", d.h),
        "Hour12" => format!("{:02}", if d.h % 12 == 0 { 12 } else { d.h % 12 }),
        "HourShort" => format!("{}", d.h),
        "AMPM" => (if d.h < 12 { "AM" } else { "PM" }).to_string(),
        "Minute" => format!("{:02}", d.mi),
        "Second" => format!("{:02}", d.s.floor() as i64),
        "Millisecond" => format!("{:03}", ((d.s.fract()) * 1000.0).round() as i64),
        "ISODate" => format!("{:04}-{:02}-{:02}", d.y, d.mo, d.d),
        "ISODateTime" => format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", d.y, d.mo, d.d, d.h, d.mi, d.s.floor() as i64),
        "Date" => format!("{} {} {} {}", day, d.d, mon, d.y),
        "DateShort" => format!("{} {} {} {}", &day[..3], d.d, &mon[..3], d.y),
        "Time" => format!("{:02}:{:02}:{:02}", d.h, d.mi, d.s.floor() as i64),
        "DateTime" => format!("{} {} {} {} {:02}:{:02}:{:02}", day, d.d, mon, d.y, d.h, d.mi, d.s.floor() as i64),
        "DateTimeShort" => format!("{} {} {} {} {:02}:{:02}:{:02}", &day[..3], d.d, &mon[..3], d.y, d.h, d.mi, d.s.floor() as i64),
        _ => return None,
    })
}

/// DateValue elements: numbers where Mathematica gives numbers.
fn value_of(d: &D, el: &str) -> Option<Expr> {
    Some(match el {
        "Year" => Expr::int(d.y),
        "Month" => Expr::int(d.mo),
        "Day" => Expr::int(d.d),
        "Hour" => Expr::int(d.h),
        "Minute" => Expr::int(d.mi),
        "Second" => {
            if d.s.fract() == 0.0 {
                Expr::int(d.s as i64)
            } else {
                Expr::Real(d.s)
            }
        }
        "Quarter" => Expr::int((d.mo - 1) / 3 + 1),
        "Week" | "ISOWeek" => Expr::int(d.iso_week()),
        "DayOfYear" | "ISOYearDay" => Expr::int(d.day_of_year()),
        "DayName" | "ISOWeekDay" if el == "DayName" => Expr::sym(DAYS[d.weekday()]),
        "ISOWeekDay" => Expr::int(d.weekday() as i64 + 1),
        "MonthName" => Expr::string(MONTHS[(d.mo - 1) as usize]),
        "MonthNameShort" => Expr::string(&MONTHS[(d.mo - 1) as usize][..3]),
        "DaysInMonth" => Expr::int(month_len(d.y, d.mo)),
        _ => return None,
    })
}

// ---------------------------------------------------------------------------
// arithmetic
// ---------------------------------------------------------------------------

fn unit_of(u: &str) -> Option<&'static str> {
    let u = u.trim_end_matches('s');
    ["Year", "Quarter", "Month", "Week", "Day", "Hour", "Minute", "Second"].into_iter().find(|x| *x == u)
}

/// Add n units to a date. Adding months keeps the day where it can, and
/// otherwise uses the month's last day (31 Jan + 1 month = 29 Feb in 2024).
pub(crate) fn add(d: D, n: f64, unit: &str) -> Option<D> {
    if n.is_nan() || n.abs() >= MAX_SECONDS {
        return None;
    }
    let whole = n.trunc() as i64;
    let mut out = d;
    match unit {
        "Year" | "Quarter" | "Month" => {
            let months = whole * match unit {
                "Year" => 12,
                "Quarter" => 3,
                _ => 1,
            };
            let year = (d.y as f64) + months as f64 / 12.0;
            if year.is_nan() || year.abs() >= MAX_YEARS {
                return None;
            }
            let m0 = d.mo - 1 + months;
            out.y = d.y + m0.div_euclid(12);
            out.mo = m0.rem_euclid(12) + 1;
            out.d = d.d.min(month_len(out.y, out.mo));
            let frac = n - n.trunc();
            if frac != 0.0 {
                // the rest as days of the following month
                let len = month_len(out.y, out.mo) as f64 * if unit == "Year" { 12.0 } else if unit == "Quarter" { 3.0 } else { 1.0 };
                out = add(out, frac * len, "Day")?;
            }
            Some(out)
        }
        _ => {
            let secs = n * match unit {
                "Week" => 7.0 * 86400.0,
                "Day" => 86400.0,
                "Hour" => 3600.0,
                "Minute" => 60.0,
                _ => 1.0,
            };
            let mut r = D::from_abs(d.abs() + secs, d.n)?;
            // whole days added to a date keep its granularity
            if d.n <= 3 && secs % 86400.0 != 0.0 {
                r.n = 6;
            }
            Some(r.with_granularity(r.n.max(d.n)))
        }
    }
}

/// Whole calendar months from a to b (b >= a), plus the fraction of the next one.
fn months_between(a: &D, b: &D) -> f64 {
    // NaN only at the very ends of the date range
    let at = |m: i64| add(*a, m as f64, "Month").map_or(f64::NAN, |d| d.abs());
    let mut whole = (b.y - a.y) * 12 + (b.mo - a.mo);
    if at(whole) > b.abs() {
        whole -= 1;
    }
    let (base, next) = (at(whole), at(whole + 1));
    whole as f64 + (b.abs() - base) / (next - base)
}

fn difference(a: &D, b: &D, unit: &str) -> f64 {
    let secs = b.abs() - a.abs();
    match unit {
        "Year" | "Quarter" | "Month" => {
            let m = if secs >= 0.0 { months_between(a, b) } else { -months_between(b, a) };
            m / match unit {
                "Year" => 12.0,
                "Quarter" => 3.0,
                _ => 1.0,
            }
        }
        "Week" => secs / (7.0 * 86400.0),
        "Hour" => secs / 3600.0,
        "Minute" => secs / 60.0,
        "Second" => secs,
        _ => secs / 86400.0,
    }
}

fn number(x: f64) -> Expr {
    if (x - x.round()).abs() < 1e-9 && x.abs() < 1e15 {
        Expr::int(x.round() as i64)
    } else {
        Expr::Real(x)
    }
}

/// {n, "Unit"}, {{n1, "Unit1"}, ...}, or a number of days.
fn steps(e: &Expr) -> Option<Vec<(f64, &'static str)>> {
    if let Some(n) = num::num_f64(e) {
        return Some(vec![(n, "Day")]);
    }
    if let Some(u) = e.as_str().and_then(unit_of) {
        return Some(vec![(1.0, u)]);
    }
    if e.is_list() && e.args().len() == 2 && num::num_f64(&e.args()[0]).is_some() {
        let u = unit_of(e.args()[1].as_str()?)?;
        return Some(vec![(num::num_f64(&e.args()[0])?, u)]);
    }
    if e.is_list() {
        let mut out = Vec::new();
        for x in e.args() {
            out.extend(steps(x)?);
        }
        return Some(out);
    }
    None
}

// ---------------------------------------------------------------------------
// builtins
// ---------------------------------------------------------------------------

fn dates_in(e: &Expr) -> Option<Vec<D>> {
    if e.is_list() && !e.args().is_empty() && e.args().iter().all(|x| x.has_head("DateObject") || x.as_str().is_some()) {
        e.args().iter().map(date_of).collect()
    } else {
        None
    }
}

/// Apply `f` to one date, or to each date in a list of dates.
fn each(e: &Expr, f: &mut dyn FnMut(&D) -> Option<Expr>) -> Option<Expr> {
    if let Some(ds) = dates_in(e) {
        #[allow(clippy::redundant_closure)] // f is a &mut dyn FnMut, which map cannot take by value
        let v: Option<Vec<Expr>> = ds.iter().map(|d| f(d)).collect();
        return v.map(Expr::list);
    }
    f(&date_of(e)?)
}

pub fn call(k: &mut Kernel, name: &str, e: &Expr) -> Option<R<Option<Expr>>> {
    let a = e.args();
    let r: Option<Expr> = match name {
        "DateObject" => {
            match a.len() {
                0 => Some(now().to_expr()),
                _ => {
                    // already a normalized date: leave it
                    if a.len() == 1 && a[0].is_list() && date_of(&a[0]).is_some_and(|d| d.to_expr() == *e) {
                        return Some(Ok(None));
                    }
                    if a.len() == 1 && a[0].is_list() && dates_in(&a[0]).is_some() {
                        // DateObject[{"2024-01-01", "2024-02-01"}] converts each
                        return Some(Ok(dates_in(&a[0]).map(|v| Expr::list(v.iter().map(D::to_expr).collect()))));
                    }
                    match date_of(&a[0]) {
                        Some(mut d) => {
                            if let Some(g) = a.get(1).and_then(|g| g.as_str()) {
                                match granularity(g) {
                                    Some(n) => d = d.with_granularity(n),
                                    None => return Some(Ok(None)),
                                }
                            }
                            Some(d.to_expr())
                        }
                        None => {
                            if let Some(s) = a[0].as_str() {
                                k.message("DateObject", "str", &format!("The string \"{}\" cannot be read as a date.", s));
                                return Some(Ok(Some(c("DateObject", vec![Expr::sym("$Failed")]))));
                            }
                            None
                        }
                    }
                }
            }
        }
        "Now" => Some(now().to_expr()),
        "Today" => Some(now().with_granularity(3).to_expr()),
        "DateObjectQ" => Some(Expr::boolean(a.len() == 1 && a[0].has_head("DateObject") && date_of(&a[0]).is_some())),
        "DateList" => {
            let f = |d: &D| {
                let full = d.with_granularity(6);
                Some(Expr::list(vec![Expr::int(full.y), Expr::int(full.mo), Expr::int(full.d), Expr::int(full.h), Expr::int(full.mi), Expr::Real(full.s)]))
            };
            match a.first() {
                None => f(&now()),
                Some(x) => each(x, &mut |d| f(d)),
            }
        }
        "AbsoluteTime" | "UnixTime" => {
            let off = if name == "UnixTime" { (0 - DAYS_1900) as f64 * 86400.0 } else { 0.0 };
            match a.first() {
                None => Some(number((now().abs() - off).floor())),
                Some(x) => each(x, &mut |d| Some(number(d.abs() - off))),
            }
        }
        "FromAbsoluteTime" | "FromUnixTime" => {
            let off = if name == "FromUnixTime" { (0 - DAYS_1900) as f64 * 86400.0 } else { 0.0 };
            let t = a.first().and_then(num::num_f64)?;
            Some(D::from_abs(t + off, 6)?.to_expr())
        }
        "DateString" => {
            let (d, spec) = match a.len() {
                0 => (now(), None),
                1 if a[0].as_str().is_some_and(|s| element(&now(), s).is_some()) && parse_date(a[0].as_str().unwrap_or("")).is_none() => (now(), Some(a[0].clone())),
                _ => {
                    if let Some(ds) = dates_in(&a[0]) {
                        // a list of dates
                        let mut out = Vec::new();
                        for d in ds {
                            out.push(Expr::string(&date_string(&d, a.get(1))?));
                        }
                        return Some(Ok(Some(Expr::list(out))));
                    }
                    (date_of(&a[0])?, a.get(1).cloned())
                }
            };
            Some(Expr::string(&date_string(&d, spec.as_ref())?))
        }
        "DateValue" => {
            if !argr(k, e, 1, 2) {
                return Some(Ok(None));
            }
            let (target, el) = if a.len() == 1 { (None, &a[0]) } else { (Some(&a[0]), &a[1]) };
            let mut get = |d: &D| -> Option<Expr> {
                if el.is_list() {
                    el.args().iter().map(|x| value_of(d, x.as_str()?)).collect::<Option<Vec<_>>>().map(Expr::list)
                } else {
                    value_of(d, el.as_str()?)
                }
            };
            match target {
                None => get(&now()),
                Some(t) => each(t, &mut get),
            }
        }
        "DayName" => match a.first() {
            None => Some(Expr::sym(DAYS[now().weekday()])),
            Some(x) => each(x, &mut |d| Some(Expr::sym(DAYS[d.weekday()]))),
        },
        "LeapYearQ" => {
            let y = match a.first() {
                Some(x) if x.is_number() => num::num_f64(x)? as i64,
                Some(x) => date_of(x)?.y,
                None => return Some(Ok(None)),
            };
            Some(Expr::boolean(leap(y)))
        }
        "DatePlus" => {
            if !argr(k, e, 1, 2) {
                return Some(Ok(None));
            }
            let (target, by) = if a.len() == 1 { (None, &a[0]) } else { (Some(&a[0]), &a[1]) };
            let st = steps(by)?;
            let mut go = |d: &D| {
                let mut r = *d;
                for (n, u) in &st {
                    r = add(r, *n, u)?;
                }
                Some(r.to_expr())
            };
            match target {
                None => go(&now().with_granularity(3)),
                Some(t) => each(t, &mut go),
            }
        }
        "DateDifference" => {
            if !argr(k, e, 2, 3) {
                return Some(Ok(None));
            }
            let (d1, d2) = (date_of(&a[0])?, date_of(&a[1])?);
            match a.get(2) {
                None => Some(number(difference(&d1, &d2, "Day"))),
                Some(u) if u.as_str().and_then(unit_of).is_some() => Some(number(difference(&d1, &d2, unit_of(u.as_str()?)?))),
                Some(u) if u.is_list() => {
                    // {"Year", "Month", "Day"}: whole years, then whole months, then the rest
                    let units: Option<Vec<&str>> = u.args().iter().map(|x| x.as_str().and_then(unit_of)).collect();
                    let units = units?;
                    let mut cur = d1;
                    let mut out = Vec::new();
                    for (i, un) in units.iter().enumerate() {
                        let v = difference(&cur, &d2, un);
                        let take = if i + 1 < units.len() { v.trunc() } else { v };
                        out.push(Expr::list(vec![number(take), Expr::string(un)]));
                        cur = add(cur, take, un)?;
                    }
                    Some(Expr::list(out))
                }
                _ => None,
            }
        }
        "DateRange" => {
            if !argr(k, e, 2, 3) {
                return Some(Ok(None));
            }
            let (d1, d2) = (date_of(&a[0])?, date_of(&a[1])?);
            let st = match a.get(2) {
                Some(x) => steps(x)?,
                None => vec![(1.0, if d1.n <= 2 { if d1.n == 1 { "Year" } else { "Month" } } else { "Day" })],
            };
            if st.len() != 1 || st[0].0 <= 0.0 {
                return Some(Ok(None));
            }
            let (n, u) = st[0];
            let mut out = Vec::new();
            let mut i = 0.0;
            while let Some(d) = add(d1, n * i, u) {
                if d.abs() > d2.abs() + 1e-6 || out.len() > 1_000_000 {
                    break;
                }
                out.push(d.to_expr());
                i += 1.0;
            }
            Some(Expr::list(out))
        }
        "MovingAverage" | "MovingMedian" => {
            if !argr(k, e, 2, 2) || !a[0].is_list() {
                return Some(Ok(None));
            }
            let n = num::num_f64(&a[1]).map(|x| x as usize).filter(|n| *n >= 1)?;
            let xs = a[0].args();
            if n > xs.len() {
                k.message(name, "arg2", "The window is longer than the list.");
                return Some(Ok(None));
            }
            let f = if name == "MovingAverage" { "Mean" } else { "Median" };
            let mut out = Vec::new();
            for w in xs.windows(n) {
                out.push(match k.eval(&c(f, vec![Expr::list(w.to_vec())])) {
                    Ok(v) => v,
                    Err(fl) => return Some(Err(fl)),
                });
            }
            Some(Expr::list(out))
        }
        "ExponentialMovingAverage" => {
            if !argr(k, e, 2, 2) || !a[0].is_list() || a[0].args().is_empty() {
                return Some(Ok(None));
            }
            let alpha = a[1].clone();
            let xs = a[0].args();
            let mut y = xs[0].clone();
            let mut out = vec![y.clone()];
            for x in &xs[1..] {
                // y + alpha (x - y)
                y = match k.eval(&c("Plus", vec![y.clone(), c("Times", vec![alpha.clone(), c("Plus", vec![x.clone(), c("Times", vec![Expr::int(-1), y.clone()])])])])) {
                    Ok(v) => v,
                    Err(fl) => return Some(Err(fl)),
                };
                out.push(y.clone());
            }
            Some(Expr::list(out))
        }
        "Ratios" => {
            if !argr(k, e, 1, 1) || !a[0].is_list() {
                return Some(Ok(None));
            }
            let xs = a[0].args();
            let mut out = Vec::new();
            for w in xs.windows(2) {
                out.push(match k.eval(&c("Divide", vec![w[1].clone(), w[0].clone()])) {
                    Ok(v) => v,
                    Err(fl) => return Some(Err(fl)),
                });
            }
            Some(Expr::list(out))
        }
        "DateListPlot" => return Some(date_list_plot(k, e)),
        _ => return None,
    };
    Some(Ok(r))
}

fn date_string(d: &D, spec: Option<&Expr>) -> Option<String> {
    match spec {
        None => Some(match d.n {
            1..=3 => element(d, "Date")?,
            _ => element(d, "DateTime")?,
        }),
        Some(s) if s.as_str().is_some() => {
            let s = s.as_str()?;
            element(d, s).or_else(|| Some(s.to_string()))
        }
        Some(l) if l.is_list() => {
            let mut out = String::new();
            for x in l.args() {
                let s = x.as_str()?;
                out.push_str(&element(d, s).unwrap_or_else(|| s.to_string()));
            }
            Some(out)
        }
        _ => None,
    }
}

/// Compare two dates (for Less, Greater, ...).
pub fn compare(a: &Expr, b: &Expr) -> Option<std::cmp::Ordering> {
    if !(a.has_head("DateObject") && b.has_head("DateObject")) {
        return None;
    }
    date_of(a)?.abs().partial_cmp(&date_of(b)?.abs())
}

// ---------------------------------------------------------------------------
// DateListPlot
// ---------------------------------------------------------------------------

/// DateListPlot[{{date, v}, ...}] or several such series, or
/// DateListPlot[{v1, v2, ...}, start] (one value per day from start).
/// Drawn as ListLinePlot over decimal years (long spans) or days, with date labels.
fn date_list_plot(k: &mut Kernel, e: &Expr) -> R<Option<Expr>> {
    let a = e.args();
    if a.is_empty() {
        return Ok(None);
    }
    let mut opts: Vec<Expr> = a[1..].iter().filter(|x| x.has_head("Rule") || x.has_head("RuleDelayed")).cloned().collect();
    let plain: Vec<&Expr> = a[1..].iter().filter(|x| !(x.has_head("Rule") || x.has_head("RuleDelayed"))).collect();
    let is_pair = |p: &Expr| p.is_list() && p.args().len() == 2 && date_of(&p.args()[0]).is_some() && !p.args()[0].is_number();
    // one series or several
    let series: Vec<Vec<(f64, Expr)>> = if !plain.is_empty() && a[0].is_list() && a[0].args().iter().all(|x| !x.is_list()) {
        // values from a start date, one per day
        let start = match date_of(plain[0]) {
            Some(d) => d,
            None => return Ok(None),
        };
        vec![a[0].args().iter().enumerate().filter_map(|(i, v)| add(start, i as f64, "Day").map(|d| (d.abs(), v.clone()))).collect()]
    } else if a[0].is_list() && !a[0].args().is_empty() && a[0].args().iter().all(is_pair) {
        vec![a[0].args().iter().map(|p| (date_of(&p.args()[0]).map(|d| d.abs()).unwrap_or(0.0), p.args()[1].clone())).collect()]
    } else if a[0].is_list() && !a[0].args().is_empty() && a[0].args().iter().all(|s| s.is_list() && !s.args().is_empty() && s.args().iter().all(is_pair)) {
        a[0].args().iter().map(|s| s.args().iter().map(|p| (date_of(&p.args()[0]).map(|d| d.abs()).unwrap_or(0.0), p.args()[1].clone())).collect()).collect()
    } else {
        k.message("DateListPlot", "ldata", "DateListPlot needs {{date, value}, ...} pairs, or a list of values and a start date.");
        return Ok(None);
    };
    let all: Vec<f64> = series.iter().flatten().map(|p| p.0).collect();
    if all.is_empty() {
        return Ok(None);
    }
    let (lo, hi) = all.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), x| (l.min(*x), h.max(*x)));
    let span_days = (hi - lo) / 86400.0;
    // long spans: x in decimal years, with plain year ticks; short spans: x in
    // days from the first date, ticked at month (or day) starts
    let long = span_days > 3.0 * 365.0;
    let to_x = |t: f64| -> f64 {
        if long {
            let d = match D::from_abs(t, 6) {
                Some(d) => d,
                None => return f64::NAN,
            };
            let start = D { y: d.y, mo: 1, d: 1, h: 0, mi: 0, s: 0.0, n: 1 }.abs();
            let end = D { y: d.y + 1, mo: 1, d: 1, h: 0, mi: 0, s: 0.0, n: 1 }.abs();
            d.y as f64 + (t - start) / (end - start)
        } else {
            (t - lo) / 86400.0
        }
    };
    let data: Vec<Expr> = series
        .iter()
        .map(|s| Expr::list(s.iter().filter(|(_, v)| !v.has_head("Missing") && !v.is_null()).map(|(t, v)| Expr::list(vec![Expr::Real(to_x(*t)), v.clone()])).collect()))
        .collect();
    if !long && !opts.iter().any(|o| o.args().first().is_some_and(|x| x.is_sym("Ticks"))) {
        let first = match D::from_abs(lo, 3) {
            Some(f) => f,
            None => return Ok(None),
        };
        let mut ticks = Vec::new();
        // as many labels as fit across the plot: about 70 pixels each, with
        // less room when a legend takes the right-hand side
        let opt_of = |name: &str| opts.iter().find(|o| o.args().first().is_some_and(|x| x.is_sym(name))).map(|o| o.args()[1].clone());
        let mut width = crate::graphics::build::image_width(opt_of("ImageSize").as_ref(), 400.0) as f64;
        if opt_of("PlotLegends").is_some() {
            width *= 0.7;
        }
        let fit = ((width - 60.0) / 70.0).floor().max(2.0);
        if span_days > 45.0 {
            // month starts, every 1, 2, 3, 4, 6 or 12 months (whichever is the
            // smallest that fits), on months that divide the year evenly
            let months = (span_days / 30.44).ceil() + 1.0;
            let every = [1, 2, 3, 4, 6, 12, 24, 36].into_iter().find(|e| (months / *e as f64).ceil() <= fit).unwrap_or(36);
            let mut d = D { y: first.y, mo: first.mo, d: 1, h: 0, mi: 0, s: 0.0, n: 2 };
            while d.abs() <= hi {
                if d.abs() >= lo && ((d.y * 12 + d.mo - 1) % every) == 0 {
                    ticks.push(Expr::list(vec![Expr::Real((d.abs() - lo) / 86400.0), Expr::string(&format!("{} {}", &MONTHS[(d.mo - 1) as usize][..3], d.y))]));
                }
                d = match add(d, 1.0, "Month") {
                    Some(d) => d,
                    None => break,
                };
            }
        } else {
            let every = ((span_days / (fit + 1.0)).ceil() as i64).max(1);
            let mut i = 0;
            while (i as f64) <= span_days {
                let d = match add(first, i as f64, "Day") {
                    Some(d) => d,
                    None => break,
                };
                ticks.push(Expr::list(vec![Expr::Real((d.abs() - lo) / 86400.0), Expr::string(&format!("{} {}", d.d, &MONTHS[(d.mo - 1) as usize][..3]))]));
                i += every;
            }
        }
        opts.push(c("Rule", vec![Expr::sym("Ticks"), Expr::list(vec![Expr::list(ticks), Expr::sym("Automatic")])]));
    }
    let data = if data.len() == 1 { data.into_iter().next().unwrap() } else { Expr::list(data) };
    let mut args = vec![data];
    args.extend(opts);
    Ok(Some(k.eval(&c("ListLinePlot", args))?))
}
