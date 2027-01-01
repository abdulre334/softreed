"""Starts the shop and the pretended Stripe, and gives helpers to the tests and attacks here."""
import http.client, json, os, re, socket, subprocess, sys, tempfile, time, urllib.parse, shutil, sqlite3
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); reed = os.environ.get("REED", "reed")
def free():
    with socket.socket() as s: s.bind(("127.0.0.1", 0)); return s.getsockname()[1]
class World:
    def __init__(self, **settings):
        self.dir = tempfile.mkdtemp(prefix="pay-"); self.port, self.sport = free(), free(); self.host = f"localhost:{self.port}"; self.base = f"http://{self.host}"
        for f in ("src", "public", "fake", "reed.toml"): (shutil.copytree if os.path.isdir(f"{root}/{f}") else shutil.copy)(f"{root}/{f}", f"{self.dir}/{f}")
        os.mkdir(self.dir + "/data")
        with open(self.dir + "/reed.toml") as f: t = f.read()
        with open(self.dir + "/reed.toml", "w") as f: f.write(t.replace("net=api.stripe.com", f"net=127.0.0.1:{self.sport}"))
        self.settings = dict(STRIPE_SECRET_KEY="sk_test_pretended", STRIPE_WEBHOOK_SECRET="whsec_pretended_0123456789", FAKE_STRIPE=f"http://127.0.0.1:{self.sport}", PORT=self.port, BASE_URL=self.base) | settings
        self.log = open(self.dir + "/log.txt", "w+"); self.procs = []
        self.start(["run", "--allow-serve", "--allow-read=data", "--allow-write=data", "--allow-net=127.0.0.1", "fake/stripe.reed", str(self.sport), f"http://127.0.0.1:{self.port}"], self.sport)
        self.shop = self.start(["run"], self.port)
    def start(self, args, port):
        env = {k: v for k, v in os.environ.items() if not k.startswith("STRIPE")} | {k: str(v) for k, v in self.settings.items()}
        p = subprocess.Popen([reed, *args], cwd=self.dir, env=env, stdout=self.log, stderr=self.log); self.procs.append(p)
        for _ in range(200):
            try: socket.create_connection(("127.0.0.1", port), 1).close(); return p
            except OSError:
                if p.poll() is not None: raise SystemExit("did not start:\n" + self.said())
                time.sleep(.05)
        raise SystemExit("did not start")
    def said(self): self.log.flush(); return open(self.dir + "/log.txt", encoding="utf-8", errors="replace").read()
    def db(self, sql, *v):
        c = sqlite3.connect(self.dir + "/data/shop.db", timeout=10)
        try: r = c.execute(sql, v).fetchall(); c.commit(); return r
        finally: c.close()
    def stop(self):
        for p in self.procs:
            if p.poll() is None: p.terminate()
        for p in self.procs: p.wait(15)
        self.log.close(); shutil.rmtree(self.dir, ignore_errors=True)
    def fake(self, path, body=""):
        c = http.client.HTTPConnection("127.0.0.1", self.sport, timeout=30); c.request("POST" if body is not None else "GET", path, body or None); r = c.getresponse(); return r.status, r.read().decode()
    def later(self, session, what): assert self.fake(f"/test/later/{session}/{what}")[0] == 204
    def person(self, email=None):
        self.db("DELETE FROM hits WHERE key LIKE 'register %'"); b = Browser(self); b.email = email or f"p{time.time_ns()}@example.org"; r = b.post("/register", email=b.email, password="correct horse battery"); assert r.status == 303, (r.status, r.text[-600:]); return b
class Answer: pass
class Browser:
    def __init__(self, world): self.w, self.cookies = world, {}
    def ask(self, method, path, body=None, headers={}, port=None):
        c = http.client.HTTPConnection("127.0.0.1", port or self.w.port, timeout=40); h = {"Host": self.w.host} | ({"Cookie": "; ".join(f"{k}={v}" for k, v in self.cookies.items())} if self.cookies and not port else {}) | headers
        c.request(method, path, body, h); r = c.getresponse(); a = Answer(); a.status, a.headers, a.text = r.status, r.headers, r.read().decode("utf-8", "replace"); c.close(); a.to = r.headers.get("location") or ""
        for s in r.headers.get_all("set-cookie") or []:
            k, v = s.split(";")[0].split("=", 1)
            if "Max-Age=0" in s: self.cookies.pop(k, None)
            else: self.cookies[k] = v
        return a
    def get(self, path, **h): return self.ask("GET", path.replace(self.w.base, ""), headers=h)
    def post(self, path, headers=None, **fields):
        return self.ask("POST", path, urllib.parse.urlencode(fields), {"Origin": self.w.base, "Content-Type": "application/x-www-form-urlencoded"} | (headers or {}))
    def proof(self): return re.search(r'name="proof" type="hidden" value="(\w+)"', self.get("/").text)[1]
    def form(self, product="check"):
        t = self.get("/").text; f = next(x for x in t.split("<form")[1:] if f'value="{product}"' in x); return {n: v for n, v in re.findall(r'name="(\w+)" type="hidden" value="([^"]*)"', f)}
    def buy(self, product="check", quantity=1): return self.post("/buy", **self.form(product), quantity=quantity)
    def pay(self, url, do="pay"):
        a = self.ask("POST", urllib.parse.urlparse(url).path, urllib.parse.urlencode({"do": do}), {"Content-Type": "application/x-www-form-urlencoded"}, port=self.w.sport); return a.to
    def status(self, order): return re.search(r'class="state (\w+)"', self.get(order).text)[1]
    def wait(self, order, want, seconds=15):
        end = time.time() + seconds
        while time.time() < end:
            if self.status(order) == want: return True
            time.sleep(.2)
        return False
bad = []
def check(what, good, more=""):
    print("ok   " if good else "FAIL ", what, "" if good else more, flush=True)
    if not good: bad.append(what)
def finish(): print(f"\n{len(bad)} failed"); sys.exit(bool(bad))
