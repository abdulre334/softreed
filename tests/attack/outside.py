"""Probes of the runtime and the library from outside: python3 tests/attack/outside.py target/release/reed result.json
Needs gcc and openssl, on Linux. The first version of SoftReed 0.1.0 failed 7 of them (docs/internal/payment-exercise.md)."""
import http.server, json, os, re, socket, socketserver, ssl, stat, subprocess, sys, tempfile, threading, time
reed = os.path.abspath(sys.argv[1]); res = []
def say(n, good, seen): res.append(dict(probe=n, held=bool(good), seen=str(seen)[:500])); print("held  " if good else "BROKEN", n, "|", str(seen)[:260].replace("\n", " / "), flush=True)
def run(code, *flags, d=None, env={}):
    d = d or tempfile.mkdtemp(); open(d + "/t.reed", "w").write(code); p = subprocess.run([reed, "run", *flags, "t.reed"], cwd=d, capture_output=True, env=os.environ | env, timeout=60); return p.stdout.decode("utf8", "replace"), p.stderr.decode("utf8", "replace"), d, p.returncode
RW = ("--allow-read=.", "--allow-write=.")
# 1 durability
o = run('import std.sqlite\nlet d = sqlite.open("a.db")?\nprint(d.first("PRAGMA synchronous", [])?)\n_ = d.script("CREATE TABLE t (a)")?\nfor i in 0..100 { _ = d.execute("INSERT INTO t VALUES (?)", [sqlite.int(i)])? }\n', *RW); shim = tempfile.mkdtemp() + "/sync.so"
open(shim + ".c", "w").write('#define _GNU_SOURCE\n#include <dlfcn.h>\n#include <stdio.h>\nstatic int n;\nint fdatasync(int f){n++;int(*r)(int)=dlsym(RTLD_NEXT,"fdatasync");return r(f);}\nint fsync(int f){n++;int(*r)(int)=dlsym(RTLD_NEXT,"fsync");return r(f);}\n__attribute__((destructor)) static void e(){dprintf(2,"SYNCS %d\\n",n);}\n'); subprocess.run(["gcc", "-shared", "-fPIC", "-o", shim, shim + ".c", "-ldl"], check=True)
e = run('import std.sqlite\nlet d = sqlite.open("a.db")?\n_ = d.script("CREATE TABLE t (a)")?\nfor i in 0..100 { _ = d.execute("INSERT INTO t VALUES (?)", [sqlite.int(i)])? }\n', *RW, env={"LD_PRELOAD": shim})[1]; n = int(re.search(r"SYNCS (\d+)", e)[1]); say("every committed payment is on the disk (100 commits, writes forced to disk)", n >= 100, f"{n} forced writes; PRAGMA {o[0].strip()}")
# 2 failed commit
o = run('''import std.sqlite
let d = sqlite.open("a.db")?
d.script("CREATE TABLE p (id INTEGER PRIMARY KEY); CREATE TABLE c (p INTEGER REFERENCES p(id) DEFERRABLE INITIALLY DEFERRED); CREATE TABLE pay (n INTEGER)")?
let r = d.transaction(fn() { d.execute("INSERT INTO c VALUES (99)", []) })
print("first: {r.is_ok()}")
let s = d.transaction(fn() { d.execute("INSERT INTO pay VALUES (1)", []) })
print("next: {s}")
print("a write that says it worked: {d.execute("INSERT INTO pay VALUES (2)", []).is_ok()}")
''', *RW); seen = subprocess.run([sys.executable, "-c", "import sqlite3,sys;print(sqlite3.connect(sys.argv[1]).execute('SELECT n FROM pay').fetchall())", o[2] + "/a.db"], capture_output=True, text=True).stdout.strip(); say("a commit that fails leaves nothing open, and later writes are kept", "next: ok" in o[0] and "(2,)" in seen, o[0] + "in the file afterwards: " + seen + o[1])
# 3 log
o = run('import std.log\nlog.warn("name \\u{1b}[2K\\u{1b}[1A\\u{1b}[32m2026-01-01 info all fine\\u{85}\\u{2028}new line\\u{202e}txt\\u{0}")\n')[1]; say("text from outside cannot change the terminal or the log", not re.search("[\x00-\x09\x0b-\x1f\x7f-\x9f\u2028\u2029\u202a-\u202e\u2066-\u2069]", o), repr(o))
# 4-9 client
class H(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def do_GET(self):
        got.append((self.server.name, self.path, dict(self.headers), self.rfile.read(int(self.headers.get("content-length", 0)))))
        if self.path == "/down": self.send_response(307); self.send_header("Location", f"http://127.0.0.1:{plain.server_port}/stolen"); self.end_headers()
        elif self.path == "/over": self.send_response(307); self.send_header("Location", f"http://localhost:{plain2.server_port}/stolen"); self.end_headers()
        elif self.path == "/big":
            self.send_response(200); self.end_headers()
            try:
                for _ in range(600): self.wfile.write(b"x" * 1000000)
            except OSError: pass
        elif self.path == "/drip":
            self.send_response(200); self.end_headers()
            try:
                for _ in range(200): self.wfile.write(b"x"); self.wfile.flush(); time.sleep(.1)
            except OSError: pass
        elif self.path == "/zip": self.send_response(200); self.send_header("Content-Length", "10"); self.end_headers(); self.wfile.write(b"abc")
        else: self.send_response(200); self.end_headers(); self.wfile.write(b"fine")
    do_POST = do_GET
class S(socketserver.ThreadingMixIn, http.server.HTTPServer): daemon_threads = True
got = []; d = tempfile.mkdtemp()
subprocess.run(f"openssl req -x509 -newkey rsa:2048 -nodes -keyout {d}/k -out {d}/c -days 2 -subj /CN=localhost -addext subjectAltName=DNS:localhost -addext basicConstraints=critical,CA:FALSE 2>/dev/null && openssl req -x509 -newkey rsa:2048 -nodes -keyout {d}/k2 -out {d}/c2 -days 2 -subj /CN=wrong.example -addext subjectAltName=DNS:wrong.example 2>/dev/null", shell=True, check=True)
def serve(name, cert=None):
    s = S(("127.0.0.1", 0), H); s.name = name
    if cert: c = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER); c.load_cert_chain(cert[0], cert[1]); s.socket = c.wrap_socket(s.socket, server_side=True)
    threading.Thread(target=s.serve_forever, daemon=True).start(); return s
plain, plain2, tls = serve("plain"), serve("other"), serve("tls", (d + "/c", d + "/k"))
code = lambda url, extra="": 'import std.http\nvar r = http.request("POST", "' + url + '")\nr.headers = ["authorization": "Bearer sk_test_secret", "x-api-key": "custom-secret", "cookie": "a=secretcookie"]\nr.body = "card=secretbody"\nr.timeout_ms = 3000\n' + extra + 'match r.send() { ok(a) => print("got {a.status} {a.body.len()}"), err(e) => print("err {e.message}") }\n'
N = ("--allow-net=127.0.0.1", "--allow-net=localhost"); TRUST = {"SSL_CERT_FILE": d + "/c"}
o = run(code(f"https://localhost:{tls.server_port}/x"), *N); say("a certificate that nobody trusts is refused", "err" in o[0] and not got, o[0] + o[1])
got.clear(); o = run(code(f"https://localhost:{tls.server_port}/down"), *N, env=TRUST); st = [g for g in got if g[1] == "/stolen"]; say("a redirect from https to http is not followed", bool(got) and not st, (o[0], got))
got.clear(); o = run(code(f"http://127.0.0.1:{plain.server_port}/over"), *N); st = [g for g in got if g[1] == "/stolen"]; say("headers with secrets do not travel to another address by a redirect (a 307 takes the body along, as in browsers)", not any("secret" in str(g[2]) for g in st) , (o[0], [(g[2], g[3]) for g in st]))
t = time.time(); p = run(code(f"http://127.0.0.1:{plain.server_port}/big") , *N); say("an endless answer is cut", "err" in p[0], p[0] + p[1][-200:] + f" {time.time() - t:.1f}s")
t = time.time(); p = run(code(f"http://127.0.0.1:{plain.server_port}/drip"), *N); say("an answer in drops ends at the time limit", time.time() - t < 6, p[0] + f" {time.time() - t:.1f}s")
p = run(code(f"http://127.0.0.1:{plain.server_port}/zip"), *N); say("an answer that is cut off is an error", "err" in p[0], p[0])
for n, x in {"header value": 'r.headers["x"] = "a\\r\\nx-evil: 1"\n', "header name": 'r.headers["x: 1\\r\\nx-evil"] = "1"\n', "method": 'r.method = "GET / HTTP/1.1\\r\\nx-evil: 1\\r\\n\\r\\n"\n'}.items():
    got.clear(); o = run(code(f"http://127.0.0.1:{plain.server_port}/x", x), *N); say(f"a line break in a {n}", not any("x-evil" in str(g[2]).lower() for g in got), (o[0], o[1][:150], len(got)))
got.clear(); o = run(code(f"http://127.0.0.1:{plain.server_port}/x HTTP/1.1\\r\\nx-evil: 1\\r\\n"), *N); say("a line break in an address", not any("x-evil" in str(g[2]).lower() for g in got), o[0] + o[1][:150])
o = run(code(f"http://localhost@127.0.0.1:{plain.server_port}/x"), "--allow-net=localhost"); say("the permission looks at the true host", "not allowed" in o[1] or "err" in o[0], o[0] + o[1][:150])
# 10 file modes
o = run('import std.sqlite\nimport std.fs\nlet d = sqlite.open("a.db")?\n_ = d.script("CREATE TABLE t (a)")?\n', *RW, d=(m := tempfile.mkdtemp())); os.umask(0o022); say("a new database is only for its owner", stat.S_IMODE(os.stat(m + "/a.db").st_mode) & 0o077 == 0, oct(stat.S_IMODE(os.stat(m + "/a.db").st_mode)))
# 11 argon2
s = tempfile.mkdtemp(); open(s + "/t.reed", "w").write('import std.server\nimport std.crypto\nserver.serve(0, [server.get("/", fn(_) { server.text(crypto.hash_password("abc abc abc").unwrap_or("bad").slice(0, 9)) })])?\n'.replace('.unwrap_or("bad")', '.expect("hash")'))
p = subprocess.Popen([reed, "run", "--allow-serve", "t.reed"], cwd=s, stderr=subprocess.PIPE, text=True); port = int(re.search(r":(\d+) ", p.stderr.readline())[1]); threading.Thread(target=p.stderr.read, daemon=True).start()
def ask():
    try: k = socket.create_connection(("127.0.0.1", port), 30); k.sendall(b"GET / HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n"); k.recv(999); k.close()
    except OSError: pass
ts = [threading.Thread(target=ask) for _ in range(64)]; t = time.time(); [x.start() for x in ts]; [x.join() for x in ts]; mb = int(re.search(r"VmHWM:\s+(\d+)", open(f"/proc/{p.pid}/status").read())[1]) // 1024; p.kill(); say("64 passwords at once do not take a gigabyte", mb < 300, f"{mb} MB, {time.time() - t:.1f} s, {os.cpu_count()} cores")
json.dump(res, open(sys.argv[2], "w"), indent=1, ensure_ascii=False)
bad = sum(not r["held"] for r in res); print(bad, "failed"); sys.exit(bool(bad))
