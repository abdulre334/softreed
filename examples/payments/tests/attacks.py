"""Attacks on the shop, all against our own machine: python3 tests/attacks.py [evidence.json]
Every line says what an attacker tries. `held` means that it did not work."""
import hashlib, hmac, stat, threading
from concurrent.futures import ThreadPoolExecutor
from run import *
book, area, SECRET = [], "", b"whsec_pretended_0123456789"
def chapter(n, name): global area; area = f"{n}. {name}"; print("\n" + area)
def held(what, good, seen=""):
    seen = str(seen); book.append(dict(surface=area, attack=what, held=bool(good), seen=seen[:600])); print("  held  " if good else "  BROKEN", what, "" if good else "| " + seen[:300], flush=True)
    if not good: bad.append(f"{area}: {what}")
def many(n, f, at_once=None):
    with ThreadPoolExecutor(at_once or n) as p: return list(p.map(f, range(n)))
def signed(body, at=None, secret=SECRET):
    at = int(time.time()) if at is None else at; b = body if isinstance(body, bytes) else body.encode(); return f"t={at},v1={hmac.new(secret, str(at).encode() + b'.' + b, hashlib.sha256).hexdigest()}"
def event(sid, kind="checkout.session.completed", id=None, live=False, **more): return json.dumps({"id": id or f"evt_{time.time_ns()}", "object": "event", "type": kind, "livemode": live, "data": {"object": {"id": sid, "object": "checkout.session", "payment_status": "paid", "status": "complete", **more}}})
def hook(w, body, header=None, **h):
    return Browser(w).ask("POST", "/webhook/stripe", body.encode() if isinstance(body, str) else body, {"Content-Type": "application/json"} | ({"Stripe-Signature": header} if header is not None else {}) | h)
def raw(w, data, wait=5):
    s = socket.create_connection(("127.0.0.1", w.port), 5); s.settimeout(wait); out = b""
    try:
        s.sendall(data.encode("latin1") if isinstance(data, str) else data)
        while chunk := s.recv(65536): out += chunk
    except OSError: pass
    finally: s.close()
    return out.decode("latin1")
def code(path): return path.rsplit("/", 1)[1]
def state(w, path): return w.db("SELECT status FROM orders WHERE code = ?", code(path))[0][0]
def sane(w):
    """What must always be true, whatever happened."""
    return {n: w.db(q)[0][0] for n, q in {
        "delivered without payment": "SELECT count(*) FROM deliveries d JOIN orders o ON o.id = d.of WHERE NOT EXISTS (SELECT 1 FROM history h WHERE h.of = o.id AND h.now = 'paid')",
        "paid without delivery": "SELECT count(*) FROM orders o WHERE status = 'paid' AND NOT EXISTS (SELECT 1 FROM deliveries d WHERE d.of = o.id)",
        "delivered twice": "SELECT count(*) FROM (SELECT of FROM deliveries GROUP BY of HAVING count(*) > 1)",
        "wrong amount": "SELECT count(*) FROM orders WHERE amount <> unit * quantity OR amount < 1", "one session, two orders": "SELECT count(*) FROM (SELECT session FROM orders WHERE session IS NOT NULL GROUP BY session HAVING count(*) > 1)",
        "history does not end at the state": "SELECT count(*) FROM orders o WHERE status <> (SELECT now FROM history h WHERE h.of = o.id ORDER BY h.rowid DESC LIMIT 1)"}.items()}
if __name__ == "__main__":
    print(sqlite3.sqlite_version); w = World(); out = sys.argv[1] if len(sys.argv) > 1 else None
    try:
        a, b, v = w.person(), w.person(), Browser(w); ar = a.buy("page"); ao = a.pay(ar.to); a.wait(ao, "paid"); ao = ao.replace(w.base, ""); acode = re.search(r"NL-[\w-]+", a.get(ao).text)[0]
        chapter(1, "Authentication bypass")
        places = ["/orders", ao, "/admin", "/admin" + ao]
        held("pages without a session", all(v.get(p).status == 303 for p in places))
        for c in ["session=", "session=" + "0" * 64, "session=' OR 1=1 --", "session=" + "a" * 63 + "'", "session=" + w.db("SELECT token FROM sessions")[0][0], "Session=" + a.cookies["session"], "session=" + a.cookies["session"].upper(), "session=" + "0" * 64 + "; session=" + "1" * 64]:
            held(f"cookie {c[:30]}", v.get("/orders", Cookie=c).status == 303)
        tricks = ["//admin", "/admin/", "/ADMIN", "/%61dmin", "/admin;x", "/./admin", "/x/../admin", "/admin%2f", "/admin%00", "/admin?x", "/admin#x", "/%2e/admin", "\\admin"]
        held("odd spellings of /admin", not any("messages from Stripe" in raw(w, f"GET {p} HTTP/1.1\r\nHost: {w.host}\r\nCookie: session={b.cookies['session']}\r\nConnection: close\r\n\r\n") for p in tricks))
        held("other methods", all(v.ask(m, "/orders", None, {"Origin": w.base}).status in (303, 404, 405, 501, 400) for m in ["HEAD", "PUT", "PATCH", "DELETE", "OPTIONS", "TRACE", "get", "XYZ"]))
        held("headers that rename the address", v.get("/", **{"X-Original-URL": "/admin", "X-Rewrite-URL": "/admin", "X-HTTP-Method-Override": "POST"}).text.count("All orders") == 0)
        held("a wrong password, an empty one, a list", all(Browser(w).post("/login", email=a.email, password=p).status == 401 for p in ["", "x", "correct horse batter", "correct horse battery "]))

        chapter(2, "Authorization bypass")
        held("a customer opens the administration", all(b.get(p).status == 404 and acode not in b.get(p).text for p in ["/admin", "/admin" + ao]))
        held("a customer asks Stripe as administrator", b.post("/admin" + ao + "/ask", proof=b.proof()).status == 404)
        b.post("/register", email="x@example.org", password="correct horse battery", admin="1", role="admin"); held("becoming administrator by extra fields", w.db("SELECT count(*) FROM users WHERE admin = 1")[0][0] == 0)

        chapter(3, "IDOR")
        held("the order of somebody else", b.get(ao).status == 404); held("and paying it again", b.post(ao + "/again", proof=b.proof()).status == 404)
        held("counting through numbers", all(b.get(f"/order/{n}").status == 404 for n in range(5))); held("the answer does not tell whether it exists", b.get(ao).text == b.get("/order/" + "0" * 32).text)
        codes = [r[0] for r in w.db("SELECT code FROM orders")]; held("numbers are long and random", all(len(c) == 32 for c in codes))

        chapter(4, "SQL injection")
        evil = ["' OR '1'='1", "'; DROP TABLE orders; --", "\" OR 1=1 --", "1 UNION SELECT password FROM users", "%' --", "\\'", "x' AND (SELECT count(*) FROM users) > 0 --", "NULL", "${1}", "?1"]
        before = w.db("SELECT count(*) FROM orders")[0][0]; proof = a.proof()
        r = [a.post("/buy", **(a.form() | {"product": e})).status for e in evil[:6]]; held("in the product", set(r) == {422}, r)
        r = [a.post("/buy", **(a.form() | {"quantity": e})).status for e in evil[:6]]; held("in the number", set(r) == {422}, r)
        r = [a.post("/buy", **(a.form() | {"once": e})).status for e in evil[:6]]; held("in the form number", set(r) == {422}, r)
        r = [a.get("/order/" + urllib.parse.quote(e, safe="")).status for e in evil]; held("in the address", set(r) == {404}, r)
        r = [Browser(w).post("/login", email=e, password=e).status for e in evil]; held("in the login", set(r) <= {401, 429}, r); held("nothing was added or lost", w.db("SELECT count(*) FROM orders")[0][0] == before and w.db("PRAGMA integrity_check")[0][0] == "ok")

        chapter(5, "XSS")
        x = ["<script>alert(1)</script>@x.org", "\"><img src=x onerror=alert(1)>", "' onfocus=alert(1) autofocus='", "</title><svg/onload=alert(1)>", "javascript:alert(1)", "{{7*7}}", "\u202e\u0000<b>"]
        r = [Browser(w).post("/register", email=e, password="correct horse battery") for e in x]; held("reflected in the form", not any(re.search(r"<script|<img|<svg|\" ?on|<b>", t.text) for t in r), [t.status for t in r])
        r = [a.get("/order/" + urllib.parse.quote(e, safe="")) for e in x]; held("reflected from the address", not any(re.search(r"<script|<img|<svg|<b>", t.text) for t in r))
        w.db("UPDATE products SET name = ?, about = ? WHERE id = 'care'", x[1], x[0]); t = a.get("/").text; held("stored in the database", "<img src=x" not in t and "<script" not in t and "&lt;img" in t)
        r = a.buy("care"); held("and on the way to Stripe and back", r.status == 303 and "<img" not in a.get("/orders").text)
        w.db("UPDATE orders SET url = 'javascript:alert(1)' WHERE name LIKE '%img%'"); o = "/order/" + w.db("SELECT code FROM orders WHERE url LIKE 'java%'")[0][0]; held("a script as payment address, planted in the database", "javascript:" not in a.get(o).text, re.findall(r'href="java[^"]*"', a.get(o).text))
        p = a.get("/").headers.get("content-security-policy"); held("the browser is told to run no script", "default-src 'none'" in p and "script-src" not in p and "unsafe" not in p, p)

        chapter(6, "CSRF")
        f = b.form(); n = lambda: w.db("SELECT count(*) FROM orders")[0][0]; before = n()
        for o in [None, "null", "http://evil.example", w.base + ".evil.example", w.base.replace("localhost", "127.0.0.1"), w.base.replace("http", "https"), w.base + "/", w.base.upper()]:
            h = {"Cookie": f"session={b.cookies['session']}", "Content-Type": "application/x-www-form-urlencoded"} | ({"Origin": o} if o else {}); r = Browser(w).ask("POST", "/buy", urllib.parse.urlencode(f | {"quantity": 1}), h); held(f"a form from {o}", r.status == 403, r.status)
        held("our origin, but the browser says cross-site", b.post("/buy", headers={"Sec-Fetch-Site": "cross-site"}, **f, quantity=1).status == 403)
        held("without the proof, or with that of another", b.post("/buy", **{k: x for k, x in f.items() if k != "proof"}, quantity=1).status == 403 and b.post("/buy", **(f | {"proof": a.proof()}), quantity=1).status == 403)
        held("login and logout from elsewhere", Browser(w).post("/login", headers={"Origin": "http://evil.example"}, email=a.email, password="correct horse battery").status == 403 and b.post("/logout", headers={"Origin": "http://evil.example"}).status == 403)
        held("changes by GET", all(b.get(p + "?" + urllib.parse.urlencode(f | {"quantity": 1})).status in (404, 405) for p in ["/buy", "/logout"])); held("nothing was ordered", n() == before)

        chapter(7, "SSRF")
        s = lambda: json.loads(w.fake("/test/calls", None)[1]); before = len(s())
        for sid in ["../../v1/customers", "cs_test_/../../balance", "http://169.254.169.254/latest", "cs_test_x?expand=y", "cs_live_abc", "cs_test_" + "a" * 5000]: hook(w, (e := event(sid)), signed(e))
        time.sleep(4); held("addresses in a signed message", len(s()) == before, s()[before:])
        w.db("UPDATE orders SET session = 'cs_test_/../../v1/customers', status = 'open', asked = 1 WHERE code = ?", code(o)); time.sleep(2); held("an address planted in the database", not any("customers" in c for c in s()))
        w.fake("/test/set/broken", "elsewhere"); r = b.buy(); w.fake("/test/set/broken", ""); held("a redirect of the payment service is not followed with the key", "/stolen" not in w.said() and "/order/" in r.to)
        p = subprocess.run([reed, "run", "-"], input="", capture_output=True, text=True); open(w.dir + "/src/out.reed", "w").write('import std.http\nfn main() { print(http.get("http://169.254.169.254/").is_ok()) }\n'); p = subprocess.run([reed, "run", "src/out.reed"], cwd=w.dir, capture_output=True, text=True); held("the program itself may only talk to Stripe", "not allowed to connect" in p.stderr, p.stderr + p.stdout)

        chapter(8, "Payment amount manipulation")
        c = w.person(); r = c.post("/buy", **c.form("page"), quantity=1, amount=1, price=1, unit=1, unit_amount=1, currency="idr", total=0, name="free"); held("own amounts in the form", w.db("SELECT unit, amount, currency, name FROM orders WHERE user = (SELECT id FROM users WHERE email = ?)", c.email) == [(39000, 39000, "usd", "Landing page")])
        q = ["0", "-1", "1.5", "1e3", "99999999999999999999", "9223372036854775807", "", " ", "1;2", "0x1", "\uff11", "1\u0000", "NaN", "+1", " 1", "01", "1_0"]; r = {x: c.post("/buy", **c.form("page"), quantity=x).status for x in q}; held("odd numbers", all(s == 422 for x, s in r.items() if x not in ("+1", " 1", "01")), r); held("+1 and 01 mean one, and cost what one costs", {x[0] for x in w.db("SELECT amount FROM orders WHERE user = (SELECT id FROM users WHERE email = ?)", c.email)} == {39000}, r)
        body = urllib.parse.urlencode(c.form("page")) + "&quantity=1&quantity=-5&product=check"; r = c.ask("POST", "/buy", body, {"Origin": w.base, "Content-Type": "application/x-www-form-urlencoded"}); held("the same field twice", w.db("SELECT count(*) FROM orders WHERE amount <= 0")[0][0] == 0, r.status)
        for what in ("cheaper", "rupiah", "other", "live"):
            d = w.person(); r = d.buy(); w.later(code(r.to), what); o = d.pay(r.to).replace(w.base, ""); time.sleep(2); held(f"Stripe says something else than our order: {what}", state(w, o) in ("review", "open") and "NL-" not in d.get(o).text, state(w, o))

        chapter(9, "Fake payment confirmation")
        d = w.person(); r = d.buy(); o = "/order/" + w.db("SELECT code FROM orders WHERE session = ?", code(r.to))[0][0]
        for t in ["?paid=1", "?payment_status=paid&session_id=" + code(r.to), "?redirect_status=succeeded", "?status=complete"]: d.get(o + t)
        time.sleep(1.5); held("opening the page behind the payment without paying", d.status(o) == "open"); held("sending a status", d.post(o, proof=d.proof(), status="paid").status in (404, 405) and d.post(o + "/again", proof=d.proof(), status="paid").status == 303 and d.status(o) == "open")

        chapter(10, "Webhook forgery")
        e = event(code(r.to)); good = signed(e); t = int(time.time()); mac = good.split("v1=")[1]
        forged = {"no signature": None, "empty": "", "another secret": signed(e, secret=b"x"), "empty secret": signed(e, secret=b""), "only v0": f"t={t},v0={mac}", "no time": f"v1={mac}", "two times": f"t={t},t={t + 1},v1={mac}", "half of it": good[:-32], "one letter wrong": good[:-1] + ("0" if good[-1] != "0" else "1"), "capital letters": good.upper(), "no value": f"t={t},v1=", "time that is no number": f"t=now,v1={mac}", "very long": "t=1," + "v1=0," * 60000}
        for n, h in forged.items(): x = hook(w, e, h); held(n, x.status in (400, 401, 431), x.status)
        held("another body with a true signature", hook(w, e.replace("paid", "pain"), good).status == 401); held("a space more", hook(w, e + " ", good).status == 401)
        held("other methods", all(Browser(w).ask(m, "/webhook/stripe", None, {"Stripe-Signature": good}).status in (404, 405) for m in ("GET", "PUT")))
        x = hook(w, (l := event(code(r.to), live=True)), signed(l)); held("a true message about real money", x.status == 400)
        x = hook(w, e, good); time.sleep(2); held("a true signature, but Stripe says not paid", x.status == 200 and d.status(o) == "open", (x.status, d.status(o)))

        chapter(11, "Replay")
        for dt in (-301, -86400, 310, 10**6): held(f"{dt} seconds off", hook(w, e, signed(e, int(time.time()) + dt)).status == 401)
        d.pay(r.to); d.wait(o, "paid"); w.later(code(r.to), "refund"); d.wait(o, "refunded"); e2 = event(code(r.to), id="evt_replay"); [hook(w, e2, signed(e2)) for _ in range(20)]; time.sleep(2); held("paid again after it was refunded", d.status(o) == "refunded")

        chapter(12, "Duplicate processing")
        d = w.person(); r = d.buy(); w.fake("/test/set/silent", "1"); o = d.pay(r.to).replace(w.base, ""); w.fake("/test/set/silent", ""); e = event(code(r.to)); h = signed(e); s1 = many(50, lambda i: hook(w, e, h).status); s2 = many(30, lambda i: hook(w, (x := event(code(r.to), id=f"evt_many{i}")), signed(x)).status)
        d.wait(o, "paid"); time.sleep(3); held("80 messages for one payment at once: one delivery", set(s1 + s2) == {200} and w.db("SELECT count(*) FROM deliveries d JOIN orders o ON o.id = d.of WHERE o.code = ?", code(o))[0][0] == 1, (set(s1 + s2), sane(w)))
        d = w.person(); f = d.form() | {"quantity": 1}; before = len(s()); r = many(30, lambda i: d.post("/buy", **f)); held("the button 30 times at once: one order, one payment page", w.db("SELECT count(*) FROM orders WHERE user = (SELECT id FROM users WHERE email = ?)", d.email)[0][0] == 1 and sum("/c/pay/" in x.to for x in r) == 1 and {x.status for x in r} <= {303, 429}, [x.status for x in r])

        chapter(13, "Race conditions")
        d = w.person(); fs = [d.form("hour") | {"quantity": 1} for _ in range(20)]; r = many(20, lambda i: d.post("/buy", **fs[i]).status); k = w.db("SELECT count(*) FROM orders WHERE user = (SELECT id FROM users WHERE email = ?)", d.email)[0][0]; held("more open orders than allowed", k <= 5, (k, r))
        r = many(15, lambda i: Browser(w).post("/register", email="same@example.org", password="correct horse battery").status); held("one address, 15 accounts at once", w.db("SELECT count(*) FROM users WHERE email = 'same@example.org'")[0][0] == 1, r)
        r = many(40, lambda i: Browser(w).post("/login", email=b.email, password=f"wrong {i}").status); held("40 wrong passwords at once: at most 8 are looked at", r.count(401) <= 8, r)
        o = w.db("SELECT code, session FROM orders WHERE status = 'open' ORDER BY id DESC LIMIT 1")[0]; many(12, lambda i: d.pay("http://x/c/pay/" + o[1])); d.wait("/order/" + o[0], "paid"); held("paid 12 times at once", w.db("SELECT count(*) FROM history h JOIN orders o ON o.id = h.of WHERE o.code = ? AND h.now = 'paid'", o[0])[0][0] == 1)
        held("everything still fits together", not any(sane(w).values()), sane(w))

        chapter(14, "Session fixation")
        w.db("DELETE FROM hits"); d = Browser(w); d.cookies["session"] = "f" * 64; d.post("/login", email=a.email, password="correct horse battery"); held("a planted session is replaced at login", d.cookies["session"] != "f" * 64 and v.get("/orders", Cookie="session=" + "f" * 64).status == 303)

        chapter(15, "Session hijacking")
        old = d.cookies["session"]; d.post("/logout", proof=d.proof()); held("a session after logout", v.get("/orders", Cookie="session=" + old).status == 303); d.post("/login", email=a.email, password="correct horse battery"); one = d.cookies["session"]; d.ask("POST", "/login", urllib.parse.urlencode(dict(email=a.email, password="correct horse battery")), {"Origin": w.base}); held("the one before a second login", d.cookies["session"] != one and v.get("/orders", Cookie="session=" + one).status == 303)
        w.db("UPDATE sessions SET used = used - 1900000"); held("after half an hour of rest", d.get("/orders").status == 303); toks = many(20, lambda i: w.db("SELECT token FROM sessions")[0][0]); held("in no address and no page", d.cookies["session"] not in d.get("/").text)
        d = Browser(w); d.post("/login", email=a.email, password="correct horse battery"); w.db("UPDATE sessions SET ends = 1"); held("after twelve hours in any case", d.get("/orders").status == 303)

        chapter(16, "Cookies"); h = World(BASE_URL="https://shop.example.org", BEHIND_PROXY="1")
        try:
            r = Browser(h).post("/register", headers={"Origin": "https://shop.example.org"}, email="s@example.org", password="correct horse battery"); c = r.headers.get("set-cookie") or ""
            held("flags behind HTTPS", all(x in c for x in ("__Host-session=", "Path=/", "HttpOnly", "SameSite=Lax", "Secure")) and "Domain" not in c, re.sub(r"=\w{64}", "=...", c)); held("HTTPS is demanded for later", "max-age=" in (r.headers.get("strict-transport-security") or "")); held("a cookie without __Host- does not count", Browser(h).get("/orders", Cookie=c.split(";")[0].replace("__Host-", "")).status == 303)
            chapter(19, "Rate limits"); L = lambda x, email, ip=None: Browser(x).post("/login", headers=({"Origin": x.settings["BASE_URL"]} | ({"X-Forwarded-For": ip} if ip else {})), email=email, password="wrong").status
            r = [L(h, "s@example.org", f"10.0.0.{i}, 198.51.100.7") for i in range(12)]; held("invented addresses before the true one", 429 in r, r); r = [L(h, f"n{i}@example.org", f"10.0.1.{i}, 198.51.100.8") for i in range(45)]; held("many accounts from one address", 429 in r, r); r = [L(h, "s@example.org", f"203.0.113.{i}") for i in range(110)]; held("one account from a hundred addresses", 429 in r, r[-5:])
            h.db("DELETE FROM hits"); [L(h, "s@example.org", "198.51.100.9") for i in range(12)]; r = Browser(h).post("/login", headers={"Origin": "https://shop.example.org", "X-Forwarded-For": "192.0.2.1"}, email="s@example.org", password="correct horse battery").status; held("one attacker does not lock the owner out", r == 303, r)
        finally: h.stop()
        w.db("DELETE FROM hits"); r = [L(w, b.email, f"1.2.3.{i}") for i in range(12)]; held("without a proxy the invented address does not count", 429 in r, r)
        w.db("DELETE FROM hits"); r = [L(w, x) for x in [b.email, b.email.upper(), " " + b.email, b.email + " ", b.email.title()] * 3]; held("other spellings of one address", 429 in r, r); w.db("DELETE FROM hits"); r = [Browser(w).post("/register", email=f"z{i}@example.org", password="correct horse battery").status for i in range(12)]; held("many new accounts", 429 in r, r)

        chapter(17, "Secrets"); d = Browser(w); d.post("/login", email=a.email, password="correct horse battery")
        files = ["/.env", "/reed.toml", "/src/main.reed", "/data/shop.db", "/../.env", "/%2e%2e/.env", "/public/../.env", "/style.css/../../.env", "/style.css%2f..%2f..%2f.env", "/.git/config", "/log.txt"]; held("files of the server", all(" 404 " in (x := raw(w, f"GET {f} HTTP/1.1\r\nHost: {w.host}\r\nConnection: close\r\n\r\n"))[:20] or " 400 " in x[:20] for f in files))
        pages = "".join(d.get(p).text for p in ["/", "/orders", ao, "/login", "/nothing"]); held("keys in pages", not re.search(r"sk_|whsec|argon", pages)); held("keys, passwords, sessions, signatures or addresses of customers in the log", not re.search(r"sk_test_|whsec_|argon|correct horse|v1=|@example\.org", w.said()), re.findall(r".*(?:sk_test_|whsec_|v1=|@example\.org).*", w.said())[:2])
        dump = "\n".join(sqlite3.connect(w.dir + "/data/shop.db").iterdump()); held("keys, passwords or sessions in the database", not any(x in dump for x in ["sk_test", "whsec", "correct horse", d.cookies["session"]]))
        held("the server does not tell what it is", not d.get("/").headers.get("server") and not d.get("/").headers.get("x-powered-by"))

        chapter(18, "API abuse"); d = w.person(); r = d.buy(); o = "/order/" + w.db("SELECT code FROM orders WHERE session = ?", code(r.to))[0][0]; mine = lambda: sum(code(r.to) in c for c in s()); before = mine(); end = time.time() + 40
        while time.time() < end: d.get(o); time.sleep(1)
        k = mine() - before; held("one open page makes us ask Stripe all the time (40 seconds, at most 5 questions)", k <= 5, f"{k} questions")

        chapter(20, "Database access and leak")
        modes = {f: oct(stat.S_IMODE(os.stat(f"{w.dir}/data/{f}").st_mode)) for f in os.listdir(w.dir + "/data") if f.startswith("shop")}; held("other users of the computer can read the database", all(int(m, 8) & 0o077 == 0 for m in modes.values()), modes)
        held("the program may not read other files", "not allowed to" in subprocess.run([reed, "run", "src/peek.reed"], cwd=(open(w.dir + "/src/peek.reed", "w").write('import std.fs\nfn main() { print(fs.read_text("/etc/passwd").is_ok()) }\n'), w.dir)[1], capture_output=True, text=True).stderr)

        chapter(21, "Resource exhaustion"); ok_ = lambda: v.get("/").status == 200
        r = raw(w, f"POST /login HTTP/1.1\r\nHost: {w.host}\r\nOrigin: {w.base}\r\nContent-Length: 999999999\r\n\r\n".encode()); held("a body of 1 GB is refused before it comes", " 413 " in r[:20], r[:60]); r = raw(w, f"GET / HTTP/1.1\r\nHost: {w.host}\r\n".encode() + b"X: " + b"a" * 200000 + b"\r\n\r\n"); held("a huge header", r[:12].endswith(("431", "400")) , r[:40])
        socks = [socket.create_connection(("127.0.0.1", w.port)) for _ in range(60)]; [k.sendall(b"POST /login HTTP/1.1\r\nHost: x\r\nContent-Length: 100\r\n\r\na") for k in socks]; held("60 connections that never finish", ok_()); [k.close() for k in socks]
        rss = lambda: int(re.search(r"VmHWM:\s+(\d+)", open(f"/proc/{w.shop.pid}/status").read())[1]) // 1024; w.db("DELETE FROM hits"); t0 = time.time(); times = []
        def watch():
            while times is not None and time.time() < t0 + 6:
                x = time.time()
                try: v.get("/")
                except OSError: pass
                times.append(time.time() - x); time.sleep(.05)
        th = threading.Thread(target=watch); th.start(); r = many(400, lambda i: Browser(w).post("/login", headers={"X-Forwarded-For": f"9.9.{i // 250}.{i % 250}"}, email=f"q{i}@example.org", password="x" * 200).status, 100); th.join(); held("400 logins at once: pages stay below a second, memory below 500 MB", max(times) < 1 and rss() < 500, f"slowest page {max(times):.2f} s, peak {rss()} MB, {len(times)} pages, answers { {x: r.count(x) for x in set(r)} }")
        w.fake("/test/set/slow", "8000"); d = [w_ for w_ in (None,)]; ps = []
        w.db("DELETE FROM hits")
        for i in range(10): ps.append(w.person())
        forms = [(p, p.form() | {"quantity": 1}) for p in ps for _ in range(5)]; w.db("DELETE FROM hits"); th = [threading.Thread(target=lambda x=x: x[0].post("/buy", **x[1])) for x in forms]; [x.start() for x in th]; time.sleep(1.5); x = time.time()
        try: v.get("/"); x = time.time() - x
        except OSError as err: x = 99
        w.fake("/test/set/slow", "0"); [t.join() for t in th]; held("50 orders wait for a slow Stripe: others still get pages", x < 1, f"{x:.2f} s")

        chapter(22, "Malicious input")
        junk = [b"\x00" * 100, b"\xff\xfe" * 50, b"product=%00&once=%ff%fe", b"a" * 200000, b"&" * 50000, b"%" * 1000, b"=&=&="]; r = [a.ask("POST", "/login", j, {"Origin": w.base, "Content-Type": "application/x-www-form-urlencoded"}).status for j in junk]; held("broken forms", all(x < 500 for x in r), r)
        docs = ["[" * 100000, "{", "null", "[]", "1e999", '"x"', '{"id":1}', '{"id":"evt_1","id":"evt_2"}', '{"id":"evt_x","type":["a"],"livemode":false}', '{"id":"evt_x","type":"checkout.session.completed","livemode":false,"data":null}', '{"id":"evt_y","type":"checkout.session.completed","livemode":false,"data":{"object":{"id":{"a":1}}}}', '{"id":"evt_z\\u0000","type":"checkout.session.completed","livemode":"false"}', "\ufeff{}"]; r = [hook(w, j, signed(j)).status for j in docs]; held("signed nonsense", all(x < 500 for x in r), r); j = b'{"id":"\xff"}'; held("signed, but no text", hook(w, j, signed(j)).status == 400)
        sm = f"POST / HTTP/1.1\r\nHost: {w.host}\r\nContent-Length: 6\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\nGET /admin HTTP/1.1\r\n\r\n"; r = raw(w, sm.encode()); held("two lengths for one body", r[:12].endswith(("400", "411", "501")) and r.count("HTTP/1.1 ") == 1, r[:40]); r = raw(w, f"POST /login HTTP/1.1\r\nHost: {w.host}\r\nContent-Length: 5\r\nContent-Length: 6\r\n\r\nabcdef".encode()); held("two different Content-Length", " 400 " in r[:20], r[:40])
        r = a.get("/order/x%0d%0aSet-Cookie:%20a=b"); held("a line break into the headers", "a=b" not in str(r.headers)); held("the server lives", ok_())

        chapter(24, "Configuration")
        def start(**s):
            env = {k: x for k, x in os.environ.items()} | dict(STRIPE_SECRET_KEY="sk_test_abc123", STRIPE_WEBHOOK_SECRET="whsec_abc123", PORT="1", BASE_URL="https://x.example.org") | s
            try: p = subprocess.run([reed, "run"], cwd=w.dir, env={k: x for k, x in env.items() if x is not None}, capture_output=True, text=True, timeout=4); return p.returncode, p.stderr
            except subprocess.TimeoutExpired: return 0, "it runs"
        for n, s_ in {"a live key": dict(STRIPE_SECRET_KEY="sk_live_secretvalue"), "a live restricted key": dict(STRIPE_SECRET_KEY="rk_live_secretvalue"), "no key": dict(STRIPE_SECRET_KEY=""), "no webhook secret": dict(STRIPE_WEBHOOK_SECRET=""), "an address without HTTPS": dict(BASE_URL="http://shop.example.org"), "a pretended Stripe on another computer": dict(FAKE_STRIPE="http://10.0.0.1"), "a true key with the pretended Stripe": dict(FAKE_STRIPE="http://127.0.0.1:9")}.items(): c, t = start(**s_); held(f"it does not start with {n}, and does not show it", c == 1 and "secretvalue" not in t and "abc123" not in t, (c, t[-200:]))
        hd = v.get("/").headers; held("the headers for browsers", all(hd.get(x) for x in ["content-security-policy", "x-content-type-options", "x-frame-options", "referrer-policy", "permissions-policy", "cross-origin-opener-policy"]) and hd.get("cache-control") == "no-store"); held("only this computer can reach the port", [l.split()[1].split(":")[0] for l in open("/proc/net/tcp") if l.split()[1].endswith(f":{w.port:04X}") and l.split()[3] == "0A"] == ["0100007F"])

        chapter(25, "Error handling"); lock = sqlite3.connect(w.dir + "/data/shop.db", isolation_level=None); lock.execute("BEGIN IMMEDIATE"); e = event("cs_test_locked"); r = hook(w, e, signed(e)); p = Browser(w).post("/register", email="l@example.org", password="correct horse battery"); lock.execute("ROLLBACK"); held("the database is locked: Stripe is told to come again", r.status == 500, r.status); held("and the visitor hears no details", p.status == 500 and "Something went wrong" in p.text and not re.search(r"sqlite|locked|panic|\.reed", p.text), p.text[-300:]); held("afterwards all is well", hook(w, e, signed(e)).status == 200 and ok_())
        lock.close(); w.db("ALTER TABLE products RENAME TO gone"); p = v.get("/"); w.db("ALTER TABLE gone RENAME TO products"); held("a missing table: no details", p.status == 500 and "gone" not in p.text and "SELECT" not in p.text); 

        chapter(26, "Concurrent transactions and sudden death"); w.db("DELETE FROM hits"); 
        ps = [w.person() for _ in range(8)]
        def life(i):
            for _ in range(4):
                try: r = ps[i].buy("check", 1 + i % 5); "/c/pay/" in r.to and ps[i].pay(r.to)
                except (OSError, http.client.HTTPException, StopIteration, TypeError): time.sleep(.3)
        th = threading.Thread(target=lambda: many(8, life)); th.start(); 
        for _ in range(3): time.sleep(.8); w.shop.kill(); w.shop.wait(); w.shop = w.start(["run"], w.port)
        th.join(); paid = dict(sqlite3.connect(f"{w.dir}/data/fake-{w.sport}.db").execute("SELECT id, payment FROM sessions").fetchall()); ids = tuple(p.email for p in ps); w.db("UPDATE orders SET asked = 1 WHERE status = 'open'"); time.sleep(8)
        rows = w.db(f"SELECT session, status FROM orders WHERE user IN (SELECT id FROM users WHERE email IN ({','.join('?' * 8)}))", *ids); lost = [r for r in rows if r[0] and paid.get(r[0]) == "paid" and r[1] != "paid"]; held("killed three times in the middle of payments: every payment is found again", not lost and sum(r[1] == "paid" for r in rows) > 5, (lost, len(rows))); held("everything fits together", not any(sane(w).values()), sane(w)); held("the file is sound", w.db("PRAGMA integrity_check")[0][0] == "ok" and not w.db("PRAGMA foreign_key_check"))
        n = w.said().count("panic"); held("no request ended in a panic", n == 0, re.findall(r".*panic.*\n.*", w.said())[:3])
    finally:
        if out: json.dump(book, open(out, "w"), indent=1, ensure_ascii=False)
        w.stop()
    print(f"\n{len(book)} attacks, {sum(not x['held'] for x in book)} worked"); [print("  ", x) for x in bad]; sys.exit(bool(bad))
