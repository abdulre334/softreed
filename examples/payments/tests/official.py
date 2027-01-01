"""Against Stripe's own Node library: are the signature, the fields and the event names the real ones?
Needs `npm i stripe typescript @types/node` in the folder given: python3 tests/official.py /tmp/st"""
from run import *
lib = sys.argv[1]
def node(code): p = subprocess.run(["node", "-e", code], cwd=lib, capture_output=True, text=True); assert p.returncode == 0, p.stderr; return p.stdout
w = World()
try:
    a = w.person(); body = json.dumps({"id": "evt_official1", "object": "event", "type": "checkout.session.expired", "livemode": False, "data": {"object": {"id": "cs_test_none", "note": "é \U0001f600"}}}, ensure_ascii=False)
    now = int(time.time())
    def sign(secret="whsec_pretended_0123456789", at=now): return node(f"const s=require('stripe')('sk_test_x');process.stdout.write(s.webhooks.generateTestHeaderString({{payload:{json.dumps(body)},secret:{json.dumps(secret)},timestamp:{at}}}))")
    send = lambda h: a.ask("POST", "/webhook/stripe", body.encode(), {"Stripe-Signature": h, "Content-Type": "application/json"}).status
    check("a signature made by Stripe's library is accepted", send(sign()) == 200); check("one with another secret is not", send(sign("whsec_other")) == 401); check("one that is too old is not", send(sign(at=now - 400)) == 401)
    # What SoftReed really sends, recorded at the pretended Stripe, checked by the types of the library.
    a.buy("hour", 2); form = urllib.parse.parse_qsl(sqlite3.connect(f"{w.dir}/data/fake-{w.sport}.db").execute("SELECT body FROM once").fetchone()[0]); tree = {}
    for k, v in form:
        path = re.findall(r"[^\[\]]+", k); at = tree
        for p in path[:-1]: at = at.setdefault(p, {})
        at[path[-1]] = int(v) if v.isdigit() else v == "true" if v in ("true", "false") else v
    lists = lambda x: [lists(v) for v in x.values()] if isinstance(x, dict) and all(k.isdigit() for k in x) else {k: lists(v) for k, v in x.items()} if isinstance(x, dict) else x
    known = re.search(r"const kinds = \[(.*?)\]", open(root + "/src/shop.reed").read(), re.S)[1]
    with open(lib + "/check.ts", "w") as f: f.write(f"""import Stripe from 'stripe';
const p: Stripe.Checkout.SessionCreateParams = {json.dumps(lists(tree))};
const k: Stripe.Event.Type[] = [{known}];
const words: [Stripe.Checkout.Session.Mode, Stripe.Checkout.Session.Status, Stripe.Checkout.Session.Status, Stripe.Checkout.Session.Status, Stripe.Checkout.Session.PaymentStatus, Stripe.Checkout.Session.PaymentStatus] = ['payment', 'open', 'complete', 'expired', 'paid', 'unpaid'];
declare const s: Stripe.Checkout.Session;
const i = s.payment_intent as Stripe.PaymentIntent; const c = i.latest_charge as Stripe.Charge;
const used: [string, string | null, boolean, string, string | null, string, number | null, string | null, string | null, string, number, boolean] =
  [s.id, s.url, s.livemode, s.mode, s.status, s.payment_status, s.amount_total, s.currency, s.client_reference_id, i.status, c.amount_refunded, c.disputed];
""")
    p = subprocess.run(["npx", "tsc", "--noEmit", "--strict", "--skipLibCheck", "--module", "nodenext", "--moduleResolution", "nodenext", "check.ts"], cwd=lib, capture_output=True, text=True); check("fields, events and answers have the types of the library", p.returncode == 0, p.stdout)
    # The check itself must be able to fail.
    t = open(lib + "/check.ts").read().replace("client_reference_id\":", "client_ref\":"); open(lib + "/check.ts", "w").write(t); p = subprocess.run(["npx", "tsc", "--noEmit", "--strict", "--skipLibCheck", "--module", "nodenext", "--moduleResolution", "nodenext", "check.ts"], cwd=lib, capture_output=True, text=True); check("a wrong name is noticed", p.returncode != 0)
    v = node("process.stdout.write(require('stripe').API_VERSION||require('fs').readFileSync('node_modules/stripe/cjs/apiVersion.js','utf8'))"); check("the version is the one of the library", re.search(r'version = "([^"]+)"', open(root + "/src/stripe.reed").read())[1] in v, v)
finally: w.stop()
finish()
