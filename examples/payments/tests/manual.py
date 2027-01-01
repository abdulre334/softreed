"""Cases that need more thought than a list of inputs: python3 tests/manual.py [evidence.json]"""
import statistics
import attacks; from attacks import *
w = World(); out = sys.argv[1] if len(sys.argv) > 1 else None
try:
    chapter("M1", "An old answer overtakes a new one")
    a = w.person(); r = a.buy(); o = a.pay(r.to).replace(w.base, ""); a.wait(o, "paid"); sid = code(r.to); p = subprocess.run([reed, "run", "admin", a.email], cwd=w.dir, capture_output=True); proof = a.proof()
    # The administrator asks; the answer ("paid") is slow. Meanwhile the bank of the customer disputes the payment.
    w.fake("/test/set/after", "2500"); t = threading.Thread(target=lambda: a.post("/admin" + o + "/ask", proof=proof)); t.start(); time.sleep(.5); w.fake("/test/set/after", ""); w.later(sid, "dispute"); x = a.wait(o, "disputed", 2); t.join(); time.sleep(1); held("the order stays disputed, and the code stays closed", x and a.status(o) == "disputed", (x, a.status(o)))
    chapter("M2", "Growth of the database by a visitor who is refused")
    w.db("DELETE FROM hits"); many(400, lambda i: Browser(w).post("/login", email=f"g{i}@example.org", password="x").status, 20); n = w.db("SELECT count(*) FROM hits")[0][0]; held("400 refused logins write no more than the limit allows", n <= 130, f"{n} rows")
    chapter("M3", "Which addresses have an account?")
    w.db("DELETE FROM hits"); ts = {"known": [], "unknown": []}
    for i in range(40):
        for k, e in (("known", a.email), ("unknown", f"u{i}@example.org")): w.db("DELETE FROM hits"); t = time.perf_counter(); Browser(w).post("/login", email=e, password="wrong wrong wrong"); ts[k].append(time.perf_counter() - t)
    m = {k: statistics.median(x) * 1000 for k, x in ts.items()}; held("the time of a wrong login does not tell", abs(m["known"] - m["unknown"]) < 4, {k: f"{x:.1f} ms" for k, x in m.items()})
    chapter("M4", "Behind a proxy all visitors have one address"); h = World(BASE_URL="https://shop.example.org", BEHIND_PROXY="1")
    try:
        # Connections of a proxy: many visitors who send slowly.
        socks = [socket.create_connection(("127.0.0.1", h.port)) for _ in range(150)]; [k.sendall(b"GET / HTTP/1.1\r\nHost: x\r\n") for k in socks]; time.sleep(.5); r = [Browser(h).get("/").status for _ in range(5)]; held("150 slow visitors do not shut out the others", r == [200] * 5, r); [k.close() for k in socks]
    finally: h.stop()
    chapter("M5", "What is inside a build")
    open(w.dir + "/.env", "w").write("STRIPE_SECRET_KEY=sk_test_inthefile\nSTRIPE_WEBHOOK_SECRET=whsec_inthefile\n"); p = subprocess.run([reed, "build"], cwd=w.dir, capture_output=True, text=True); held("a server does not become a page with its whole text inside", p.returncode != 0 and not os.path.exists(w.dir + "/dist/index.html"), (p.returncode, p.stderr[-200:]))
    t0 = time.time(); p = subprocess.run([reed, "build", "--exe"], cwd=w.dir, capture_output=True, text=True); f = [x for d, _, fs in os.walk(w.dir) for n in fs if os.path.getmtime(x := os.path.join(d, n)) > t0 - 1 and "/data/" not in x and n not in (".env", "log.txt")]; data = b"".join(open(x, "rb").read() for x in f); held("no secret of .env in the program file", p.returncode == 0 and len(data) > 1000000 and b"inthefile" not in data, (p.returncode, p.stderr[-200:], f)); os.remove(w.dir + "/.env")
    chapter("M6", "A flood of forged messages")
    big = b'{"id":"evt_' + b"x" * 250000 + b'"}'; t = time.time(); rs = many(300, lambda i: hook(w, big, signed(big, secret=b"no")).status, 30); dt = time.time() - t; t = time.time(); Browser(w).get("/"); held("300 large ones are refused, and pages stay fast", set(rs) == {401} and time.time() - t < .5, f"{dt:.1f} s, {set(rs)}")
finally:
    if out: json.dump(attacks.book, open(out, "w"), indent=1, ensure_ascii=False)
    w.stop()
print(f"\n{len(attacks.book)} cases, {sum(not x['held'] for x in attacks.book)} worked"); sys.exit(bool(bad))
