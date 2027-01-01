"""Random input: python3 tests/fuzz.py [requests] [messages] [walks] [seed]. The same seed gives the same run."""
import random
import attacks; from attacks import *
R, M, W, SEED = (list(map(int, sys.argv[1:5])) + [6000, 3000, 25, 1][len(sys.argv[1:5]):]); rnd = random.Random(SEED); w = World()
def alive(): return Browser(w).get("/").status == 200
try:
    a = w.person(); r = a.buy(); o = a.pay(r.to).replace(w.base, ""); a.wait(o, "paid"); cookie = f"session={a.cookies['session']}"
    # 1. Damaged requests on raw connections.
    seeds = [f"GET {p} HTTP/1.1\r\nHost: {w.host}\r\nCookie: {cookie}\r\nConnection: close\r\n\r\n".encode() for p in ["/", "/orders", o, "/login", "/admin", "/style.css?x=1"]]
    for p, f in (("/login", "email=a%40b.org&password=xxxxxxxxxxxx"), ("/buy", urllib.parse.urlencode(a.form() | {"quantity": 1})), ("/webhook/stripe", '{"id":"evt_1","type":"x"}')): seeds.append(f"POST {p} HTTP/1.1\r\nHost: {w.host}\r\nOrigin: {w.base}\r\nCookie: {cookie}\r\nStripe-Signature: t=1,v1=00\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {len(f)}\r\nConnection: close\r\n\r\n{f}".encode())
    words = [b"\r\n", b"\r", b"\n", b"\x00", b"%00", b"%", b":", b" ", b"\xff", b"..", b"/", b"Content-Length: 0\r\n", b"Transfer-Encoding: chunked\r\n", b"9" * 30, b"-1", b"&", b"=", b"A" * 9000, "é😀".encode(), b"HTTP/9.9", b"Host: \r\n", b"Expect: 100-continue\r\n"]
    def damage(b):
        b = bytearray(b)
        for _ in range(rnd.randint(1, 5)):
            i = rnd.randrange(len(b) + 1); k = rnd.random()
            if k < .3: b[i:i] = rnd.choice(words)
            elif k < .55: del b[i:i + rnd.randint(1, 30)]
            elif k < .8 and i < len(b): b[i] = rnd.randrange(256)
            else: j = rnd.randrange(len(b) + 1); b[i:i] = b[min(i, j):max(i, j)][:400]
            if not b: b = bytearray(b"x")
        return bytes(b)
    cases = [damage(rnd.choice(seeds)) for _ in range(R)]; seen = {}
    def one(i): t = raw(w, cases[i], 3)[:12]; return t.split(" ")[1] if t.startswith("HTTP/1.1 ") else "closed"
    for i, s in enumerate(many(R, one, 24)): seen.setdefault(s, []).append(i)
    print({k: len(v) for k, v in sorted(seen.items())}); fives = [cases[i] for k, v in seen.items() if k.startswith("5") and k != "501" and k != "505" for i in v]; check(f"{R} damaged requests: no answer 500, no panic, still alive", not fives and "panic" not in w.said() and alive(), fives[:2] or re.findall(r".*panic.*\n.*", w.said())[:2])
    # 2. Messages with a true signature but random content, and signatures with random damage.
    keys = ["id", "type", "livemode", "data", "object", "payment_intent", "x"]; kinds = ["checkout.session.completed", "charge.refunded", "checkout.session.expired", "charge.dispute.created", "nothing"]
    def value(d=0):
        k = rnd.random()
        if d < 4 and k < .4: return {rnd.choice(keys): value(d + 1) for _ in range(rnd.randint(0, 5))}
        if d < 4 and k < .5: return [value(d + 1) for _ in range(rnd.randint(0, 4))]
        return rnd.choice([None, True, False, 0, -1, 1e308, 2**63, "", "evt_1", code(r.to), "cs_test_x", "pi_x", "\x00", "😀" * 50, "x" * 3000, kinds[0], "../..", "'; DROP TABLE orders; --"])
    msgs = []
    for i in range(M):
        v = value() if rnd.random() < .3 else {"id": rnd.choice([f"evt_{SEED}_{i}", value()]), "type": rnd.choice(kinds), "livemode": rnd.choice([False, False, False, value()]), "data": {"object": {"id": rnd.choice([code(r.to), value()]), "payment_intent": value(), "payment_status": "paid"}}}
        b = json.dumps(v).encode(); msgs.append((b if rnd.random() < .8 else damage(b), rnd.random() < .85))
    def send(i): b, true = msgs[i]; h = signed(b); return true, hook(w, b, h if true else damage(h.encode()).decode("latin1").replace("\r", "").replace("\n", "").replace("\x00", "") + "x").status
    c = {}
    for x in many(M, send, 16): c[x] = c.get(x, 0) + 1
    print({f"{'true' if k[0] else 'damaged'} {k[1]}": v for k, v in sorted(c.items())}); check(f"{M} random messages: refused or taken, nothing breaks", all(s in (200, 400, 401, 431) for _, s in c) and "panic" not in w.said(), re.findall(r".*panic.*\n.*", w.said())[:2]); check("none with a damaged signature got in", not any(s == 200 for t, s in c if not t), c)
    end = time.time() + 60
    while w.db("SELECT count(*) FROM events WHERE state = 'waiting' AND next < ?", int(time.time() * 1000) - 3000)[0][0] and time.time() < end: time.sleep(1)
    check("and the paid order is as it was", a.status(o) == "paid" and not any(sane(w).values()), (a.status(o), sane(w)))
    # 3. Random walks: customers, banks, broken lines and lost messages in any order. In the end the shop must say what Stripe says.
    log = []
    def walk(i):
        q = random.Random(f"{SEED}/{i}"); p = Browser(w); p.email = f"walk{SEED}x{i}@example.org"
        for _ in range(5):
            r = p.post("/register", email=p.email, password="correct horse battery")
            if r.status == 303: break
            w.db("DELETE FROM hits WHERE key LIKE 'register %'")
        f = p.form(q.choice(["check", "hour", "page"])) | {"quantity": q.randint(1, 3)}; r = p.post("/buy", **f); steps = ["buy"]
        if "/c/pay/" not in r.to: return steps, None, r.to
        sid = code(r.to)
        for _ in range(q.randint(2, 9)):
            s = q.choice(["pay", "bank", "leave", "arrived", "bounced", "expire", "refund", "part", "dispute", "won", "again", "look", "message", "quiet", "loud", "restart" if i == 3 else "look"]); steps.append(s); now = dict(zip(("st", "pay", "int"), sqlite3.connect(f"{w.dir}/data/fake-{w.sport}.db", timeout=20).execute("SELECT status, payment, intent_status FROM sessions WHERE id = ?", (sid,)).fetchone()))
            try:
                if s in ("pay", "bank", "leave"): p.pay(r.to, s)
                elif s in ("arrived", "bounced") and now["int"] == "processing" or s == "expire" and now["st"] == "open" or s in ("refund", "part", "dispute", "won") and now["pay"] == "paid": w.later(sid, s)
                elif s == "again": p.post("/buy", **f)
                elif s == "look": p.get("/orders")
                elif s == "message": e = event(sid, q.choice(kinds)); hook(w, e, signed(e))
            except (OSError, http.client.HTTPException): pass
            time.sleep(q.random() * .3)
        return steps, sid, p.email
    walks = many(W, walk, 6)
    # A refund or dispute after the last message is only known if one more message comes, as Stripe sends it again.
    for s, sid, _ in walks:
        if sid: e = event(sid); hook(w, e, signed(e))
    w.db("UPDATE orders SET asked = 1 WHERE status IN ('open', 'processing')"); time.sleep(10); wrong = []
    for s, sid, e in walks:
        if not sid: continue
        st, pay, it, ref, dis, amount = sqlite3.connect(f"{w.dir}/data/fake-{w.sport}.db").execute("SELECT status, payment, intent_status, refunded, disputed, amount FROM sessions WHERE id = ?", (sid,)).fetchone(); mine, valid = w.db("SELECT o.status, (SELECT valid FROM deliveries d WHERE d.of = o.id) FROM orders o WHERE session = ?", sid)[0]
        want = ("disputed" if dis else "refunded" if ref >= amount else "paid") if pay == "paid" else st if st in ("open", "expired") else "failed" if it == "requires_payment_method" else "processing"
        if mine != want or bool(valid) != (want == "paid"): wrong.append((s, mine, want, valid))
    check(f"{W} random walks end as Stripe says", not wrong, wrong[:4]); check("everything fits together", not any(sane(w).values()), sane(w)); check("no panic at all", "panic" not in w.said())
finally: w.stop()
finish()
