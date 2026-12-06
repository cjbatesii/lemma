"""Scripts and packages: run examples/scripts/analyze.wl with lemma-console,
the way a person would from the command line, and compare what it prints
with pandas. Also checks exit codes and -code mode."""
import ast, os, re, subprocess, sys, tempfile, shutil
import pandas as pd

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CONSOLE = os.environ.get("LEMMA_CONSOLE") or os.path.join(ROOT, "target", "debug", "lemma-console")
DATA = os.path.join(ROOT, "examples", "data", "diabetes.csv")

work = tempfile.mkdtemp()
shutil.copytree(os.path.join(ROOT, "examples", "scripts"), os.path.join(work, "scripts"))
os.makedirs(os.path.join(work, "data"))
shutil.copy(DATA, os.path.join(work, "data"))
sdir = os.path.join(work, "scripts")

df = pd.read_csv(DATA)
ok = bad = 0

def check(cond, what):
    global ok, bad
    if cond:
        ok += 1
    else:
        bad += 1
        print("DIFFERS:", what)

for col in df.columns:
    r = subprocess.run([CONSOLE, "analyze.wl", "../data/diabetes.csv", col], cwd=sdir, capture_output=True, text=True)
    check(r.returncode == 0, f"{col}: exit code {r.returncode}: {r.stderr}")
    check(r.stderr == "", f"{col}: messages {r.stderr!r}")
    x = df[col].astype(float)
    m = re.search(r"n -> (\d+), mean -> ([-\d.]+), sd -> ([-\d.]+), min -> ([-\d.]+), max -> ([-\d.]+)", r.stdout)
    check(m is not None, f"{col}: no summary in {r.stdout!r}")
    if m:
        n, mean, sd, lo, hi = m.groups()
        check(int(n) == len(x), f"{col}: n {n}")
        check(abs(float(mean) - round(x.mean(), 2)) < 1e-9, f"{col}: mean {mean} vs {x.mean():.4f}")
        check(abs(float(sd) - round(x.std(), 2)) < 1e-9, f"{col}: sd {sd} vs {x.std():.4f}")
        check(float(lo) == x.min() and float(hi) == x.max(), f"{col}: range {lo}..{hi}")
    z = (x - x.mean()) / x.std()
    want = sorted(x[abs(z) > 2.5])
    m = re.search(r"(\d+) outliers beyond 2.5 standard deviations: \{(.*)\}", r.stdout)
    check(m is not None, f"{col}: no outliers line")
    if m:
        got = [float(v) for v in m.group(2).split(",")] if m.group(2).strip() else []
        check(int(m.group(1)) == len(want) and got == want, f"{col}: outliers {got} vs {want}")
    written = os.path.join(sdir, "outliers.csv")
    check(os.path.exists(written), f"{col}: outliers.csv not written")
    if os.path.exists(written):
        vals = [float(l) for l in open(written).read().split()]
        check(vals == want, f"{col}: outliers.csv {vals} vs {want}")
        os.remove(written)

# a missing column ends the script with Exit[2]
r = subprocess.run([CONSOLE, "analyze.wl", "../data/diabetes.csv", "weight"], cwd=sdir, capture_output=True, text=True)
check(r.returncode == 2, f"missing column: exit code {r.returncode}")
# a syntax error fails the script
bad_file = os.path.join(work, "bad.wl")
open(bad_file, "w").write("x = 1\ny = Sin[\n")
r = subprocess.run([CONSOLE, bad_file], capture_output=True, text=True)
check(r.returncode == 1 and "bad.wl:2" in r.stderr, f"syntax error: exit {r.returncode}, {r.stderr!r}")
# -code prints one result
r = subprocess.run([CONSOLE, "-code", "Total[Range[100]]"], capture_output=True, text=True)
check(r.stdout.strip() == "5050", f"-code: {r.stdout!r}")

shutil.rmtree(work)
print(f"scripts: {ok} agree, {bad} differ")
raise SystemExit(1 if bad else 0)
