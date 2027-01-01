"""Tests the finished website in a real browser, with HTTPS, the headers of `_headers` and the
addresses of `_redirects`: `/docs/types` is `docs/types.html`, as on Netlify and Vercel.

    pip install playwright cryptography; npm pack axe-core
    python tests/browser/site.py site/out path/to/axe.min.js [path/to/chrome]
"""
import datetime, functools, html, http.server, ipaddress, json, os, pathlib, re, ssl, sys, tempfile, threading, time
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
goes = [l.split() for l in (out / "_redirects").read_text().splitlines()]
def find(path):
    """What is sent for an address: (status, file or new address)."""
    there = next((f for f in ([path + "index.html"] if path == "/" else [path, path + ".html"]) if (out / f.lstrip("/")).is_file()), None)
    for a, b, how in goes:
        if a == path and (how.endswith("!") or not there): return (200, b) if how == "200" else (int(how.strip("!")), b)
    if there: return 200, there
    return (301, path.rstrip("/")) if path.endswith("/") else (404, "/404.html")
class Server(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *_): pass
    def do_GET(self):
        path, _, more = self.path.partition("?"); self.asked = path; self.status, to = find(path)
        if self.status in (301, 308):
            self.send_response(self.status); self.send_header("Location", to); self.send_header("Content-Length", "0"); self.end_headers(); return
        self.path = to; super().do_GET()
    def send_response(self, code, message=None): super().send_response(404 if code == 200 and self.status == 404 else code, message)
    def handle(self):
        try: super().handle()
        except ConnectionError: pass  # the browser went on to the next page
    def end_headers(self):
        for start, headers in rules:
            if self.asked.startswith(start):
                for k, v in headers: self.send_header(k, v)
        super().end_headers()
key = ec.generate_private_key(ec.SECP256R1()); name = x509.Name([x509.NameAttribute(x509.NameOID.COMMON_NAME, "localhost")]); now = datetime.datetime.now(datetime.timezone.utc)
cert = x509.CertificateBuilder().subject_name(name).issuer_name(name).public_key(key.public_key()).serial_number(1).not_valid_before(now - datetime.timedelta(1)).not_valid_after(now + datetime.timedelta(2)).add_extension(x509.SubjectAlternativeName([x509.IPAddress(ipaddress.ip_address("127.0.0.1"))]), False).sign(key, hashes.SHA256())
pem = tempfile.NamedTemporaryFile(suffix=".pem", delete=False)
pem.write(key.private_bytes(serialization.Encoding.PEM, serialization.PrivateFormat.PKCS8, serialization.NoEncryption()) + cert.public_bytes(serialization.Encoding.PEM)); pem.close()
s = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Server, directory=str(out)))
tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER); tls.load_cert_chain(pem.name); s.socket = tls.wrap_socket(s.socket, server_side=True)
threading.Thread(target=s.serve_forever, daemon=True).start()
base = f"https://127.0.0.1:{s.server_port}"; url = lambda f: "/" if f == "index" else "/" + f
pages = sorted(p.relative_to(out).as_posix()[:-5] for p in out.rglob("*.html"))
apps = [p for p in pages if p.startswith("apps/")]; documents = [p for p in pages if p not in apps]
texts = {p: (out / (p + ".html")).read_text("utf-8") for p in documents}; bare = {p: re.sub(r"<pre.*?</pre>|<code>.*?</code>", "", t, flags=re.S) for p, t in texts.items()}
# ---- addresses ----
def follow(path):
    seen = [path]
    while True:
        status, to = find(seen[-1].split("#")[0])
        if status == 200 or status == 404: return status, seen
        if to in seen: return 0, seen + [to]
        seen.append(to)
links = {(p, l.split("?")[0]) for p, t in texts.items() for l in re.findall(r"""\s(?:href|src|srcset|action)='(/[^']*)'""", t)}
wrong = [(p, l, find(l.split("#")[0])) for p, l in sorted(links) if find(l.split("#")[0])[0] != 200]
check(f"{len(links)} links inside the site lead somewhere without a detour", not wrong, wrong[:5])
check("no link shows .html", not [l for _, l in links if ".html" in l], [l for _, l in links if ".html" in l][:5])
check("no name in the page is there twice", not [p for p, t in bare.items() if len(i := re.findall(r"\sid='([^']+)'", t)) != len(set(i))])
own = [url(p) for p in pages if p not in ("404", "index")]
check(f"{len(own)} addresses with .html lead to the one without, in one step", all(follow(u + ".html") == (200, [u + ".html", u]) for u in own), [follow(u + ".html") for u in own if follow(u + ".html") != (200, [u + ".html", u])][:3])
check("so does an address with a / at the end", all(follow(u + "/")[0] == 200 for u in own))
old = [a for a, b, how in goes if how == "301"]; paths = [follow(a) for a in old]
check(f"{len(old)} old addresses lead to a page in one step, no circle", all(s == 200 and len(w) == 2 for s, w in paths), [w for s, w in paths if s != 200 or len(w) != 2][:5])
check("their parts are there", not [b for a, b, _ in goes if "#" in b and f"id='{b.split('#')[1]}'" not in texts[b.split("#")[0][1:]]])
# ---- for search engines ----
site_of = re.search(r"<loc>(https://[^/]+)/", (out / "sitemap.xml").read_text())[1]; one = lambda p, pattern: re.findall(pattern, texts[p])
listed = re.findall(r"<loc>(.*?)</loc>", (out / "sitemap.xml").read_text()); hidden = {p for p, t in texts.items() if "name='robots' content='noindex" in t}
check("search engines leave out only the search and the page for a wrong address", hidden == {"search", "404"} or len(hidden) == len(texts), hidden)
if len(hidden) == 2: check("each page names its own address, once, and the sitemap has exactly these", all(one(p, r"rel='canonical' href='([^']+)'") == [site_of + url(p)] == one(p, r"og:url' content='([^']+)'") for p in documents if p not in hidden) and sorted(listed) == sorted(site_of + url(p) for p in documents if p not in hidden))
check("robots.txt names the sitemap", f"Sitemap: {site_of}/sitemap.xml" in (out / "robots.txt").read_text() and "Disallow: /" not in (out / "robots.txt").read_text())
for what, pattern, low, high in (("title", r"<title>(.*?)</title>", 10, 72), ("description", r"name='description' content='([^']+)'", 70, 175)):
    all_of = {p: one(p, pattern) for p in documents}; check(f"every page has its own {what}, of a length that is shown", all(len(v) == 1 and low <= len(v[0]) <= high for v in all_of.values()) and len({v[0] for v in all_of.values()}) == len(all_of), [(p, v) for p, v in all_of.items() if len(v) != 1 or not low <= len(v[0]) <= high][:3])
bad_data = []
for p in documents:
    for text in one(p, r"<script type='application/ld\+json'>(.*?)</script>"):
        d = json.loads(text); words = html.unescape(re.sub(r"<[^>]+>", " ", texts[p].split("<body", 1)[1]))
        if d["@context"] != "https://schema.org" or "@type" not in d: bad_data.append((p, "type"))
        if d["@type"] == "BreadcrumbList" and not all(i["name"] in words and i["position"] == n + 1 and find(i["item"][len(site_of):])[0] == 200 for n, i in enumerate(d["itemListElement"])): bad_data.append((p, d))
        if re.search("rating|review|offers", text, re.I): bad_data.append((p, "a claim that nobody can check"))
check("structured data can be read, and says only what the page shows", not bad_data, bad_data[:3])
check("no internal version is named", not [p for p, t in texts.items() if re.search(r"rc\.\d|release candidate|1\.0\.0-", t)], [p for p, t in texts.items() if re.search(r"rc\.\d|release candidate|1\.0\.0-", t)])
# ---- rules inside the pages ----
check("the only scripts are files of this site; no style or event inside", not [p for p, t in bare.items() if re.sub(r"<script src='/parts/search\.js\?\w+' defer></script>|<script type='application/ld\+json'>.*?</script>", "", t).count("<script") or re.search(r"<style|\sstyle=|\son\w+=|javascript:", t)])
check("the only forms lead to the search of this site", all(set(re.findall(r"<form[^>]*?action='([^']*)'", t)) == {"/search"} and "form-action 'self'" in t for t in texts.values()))
check("only the playground page has a frame, and only from this site", [p for p, t in texts.items() if "<iframe" in t] == ["playground"] and "frame-src 'self'" in texts["playground"])
rule = lambda t: re.search(r'Content-Security-Policy\' content="([^"]*)"', t)[1]
check("every document has the strict rule", all(rule(t).startswith("default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; worker-src blob:; connect-src 'self';") and "unsafe-inline" not in rule(t) for t in texts.values()))
check("nothing is loaded from elsewhere", not [p for p, t in texts.items() if re.search(r"\ssrc='(https?:)?//|rel='(stylesheet|preload|icon)' href='(https?:)?//", t)])
check("one h1, a title and a description each", all(t.count("<h1") == 1 and "<title>" in t and "name='description' content='" in t and "content=''" not in t for t in texts.values()), [p for p, t in texts.items() if t.count("<h1") != 1 or "content=''" in t])
check("no key or private address", not [p for p in out.rglob("*") if p.is_file() and p.suffix in (".html", ".txt", ".md", ".json") and p.name not in ("THIRD-PARTY.txt", "LICENSE.txt") and re.search(rb"(?<![A-Za-z0-9+/])(gsk_\w{20}|AKIA[0-9A-Z]{16}|ghp_\w{30}|sk-\w{30})|[\w.]+@gmail\.com|BEGIN [A-Z ]*PRIVATE", p.read_bytes())])
with sync_playwright() as p:
    b = p.chromium.launch(executable_path=chrome) if chrome else p.chromium.launch(channel="chrome")
    def fresh(w=1280, h=850, scheme="light", **k):
        c = b.new_context(viewport={"width": w, "height": h}, color_scheme=scheme, ignore_https_errors=True, bypass_csp=k.pop("free", False), **k)
        g = c.new_page(); g.set_default_timeout(15000); g.wrong, g.asked = [], []
        g.on("console", lambda m: g.wrong.append(m.text) if m.type == "error" else None); g.on("pageerror", lambda e: g.wrong.append(str(e))); g.on("request", lambda r: g.asked.append(r.url))
        return g
    g = fresh(); wrong, foreign, wide = [], set(), []
    m = fresh(360, 740)
    for f in documents:
        g.goto(base + url(f)); m.goto(base + url(f))
        if m.evaluate("document.documentElement.scrollWidth > innerWidth"): wide.append(f)
    foreign = {u for u in g.asked if not u.startswith((base + "/", "data:", "blob:" + base))}
    check(f"{len(documents)} documents open without an error", not g.wrong, g.wrong[:5])
    check("the browser asks only this server", not foreign, foreign)
    check("nothing is wider than a phone of 360 pixels", not wide, wide)
    # Every page at every size: the page does not move sideways, no part has a bar of its own to
    # move sideways, no text is cut off, no line of text lies on another one.
    LOOK = """() => { const out = []; if (document.documentElement.scrollWidth > innerWidth) out.push('page wider by ' + (document.documentElement.scrollWidth - innerWidth));
      for (const e of document.querySelectorAll('body *')) { const c = getComputedStyle(e); if (e.closest('[popover]:not(:popover-open), .sr, .skip, svg, thead, .finding .field > span') || !e.getClientRects().length) continue;
        const name = e.tagName + '.' + e.className;
        if (e.clientWidth && e.scrollWidth > e.clientWidth + 1 && c.overflowX !== 'visible' && !e.classList.contains('hero')) out.push('cut or scrolled: ' + name);
        const b = e.getBoundingClientRect(); if (b.right > innerWidth + 1 || b.left < -1) out.push('outside: ' + name); }
      return out.slice(0, 3) }"""
    for w in (320, 390, 600, 768, 960, 1024, 1280, 1920):
        x = fresh(w, 800); found = {}
        for f in documents:
            x.goto(base + url(f)); seen = x.evaluate(LOOK)
            if seen: found[f] = seen
        check(f"{len(documents)} documents fit into {w} pixels", not found, dict(list(found.items())[:4]) | {"pages": len(found)})
        for f in apps:
            x.goto(base + url(f)); x.wait_for_timeout(400); over = x.evaluate("document.documentElement.scrollWidth - innerWidth"); 
            if over > 0: check(f"{f} fits into {w} pixels", False, over)
        x.goto(base + "/playground"); check(f"the playground has one bar to scroll at most, {w}", x.evaluate("document.documentElement.scrollHeight <= innerHeight + 1"))
    r = g.goto(base + "/")
    check("headers", r.headers.get("x-content-type-options") == "nosniff" and r.headers.get("x-frame-options") == "SAMEORIGIN" and r.headers.get("referrer-policy") == "no-referrer", r.headers)
    for scheme in ("light", "dark"):
        a = fresh(scheme=scheme, free=True); found = {}
        for f in documents if scheme == "light" else ["index", "learn", "docs", "docs/backend", "docs/library", "docs/errors", "download", "examples", "examples/chat", "licence", "docs/features"]:
            a.goto(base + url(f)); a.evaluate(axe)
            for v in a.evaluate("axe.run({runOnly:['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa','best-practice']})")["violations"]:
                found.setdefault(v["id"], (f, v["nodes"][0]["html"][:160], len(v["nodes"])))
        check(f"accessibility, {scheme}", not found, found)
    off = fresh(java_script_enabled=False); off.goto(base + "/docs/spec"); check("documents work without JavaScript", "SoftReed" in off.inner_text("main"))
    off.click(".seek"); off.fill("#q", "tea"); off.keyboard.press("Enter"); off.wait_for_url("**/search?q=tea"); check("the search leads to the list of everything without JavaScript", off.is_visible("main a[href='/docs/types']") and "needs JavaScript" in off.inner_text("main noscript"))
    off.goto(base + "/docs/tools"); off.click(".large summary:has-text('Build')"); check("the list opens without JavaScript", off.is_visible(".large a:has-text('Backend')"))
    m.goto(base + "/docs/spec"); m.click(".small > details > summary"); m.click(".small summary:has-text('Tools')"); m.click(".small a:has-text('Packages')"); m.wait_for_url("**/docs/packages"); check("the list of documents on a phone", True)
    m.click(".burger"); check("the menu on a phone opens", m.is_visible("#all .quick")); m.keyboard.press("Escape"); check("and closes with Escape", not m.is_visible("#all"))
    m.click(".burger"); m.click("#all summary:has-text('Trust')"); m.click("#all a:has-text('Benchmarks')"); m.wait_for_url("**/docs/benchmarks"); check("and leads to a document", True)
    g.goto(base + "/"); g.focus("#p0"); g.keyboard.press("ArrowRight"); check("the three places change with the arrow keys", g.is_visible(".v1") and not g.is_visible(".v0"))
    still = fresh(reduced_motion="reduce"); still.goto(base + "/"); check("no movement for who does not want it", still.evaluate("getComputedStyle(document.querySelector('.main')).transitionDuration") == "0s")
    g.goto(base + "/"); g.keyboard.press("Tab"); check("the first Tab offers to skip the menu", g.evaluate("document.activeElement.textContent") == "Skip to the content")
    # ---- every place that looks as if it did something ----
    dead = []; k = fresh()
    for f in documents:
        k.goto(base + url(f))
        # Links are checked above. Here: each button that is seen changes something, and each list opens.
        dead += [(f, x) for x in k.evaluate("""() => { const out = [], seen = (e) => e.getClientRects().length && getComputedStyle(e).visibility !== 'hidden';
          for (const e of document.querySelectorAll('button')) if (seen(e)) { const t = document.getElementById(e.getAttribute('popovertarget')); if (!t) { out.push(e.outerHTML); continue } e.click(); if (!t.matches(':popover-open')) out.push('does not open: ' + e.outerHTML); t.hidePopover(); }
          for (const e of document.querySelectorAll('summary')) if (seen(e)) { const was = e.parentElement.open; e.click(); if (e.parentElement.open === was) out.push('does not open: ' + e.outerHTML); }
          for (const e of document.querySelectorAll('label')) if (!e.control) out.push('a label for nothing');
          for (const e of document.querySelectorAll('a')) if (!e.getAttribute('href')) out.push(e.outerHTML);
          return out }""")]
    check(f"every button and list on {len(documents)} pages does something", not dead, dead[:5])
    # ---- the way of a visitor, with back, forward and reload ----
    v = fresh(); v.goto(base + "/"); way = ["/"]
    for name in ("Learn", "Docs", "Library", "Examples", "Playground", "Download"):
        v.click(f".menu a:text-is('{name}')"); v.wait_for_load_state(); way.append(v.evaluate("location.pathname"))
    check("the main menu", way == ["/", "/learn", "/docs", "/docs/library", "/examples", "/playground", "/download"], way)
    back = []
    for _ in range(3): v.go_back(); back.append(v.evaluate("location.pathname"))
    v.go_forward(); back.append(v.evaluate("location.pathname")); v.reload(); back.append(v.evaluate("location.pathname"))
    check("back, forward and reload", back == ["/playground", "/examples", "/docs/library", "/examples", "/examples"], back)
    e = fresh(); r = e.goto(base + "/no/such/page"); check("a wrong address: status 404, a page with its style in every folder, and a way on", r.status == 404 and "no page" in e.inner_text("h1") and e.evaluate("document.fonts.size") > 3 and e.locator("main a").count() == 3)
    # ---- search, inside every page ----
    q = fresh(); q.goto(base + "/docs/types"); before = len(q.asked)
    # On a slow computer letters arrive before the page hears that the search is open.
    w = fresh(); w.goto(base + "/docs/types"); w.keyboard.press("/"); w.evaluate("""() => { const f = document.querySelector('#find input'); f.value = 'tra'; f.setSelectionRange(3, 3); f.dispatchEvent(new Event('input', {bubbles: true})); document.querySelector('#find').dispatchEvent(new ToggleEvent('toggle', {oldState: 'closed', newState: 'open'})); }"""); w.keyboard.type("its"); w.wait_for_selector("#find .hit"); check("letters that were faster than the page stay", w.input_value("#find input") == "traits", w.input_value("#find input"))
    check("the search costs a page nothing until somebody uses it", not [u for u in q.asked if ".wasm" in u or "search-" in u])
    q.keyboard.press("/"); t = time.time(); q.keyboard.type("transaction"); q.wait_for_selector("#find .hit"); took = time.time() - t
    check(f"/ opens it, nothing typed is lost, the first answer after {took * 1000:.0f} ms", took < 3 and q.input_value("#find input") == "transaction" and q.url == base + "/docs/types", q.input_value("#find input"))
    ask = lambda g, text, at="#find ": (g.fill(at + "input", text), g.wait_for_timeout(350))
    t = time.time(); q.fill("#find input", "sqlite")
    while time.time() - t < 3 and not q.evaluate("document.querySelector('#find .hit .found')?.textContent.toLowerCase() === 'sqlite'"): pass
    check(f"the next answer after {(time.time() - t) * 1000:.0f} ms", time.time() - t < 1)
    ask(q, "read file"); hits = q.locator("#find .hit").all(); check("title, page, text and every word marked", len(hits) > 2 and all(h.locator(".name").inner_text() and h.locator(".from").inner_text() for h in hits) and {"read", "file"} <= {x.lower() for x in q.locator("#find .found").all_inner_texts()})
    expected = {"install windows": "/docs/install#windows", "first program": "/docs/getting-started#first-program", "types": "/docs/types", "array": "/docs/library#listt", "deploy": "/docs/backend#going-public", "website is written in softreed": "/docs/decisions", "calculator": "/examples/calculator", "testing": "/docs/testing", "download": "/download", "playground": "/playground"}
    lost = {}
    for text, to in expected.items():
        ask(q, text); got = [h.get_attribute("href") for h in q.locator("#find .hit").all()[:4]]
        if not any(x.startswith(to) for x in got): lost[text] = got
    check("the page that is meant is among the first four", not lost, lost)
    all_hits = set()
    for text in ("reed", "softreed", "example", "the page", "file", "error", "list", "security", "version"):
        for kind in ("Guides", "Reference", "Examples", "Project"):
            q.click(f"#find .tabs button:text-is('{kind}')"); ask(q, text); all_hits |= {h.get_attribute("href") for h in q.locator("#find .hit").all()}
    ids = {p: set(re.findall(r"\sid='([^']+)'", t)) for p, t in texts.items()}
    check(f"{len(all_hits)} results lead to a page, and to a part that is there", not [h for h in all_hits if find(h.split("#")[0])[0] != 200 or "#" in h and h.split("#")[1] not in ids[h.split("#")[0][1:]]])
    q.click("#find .tabs button:text-is('Reference')"); ask(q, "text"); check("the kinds", q.locator("#find .hit").count() > 0 and all(x.startswith("Reference") for x in q.locator("#find .from").all_inner_texts())); q.click("#find .tabs button:text-is('Everything')")
    ask(q, "types"); q.focus("#find input"); now = lambda: q.evaluate("document.activeElement.getAttribute('href') || document.activeElement.tagName")
    seq = []
    for key in ("ArrowDown", "ArrowDown", "ArrowUp", "ArrowUp"): q.keyboard.press(key); seq.append(now())
    first = q.locator("#find .hit").first.get_attribute("href"); check("arrow keys go to the results and back to the field", seq[0] == first == seq[2] and seq[1] != first and seq[3] == "INPUT", seq)
    q.keyboard.press("ArrowDown"); q.keyboard.press("ArrowDown"); goal = now(); q.keyboard.press("Enter"); q.wait_for_timeout(500); check("Enter opens the chosen result, and the search is gone", q.url == base + goal and not q.is_visible("#find"), (q.url, goal))
    q.go_back(); q.wait_for_timeout(300); check("back returns to the page before", q.evaluate("location.pathname") == "/docs/types", q.url)
    q.keyboard.press("Control+k"); q.keyboard.type("breakpoint"); q.keyboard.press("Enter"); q.wait_for_url(lambda u: "breakpoint" not in u and not u.endswith("/docs/types"), timeout=9000); check("Ctrl+K, and Enter at once opens the first result, even before it is there", "search" not in q.url, q.url)
    q.goto(base + "/docs/types"); q.keyboard.press("/"); q.wait_for_selector("#find .tabs"); q.keyboard.press("Escape"); check("Escape closes it", not q.is_visible("#find")); q.click(".seek"); q.mouse.click(5, 700); check("so does a click beside it", not q.is_visible("#find")); q.click(".seek"); q.click("#find .close"); check("and the button", not q.is_visible("#find"))
    q.click(".seek"); ask(q, ""); check("empty: ideas to begin with", q.locator("#find .row button").count() == 6 and q.locator("#find .hit").count() == 0); q.click("#find .row button >> nth=1"); q.wait_for_selector("#find .hit"); check("an idea is searched", q.input_value("#find input") == "missing value")
    ask(q, "zzzz"); check("nothing found says so, and leads on", "Nothing found" in q.inner_text("#find") and q.locator("#find .hit").count() == 3)
    ask(q, "types zzzz"); check("some of the words, if no place has all", "some of them" in q.inner_text("#find .note") and q.locator("#find .hit").count() > 3)
    ask(q, "<img src=x onerror=alert(1)>"); check("what is typed stays text", q.locator("#find img").count() == 0)
    ask(q, "x" * 5000); ask(q, "\u0000\u202e' \" \\ {} [] ( . *"); ask(q, "json"); check("strange input does not stop it", q.locator("#find .hit").count() > 3)
    q.goto(base + "/docs"); q.goto(base + "/docs/types#your-own-types"); q.click(".seek"); ask(q, "your own types"); q.click("#find .hit[href='/docs/types#your-own-types']"); q.wait_for_timeout(300); check("a result on the same page closes the search too", not q.is_visible("#find"))
    check("search: no error, and nothing sent", not q.wrong and all(u.startswith((base + "/", "data:", "blob:")) and "transaction" not in u for u in q.asked), (q.wrong[:3]))
    s1 = fresh(); s1.goto(base + "/search?q=" + "%3Cb%3Emap%3C%2Fb%3E%20keys"); s1.wait_for_selector("main .hit"); check("/search?q= is the same search, in the page, and signs arrive as they are", s1.input_value("main input") == "<b>map</b> keys" and s1.locator("main b").count() == 0 and not s1.is_visible(".everything") and not s1.wrong, s1.wrong)
    h = fresh(390, 780); h.goto(base + "/examples/chat"); h.click(".seek"); ask(h, "limits"); h.wait_for_selector("#find .hit"); check("the search on a phone fits", h.evaluate("(() => { const f = document.querySelector('#find'); return f.scrollWidth <= f.clientWidth && document.documentElement.scrollWidth <= innerWidth })()"))
    b1 = fresh(); b1.route("**/*.wasm", lambda r: r.abort()); b1.goto(base + "/docs"); b1.click(".seek"); b1.wait_for_timeout(500); b1.fill("#find input", "tea"); b1.keyboard.press("Enter"); b1.wait_for_url("**/search?q=tea"); check("if the machine cannot be loaded, the form still works", True)
    for scheme in ("light", "dark"):
        a = fresh(scheme=scheme, free=True); a.goto(base + "/docs/types"); a.click(".seek"); ask(a, "limits"); a.evaluate(axe); found = a.evaluate("axe.run()")["violations"]; check(f"accessibility of the search, {scheme}", not found, [(x["id"], x["nodes"][0]["html"][:200]) for x in found])
    # ---- programs ----
    y = fresh(); y.goto(base + "/playground"); f = y.frame_locator("iframe"); f.locator("button:has-text('Run')").click(); y.wait_for_timeout(1500); check("the playground runs a program inside the site", "Hello, world" in f.locator("body").inner_text() and not y.wrong, y.wrong)
    for f in apps:
        e = fresh(); e.goto(base + url(f)); e.wait_for_selector("h1, button"); check(f"{f} starts", not e.wrong, e.wrong)
    # ---- weight ----
    z = fresh(); z.goto(base + "/", wait_until="load")
    size = z.evaluate("performance.getEntriesByType('resource').reduce((a, r) => a + r.encodedBodySize, performance.getEntriesByType('navigation')[0].encodedBodySize)")
    paint = z.evaluate("new Promise(r => new PerformanceObserver(l => r(l.getEntries().at(-1).startTime)).observe({type:'largest-contentful-paint',buffered:true}))")
    shift = z.evaluate("new Promise(r => { let s = 0; new PerformanceObserver(l => l.getEntries().forEach(e => s += e.value)).observe({type:'layout-shift',buffered:true}); setTimeout(() => r(s), 500) })")
    print(f"start page: {size / 1000:.0f} KB without compression, {len(z.asked)} requests, largest part visible after {paint:.0f} ms on this computer, moved by {shift:.3f}")
    check("the start page is light", size < 250_000 and shift < 0.1)
    b.close()
os.unlink(pem.name)
print(f"{bad} failed"); sys.exit(bad > 0)
