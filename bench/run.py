"""Runs the benchmarks and prints a Markdown table: median wall time and peak memory.

    python bench/run.py path/to/reed [rounds]

Rust, Go and TypeScript (compiled with `tsc`, run by Node.js) join in if they are installed;
their compiling is not part of the times.

Every program is a whole process, so the times include start-up. The programs in the
three languages do the same steps; their outputs are compared before anything is timed.
Memory is shown on Linux and macOS, and only above the ~15 MB of this script itself.
"""
import os, platform, shutil, statistics, subprocess, sys, tempfile, time

here = os.path.dirname(os.path.abspath(__file__))
reed = os.path.abspath(sys.argv[1]) if len(sys.argv) > 1 else "reed"
rounds = int(sys.argv[2]) if len(sys.argv) > 2 else 11
langs = [("SoftReed", [reed, "run", "--allow-read=.", "--allow-write=."], "reed"), ("Python", [sys.executable], "py")]
lua = shutil.which("lua5.4") or shutil.which("lua")
if lua:
    langs.append(("Lua", [lua], "lua"))

NAMES = ["hello", "fib", "sieve", "words", "nbody", "records", "strings", "files", "parallel"]
made = tempfile.mkdtemp(prefix="reed-bench-")
compiled, versions = {}, []
def build(lang, cmd, version):
    """Compiles all programs of a language and remembers how to start each."""
    if not shutil.which(cmd[0]):
        return
    p = subprocess.run(cmd, cwd=os.path.join(here, lang), capture_output=True, text=True)
    if p.returncode:
        sys.exit(f"{lang}: {p.stdout}{p.stderr}")
    versions.append(subprocess.run(version, capture_output=True, text=True).stdout.strip().split("(")[0].strip())
    compiled[lang] = True
build("rust", ["cargo", "build", "--release", "--quiet", "--target-dir", made + "/rust"], ["rustc", "--version"])
if shutil.which("go"):
    for f in sorted(os.listdir(os.path.join(here, "go"))):
        subprocess.run(["go", "build", "-o", f"{made}/go/{f[:-3]}", f], cwd=os.path.join(here, "go"), check=True)
    versions.append(subprocess.run(["go", "version"], capture_output=True, text=True).stdout.split()[2])
    compiled["go"] = True
if shutil.which("node"):
    build("ts", ["tsc", "--target", "es2022", "--module", "es2022", "--ignoreConfig", "--outDir", made + "/ts"] + sorted(f for f in os.listdir(os.path.join(here, "ts"))), ["node", "--version"])
    if "ts" in compiled:
        versions[-1] = "Node.js " + versions[-1]

def program(lang, name):
    path = {"rust": f"{made}/rust/release/{name}", "go": f"{made}/go/{name}", "ts": f"{made}/ts/{name}.js"}[lang]
    if not os.path.exists(path):
        return None
    return ["node", path] if lang == "ts" else [path]

def once(cmd):
    start = time.perf_counter()
    p = subprocess.Popen(cmd, stdout=subprocess.PIPE)
    out = p.stdout.read()
    if hasattr(os, "wait4"):
        _, status, use = os.wait4(p.pid, 0)
        p.returncode = status
        mb = use.ru_maxrss / (1024 * 1024 if sys.platform == "darwin" else 1024)
    else:
        p.wait()
        mb = None
    if p.returncode:
        sys.exit(f"failed: {cmd}")
    return time.perf_counter() - start, mb, out.split()

def version(cmd):
    return subprocess.run(cmd, capture_output=True, text=True).stdout.strip() or "?"

try:
    import resource
    floor = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss / (1024 * 1024 if sys.platform == "darwin" else 1024)
except ImportError:
    floor = 0
print(f"{platform.platform()}, {os.cpu_count()} CPU(s), {rounds} rounds, median\n")
print("; ".join([version([reed, "version"]), "Python " + platform.python_version()] + ([version([lua, "-v"]).split("  ")[0]] if lua else []) + versions), "\n")
titles = [n for n, _, _ in langs] + [{"rust": "Rust", "go": "Go", "ts": "TypeScript"}[c] for c in compiled]
print("| Program | " + " | ".join(titles) + " |")
print("|---|" + "---:|" * len(titles))
for name in NAMES:
    cells, want = [], None
    starts = [(cmd + [f"{here}/{name}.{ext}"] if os.path.exists(f"{here}/{name}.{ext}") else None, ext) for _, cmd, ext in langs]
    for cmd, ext in starts + [(program(c, name), c) for c in compiled]:
        if not cmd:
            cells.append("-")
            continue
        runs = [once(cmd) for _ in range(rounds)]
        want = want or runs[0][2]
        if runs[0][2] != want:
            sys.exit(f"{name}: different output in .{ext}: {runs[0][2]} instead of {want}")
        ms = statistics.median(r[0] for r in runs) * 1000
        mb = max((r[1] for r in runs if r[1]), default=None)
        # A child starts as a copy of this script, so anything smaller cannot be seen.
        cells.append(f"{ms:.0f} ms" + (f", {mb:.0f} MB" if mb and mb > floor * 1.1 else ""))
    print(f"| {name} | " + " | ".join(cells) + " |")
shutil.rmtree(made)
