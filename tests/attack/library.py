"""Calls every function of the library whose parameters are simple with extreme values. A program may
stop with a message; `reed` itself must never crash, hang, or use up the memory.

    python3 tests/attack/library.py target/release/reed [rounds] [first number]
"""
import os, random, re, resource, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
reed = os.path.abspath(sys.argv[1]); rounds = int(sys.argv[2]) if len(sys.argv) > 2 else 40; first = int(sys.argv[3]) if len(sys.argv) > 3 else 0
root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../lib"); work = tempfile.mkdtemp()
INT = ["0", "1", "(-1)", "2", "7", "64", "1000000", "9223372036854775807", "(-9223372036854775807 - 1)", "4294967296", "(-62135596800000)", "253402300800000"]
FLOAT = ["0.0", "(-0.0)", "1.5", "1.0e308", "(-1.0e308)", "1.0e-308", "(1.0e308 * 10.0)", "((1.0e308 * 10.0) - (1.0e308 * 10.0))"]
STR = ['""', '"a"', '"a b,c;d\\n\\"e\\""', '"\\u{0}"', '"\\u{1F600}\\u{301}é"', '"../../etc/passwd"', '"%zz%00"', '"[".repeat(5000)', '"(a*)*$"', '"9".repeat(400)', '"-1e999"', '"\\u{202e}x"', '"2026-02-30T25:61:61Z"', '"\\r\\nX: 1"', '"x".repeat(100000)', '"{\\"a\\":[1,{}]}".replace("\'", "")']
STR[-1] = 'r#"{"a":[1,{}]}"#'
VALUES = {"Int": INT, "Float": FLOAT, "Str": STR, "Bool": ["true", "false"], "List[Int]": ["[]", "[1, 9223372036854775807]", "[3, 1, 2]"], "List[Str]": ["[]", '["", "a"]', '["-x", "\\u{0}"]'], "List[Float]": ["[]", "[1.0e308, 1.0e308]"], "Map[Str, Str]": ["[:]", '["a": "\\n"]'],
          "List[List[Str]]": ["[]", '[["a"], []]'], "Bytes": ['bytes.from_text("")', 'bytes.from_text("\\u{0}é")', 'bytes.from_text("x".repeat(70000))'], "bytes.Bytes": ['bytes.from_text("")', 'bytes.from_text("\\u{0}é")']}
# These wait, end the program, or need something from outside; other tests look at them.
SKIP = {"sleep", "exit", "input", "serve", "serve_with", "serve_limited", "launch", "panic", "read_line"}
calls = []
def params(text):
    return [p.split(":", 1)[1].strip() for p in re.findall(r"\w+\s*:\s*(?:[^,\[\(]|\[[^\]]*(?:\[[^\]]*\])?[^\]]*\]|\([^)]*\))+", text)]
for f in sorted(os.listdir(root + "/std")):
    module = f[:-5]
    for name, args in re.findall(r"^pub (?:native )?fn (\w+)\(([^)]*)\)", open(f"{root}/std/{f}", encoding="utf-8").read(), re.M):
        types = params(args)
        if name not in SKIP and all(t in VALUES for t in types) and (types or args.strip() == ""): calls.append((module, None, name, types))
of = None
for line in open(root + "/core.reed", encoding="utf-8"):
    if m := re.match(r"(?:pub struct|impl(?:\[[^\]]*\])?) (\w+)", line): of = {"Str": "Str", "Int": "Int", "Float": "Float", "List": "List[Str]", "Map": "Map[Str, Str]"}.get(m[1])
    m = re.match(r"\s+pub (?:native )?fn (\w+)\((?:mut )?self(?:, ([^)]*))?\)", line)
    if m and of and "fn(" not in line:
        types = [{"T": "Str", "K": "Str", "V": "Str", "List[T]": "List[Str]"}.get(x, x) for x in params(m[2] or "")]
        if all(x in VALUES for x in types): calls.append((None, of, m[1], types))
print(len(calls), "functions")
def one(i):
    r = random.Random(i); module, of, name, types = calls[i % len(calls)]
    used = {"bytes"} | ({module} if module else set())
    args = ", ".join(r.choice(VALUES[t]) for t in types)
    call = f"{module}.{name}({args})" if module else f"subject.{name}({args})"
    start = "" if module else f"    var subject: {of} = {r.choice(VALUES[of])}\n"
    p = f"{work}/{i}.reed"; open(p, "w", encoding="utf-8").write("".join(f"import std.{u}\n" for u in sorted(used)) + f"fn main() {{\n{start}    let x = {call}\n    print(\"{{x}}\".len())\n}}\n")
    try: o = subprocess.run([reed, "run", f"--allow-read={work}", f"--allow-write={work}", p], capture_output=True, text=True, errors="replace", timeout=40, stdin=subprocess.DEVNULL, preexec_fn=lambda: resource.setrlimit(resource.RLIMIT_AS, (3 << 30, 3 << 30)))
    except subprocess.TimeoutExpired: return (start + call, "hangs")
    os.remove(p)
    if o.returncode < 0 or "internal error" in o.stderr or "RUST_BACKTRACE" in o.stderr or "panicked at" in o.stderr: return (start + call, o.returncode, o.stderr[:300])
    if "error" in o.stderr and "cannot find" not in o.stderr and re.search(r"^error", o.stderr, re.M): return ("compile", name, o.stderr[:160])
with ThreadPoolExecutor(3) as e: results = [x for x in e.map(one, range(first, first + rounds * len(calls))) if x]
bad = [x for x in results if x[0] != "compile"]; left = {x[1] for x in results if x[0] == "compile"}
print(rounds * len(calls), "calls;", len(left), "functions could not be called this way:", " ".join(sorted(left))); print(len(bad), "crashes"); [print(b) for b in bad[:20]]; sys.exit(bool(bad))
