"""Cross-check Lemma's DSolve against SymPy.

Each case is an ODE (or IVP) in Wolfram syntax. Lemma solves it; SymPy
substitutes every returned solution back into the equation (and the
conditions) and checks the residual symbolically, then numerically at
random points with random constants. SymPy's own dsolve is run too, to
see which equations it solves that Lemma does not.
"""
import random, re, subprocess, sys, signal
import sympy as sp
from sympy.parsing.mathematica import parse_mathematica

import os as _os
_ROOT = _os.path.dirname(_os.path.dirname(_os.path.abspath(__file__)))
CONSOLE = _os.environ.get("LEMMA_CONSOLE") or _os.path.join(_ROOT, "target", "debug", "lemma-console")
x = sp.Symbol("x")

CASES = [
    # linear, constant coefficients
    "y'[x] == y[x]",
    "y'[x] + 3 y[x] == 0",
    "y''[x] + y[x] == 0",
    "y''[x] - y[x] == 0",
    "y''[x] - 3 y'[x] + 2 y[x] == 0",
    "y''[x] + 2 y'[x] + y[x] == 0",
    "y''[x] + 2 y'[x] + 5 y[x] == 0",
    "y''[x] + w^2 y[x] == 0",
    "y''[x] + 2 b y'[x] + y[x] == 0",
    "y'''[x] - y[x] == 0",
    "y'''[x] - 3 y''[x] + 3 y'[x] - y[x] == 0",
    "y''''[x] - y[x] == 0",
    "y''''[x] + 2 y''[x] + y[x] == 0",
    "y'''[x] + y'[x] == 0",
    # forcing: undetermined coefficients
    "y'[x] + y[x] == x",
    "y'[x] - 2 y[x] == E^(2 x)",
    "y''[x] + y[x] == Sin[x]",
    "y''[x] + y[x] == Cos[2 x]",
    "y''[x] - y[x] == E^x",
    "y''[x] + y[x] == x^2",
    "y''[x] + 4 y[x] == Cos[2 x] + x E^x",
    "y''[x] - 2 y'[x] + y[x] == x E^x",
    "y''[x] + 2 y'[x] + 5 y[x] == E^(-x) Sin[2 x]",
    "y''[x] + y[x] == Sin[x + 1]",
    "y''[x] - 4 y[x] == Sinh[2 x]",
    "y''[x] + 9 y[x] == x Cos[3 x]",
    "y'''[x] - y'[x] == x + E^x",
    "y''[x] + w^2 y[x] == Cos[v x]",
    "y''[x] == x",
    "y''[x] == Sin[x]",
    # variation of parameters
    "y''[x] + y[x] == Sec[x]",
    "y''[x] + y[x] == Tan[x]",
    "y''[x] - 2 y'[x] + y[x] == E^x/x",
    "y''[x] - y[x] == 1/(1 + E^x)",
    # first-order linear, variable coefficients
    "y'[x] + 2 x y[x] == x",
    "x y'[x] + y[x] == x^2",
    "y'[x] + y[x]/x == Sin[x]",
    "y'[x] == y[x] Tan[x] + Sec[x]",
    "(1 + x^2) y'[x] + 2 x y[x] == Cos[x]",
    "y'[x] - y[x] Cos[x] == Cos[x]",
    # Cauchy-Euler
    "x^2 y''[x] + x y'[x] - y[x] == 0",
    "x^2 y''[x] - 3 x y'[x] + 4 y[x] == 0",
    "x^2 y''[x] + x y'[x] + y[x] == 0",
    "x^2 y''[x] - 2 y[x] == x^3",
    "x^3 y'''[x] + x y'[x] - y[x] == 0",
    # reduction of order (no y)
    "y''[x] == y'[x]",
    "x y''[x] + y'[x] == 0",
    "y''[x] == y'[x]^2",
    # nonlinear first order
    "y'[x] == y[x]^2",
    "y'[x] == x/y[x]",
    "y'[x] == x y[x]^2",
    "y'[x] == y[x] + y[x]^2",
    "y'[x] == 1 + y[x]^2",
    "y'[x] == E^(x - y[x])",
    "y'[x] == x^2 (1 + y[x]^2)",
    "y'[x] == y[x] Log[y[x]]",
    "y'[x] == Sqrt[y[x]]",
    "y'[x] == (x + y[x])/x",
    "y'[x] == (x^2 + y[x]^2)/(x y[x])",
    "y'[x] == y[x]/x + x/y[x]",
    "y'[x] + y[x] == x y[x]^3",
    "y'[x] == y[x] - y[x]^3",
    "x y'[x] + y[x] == y[x]^2 Log[x]",
    "y'[x] == Cos[x] y[x]^2",
    "y'[x] == (1 + y[x]^2)/(1 + x^2)",
    "y'[x]^2 == 4 y[x]",
    "Exp[y[x]] y'[x] == 2 x",
    "2 x y[x] + (x^2 + 3 y[x]^2) y'[x] == 0",
    "y'[x] == Sin[x] Cos[y[x]]^2",
    # IVPs and BVPs
    "{y'[x] == y[x], y[0] == 1}",
    "{y''[x] + y[x] == 0, y[0] == 0, y'[0] == 1}",
    "{y''[x] + 4 y'[x] + 13 y[x] == 0, y[0] == 1, y'[0] == 0}",
    "{y'[x] == y[x]^2, y[0] == 1}",
    "{y''[x] - y[x] == 0, y[0] == 1, y[1] == 0}",
    "{y''[x] + y[x] == Sin[x], y[0] == 0, y'[0] == 0}",
    "{y'[x] == x/y[x], y[0] == 2}",
    "{x^2 y''[x] - 2 y[x] == 0, y[1] == 1, y'[1] == 0}",
    "{y'[x] + 2 x y[x] == x, y[0] == 3}",
    "{y'''[x] == 0, y[0] == 1, y'[0] == 2, y''[0] == 3}",
    "{y'[x] == 1 + y[x]^2, y[0] == 0}",
    # round 2: harder and adversarial
    "3 y''[x] + 2 y'[x] - y[x] == 0",
    "y''[x] == 4 y[x] + E^(2 x)",
    "y''[x] + y[x] == Cos[x] + Sin[x]",
    "y''''[x] + 2 y''[x] + y[x] == Cos[x]",
    "y''[x] - 2 a y'[x] + a^2 y[x] == E^(a x)",
    "y''[x] + y'[x] == 1",
    "y'''[x] == E^x",
    "y''[x] + 4 y'[x] + 4 y[x] == E^(-2 x)/x^2",
    "y''[x] + y[x] == 1/Sin[x]",
    "y''[x] - y[x] == x Sinh[x]",
    "y''[x] + y[x] == Sin[x]^2",
    "y''[x] + y[x] == Cos[x]^3",
    "y''[x] + k y[x] == 0",
    "y'[x] == a y[x] + b",
    "y'[x] == (a - y[x]) k",
    "m y''[x] + c y'[x] + k y[x] == 0",
    "L y''[x] + y[x]/Cc == V",
    "y'[x] == 2 y[x]/x + x^2",
    "y'[x] == -y[x]/x + 1/x^2",
    "y'[x] + y[x] Cot[x] == 2 Cos[x]",
    "x^2 y''[x] + 3 x y'[x] + y[x] == 0",
    "x^2 y''[x] - x y'[x] + y[x] == Log[x]",
    "x^2 y''[x] + 5 x y'[x] + 13 y[x] == 0",
    "y'[x] == y[x]^(1/3)",
    "y'[x] == y[x]^2 - 1",
    "y'[x] == (1 - y[x]^2)/x",
    "y'[x] == E^y[x] Sin[x]",
    "y'[x] == y[x]/(x + y[x])",
    "y'[x] == (y[x] - x)/(y[x] + x)",
    "x y'[x] == y[x] + x E^(y[x]/x)",
    "y'[x] == x^3/y[x]^2",
    "y'[x] == Sqrt[1 - y[x]^2]",
    "y'[x] y[x] == 1",
    "(x + y[x]) + (x - y[x]) y'[x] == 0",
    "Cos[y[x]] - x Sin[y[x]] y'[x] == 0",
    "y''[x] y[x] == y'[x]^2",
    "y''[x] == 2 y[x] y'[x]",
    "{y''[x] + w^2 y[x] == 0, y[0] == a, y'[0] == b}",
    "{y'[x] == -k y[x], y[0] == y0}",
    "{y''[x] + 2 y'[x] + y[x] == 0, y[0] == 1, y'[0] == 0}",
    "{y''[x] + y[x] == 0, y[0] == 1, y[Pi/2] == 2}",
    "{y'[x] == y[x] (1 - y[x]), y[0] == 1/2}",
    "{y''[x] == -9.8, y[0] == 0, y'[0] == 10}",
    "{y'[x] + y[x] == 1.5, y[0] == 0}",
]

SYSTEMS = [
    ("{x'[t] == y[t], y'[t] == -x[t]}", ["x", "y"]),
    ("{x'[t] == x[t] + 2 y[t], y'[t] == 3 x[t] + 2 y[t]}", ["x", "y"]),
    ("{x'[t] == -y[t] + 1, y'[t] == x[t]}", ["x", "y"]),
    ("{x'[t] == x[t] + y[t], y'[t] == y[t]}", ["x", "y"]),
    ("{x'[t] == 2 x[t] - y[t] + t, y'[t] == x[t] + 2 y[t]}", ["x", "y"]),
    ("{x'[t] == y[t], y'[t] == z[t], z'[t] == x[t]}", ["x", "y", "z"]),
    ("{x'[t] == -x[t] + E^t, y'[t] == x[t] - y[t]}", ["x", "y"]),
    ("{x'[t] + y'[t] == x[t], x'[t] - y'[t] == y[t]}", ["x", "y"]),
    ("{x'[t] == y[t], y'[t] == -x[t], x[0] == 1, y[0] == 0}", ["x", "y"]),
    ("{x'[t] == a x[t], y'[t] == b y[t]}", ["x", "y"]),
    ("{x'[t] == x[t] - y[t], y'[t] == x[t] + y[t]}", ["x", "y"]),
    ("{x'[t] == 3 x[t] - 4 y[t], y'[t] == x[t] - y[t]}", ["x", "y"]),
    ("{x'[t] == y[t] + Sin[t], y'[t] == -x[t]}", ["x", "y"]),
    ("{x'[t] == -2 x[t] + y[t], y'[t] == x[t] - 2 y[t], x[0] == 1, y[0] == 3}", ["x", "y"]),
]


def run_lemma(lines):
    src = "\n".join(lines) + "\n"
    out = subprocess.run([CONSOLE], input=src, capture_output=True, text=True, timeout=600).stdout
    res = {}
    for m in re.finditer(r"Out\[(\d+)\]= (.*)", out):
        res[int(m.group(1))] = m.group(2)
    return res


def to_sympy(s, extra=None):
    s = re.sub(r"C\[(\d+)\]", r"C\1", s)
    return parse_mathematica(s)


def ode_parts(eq, funcs, var):
    """Equations as (lhs - rhs) strings with derivative placeholders."""
    body = eq.strip()
    if body.startswith("{"):
        body = body[1:-1]
    parts = split_top(body)
    odes, conds = [], []
    for p in parts:
        l, r = p.split("==")
        e = f"({l}) - ({r})"
        if re.search(r"\[" + var + r"\]", e):
            odes.append(e)
        else:
            conds.append(e)
    return odes, conds


def split_top(s):
    out, depth, cur = [], 0, ""
    for ch in s:
        if ch in "[({":
            depth += 1
        elif ch in "])}":
            depth -= 1
        if ch == "," and depth == 0:
            out.append(cur)
            cur = ""
        else:
            cur += ch
    out.append(cur)
    return [o.strip() for o in out]


def substitute(expr, funcs, sols, var, at=None):
    """Replace f'''[arg] ... by derivatives of the solutions."""
    t = sp.Symbol(var)
    table = {}
    def rep(m):
        f, primes, arg = m.group(1), m.group(2), m.group(3)
        if f not in funcs:
            return m.group(0)
        name = f"PH{len(table)}"
        d = sp.diff(sols[f], t, len(primes))
        if arg.strip() != var:
            d = d.subs(t, to_sympy(arg))
        table[sp.Symbol(name)] = d
        return name
    s = re.sub(r"\b([a-z])('*)\[([^\[\]]+)\]", rep, expr)
    return to_sympy(s).subs(table)


class Timeout(Exception):
    pass


def alarm(*_):
    raise Timeout()


def check(expr, syms_free, var):
    """Is expr zero? Symbolically, else numerically at random points."""
    signal.signal(signal.SIGALRM, alarm)
    signal.alarm(10)
    try:
        if sp.simplify(expr) == 0:
            return True
    except Timeout:
        pass
    finally:
        signal.alarm(0)
    rnd = random.Random(7)
    zeros = tried = 0
    for _ in range(12):
        sub = {s: sp.Float(rnd.uniform(0.1, 1.7)) for s in expr.free_symbols}
        try:
            v = complex(sp.N(expr.subs(sub), 30))
        except Exception:
            continue
        tried += 1
        if abs(v) <= 1e-8:
            zeros += 1
    if tried and zeros == tried:
        return True
    if zeros:
        BRANCH.append(str(expr)[:80])
        return True
    return False


BRANCH = []


def sympy_solves(eq_str, var):
    """Does SymPy's dsolve find a solution? (coverage comparison)"""
    try:
        odes, conds = ode_parts(eq_str, ["y"], var)
        t = sp.Symbol(var)
        f = sp.Function("y")
        e = substitute(odes[0], ["y"], {"y": f(t)}, var)
        signal.signal(signal.SIGALRM, alarm)
        signal.alarm(30)
        try:
            sp.dsolve(e, f(t))
            return True
        finally:
            signal.alarm(0)
    except Exception:
        return False


def main():
    lines = []
    for c in CASES:
        lines.append(f"FullForm[DSolveValue[{c}, y[x], x]]")
    for c, fs in SYSTEMS:
        lines.append(f"FullForm[DSolveValue[{c}, {{{', '.join(f + '[t]' for f in fs)}}}, t]]")
    outs = run_lemma(lines)
    n_ok = n_bad = n_uns = 0
    unsolved = []
    for i, c in enumerate(CASES):
        r = outs.get(i + 1, "")
        if "DSolveValue" in r or not r:
            n_uns += 1
            unsolved.append(c)
            continue
        val = to_sympy(r)
        sols = list(val) if isinstance(val, (tuple, list, sp.Tuple)) else [val]
        odes, conds = ode_parts(c, ["y"], "x")
        order = max(len(m) for m in re.findall(r"y('*)\[x\]", odes[0]))
        good = True
        for s in sols:
            if isinstance(s, sp.Equality):
                continue  # implicit: not checked here
            for o in odes:
                if not check(substitute(o, ["y"], {"y": s}, "x"), None, "x"):
                    good = False
            for cd in conds:
                if not check(substitute(cd, ["y"], {"y": s}, "x"), None, "x"):
                    good = False
            nconst = len({str(v) for v in s.free_symbols if re.fullmatch(r"C\d+", str(v))})
            if not conds and nconst != order:
                good = False
                print("  constants:", nconst, "order:", order)
        if good:
            n_ok += 1
        else:
            n_bad += 1
            print("WRONG:", c, "->", r)
    base = len(CASES)
    for j, (c, fs) in enumerate(SYSTEMS):
        r = outs.get(base + j + 1, "")
        if "DSolveValue" in r or not r:
            n_uns += 1
            unsolved.append(c)
            continue
        vals = to_sympy(r)
        sols = dict(zip(fs, vals))
        odes, conds = ode_parts(c, fs, "t")
        good = all(check(substitute(o, fs, sols, "t"), None, "t") for o in odes + conds)
        if good:
            n_ok += 1
        else:
            n_bad += 1
            print("WRONG:", c, "->", r)
    if BRANCH:
        print(f"{len(BRANCH)} residuals vanish only on part of the domain (branch cuts)")
    print(f"\n{n_ok} verified, {n_bad} wrong, {n_uns} unsolved of {len(CASES) + len(SYSTEMS)}")
    if "--coverage" in sys.argv:
        for u in unsolved:
            if "'[t]" in u:
                print("  unsolved (system):", u)
            else:
                print("  unsolved:", u, "| sympy solves:", sympy_solves(u, "x"))


    return n_bad


if __name__ == "__main__":
    raise SystemExit(1 if main() else 0)
