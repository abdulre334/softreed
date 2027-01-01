"""The shop from the outside, as a customer sees it: python3 tests/shop.py"""
from run import *
w = World()
try:
    v = Browser(w); check("visitors see prices and must log in", "$49.00" in v.get("/").text and "Log in to buy" in v.get("/").text and v.get("/orders").to == "/login")
    a = w.person(); r = a.buy("check", 3); check("buying leads to the payment page", r.status == 303 and r.to.startswith(f"http://127.0.0.1:{w.sport}/c/pay/cs_test_"), (r.status, r.to, r.text[-300:]))
    order = a.pay(r.to); check("paid: back at the order", order.startswith(w.base + "/order/")); check("Stripe's message makes it paid", a.wait(order, "paid")); t = a.get(order).text
    check("the receipt", "$147.00" in t and re.search(r"NL-\w{5}-\w{5}-\w{5}-\w{5}", t)); check("the list", "3 x Website check" in a.get("/orders").text)
    sid = r.to.rsplit("/", 1)[1]; w.later(sid, "part"); time.sleep(1.5); check("a part goes back", "$1.00" in a.get(order).text and a.status(order) == "paid")
    w.later(sid, "dispute"); check("a dispute", a.wait(order, "disputed") and "NL-" not in a.get(order).text); w.later(sid, "won"); check("won", a.wait(order, "paid")); w.later(sid, "refund"); check("all goes back", a.wait(order, "refunded") and "NL-" not in a.get(order).text)
    r = a.buy("hour"); o = a.pay(r.to, "leave"); check("nothing paid: open, with a way back", a.status(o) == "open" and r.to in a.get(o).text.replace("&amp;", "&"))
    w.later(r.to.rsplit("/", 1)[1], "expire"); check("expired", a.wait(o, "expired"))
    r = a.buy("care"); o = a.pay(r.to, "bank"); check("a bank takes days", a.wait(o, "processing")); w.later(r.to.rsplit("/", 1)[1], "arrived"); check("then it arrives", a.wait(o, "paid"))
    r = a.buy("care"); o = a.pay(r.to, "bank"); a.wait(o, "processing"); w.later(r.to.rsplit("/", 1)[1], "bounced"); check("or not", a.wait(o, "failed"))
    w.fake("/test/set/silent", "1"); r = a.buy(); o = a.pay(r.to); time.sleep(5.2); check("without any message the shop asks by itself", a.wait(o, "paid", 20)); w.fake("/test/set/silent", "")
    for code in ("500", "429", "nonsense"):
        w.fake("/test/set/broken", code); r = a.buy(); check(f"Stripe is out of order ({code}): the order waits", "/order/" in r.to and a.status(r.to) == "new"); w.fake("/test/set/broken", "")
        r2 = a.post(r.to + "/again", proof=a.proof()); check("and the next try works", "/c/pay/" in r2.to, r2.to); a.pay(r2.to); check("paid", a.wait(r.to, "paid"))
    w.fake("/test/set/broken", "402"); r = a.buy(); check("Stripe refuses: failed", a.status(r.to) == "failed"); w.fake("/test/set/broken", "")
    p = subprocess.run([reed, "run", "admin", a.email], cwd=w.dir, capture_output=True, text=True); check("an administrator is made on the command line", p.returncode == 0, p.stderr); t = a.get("/admin").text; check("and sees all orders", "All orders" in t and "/admin/order/" in t)
    # A restart in the middle.
    r = a.buy(); w.shop.terminate(); check("it ends in peace", w.shop.wait(15) == 0); o = a.pay(r.to); w.shop = w.start(["run"], w.port); check("paid while the shop was away", a.wait(o.replace(w.base, ""), "paid", 25))
    check("no key, password or session in the log", not re.search(r"sk_test_|whsec_|correct horse|v1=", w.said()) and not any(c in w.said() for c in a.cookies.values()))
finally:
    if bad: print(w.said()[-1500:])
    w.stop()
finish()
