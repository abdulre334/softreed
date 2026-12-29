#!/usr/bin/env python3
"""Attacks a server from several addresses at once and measures what ordinary visitors notice.

    python3 tests/load/load.py target/release/reed [SECONDS]

Needs Linux, where every address 127.x.y.z belongs to this computer."""
import os, re, socket, subprocess, sys, tempfile, threading, time

REED, SECONDS = os.path.abspath(sys.argv[1]), float(sys.argv[2]) if len(sys.argv) > 2 else 6
APP = r'''
import std.server
import std.sqlite
import std.time
let endless = "WITH RECURSIVE c(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM c) SELECT count(*) AS n FROM c"
server.serve_with(server.Options { address: "0.0.0.0", port: 0, max_body: 1048576 }, fn(r) {
    if r.path == "/query" {
        let d = sqlite.open("a.db").expect("open")
        return server.text("{d.query(endless, []).is_ok()}")
    }
    if r.path == "/memory" {
        var s = "x"
        while true { s = s + s }
    }
    if r.path == "/slow" { time.sleep(2000) }
    if r.path == "/large" { return server.text("x".repeat(20000000)) }
    server.text("fine")
})?
'''
dir = tempfile.mkdtemp()
open(dir + "/s.reed", "w").write(APP)


def start(env=None):
    p = subprocess.Popen([REED, "run", "--allow-serve", "--allow-read=.", "--allow-write=.", "s.reed"], cwd=dir, stderr=subprocess.PIPE, text=True)
    while True:
        line = p.stderr.readline()
        m = re.search(r"listening on http://[^:]+:(\d+)", line)
        if m:
            break
    threading.Thread(target=lambda: p.stderr.read(), daemon=True).start()
    return p, int(m[1])


def open_from(ip, port, text=b"", wait=30):
    s = socket.socket()
    s.settimeout(wait)
    s.setsockopt(socket.IPPROTO_IP, 24, 1)  # IP_BIND_ADDRESS_NO_PORT: many connections from one address
    s.bind((ip, 0))
    s.connect(("127.0.0.1", port))
    if text:
        s.sendall(text)
    return s


def get(ip, port, path="/", wait=30):
    with open_from(ip, port, f"GET {path} HTTP/1.1\r\nHost: x\r\n\r\n".encode(), wait) as s:
        out = b""
        while b := s.recv(1 << 16):
            out += b
    return out


def half(ip, port, stop, _):
    held = []
    while not stop.is_set():
        try:
            if len(held) < 300:
                held.append(open_from(ip, port, b"GET / HTTP/1.1\r\nHo"))
            else:
                held.pop(0).close()
        except OSError:
            time.sleep(0.01)


def ask(path):
    def run(ip, port, stop, _):
        while not stop.is_set():
            try:
                get(ip, port, path)
            except OSError:
                time.sleep(0.01)
    return run


def slow_reader(ip, port, stop, _):
    held = []
    while not stop.is_set():
        try:
            held.append(open_from(ip, port, b"GET /large HTTP/1.1\r\nHost: x\r\n\r\n"))
        except OSError:
            pass
        time.sleep(0.05)


def garbage(ip, port, stop, _):
    n = 0
    bad = [b"\0" * 5000, b"GET / HTTP/1.1\r\n" + b"a: b\r\n" * 5000, b"POST / HTTP/1.1\r\nHost: x\r\nContent-Length: 99999999999\r\n\r\n", b"GET /%zz HTTP/1.1\r\nHost: x\r\n\r\n",
           b"POST / HTTP/1.1\r\nHost: x\r\nContent-Length: 1000000\r\n\r\n" + b"x" * 900000]
    while not stop.is_set():
        n += 1
        try:
            open_from(ip, port, bad[n % len(bad)]).close()
        except OSError:
            pass


CASES = [
    ("nobody else", None, 0),
    ("half requests, 1 address", half, 1),
    ("half requests, 4 addresses", half, 4),
    ("endless queries, 1 address, 100 at once", ask("/query"), 100),
    ("endless memory, 1 address, 20 at once", ask("/memory"), 20),
    ("slow work, 1 address, 200 at once", ask("/slow"), 200),
    ("slow readers of 20 MB", slow_reader, 1),
    ("broken requests", garbage, 4),
]
bad = 0
print(f"{'attack':<42} {'answers':>8} {'failed':>7} {'median':>8} {'slowest':>8} {'memory':>8}")
for name, work, count in CASES:
    p, port = start()
    stop = threading.Event()
    several = "addresses" in name
    for i in range(count):
        ip = f"127.0.1.{i + 1}" if several else "127.0.1.1"
        threading.Thread(target=work, args=(ip, port, stop, i), daemon=True).start()
    time.sleep(1.5 if work else 0)
    times, failed, end, lock = [], 0, time.time() + SECONDS, threading.Lock()

    def visitor(n):
        global failed
        while time.time() < end:
            t = time.time()
            try:
                good = get(f"127.0.2.{n + 1}", port, wait=10).endswith(b"fine")
            except OSError:
                good = False
            with lock:
                times.append(time.time() - t)
                failed += not good
            time.sleep(0.02)

    all = [threading.Thread(target=visitor, args=(n,)) for n in range(5)]
    [t.start() for t in all]
    [t.join() for t in all]
    times.sort()
    stop.set()
    peak = int(re.search(r"VmHWM:\s+(\d+)", open(f"/proc/{p.pid}/status").read())[1]) // 1024 if p.poll() is None else 0
    alive = p.poll() is None
    print(f"{name:<42} {len(times):>8} {failed:>7} {times[len(times) // 2] * 1000:>5.0f} ms {times[-1] * 1000:>5.0f} ms {peak:>5} MB" + ("" if alive else "  THE SERVER DIED"))
    bad += failed + (not alive)
    p.kill()
sys.exit(bad > 0)
