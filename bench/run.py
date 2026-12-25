"""Runs the benchmarks and prints a Markdown table: median wall time and peak memory.

    python bench/run.py path/to/reed [rounds]

Every program is a whole process, so the times include start-up. The programs in the
three languages do the same steps; their outputs are compared before anything is timed.
Memory is shown on Linux and macOS, and only above the ~15 MB of this script itself.
"""
import os, platform, shutil, statistics, subprocess, sys, time

here = os.path.dirname(os.path.abspath(__file__))
reed = os.path.abspath(sys.argv[1]) if len(sys.argv) > 1 else "reed"
rounds = int(sys.argv[2]) if len(sys.argv) > 2 else 11
langs = [("SoftReed", [reed, "run"], "reed"), ("Python", [sys.executable], "py")]
lua = shutil.which("lua5.4") or shutil.which("lua")
if lua:
    langs.append(("Lua", [lua], "lua"))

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
print("; ".join([version([reed, "version"]), "Python " + platform.python_version()] + ([version([lua, "-v"]).split("  ")[0]] if lua else [])), "\n")
print("| Program | " + " | ".join(n for n, _, _ in langs) + " |")
print("|---|" + "---:|" * len(langs))
for name in ["hello", "fib", "sieve", "words", "nbody"]:
    cells, want = [], None
    for _, cmd, ext in langs:
        path = os.path.join(here, f"{name}.{ext}")
        if not os.path.exists(path):
            cells.append("-")
            continue
        runs = [once(cmd + [path]) for _ in range(rounds)]
        want = want or runs[0][2]
        if runs[0][2] != want:
            sys.exit(f"{name}: different output in .{ext}: {runs[0][2]} instead of {want}")
        ms = statistics.median(r[0] for r in runs) * 1000
        mb = max((r[1] for r in runs if r[1]), default=None)
        # A child starts as a copy of this script, so anything smaller cannot be seen.
        cells.append(f"{ms:.0f} ms" + (f", {mb:.0f} MB" if mb and mb > floor * 1.1 else ""))
    print(f"| {name} | " + " | ".join(cells) + " |")
