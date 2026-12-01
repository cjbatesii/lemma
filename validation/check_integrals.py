"""Differentiate Lemma's antiderivatives with SymPy and compare."""
import re, random, subprocess, sympy as sp
from sympy.parsing.mathematica import parse_mathematica
import os as _os
_ROOT = _os.path.dirname(_os.path.dirname(_os.path.abspath(__file__)))
CONSOLE = _os.environ.get("LEMMA_CONSOLE") or _os.path.join(_ROOT, "target", "debug", "lemma-console")
F = """x^3 - 2 x + 1 | 1/(1 + x^2) | x/(x^2 - 1) | 1/(x^2 - 4 x + 13) | (x^2 + 1)/(x^3 - x) | Sqrt[1 - x^2]
1/Sqrt[x^2 + 1] | x Sqrt[x + 1] | E^(3 x) | x E^x | x^2 E^(-x) | E^x Sin[x] | x E^(-x) Cos[2 x] | x^2 E^x Sin[x]
Sin[x]^2 | Cos[x]^3 | Sin[x]^2 Cos[x]^2 | Tan[x] | Tan[x]^2 | Sec[x]^3 | Sin[x]/Cos[x]^3 | Sin[x]^2/Cos[x]
Cos[x]^3/Sin[x]^2 | Sec[x] Sin[x] | 1/Sin[x]^2 | Sin[3 x] Sin[x] | Sin[x] Cos[2 x] | x Sin[x] Cos[x] | E^(-x) Sin[x]^2
E^(2 x) Cos[x] Sin[x] | Log[x] | x Log[x] | Log[x]/x^2 | Sqrt[x] Log[x] | Log[x]^2 | ArcTan[x] | x ArcTan[x]
E^x/(1 + E^x) | 1/(1 + E^x) | E^(-x)/(1 + E^x) | E^(2 x)/(1 + E^x)^2 | 1/(E^x + E^(-x)) | E^(x/2)/(1 + E^x)
x/(1 + x^4) | 1/(x (1 + Log[x])) | Cos[x] E^Sin[x] | x^2/(1 + x^3) | 1/(x^2 Sqrt[x^2 - 1]) | Sinh[x]^2 | x Cosh[x]
Cos[y]^(-2) | Sec[x]^2 Tan[x] | 1/(1 - Cos[x]) | x^5 E^(x^2)"""
fs = [f.strip() for f in F.replace("\n", "|").split("|") if f.strip()]
src = "\n".join(f"FullForm[Integrate[{f}, {'y' if 'y' in f else 'x'}]]" for f in fs) + "\n"
out = subprocess.run([CONSOLE], input=src, capture_output=True, text=True).stdout
res = {int(m.group(1)): m.group(2) for m in re.finditer(r"Out\[(\d+)\]= (.*)", out)}
ok = bad = uns = 0
for i, f in enumerate(fs):
    r = res.get(i + 1, "")
    v = sp.Symbol("y" if "y" in f else "x")
    if "Integrate" in r or not r:
        uns += 1; print("unevaluated:", f); continue
    F_ = parse_mathematica(r); f_ = parse_mathematica(f)
    d = sp.diff(F_, v) - f_
    rnd = random.Random(3); good = True
    for _ in range(4):
        val = rnd.uniform(0.15, 0.85)
        z = complex(sp.N(d.subs(v, val), 25)); s = abs(complex(sp.N(f_.subs(v, val), 25))) + 1
        if abs(z) > 1e-9 * s: good = False
    if good: ok += 1
    else: bad += 1; print("WRONG:", f, "->", r)
print(f"{ok} correct, {bad} wrong, {uns} unevaluated of {len(fs)}")
raise SystemExit(1 if bad else 0)
