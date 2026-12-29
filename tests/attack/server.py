"""Malformed requests and tricks with paths against a real server: python3 tests/attack/server.py target/release/reed"""
import os, socket, subprocess, sys, tempfile, time
reed = os.path.abspath(sys.argv[1]); work = tempfile.mkdtemp(); os.chdir(work); bad = 0
os.mkdir("pub"); open("pub/a.txt", "w").write("fine"); open("pub/.env", "w").write("SECRET"); open("secret.txt", "w").write("SECRET")
if os.name != "nt": os.symlink("../secret.txt", "pub/link")
open("s.reed", "w").write('''import std.server
server.serve(18555, [
    server.get("/echo", fn(r) { server.text(r.query.get("a") ?? "none").with_header("x-a", r.query.get("a") ?? "x") }),
    server.post("/p", fn(r) { server.text("len {r.body.len()}") }),
    server.get("/f/*", fn(r) { server.file("pub", r.params["*"]) }),
])?
''')
run = subprocess.Popen([reed, "run", "--allow-serve", "--allow-read=pub", "s.reed"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
def ask(data):
    s = socket.create_connection(("127.0.0.1", 18555), 5); s.settimeout(3); out = b""
    try:
        s.sendall(data)
        while part := s.recv(65536): out += part
    except (TimeoutError, ConnectionError): pass
    return out
def check(what, data, *status):
    global bad; r = ask(data); first = r.split(b"\r\n")[0]; code = int(first.split()[1]) if first else 0
    good = code in status and r.count(b"HTTP/1.1 ") <= 1 and b"SECRET" not in r and b"evil: 1" not in r.lower()
    bad += not good; print("ok   " if good else "FAIL ", what, code, "" if good else r[:200])
for _ in range(100):
    try: socket.create_connection(("127.0.0.1", 18555), 1).close(); break
    except OSError: time.sleep(.1)
H = b"Host: x\r\n"; C = b"Connection: close\r\n\r\n"; P = b"POST /p HTTP/1.1\r\n" + H; G = b"GET /echo HTTP/1.1\r\n" + H
T = b"Transfer-Encoding: chunked\r\n\r\n"
check("an ordinary request", b"GET /echo?a=1 HTTP/1.1\r\n" + H + C, 200)
check("a line break in a header of the answer", b"GET /echo?a=x%0d%0aevil:%201 HTTP/1.1\r\n" + H + C, 500)
check("length and chunks together", P + b"Content-Length: 4\r\n" + T + b"0\r\n\r\nGET /echo?a=smuggled HTTP/1.1\r\n" + H + b"\r\n", 400, 411)
check("two lengths", P + b"Content-Length: 4\r\nContent-Length: 5\r\n\r\nabcde", 400)
for n in (b"+4", b"-4", b"4 4", b"0x4", b"99999999999999999999", b""): check(f"length {n}", P + b"Content-Length: " + n + b"\r\n\r\nabcd", 400, 411, 413)
for t in (b"xchunked", b"chunked, identity", b"chunked"): check(f"encoding {t}", P + b"Transfer-Encoding: " + t + b"\r\n\r\n4\r\nabcd\r\n0\r\n\r\n", 400, 411, 501)
check("a space before the colon", P + b"Content-Length : 4\r\n\r\nabcd", 400)
check("a header over two lines", G + b"X: a\r\n b\r\n\r\n", 400)
check("no host", b"GET /echo HTTP/1.1\r\n\r\n", 400)
check("two hosts", G + b"Host: y\r\n" + C, 400)
check("5,000 headers", G + b"".join(b"X%d: a\r\n" % i for i in range(5000)) + b"\r\n", 431)
check("a very long address", b"GET /" + b"a" * 200000 + b" HTTP/1.1\r\n" + H + b"\r\n", 414, 431)
check("garbage", bytes(range(256)) * 10 + b"\r\n\r\n", 0, 400)
check("a file", b"GET /f/a.txt HTTP/1.1\r\n" + H + C, 200)
for p in (b"/f/../secret.txt", b"/f/%2e%2e/secret.txt", b"/f/..%2fsecret.txt", b"/f/..%5csecret.txt", b"/f/%252e%252e/secret.txt", b"/f/link", b"/f/.env", b"/f/a.txt%00.html", b"/f//etc/passwd", b"/f/a.txt::$DATA", b"/f/CON", b"/f/a.txt.", b"/f/"):
    check(p.decode(), b"GET " + p + b" HTTP/1.1\r\n" + H + C, 400, 404, 500)
check("and it still works", b"GET /echo?a=1 HTTP/1.1\r\n" + H + C, 200)
run.kill(); print(bad, "failed"); sys.exit(bad > 0)
