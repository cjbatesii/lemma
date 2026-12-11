"""Build the Lemma manual: run its examples, then make the website and the PDF.

    python docs/manual/build.py check   run every example and compare with the lock
                                        file; check every built-in is documented
    python docs/manual/build.py update  run the examples and rewrite the lock file
    python docs/manual/build.py html    the website, in docs/manual/_build/site
    python docs/manual/build.py pdf     the PDF, docs/manual/_build/Lemma-Manual.pdf
    python docs/manual/build.py all     both
    python docs/manual/build.py show X  run the files whose names contain X and
                                        print each example with its output

Sources are Markdown files in chapters/ and reference/. A code block marked
```lemma is run through the Lemma console, one session per file (so a later
block sees an earlier block's definitions), from the examples/ folder (so
"data/diabetes.csv" means the same as in the notebooks). Its outputs, printed
lines and messages are written in below it, and pictures become figures.
```{.lemma .noeval} shows code without running it; .nocheck runs it but
leaves its output out of the comparison (for times and random numbers);
.noweb leaves out the Try-it link (for files the web version does not have).

The lock file records every checked output, so a change to Lemma that alters
an example fails `check` until the manual is updated on purpose.
"""
import html, json, os, re, shutil, subprocess, sys, urllib.parse

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
BUILD = os.path.join(HERE, "_build")
LOCK = os.path.join(HERE, "examples.lock.json")
CONSOLE = os.environ.get("LEMMA_CONSOLE") or os.path.join(ROOT, "target", "release", "lemma-console")
MARK = "@@lemma-manual-block@@"
NAME = re.compile(r"[$A-Za-z][A-Za-z0-9$]*")
GRAPHIC_HEADS = ("Graphics", "Graphics3D", "GraphicsRow", "Manipulate")


def sources():
    out = []
    for part in ("chapters", "reference"):
        d = os.path.join(HERE, part)
        for f in sorted(os.listdir(d)):
            if f.endswith(".md"):
                out.append((part, f[:-3], os.path.join(d, f)))
    return out


FENCE = re.compile(r"^```(?:lemma|\{\.lemma([^}]*)\})[ \t]*\n(.*?)^```[ \t]*$", re.M | re.S)


def blocks(text):
    """(start, end, code, classes) for each lemma block."""
    out = []
    for m in FENCE.finditer(text):
        classes = set(re.findall(r"\.([\w-]+)", m.group(1) or ""))
        out.append((m.start(), m.end(), m.group(2).rstrip("\n"), classes))
    return out


# ---------------------------------------------------------------------------
# Running the examples
# ---------------------------------------------------------------------------

def run_file(name, codes, figdir):
    """Run code blocks in one console session; return per-block lists of
    ("out" | "print" | "message", text, out_number)."""
    script = []
    for code in codes:
        script.append(code)
        script.append(f'Print["{MARK}"]')
    # export every graphic output, by its Out number
    heads = " | ".join(GRAPHIC_HEADS)
    # (a list of graphics is drawn side by side, as the notebook does)
    script.append(
        f'Do[With[{{g = Out[i]}}, Which[MatchQ[Head[g], {heads}], '
        f'Export["{figdir}/{name}-" <> ToString[i] <> ".svg", g], '
        f'MatchQ[g, {{(_Graphics | _Graphics3D)..}}], '
        f'Export["{figdir}/{name}-" <> ToString[i] <> ".svg", GraphicsRow[g]]]], {{i, 1, 5000}}]'
    )
    r = subprocess.run([CONSOLE], input="\n".join(script) + "\n", capture_output=True, text=True,
                       cwd=os.path.join(ROOT, "examples"), timeout=900)
    if r.returncode != 0:
        raise SystemExit(f"{name}: the console stopped (exit {r.returncode}): {r.stderr[-2000:]}")
    lines = r.stdout.splitlines()[1:]  # the banner
    res = [[]]
    cur = None
    for raw in lines:
        # the prompt, and the 8-space prompts of any continuation lines of the input
        line = re.sub(r"^(?:In\[\d+\]:= ?(?: {8})*)+", "", raw)
        if line.strip() == MARK:
            res.append([])
            cur = None
            continue
        m = re.match(r"Out\[(\d+)\]= (.*)$", line)
        if m:
            cur = ["out", m.group(2), int(m.group(1))]
            res[-1].append(cur)
            continue
        if not line.strip() and cur is None:
            continue
        if cur is not None and cur[0] == "out" and line.startswith(" " * (len("Out[]= ") + len(str(cur[2])))):
            # a continuation line of a multi-line output (MatrixForm, TableForm)
            cur[1] += "\n" + line[len("Out[]= ") + len(str(cur[2])):]
            continue
        if not line.strip():
            cur = None
            continue
        kind = "message" if re.match(r"^[\w$`]+::[\w$]+: ", line) else "print"
        cur = [kind, line, None]
        res[-1].append(cur)
    res = res[: len(codes)]
    while len(res) < len(codes):
        res.append([])
    # the third element names the block's figure file, for a graphic output
    return [[(x[0], x[1], f"{name}-{x[2]}" if x[2] is not None else None) for x in b] for b in res]


def run_blocks(part, name, codes, figdir):
    """A guide chapter runs in one session, like a notebook; each reference
    example runs in a session of its own, so entries cannot affect each other."""
    if part != "reference":
        return run_file(name, codes, figdir)
    return [run_file(f"{name}-b{j}", [code], figdir)[0] for j, code in enumerate(codes)]


def is_graphic(text):
    one = r"-(?:%s)-" % "|".join(GRAPHIC_HEADS)
    return re.fullmatch(r"%s|\{%s(?:, %s)*\}" % (one, one, one), text.strip()) is not None


def run_all():
    """Run every source file's examples; returns {file: [block results]}."""
    if not os.path.exists(CONSOLE):
        raise SystemExit(f"No Lemma console at {CONSOLE}: build it with cargo build --release -p lemma-console")
    figdir = os.path.join(BUILD, "fig")
    if os.path.isdir(figdir):
        shutil.rmtree(figdir)
    os.makedirs(figdir, exist_ok=True)
    results = {}
    for part, name, path in sources():
        text = open(path, encoding="utf-8").read()
        bl = blocks(text)
        run = [b for b in bl if "noeval" not in b[3]]
        out = run_blocks(part, name, [b[2] for b in run], figdir) if run else []
        it = iter(out)
        results[name] = [next(it) if "noeval" not in b[3] else None for b in bl]
        print(f"  {part}/{name}: {len(run)} examples", file=sys.stderr)
    # 3D pictures are large as SVG: keep a PNG of them (only the site and the
    # PDF need pictures, so a check can run without rsvg-convert)
    for f in os.listdir(figdir) if shutil.which("rsvg-convert") else []:
        p = os.path.join(figdir, f)
        if f.endswith(".svg") and os.path.getsize(p) > 300_000:
            subprocess.run(["rsvg-convert", "-z", "1.6", "-o", p[:-4] + ".png", p], check=True)
            os.remove(p)
    return results


def lint(results):
    """Examples that went wrong: a message the block does not expect (class
    .messages says it does), or an input given back unevaluated."""
    problems = []
    for part, name, path in sources():
        text = open(path, encoding="utf-8").read()
        for b, r in zip(blocks(text), results[name]):
            if r is None:
                continue
            code, classes = b[2], b[3]
            msgs = [t for k, t, _ in r if k == "message"]
            if msgs and "messages" not in classes:
                problems.append(f"{name}: unexpected message from {code.splitlines()[0][:70]!r}: {msgs[0][:150]}")
            # an output that is just the input again means the form is not supported
            stmts = [l.strip().rstrip(";") for l in code.splitlines() if l.strip() and not l.strip().endswith(";") and not l.strip().startswith("(*")]
            outs = [re.sub(r"\s+", "", t) for k, t, _ in r if k == "out"]
            for st in stmts:
                if re.sub(r"\s+", "", st) in outs and not classes & {"unevaluated", "messages"} and re.match(r"^[A-Z]\w*\[", st):
                    problems.append(f"{name}: came back unevaluated: {st[:90]!r}")
    return problems


def comparable(results):
    """What the lock file records: every checked block's outputs as text."""
    lock = {}
    for part, name, path in sources():
        text = open(path, encoding="utf-8").read()
        entries = []
        for b, r in zip(blocks(text), results[name]):
            if r is None or "nocheck" in b[3]:
                continue
            entries.append({"code": b[2], "output": [[k, t] for k, t, _ in r]})
        lock[name] = entries
    return lock


# ---------------------------------------------------------------------------
# Coverage: every built-in documented
# ---------------------------------------------------------------------------

def documented():
    names = set()
    for part, name, path in sources():
        if part != "reference":
            continue
        for line in open(path, encoding="utf-8"):
            m = re.match(r"^###\s+(.+?)\s*$", line)
            if m:
                names.update(x.strip() for x in m.group(1).split(","))
            m = re.match(r"^\|\s*`([^`]+)`\s*\|", line)
            if m:
                # a table's first cell: `Name`, `A, B`, or `Name[args]`
                cell = re.sub(r"\[.*$", "", m.group(1))
                names.update(x.strip() for x in cell.split(","))
    return names


def builtins():
    r = subprocess.run([CONSOLE], input='Print[StringRiffle[Names[], " "]]\n', capture_output=True, text=True)
    line = [l for l in r.stdout.splitlines() if "Names" in l and " " in l and "Out[" not in l]
    words = re.sub(r"In\[\d+\]:= ?", "", line[0]).split()
    return set(words)


def coverage():
    missing = sorted(builtins() - documented())
    return missing


# ---------------------------------------------------------------------------
# Markdown with outputs, for Pandoc
# ---------------------------------------------------------------------------

TITLES = {}


def title_of(path):
    for line in open(path, encoding="utf-8"):
        if line.startswith("# "):
            return line[2:].strip()
    return os.path.basename(path)


def ref_anchors():
    """name -> (page, anchor) for every reference heading or table entry."""
    out = {}
    for part, name, path in sources():
        if part != "reference":
            continue
        for line in open(path, encoding="utf-8"):
            m = re.match(r"^###\s+(.+?)\s*$", line) or re.match(r"^\|\s*`([^`]+)`\s*\|", line)
            if m:
                for x in re.sub(r"\[.*$", "", m.group(1)).split(","):
                    if NAME.fullmatch(x.strip()):
                        out.setdefault(x.strip(), (name, "ref-" + x.strip().replace("$", "S")))
    return out


def try_link(cells):
    doc = {"format": "lemma-notebook", "version": 1, "cells": [{"input": c, "label": "", "outputs": []} for c in cells]}
    return "../#lnb=" + urllib.parse.quote(json.dumps(doc, separators=(",", ":")), safe="")


def render(name, path, results, target, anchors):
    """The source with outputs and figures, as Pandoc Markdown for one target."""
    text = open(path, encoding="utf-8").read()
    if target == "pdf":
        # one document: a page link becomes a link to its chapter or anchor
        text = re.sub(r"\]\((\d\d-[\w-]+)\.html#([^)]+)\)", r"](#\2)", text)
        text = re.sub(r"\]\((\d\d-[\w-]+)\.html\)", r"](#ch-\1)", text)
        text = re.sub(r"^# (.+)$", lambda m: f"# {m.group(1)} {{#ch-{name}}}", text, count=1, flags=re.M)
    bl = blocks(text)
    out = []
    pos = 0
    prior = []
    reference = name in {s[1] for s in sources() if s[0] == "reference"}
    fig = "fig"
    for b, r in zip(bl, results[name]):
        start, end, code, classes = b
        out.append(text[pos:start])
        pos = end
        if "noeval" not in classes:
            prior = [code] if reference else prior + [code]
        if target == "html" and "noweb" not in classes and "noeval" not in classes:
            out.append('```{=html}\n<a class="try" href="%s" title="Open %s in the web version">Try it</a>\n```\n' % (html.escape(try_link(prior)), "this example" if reference else "this chapter\'s examples, up to here,"))
        out.append("```{.mathematica .input}\n" + code + "\n```\n")
        if r:
            texts = []
            for kind, t, n in r:
                if kind == "out" and is_graphic(t):
                    if texts:
                        out.append("```{.output}\n" + "\n".join(texts) + "\n```\n")
                        texts = []
                    base = n
                    ext = ".png" if os.path.exists(os.path.join(BUILD, "fig", base + ".png")) else ".svg"
                    if target == "pdf" and ext == ".svg":
                        ext = ".pdf"
                    out.append(f"\n![]({fig}/{base}{ext}){{.figure}}\n")
                else:
                    texts.append(t)
            if texts:
                out.append("```{.output}\n" + "\n".join(texts) + "\n```\n")
    out.append(text[pos:])
    md = "".join(out)
    # reference headings get one anchor per name
    def heading(m):
        names = [x.strip() for x in m.group(1).split(",")]
        if not all(NAME.fullmatch(n) for n in names):
            return m.group(0)
        extra = "".join(f'[]{{#ref-{n.replace("$", "S")}}}' for n in names[1:])
        return f"### {m.group(1)} {{#ref-{names[0].replace('$', 'S')}}}\n{extra}\n" if extra else f"### {m.group(1)} {{#ref-{names[0].replace('$', 'S')}}}\n"
    if name in {s[1] for s in sources() if s[0] == "reference"}:
        md = re.sub(r"^###\s+(.+?)\s*$\n", heading, md, flags=re.M)
        md = re.sub(r"^\|\s*`([^`]+)`\s*\|", lambda m: "| " + "".join(f'[]{{#ref-{x.strip().replace("$", "S")}}}' for x in re.sub(r"\[.*$", "", m.group(1)).split(",")) + f"`{m.group(1)}` |", md, flags=re.M)
    # `Name` in the text links to its reference entry (not inside code blocks or headings)
    def link(m):
        n = m.group(1)
        if n not in anchors:
            return m.group(0)
        page, anchor = anchors[n]
        href = f"#{anchor}" if target == "pdf" else (f"#{anchor}" if page == name else f"{page}.html#{anchor}")
        return f"[`{n}`]({href})"
    parts = re.split(r"(^```.*?^```[ \t]*$|^#.*$)", md, flags=re.M | re.S)
    for i in range(0, len(parts), 2):
        parts[i] = re.sub(r"(?<!\[)`([A-Z$][A-Za-z0-9$]*)`(?!\])", link, parts[i])
    return "".join(parts)


# ---------------------------------------------------------------------------
# Website
# ---------------------------------------------------------------------------

def build_html(results):
    site = os.path.join(BUILD, "site")
    if os.path.isdir(site):
        shutil.rmtree(site)
    os.makedirs(site)
    shutil.copytree(os.path.join(BUILD, "fig"), os.path.join(site, "fig"))
    for f in ("style.css", "search.js"):
        shutil.copy(os.path.join(HERE, "assets", f), site)
    anchors = ref_anchors()
    srcs = sources()
    nav = {"chapters": [], "reference": []}
    for part, name, path in srcs:
        nav[part].append((name, title_of(path)))
    def nav_html(current):
        items = []
        for part, label in (("chapters", "Guide"), ("reference", "Function reference")):
            items.append(f'<div class="navhead">{label}</div><ul>')
            for name, t in nav[part]:
                cls = ' class="here"' if name == current else ""
                items.append(f'<li><a{cls} href="{name}.html">{html.escape(t)}</a></li>')
            items.append("</ul>")
        items.append('<div class="navhead">More</div><ul><li><a href="functions.html">All functions, A to Z</a></li>'
                     '<li><a href="Lemma-Manual.pdf">The whole manual as a PDF</a></li><li><a href="../">The web version</a></li>'
                     '<li><a href="https://github.com/cjbatesii/lemma">Source on GitHub</a></li></ul>')
        return "\n".join(items)
    index = []
    for i, (part, name, path) in enumerate(srcs):
        md = render(name, path, results, "html", anchors)
        # the first heading is the page title, not an entry in its contents
        md = re.sub(r"^# .*\n", "", md, count=1, flags=re.M)
        prev = srcs[i - 1] if i > 0 else None
        nxt = srcs[i + 1] if i + 1 < len(srcs) else None
        pager = '<nav class="pager">' + (f'<a href="{prev[1]}.html">&larr; {html.escape(title_of(prev[2]))}</a>' if prev else "<span></span>") + \
                (f'<a href="{nxt[1]}.html">{html.escape(title_of(nxt[2]))} &rarr;</a>' if nxt else "<span></span>") + "</nav>"
        r = subprocess.run(["pandoc", "-f", "markdown-tex_math_dollars", "-t", "html5", "--template", os.path.join(HERE, "assets", "page.html"),
                            "--highlight-style", "tango", "--toc", "--toc-depth", "2",
                            "-V", f"nav={nav_html(name)}", "-V", f"pager={pager}", "-V", f"pagetitle={title_of(path)} - Lemma manual",
                            "-M", f"title={title_of(path)}",
                            "-o", os.path.join(site, name + ".html")], input=md, text=True, capture_output=True)
        if r.returncode != 0:
            raise SystemExit(f"pandoc failed on {name}: {r.stderr}")
        # the search index: every heading, with its page and a little text
        cur = None
        for line in md.splitlines():
            m = re.match(r"^(#{1,3})\s+(.+?)(\s*\{#([^}]+)\})?\s*$", line)
            if m:
                cur = {"t": re.sub(r"[`*]", "", m.group(2)), "u": f"{name}.html" + (f"#{m.group(4)}" if m.group(4) else ""), "x": ""}
                index.append(cur)
            elif cur is not None and len(cur["x"]) < 160 and line and not line.startswith(("```", "<", "!", "[]", "|")):
                cur["x"] += re.sub(r"[`*\[\]]|\(#[^)]*\)|\([\w-]+\.html#[^)]*\)", "", line) + " "
    json.dump(index, open(os.path.join(site, "search-index.json"), "w"), separators=(",", ":"))
    # contents page and the A-to-Z list
    def simple(name, title, body_md):
        r = subprocess.run(["pandoc", "-f", "markdown-tex_math_dollars", "-t", "html5", "--template", os.path.join(HERE, "assets", "page.html"),
                            "-V", f"nav={nav_html(name)}", "-V", "pager=", "-V", f"pagetitle={title}",
                            "-o", os.path.join(site, name + ".html")], input=body_md, text=True, capture_output=True)
        if r.returncode != 0:
            raise SystemExit(f"pandoc failed on {name}: {r.stderr}")
    contents = open(os.path.join(HERE, "assets", "index.md"), encoding="utf-8").read()
    contents += "\n\n## The guide\n\n" + "\n".join(f"{i + 1}. [{t}]({n}.html)" for i, (n, t) in enumerate(nav["chapters"]))
    contents += "\n\n## Function reference\n\n" + "\n".join(f"- [{t}]({n}.html)" for n, t in nav["reference"])
    simple("index", "Lemma manual", contents)
    letters = {}
    for n, (page, anchor) in sorted(anchors.items(), key=lambda x: x[0].lstrip("$").lower()):
        letters.setdefault(n.lstrip("$")[0].upper(), []).append(f"[`{n}`]({page}.html#{anchor})")
    simple("functions", "All functions - Lemma manual", "# All functions, A to Z\n\n" + "\n\n".join(f"## {L}\n\n::: az\n" + " &nbsp; ".join(v) + "\n:::" for L, v in letters.items()))
    print(f"  website: {site}", file=sys.stderr)


# ---------------------------------------------------------------------------
# PDF
# ---------------------------------------------------------------------------

def build_pdf(results):
    tex = os.path.join(BUILD, "tex")
    if os.path.isdir(tex):
        shutil.rmtree(tex)
    os.makedirs(os.path.join(tex, "fig"))
    for f in os.listdir(os.path.join(BUILD, "fig")):
        src = os.path.join(BUILD, "fig", f)
        if f.endswith(".svg"):
            subprocess.run(["rsvg-convert", "-f", "pdf", "-o", os.path.join(tex, "fig", f[:-4] + ".pdf"), src], check=True)
        else:
            shutil.copy(src, os.path.join(tex, "fig"))
    anchors = ref_anchors()
    parts = []
    first_ref = True
    for part, name, path in sources():
        md = render(name, path, results, "pdf", anchors)
        if part == "reference" and first_ref:
            parts.append("\n\n```{=latex}\n\\part{Function reference}\n```\n\n")
            first_ref = False
        parts.append(md)
    body = "```{=latex}\n\\part{The guide}\n```\n\n" + "\n\n".join(parts)
    open(os.path.join(tex, "manual.md"), "w", encoding="utf-8").write(body)
    version = re.search(r'^version = "([^"]+)"', open(os.path.join(ROOT, "Cargo.toml")).read(), re.M).group(1)
    r = subprocess.run(["pandoc", "manual.md", "-f", "markdown-tex_math_dollars", "-o", "manual.tex", "--standalone", "--top-level-division=chapter",
                        "--toc", "--toc-depth=1", "--highlight-style", "tango", "--pdf-engine=xelatex",
                        "--lua-filter", os.path.join(HERE, "assets", "output.lua"),
                        "-H", os.path.join(HERE, "assets", "header.tex"),
                        "-V", "documentclass=book", "-V", "classoption=oneside", "-V", "fontsize=11pt",
                        "-V", "mainfont=TeX Gyre Pagella", "-V", "sansfont=TeX Gyre Heros", "-V", "monofont=DejaVu Sans Mono",
                        "-V", "monofontoptions=Scale=0.82", "-V", "geometry=a4paper,margin=2.5cm,headsep=0.7cm",
                        "-V", "colorlinks", "-V", "linkcolor=[HTML]{1F5FA8}", "-V", "urlcolor=[HTML]{1F5FA8}", "-V", "toccolor=black",
                        "-V", "title=Lemma", "-V", "subtitle=The user's manual", "-V", f"date=Version {version}"], cwd=tex, text=True, capture_output=True)
    if r.returncode != 0:
        raise SystemExit(f"pandoc (LaTeX) failed: {r.stderr}")
    for _ in range(2):  # twice, for the contents and page references
        r = subprocess.run(["xelatex", "-interaction=nonstopmode", "-halt-on-error", "manual.tex"], cwd=tex, text=True, capture_output=True)
        if r.returncode != 0:
            raise SystemExit("xelatex failed:\n" + r.stdout[-4000:])
    shutil.copy(os.path.join(tex, "manual.pdf"), os.path.join(BUILD, "Lemma-Manual.pdf"))
    if os.path.isdir(os.path.join(BUILD, "site")):
        shutil.copy(os.path.join(tex, "manual.pdf"), os.path.join(BUILD, "site", "Lemma-Manual.pdf"))
    print(f"  PDF: {os.path.join(BUILD, 'Lemma-Manual.pdf')}", file=sys.stderr)


def show(want):
    """Run the files whose names contain `want` and print each example with its
    output, for proofreading while writing."""
    figdir = os.path.join(BUILD, "fig")
    os.makedirs(figdir, exist_ok=True)
    for part, name, path in sources():
        if want not in name:
            continue
        bl = blocks(open(path, encoding="utf-8").read())
        run = [b for b in bl if "noeval" not in b[3]]
        out = iter(run_blocks(part, name, [b[2] for b in run], figdir))
        for b in bl:
            if "noeval" in b[3]:
                continue
            print("\n>>> " + b[2].replace("\n", "\n... "))
            for k, t, _ in next(out):
                print(("    " if k == "out" else f"  [{k}] ") + t.replace("\n", "\n    "))


def main():
    cmd = sys.argv[1] if len(sys.argv) > 1 else "check"
    if cmd == "show":
        show(sys.argv[2])
        return
    os.makedirs(BUILD, exist_ok=True)
    results = run_all()
    lock_now = comparable(results)
    missing = coverage()
    problems = lint(results)
    for p in problems:
        print("EXAMPLE PROBLEM:", p)
    if cmd == "update":
        json.dump(lock_now, open(LOCK, "w", encoding="utf-8"), indent=1, ensure_ascii=False)
        print(f"lock file updated: {sum(len(v) for v in lock_now.values())} examples", file=sys.stderr)
    elif cmd == "check":
        old = json.load(open(LOCK, encoding="utf-8")) if os.path.exists(LOCK) else {}
        bad = 0
        for name, entries in lock_now.items():
            before = {e["code"]: e["output"] for e in old.get(name, [])}
            for e in entries:
                if e["code"] not in before:
                    print(f"NEW (not in the lock file): {name}: {e['code'][:80]!r}")
                    bad += 1
                elif before[e["code"]] != e["output"]:
                    print(f"CHANGED: {name}: {e['code'][:80]!r}\n  was: {before[e['code']]}\n  now: {e['output']}")
                    bad += 1
        total = sum(len(v) for v in lock_now.values())
        print(f"examples: {total - bad} unchanged, {bad} changed or new")
        print(f"functions documented: {len(builtins()) - len(missing)} of {len(builtins())}")
        if missing:
            print("NOT DOCUMENTED: " + " ".join(missing))
        if bad or missing or problems:
            raise SystemExit(1)
        return
    if cmd in ("html", "all"):
        build_html(results)
    if cmd in ("pdf", "all"):
        build_pdf(results)
    if missing:
        print(f"note: {len(missing)} built-ins are not documented yet", file=sys.stderr)


if __name__ == "__main__":
    main()
