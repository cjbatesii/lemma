"""Run every cross-check against the reference libraries.

Each check feeds hundreds of inputs to lemma-console and compares the
answers with SymPy, NumPy, SciPy or pandas. Build the console first
(cargo build -p lemma-console); set LEMMA_CONSOLE to use another binary.
"""
import os, subprocess, sys, time

HERE = os.path.dirname(os.path.abspath(__file__))
CHECKS = [
    ("Descriptive statistics, datasets, regression (NumPy, pandas, SciPy)", "check_statistics.py"),
    ("Distributions and hypothesis tests (SciPy)", "check_inference.py"),
    ("Differential equations (SymPy substitution)", "check_odes.py"),
    ("Antiderivatives (SymPy differentiation)", "check_integrals.py"),
    ("Scripts and packages from the command line (pandas)", "check_scripts.py"),
    ("Dates, time series, Excel, SQL, joins and pivots (datetime, pandas, openpyxl, sqlite3)", "check_realdata.py"),
    ("The million-row retail analysis, redone from the Excel file (pandas)", "check_retail.py"),
    ("Logistic regression, classifiers, k-means and PCA (statsmodels, scikit-learn)", "check_models.py"),
    ("ARIMA and seasonal ARIMA fits, forecasts, autocorrelations and Ljung-Box tests (statsmodels)", "check_forecast.py"),
]

failed = []
for title, script in CHECKS:
    print(f"\n=== {title}", flush=True)
    t = time.time()
    r = subprocess.run([sys.executable, "-W", "ignore", os.path.join(HERE, script)])
    print(f"--- {script}: {'ok' if r.returncode == 0 else 'FAILED'} ({time.time() - t:.0f}s)", flush=True)
    if r.returncode:
        failed.append(script)
print("\nAll cross-checks passed." if not failed else f"\nFailed: {', '.join(failed)}")
sys.exit(1 if failed else 0)
