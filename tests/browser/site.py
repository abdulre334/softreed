"""Tests the finished website in a real browser, with HTTPS and the headers of `_headers`.

    pip install playwright cryptography; npm pack axe-core
    python tests/browser/site.py site/out path/to/axe.min.js [path/to/chrome]
"""
import datetime, functools, http.server, ipaddress, os, pathlib, re, ssl, sys, tempfile, threading, time
from cryptography import x509
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import ec
from playwright.sync_api import sync_playwright
out = pathlib.Path(sys.argv[1]).resolve(); axe = pathlib.Path(sys.argv[2]).read_text("utf-8"); chrome = sys.argv[3] if len(sys.argv) > 3 else None
bad = 0
def check(name, good, more=""):
    global bad
    bad += not good
    print("ok   " if good else "FAIL ", name, more if not good else "")
# ---- a server like the one that will have it ----
rules = []
for line in (out / "_headers").read_text().splitlines():
    if line.startswith("/"): rules.append((line.strip().replace("*", ""), []))
    elif line.strip(): rules[-1][1].append(tuple(line.strip().split(": ", 1)))
class Server(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *_): pass
    def end_headers(self):
        for start, headers in rules:
            if self.path.startswith(start):
                for k, v in headers: self.send_header(k, v)
        super().end_headers()
key = ec.generate_private_key(ec.SECP256R1()); name = x509.Name([x509.NameAttribute(x509.NameOID.COMMON_NAME, "localhost")]); now = datetime.datetime.now(datetime.timezone.utc)
cert = x509.CertificateBuilder().subject_name(name).issuer_name(name).public_key(key.public_key()).serial_number(1).not_valid_before(now - datetime.timedelta(1)).not_valid_after(now + datetime.timedelta(2)).add_extension(x509.SubjectAlternativeName([x509.IPAddress(ipaddress.ip_address("127.0.0.1"))]), False).sign(key, hashes.SHA256())
pem = tempfile.NamedTemporaryFile(suffix=".pem", delete=False)
pem.write(key.private_bytes(serialization.Encoding.PEM, serialization.PrivateFormat.PKCS8, serialization.NoEncryption()) + cert.public_bytes(serialization.Encoding.PEM)); pem.close()
s = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Server, directory=str(out)))
tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER); tls.load_cert_chain(pem.name); s.socket = tls.wrap_socket(s.socket, server_side=True)
threading.Thread(target=s.serve_forever, daemon=True).start()
base = f"https://127.0.0.1:{s.server_port}/"
apps = ["search.html", "playground.html", "apps/calculator.html", "apps/expenses.html", "apps/signup.html"]
pages = sorted(p.relative_to(out).as_posix() for p in out.rglob("*.html"))
documents = [p for p in pages if p not in apps]
texts = {p: (out / p).read_text("utf-8") for p in documents}
check("no document has a script, a style inside, or an event", not [p for p, t in texts.items() if p != "try.html" and re.search(r"<script|<style|<iframe|<form|\sstyle=|\son\w+=|javascript:", re.sub(r"<pre.*?</pre>|<code>.*?</code>", "", t, flags=re.S))])
check("only the playground page has a frame, and only from this site", texts["try.html"].count("<iframe") == 1 and "frame-src 'self'" in texts["try.html"] and not re.search(r"<script|\son\w+=", texts["try.html"]))
check("every document has the strict rule", all("default-src 'none'" in t.split('<body')[0] and "script-src" not in t.split('<body')[0] for t in texts.values()))
check("nothing is loaded from elsewhere", not [p for p, t in texts.items() if re.search(r"(src|rel='(stylesheet|preload|icon)' href)='(https?:)?//", t)])
check("one h1, a title and a description each", all(t.count("<h1") == 1 and "<title>" in t and "name='description' content='" in t and "content=''" not in t for t in texts.values()), [p for p, t in texts.items() if t.count("<h1") != 1 or "content=''" in t])
check("no key or private address", not [p for p in out.rglob("*") if p.is_file() and p.suffix in (".html", ".txt", ".md", ".json") and p.name != "THIRD-PARTY.txt" and re.search(rb"(?<![A-Za-z0-9+/])(gsk_\w{20}|AKIA[0-9A-Z]{16}|ghp_\w{30}|sk-\w{30})|[\w.]+@gmail\.com|BEGIN [A-Z ]*PRIVATE", p.read_bytes())])
with sync_playwright() as p:
    b = p.chromium.launch(executable_path=chrome)
    def fresh(w=1280, h=850, scheme="light", **k):
        c = b.new_context(viewport={"width": w, "height": h}, color_scheme=scheme, ignore_https_errors=True, bypass_csp=k.pop("free", False), **k)
        g = c.new_page(); g.wrong, g.asked = [], []
        g.on("console", lambda m: g.wrong.append(m.text) if m.type == "error" else None); g.on("pageerror", lambda e: g.wrong.append(str(e))); g.on("request", lambda r: g.asked.append(r.url))
        return g
    g = fresh(); wrong, foreign, wide = [], set(), []
    m = fresh(360, 740)
    for f in documents:
        g.goto(base + f); m.goto(base + f)
        if m.evaluate("document.documentElement.scrollWidth > innerWidth"): wide.append(f)
    foreign = {u for u in g.asked if not u.startswith((base, "data:"))}
    check(f"{len(documents)} documents open without an error", not g.wrong, g.wrong[:5])
    check("the browser asks only this server", not foreign, foreign)
    check("nothing is wider than a phone of 360 pixels", not wide, wide)
    r = g.goto(base + "index.html")
    check("headers", r.headers.get("x-content-type-options") == "nosniff" and r.headers.get("x-frame-options") == "SAMEORIGIN" and r.headers.get("referrer-policy") == "no-referrer", r.headers)
    for scheme in ("light", "dark"):
        a = fresh(scheme=scheme, free=True); found = {}
        for f in documents if scheme == "light" else ["index.html", "docs/backend.html", "docs/library.html", "docs/errors.html", "download.html", "examples/index.html", "examples/chat.html", "licence.html", "docs/index.html", "docs/features.html"]:
            a.goto(base + f); a.evaluate(axe)
            for v in a.evaluate("axe.run({runOnly:['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa','best-practice']})")["violations"]:
                found.setdefault(v["id"], (f, v["nodes"][0]["html"][:160], len(v["nodes"])))
        check(f"accessibility, {scheme}", not found, found)
    off = fresh(java_script_enabled=False); off.goto(base + "docs/spec.html"); check("documents work without JavaScript", "SoftReed" in off.inner_text("main"))
    m.goto(base + "docs/spec.html"); m.click("summary"); m.click(".small a:has-text('Packages')"); m.wait_for_url("**/docs/packages.html"); check("the list of documents on a phone", True)
    m.click(".burger"); check("the menu on a phone opens", m.is_visible("#all .quick")); m.keyboard.press("Escape"); check("and closes with Escape", not m.is_visible("#all"))
    m.click(".burger"); m.click("#all .columns a:has-text('Benchmarks')"); m.wait_for_url("**/docs/benchmarks.html"); check("and leads to a document", True)
    g.goto(base + "docs/tools.html"); g.focus(".menu button"); g.keyboard.press("Enter"); check("the panel opens with the keyboard", g.is_visible("#all .columns")); g.mouse.click(700, 840); check("and closes with a click beside it", not g.is_visible("#all"))
    g.goto(base + "index.html"); g.focus("#use0"); g.keyboard.press("ArrowDown"); check("the four programs change with the arrow keys", g.is_visible(".u1") and not g.is_visible(".u0"))
    links = g.locator(".bed a"); wrong = [links.nth(i).get_attribute("href") for i in range(links.count()) if f"id='{links.nth(i).get_attribute('href').split('#')[1]}'" not in texts["docs/library.html"]]
    check(f"{links.count()} reeds lead to their modules", links.count() > 10 and not wrong, wrong)
    still = fresh(reduced_motion="reduce"); still.goto(base + "index.html"); check("no movement for who does not want it", still.evaluate("getComputedStyle(document.querySelector('.reed')).transitionDuration") == "0s")
    g.goto(base + "index.html"); g.keyboard.press("Tab"); check("the first Tab offers to skip the menu", g.evaluate("document.activeElement.textContent") == "Skip to the content")
    # ---- programs ----
    q = fresh(); q.goto(base + "search.html"); q.wait_for_selector("input")
    t = time.time(); q.fill("input", "transaction"); q.wait_for_selector(".hit"); took = time.time() - t
    check(f"search finds something ({took * 1000:.0f} ms)", "transaction" in q.inner_text("main").lower() and took < 2)
    a = fresh(free=True); a.goto(base + "search.html"); a.fill("input", "limits"); a.wait_for_selector(".hit"); a.evaluate(axe); v = a.evaluate("axe.run()")["violations"]; check("accessibility of the search", not v, [(x["id"], x["nodes"][0]["html"][:200]) for x in v])
    with q.context.expect_page() as opened: q.click(".hit a")
    check("a result opens its page on this server", opened.value.url.startswith(base) and ".html" in opened.value.url, opened.value.url)
    q.fill("input", "zzzz"); q.wait_for_selector("text=Nothing here has all of these words"); check("and says so if there is nothing", True)
    q.fill("input", "<img src=x onerror=alert(1)>"); q.wait_for_timeout(300); check("what is typed stays text", q.locator("main img").count() == 0)
    check("search: no error, nothing sent", not q.wrong and all(u.startswith((base, "data:", "blob:")) for u in q.asked), (q.wrong, q.asked))
    y = fresh(); y.goto(base + "try.html"); f = y.frame_locator("iframe"); f.locator("button:has-text('Run')").click(); y.wait_for_timeout(1500); check("the playground runs a program inside the site", "Hello, world" in f.locator("body").inner_text() and not y.wrong, y.wrong)
    q.fill("input", "tasks"); q.click("text=Library >> nth=-1"); q.wait_for_timeout(200)
    for f in apps[2:]:
        e = fresh(); e.goto(base + f); e.wait_for_selector("h1"); check(f"{f} starts", not e.wrong, e.wrong)
    n = fresh(); r = n.goto(base + "404.html"); check("the page for a wrong address", "does not exist" in n.inner_text("h1"))
    # ---- weight ----
    z = fresh(); z.goto(base + "index.html", wait_until="load")
    size = z.evaluate("performance.getEntriesByType('resource').reduce((a, r) => a + r.encodedBodySize, performance.getEntriesByType('navigation')[0].encodedBodySize)")
    paint = z.evaluate("new Promise(r => new PerformanceObserver(l => r(l.getEntries().at(-1).startTime)).observe({type:'largest-contentful-paint',buffered:true}))")
    shift = z.evaluate("new Promise(r => { let s = 0; new PerformanceObserver(l => l.getEntries().forEach(e => s += e.value)).observe({type:'layout-shift',buffered:true}); setTimeout(() => r(s), 500) })")
    print(f"start page: {size / 1000:.0f} KB without compression, {len(z.asked)} requests, largest part visible after {paint:.0f} ms on this computer, moved by {shift:.3f}")
    check("the start page is light", size < 250_000 and shift < 0.1)
    b.close()
os.unlink(pem.name)
print(f"{bad} failed"); sys.exit(bad > 0)
