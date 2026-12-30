"""Real-browser test of the pages that `reed build` and `reed playground` make.

    pip install playwright
    python tests/browser/chrome.py path/to/reed [path/to/chrome]

Uses the Chrome that Playwright finds unless a path is given.
"""
import functools, http.server, threading, sys, re, json, os, shutil, subprocess, tempfile, time, pathlib
from playwright.sync_api import sync_playwright
reed = os.path.abspath(sys.argv[1])
chrome = sys.argv[2] if len(sys.argv) > 2 else None
root = pathlib.Path(__file__).resolve().parents[2]
work = pathlib.Path(tempfile.mkdtemp(prefix="reed-browser-"))
base = work.as_uri() + "/"
subprocess.run([reed, "playground"], cwd=work, check=True, stdout=subprocess.DEVNULL)
for f in ["web/calculator", "web/expenses", "web/signup_form", "tour"]:
    subprocess.run([reed, "build", str(root / "examples" / (f + ".reed"))], cwd=work, check=True, stdout=subprocess.DEVNULL)
# Projects are built in a copy, so the test leaves nothing behind.
def project(name, *args):
    to = work / name
    shutil.copytree(root / "examples" / name, to, ignore=shutil.ignore_patterns("dist", "*.db*"))
    subprocess.run([reed, "build", *args], cwd=to, check=True, stdout=subprocess.DEVNULL)
    return to
project("portfolio"); project("weather")
chat = project("chat", "web/app.reed", "--allow-net=self", "--out=public/index.html")
notes = project("notes", "web/app.reed", "--allow-net=self", "--out=public/index.html")
subprocess.run([reed, "build", str(work / "weather/src/main.reed"), "--out=closed.html"], cwd=work, check=True, stdout=subprocess.DEVNULL)
class PretendedAi(http.server.BaseHTTPRequestHandler):
    def log_message(self,*_): pass
    def do_POST(self):
        said=json.loads(self.rfile.read(int(self.headers["content-length"])))["messages"][-1]["content"]
        if said=="limit" or self.headers["authorization"]!="Bearer secret-key": self.send_error(429); return
        self.protocol_version="HTTP/1.1"; self.send_response(200); self.send_header("transfer-encoding","chunked"); self.end_headers()
        def piece(d): self.wfile.write(b"%x\r\n%s\r\n"%(len(d),d)); self.wfile.flush(); time.sleep(.05)
        try:
            for w in ["begun "] + ["آہستہ é "]*(200 if said=="long" else 8):
                d=("data: "+json.dumps({"choices":[{"delta":{"content":w}}]},ensure_ascii=False)+"\n\n").encode(); piece(d[:-9]); piece(d[-9:])
                if said=="break": self.close_connection=True; return
            piece(b"data: [DONE]\n\n"); self.wfile.write(b"0\r\n\r\n")
        except OSError: pass
        self.close_connection=True
fails=[]
def wait(g,expr,arg=None,timeout=8000):
    end=time.time()+timeout/1000
    while time.time()<end:
        if g.evaluate(expr,arg) if arg is not None else g.evaluate(expr): return
        g.wait_for_timeout(30)
    raise SystemExit("FAIL  timed out: "+expr)
def ok(c,what):
    print(("ok    " if c else "FAIL  ")+what)
    if not c: fails.append(what)
LINKS = r'''import std.web

enum Msg {
    Path(Str)
    Ask(Str)
}
fn view(s: Str) -> web.Node[Msg] {
    let bad = ["//evil.com", "javascript:alert(1)", "/\\evil.com", "java\nscript:alert(1)", " javascript:alert(1)", "data:text/html,x", "/\t/evil.com"]
    web.page("Links", [
        web.field("Search", s, Msg.Ask).with_cursor(), web.link("doc", "sub/a.html#x"), web.link("web", "https://example.com"),
        web.list(bad.map(fn(b) { web.link("bad", b) }))
    ])
}
fn update(old: Str, m: Msg) -> web.Step[Str, Msg] {
    match m {
        Msg.Path(_) => web.step_with(old, [web.parameter("q", Msg.Ask)])
        Msg.Ask(t) => web.step(t)
    }
}
fn main() { web.launch(web.step(""), view, update, Msg.Path) }
'''
with sync_playwright() as p:
    direct = ["--no-proxy-server"]  # the notes service runs on this computer
    b=p.chromium.launch(executable_path=chrome,args=direct) if chrome else p.chromium.launch(channel="chrome",args=direct)
    print("browser", b.version)
    cx=b.new_context(viewport={"width":1280,"height":800},accept_downloads=True)
    def page(name):
        g=cx.new_page(); g.errs=[]
        g.on("pageerror",lambda e:g.errs.append(str(e))); g.on("console",lambda m: g.errs.append(m.text) if m.type=="error" else None)
        g.goto(base+name); return g
    # calculator
    g=page("calculator.html"); g.wait_for_selector("h1")
    ok(g.title()=="Calculator","title follows web.page")
    g.get_by_label("First number").fill("6"); g.get_by_label("Second number").fill("7"); g.get_by_label("Do what").select_option("x")
    g.wait_for_selector(".stat strong"); ok(g.inner_text(".stat strong")=="42","calculator 6 x 7 = 42")
    g.get_by_label("Do what").select_option("/"); g.get_by_label("Second number").fill("0"); g.wait_for_selector(".alert"); ok("divided by zero" in g.inner_text(".alert"),"division by zero is explained")
    g.get_by_role("button",name="Clear").click(); g.wait_for_selector(".alert",state="detached"); ok(g.get_by_label("First number").input_value()=="","clear empties the fields")
    f=g.get_by_label("First number"); f.click(); g.keyboard.type("1234567890"*5,delay=0); g.wait_for_timeout(400)
    ok(f.input_value()=="1234567890"*5,"fast typing loses nothing"); 
    f.click(); g.keyboard.press("Home"); g.keyboard.type("99"); g.wait_for_timeout(200); ok(f.input_value().startswith("991234"),"typing in the middle keeps the cursor")
    ok(not g.errs,"calculator: no browser errors "+str(g.errs)); g.screenshot(path=str(work / "calc.png"))
    # drawing: what counts is the color of real pixels
    (work / "draw.reed").write_text("""import std.web
fn view(n: Int) -> web.Node[Int] {
    web.column([
        web.canvas("a red square", 60, 40, [
            web.Shape.Rect(0, 0, 60, 40, "#0000ff"), web.Shape.Rect(10 + n, 10, 1, 1, "#ff0000"),
            web.Shape.Circle(40, 20, 6, "#00ff00"), web.Shape.Line(0, 35, 60, 35, 4, "#ffffff"), web.Shape.Rect(0, 0, 5, 5, "no color")
        ]),
        web.button("move", 5)
    ])
}
web.run(0, view, fn(n: Int, m: Int) { n + m })
""")
    subprocess.run([reed, "build", "draw.reed"], cwd=work, check=True, stdout=subprocess.DEVNULL)
    g=page("draw.html"); g.wait_for_selector("canvas")
    at=lambda x,y: g.evaluate("([x,y]) => [...document.querySelector('canvas').getContext('2d').getImageData(x,y,1,1).data].join()",[x,y])
    ok([at(10,10),at(11,10),at(40,20),at(30,35),at(2,2)]==["255,0,0,255","0,0,255,255","0,255,0,255","255,255,255,255","0,0,0,255"],"canvas draws exact pixels")
    g.get_by_role("button",name="move").click(); wait(g,"document.querySelector('canvas').getContext('2d').getImageData(15,10,1,1).data[0]==255"); ok(at(10,10)=="0,0,255,255","canvas is drawn again after a change")
    ok(g.get_by_role("img",name="a red square").count()==1 and not g.errs,"canvas has a description "+str(g.errs))
    # keys, places on a drawing, the clipboard
    (work / "input.reed").write_text("""import std.web
struct State { said: Str, held: Set[Str] }
enum Msg { Path(Str), Key(Str, Bool), At(Int, Int, Bool), Name(Str), Copy, Copied(Bool)}
fn view(s: State) -> web.Node[Msg] {
    web.page("Input", [
        web.text(s.said), web.text("held {s.held}"), web.field("Name", "", Msg.Name),
        web.canvas("board", 100, 50, [web.Shape.Rect(0, 0, 100, 50, "#eee")]).class("big").on_point(Msg.At),
        web.button("copy", Msg.Copy)
    ]).on_key(Msg.Key)
}
fn update(old: State, m: Msg) -> web.Step[State, Msg] {
    var s = old
    match m {
        Msg.Path(p) => if p == "/alone" { return web.step_with(s, [web.copy("nobody asked", Msg.Copied)]) }
        Msg.Key(name, down) => { _ = if down { s.held.add(name) } else { s.held.remove(name) } }
        Msg.At(x, y, first) => s.said = "{s.said} {x},{y},{first}"
        Msg.Name(_) => s.said = "typed"
        Msg.Copy => return web.step_with(s, [web.copy("Salam \\"SoftReed\\" 1", Msg.Copied)])
        Msg.Copied(done) => s.said = "copied {done}"
    }
    web.step(s)
}
web.launch(web.step(State { said: "", held: Set.from([]) }), view, update, Msg.Path)
""")
    (work / "input.css").write_text(".reed-app .big { width: 400px !important; }")
    subprocess.run([reed, "build", "input.reed"], cwd=work, check=True, stdout=subprocess.DEVNULL)
    cx.grant_permissions(["clipboard-read","clipboard-write"])
    g=page("input.html"); g.wait_for_selector("canvas"); held=lambda t: wait(g,"t => document.querySelectorAll('main > p')[1].textContent=='held '+t",t)
    g.keyboard.down("w"); g.keyboard.down("ArrowLeft"); held('Set["ArrowLeft", "w"]'); g.keyboard.up("w"); held('Set["ArrowLeft"]'); ok(True,"two keys at once, and letting go")
    g.evaluate("dispatchEvent(new Event('blur'))"); held('Set[]'); g.keyboard.up("ArrowLeft"); ok(True,"leaving the window lets go of keys")
    g.get_by_label("Name").press("w"); g.wait_for_timeout(200); ok("held Set[]" in g.inner_text("main") and "typed" in g.inner_text("main"),"typing in a field is not a key for the app")
    g.locator("h1,main").first.evaluate("() => document.activeElement.blur()"); g.keyboard.press("Control+b"); g.wait_for_timeout(150); ok("held Set[]" in g.inner_text("main"),"shortcuts stay with the browser")
    box=g.locator("canvas").bounding_box(); g.mouse.move(box["x"]+4*10+1,box["y"]+4*5+1); g.mouse.down(); g.wait_for_timeout(120); g.mouse.move(box["x"]+4*99+1,box["y"]+4*49+1); g.wait_for_timeout(120); g.mouse.up(); g.mouse.move(box["x"]+9,box["y"]+9); g.wait_for_timeout(120)
    ok("10,5,true 99,49,false" in g.inner_text("main") and "2,2" not in g.inner_text("main"),"places on a stretched canvas: "+g.inner_text("main p >> nth=0"))
    g.get_by_role("button",name="copy").click(); g.get_by_text("copied true").wait_for(); ok(g.evaluate("navigator.clipboard.readText()")=='Salam "SoftReed" 1',"copy fills the clipboard")
    # Whatever this test asks a page counts as a click for Chrome, so it waits first.
    h=page("input.html#/alone"); h.wait_for_timeout(1500); h.get_by_text("copied false").wait_for(); ok(g.evaluate("navigator.clipboard.readText()").startswith("Salam"),"an app cannot fill the clipboard before anybody clicked"); h.close(); g.bring_to_front()
    ok(not g.errs,"input: no browser errors "+str(g.errs))
    # opening and saving files
    (work / "files.reed").write_text("""import std.web
enum Msg { Path(Str), File(Str, Result[Str]), Save }
fn view(s: Str) -> web.Node[Msg] { web.column([web.text(s), web.file_field("Open", ".csv", Msg.File), web.button("save", Msg.Save)]) }
fn update(s: Str, m: Msg) -> web.Step[Str, Msg] {
    match m {
        Msg.Path(_) => web.step(s)
        Msg.File(name, ok(text)) => web.step("{name}: {text.lines().len()} lines, {text.lines()[0]}")
        Msg.File(name, err(e)) => web.step("{name}: {e.message}")
        Msg.Save => web.step_with(s, [web.save_file("../a:b.csv", "x,é\\n")])
    }
}
web.launch(web.step("nothing"), view, update, Msg.Path)
""", encoding="utf-8")
    subprocess.run([reed, "build", "files.reed"], cwd=work, check=True, stdout=subprocess.DEVNULL)
    (work / "in.csv").write_text("a,ü\nb,2\n", encoding="utf-8"); (work / "bad.csv").write_bytes(bytes([255, 254, 0]))
    g=page("files.html"); g.get_by_label("Open").set_input_files(str(work/"in.csv")); g.get_by_text("in.csv: 2 lines, a,ü").wait_for(); ok(True,"a text file is opened")
    g.get_by_label("Open").set_input_files(str(work/"bad.csv")); g.get_by_text("bad.csv: this file is not text").wait_for(); ok(True,"a file that is not text is explained")
    with g.expect_download() as d: g.get_by_role("button",name="save").click()
    ok(d.value.suggested_filename.endswith("a-b.csv") and "/" not in d.value.suggested_filename and open(d.value.path(),encoding="utf-8").read()=="x,é\n","a file is saved: "+d.value.suggested_filename); ok(not g.errs,"files: no browser errors "+str(g.errs))
    # expenses
    g=page("expenses.html"); g.get_by_role("button",name="Add an expense").click()
    g.get_by_role("button",name="Add expense").click(); g.wait_for_selector(".alert"); ok("what the money" in g.inner_text(".alert"),"empty form is refused")
    evil='<img src=x onerror="window.pwned=1"><script>window.pwned=1</script>'
    for t,a,c in [("Chai","50","Food"),("Bus","120","Travel"),("Electricity","4200","Bills"),(evil,"10","Fun")]:
        g.get_by_label("What for").fill(t); g.get_by_label("Amount in Rs").fill(a); g.get_by_label("Group").select_option(c); g.keyboard.press("Tab")
        g.get_by_label("Amount in Rs").press("Enter"); wait(g,"n=>document.querySelectorAll('tbody tr').length==n",arg=["Chai","Bus","Electricity",evil].index(t)+1)
    ok(g.evaluate("window.pwned")is None and evil in g.inner_text("table"),"HTML typed by a user stays text")
    g.get_by_role("button",name="Overview").click(); g.wait_for_selector(".bars"); ok("Rs\u00a04380" in g.inner_text(".grid"),"dashboard total")
    g.screenshot(path=str(work / "dash.png"))
    g.reload(); g.wait_for_selector(".bars"); ok("Rs\u00a04380" in g.inner_text(".grid"),"data is still there after a reload")
    g.get_by_role("button",name="Expenses").click(); g.get_by_role("button",name="Remove").first.click(); wait(g,"document.querySelectorAll('tbody tr').length==3")
    g.reload(); g.wait_for_selector(".bars"); ok("Rs\u00a04370" in g.inner_text(".grid"),"removing is saved too")
    g.set_viewport_size({"width":380,"height":760}); ok(g.evaluate("document.documentElement.scrollWidth")<=380,"no sideways scrolling on a phone"); g.screenshot(path=str(work / "phone.png"))
    ok(not g.errs,"expenses: no browser errors "+str(g.errs))
    # signup
    g=page("signup_form.html"); g.get_by_label("Email").fill("a@b.pk"); g.get_by_label("Password",exact=True).fill("long enough here"); g.get_by_label("Password again").fill("long enough her")
    g.get_by_label("Password again").press("Enter"); g.wait_for_selector(".error"); ok(g.locator(".error").count()==2,"form lists both problems")
    ok(g.get_by_label("Password",exact=True).get_attribute("type")=="password","password is hidden")
    g.get_by_label("Password again").fill("long enough here"); g.get_by_label("I accept the rules").check(); g.get_by_role("button",name="Create account").click(); g.get_by_text("The form is complete").wait_for(); ok(True,"complete form is accepted")
    ok("long enough" not in json.dumps(g.evaluate("({...localStorage})")),"password is not stored")
    # console program as page
    g=page("tour.html"); wait(g,"document.querySelector('#console').textContent.includes('the  ###')"); ok(True,"terminal program runs as a page")
    # network is closed
    r=g.evaluate("fetch('https://example.com').then(()=>'open').catch(()=>'closed')"); ok(r=="closed","the page cannot use the network")
    # portfolio: own style, fonts, pictures, addresses
    g=page("portfolio/dist/index.html"); g.wait_for_selector(".tile"); ok(g.locator(".tile").count()==4,"portfolio shows every project")
    ok(g.evaluate("[...document.images].length>0 && [...document.images].every(i=>i.complete&&i.naturalWidth>0)"),"pictures are inside the page")
    ok(g.evaluate("document.fonts.ready.then(()=>document.fonts.check('600 20px Bricolage'))") and g.evaluate("getComputedStyle(document.querySelector('.action')).backgroundColor")=="rgb(242, 92, 51)","own CSS and fonts are used")
    g.get_by_role("button",name="Shop").click(); wait(g,"document.querySelectorAll('.tile').length==2"); ok(True,"filter works")
    g.get_by_role("link",name="Good Seed").click(); g.get_by_role("heading",name="Good Seed").wait_for(); ok(g.url.endswith("#/work/good-seed") and g.title().startswith("Good Seed"),"a project has its own address")
    g.go_back(); g.wait_for_selector(".tile"); ok(g.locator(".tile").count()==2,"the back button returns, with the filter as it was"); g.go_forward(); g.get_by_role("heading",name="Good Seed").wait_for(); ok(True,"and forward")
    h=page("portfolio/dist/index.html#/contact"); h.get_by_role("button",name="Write the email").click(); h.wait_for_selector(".error"); ok(h.locator(".error").count()==2,"an address opens directly; empty fields explain themselves")
    h.get_by_label("Your name").fill("A&B"); h.get_by_label("What do you need?").fill("A site, please"); h.get_by_role("button",name="Write the email").click(); ok("A%26B" in h.get_by_role("link",name="Open it in your email app").get_attribute("href"),"the mail link is safe")
    h.goto(base+"portfolio/dist/index.html#/nothing"); h.get_by_text("There is nothing at this address").wait_for(); ok(True,"an unknown address is explained")
    h.goto(base+"portfolio/dist/index.html#/100%"); h.reload(); h.get_by_text("There is nothing at this address").wait_for(); ok(True,"a lone % in an address is no start page")
    h.set_viewport_size({"width":380,"height":760}); h.goto(base+"portfolio/dist/index.html#/"); h.wait_for_selector(".tile"); ok(h.evaluate("document.documentElement.scrollWidth")<=380,"portfolio fits a phone")
    ok(not g.errs and not h.errs,"portfolio: no browser errors "+str(g.errs+h.errs))
    # weather: requests, with a pretend service, because a test must not depend on the internet
    g=page("weather/dist/index.html"); free={"access-control-allow-origin":"*"}
    place=lambda c,y: {"name":"Lahore","country":c,"latitude":y,"longitude":1}
    g.route("https://geocoding-api.open-meteo.com/**",lambda r:r.fulfill(json={"results":[place("Pakistan",31.5),place("Elsewhere",9)]},headers=free))
    g.route("https://api.open-meteo.com/**",lambda r:r.fulfill(json={"current":{"temperature_2m":13.4},"daily":{"time":["2026-12-25","2026-12-26"],"temperature_2m_max":[19.1,20],"temperature_2m_min":[6,-0.2],"precipitation_probability_max":[None,80]}},headers=free))
    g.get_by_label("Town").fill("Lahore"); g.keyboard.press("Enter"); g.get_by_role("button",name="Pakistan").click(); g.wait_for_selector("polyline")
    ok("13°" in g.inner_text("main") and g.locator("tbody tr").count()==2 and "Fri" in g.inner_text("table"),"an answer from a server becomes numbers, a chart and a table")
    g.unroute("https://geocoding-api.open-meteo.com/**"); g.route("https://geocoding-api.open-meteo.com/**",lambda r:r.fulfill(status=503,body="",headers=free)); g.get_by_role("button",name="Show the weather").click(); g.wait_for_selector(".alert"); ok("503" in g.inner_text(".alert"),"an error status is explained")
    g.unroute("https://geocoding-api.open-meteo.com/**"); g.route("https://geocoding-api.open-meteo.com/**",lambda r:r.abort()); g.get_by_role("button",name="Show the weather").click(); wait(g,"document.querySelector('.alert')?.textContent.includes('cannot reach')"); ok(True,"no answer is explained")
    ok(g.evaluate("fetch('https://example.com').then(()=>'open').catch(()=>'closed')")=="closed","only the named servers can be asked")
    g=page("closed.html"); g.get_by_label("Town").fill("Lahore"); g.keyboard.press("Enter"); g.wait_for_selector(".alert"); ok("not allowed" in g.inner_text(".alert") and "--allow-net=geocoding" in g.inner_text(".alert"),"without permission there is no request")
    # notes: browser, server and database together
    srv=subprocess.Popen([reed,"run"],cwd=notes,env={**os.environ,"PORT":"0"},stderr=subprocess.PIPE,text=True)
    try:
        at=next(l for l in srv.stderr if l.startswith("listening")).split()[2]
        g=cx.new_page(); g.goto(at); g.get_by_label("Name").fill("sana"); g.get_by_label("Password").fill("short"); g.get_by_role("button",name="Create a new account").click(); g.wait_for_selector(".alert"); ok("12 characters" in g.inner_text(".alert"),"the server refuses a short password")
        g.get_by_label("Password").fill("long enough here"); g.get_by_role("button",name="Create a new account").click(); g.get_by_label("New note").fill(evil); g.get_by_role("button",name="Keep it").click(); g.get_by_text(evil,exact=True).wait_for(); ok(g.evaluate("window.pwned") is None,"a note with HTML stays text")
        ok(g.evaluate("document.cookie")=="","scripts cannot read the session"); g.reload(); g.get_by_text(evil,exact=True).wait_for(); ok(True,"notes and login survive a reload")
        other=b.new_context().new_page(); other.goto(at); other.get_by_label("Name").wait_for(); ok("pwned" not in other.inner_text("main"),"others see nothing")
        g.get_by_role("button",name="Remove").click(); g.get_by_text("Nothing here yet.").wait_for(); g.get_by_role("button",name="Log out").click(); g.get_by_label("Name").wait_for(); ok(True,"remove and log out")
    finally: srv.kill()
    # chat: an AI service that is only pretended, a server in between, and the page
    ai=http.server.ThreadingHTTPServer(("127.0.0.1",0),PretendedAi); ai.daemon_threads=True; threading.Thread(target=ai.serve_forever,daemon=True).start()
    toml=(chat / "reed.toml").read_text(encoding="utf-8"); (chat / "reed.toml").write_text(toml.replace("api.groq.com\"]","127.0.0.1\"]"),encoding="utf-8")
    (chat / ".env").write_text(f"AI_KEY=secret-key\nAI_URL=http://127.0.0.1:{ai.server_port}/x\nPORT=0\n")
    srv=subprocess.Popen([reed,"run"],cwd=chat,stderr=subprocess.PIPE,text=True)
    try:
        at=next(l for l in srv.stderr if l.startswith("listening")).split()[2]
        g=b.new_page(); bad=[]; g.on("pageerror",lambda e:bad.append(str(e))); g.goto(at); ask=lambda t:(g.get_by_label("Ask anything").fill(t),g.keyboard.press("Enter"))
        ask("salam"); g.wait_for_selector(".words"); first=g.inner_text(".words"); g.get_by_role("button",name="Delete chat").wait_for(); whole=g.inner_text(".words"); ok(len(first)<len(whole) and "آہستہ é" in whole,"an answer grows while it is written, letters stay whole")
        ask("long"); g.locator(".words").nth(1).wait_for(); g.get_by_role("button",name="Stop").click(); g.wait_for_timeout(200); x=g.locator(".words").nth(1).inner_text(); g.wait_for_timeout(700); ok(x==g.locator(".words").nth(1).inner_text(),"Stop ends an answer")
        ask("limit"); g.get_by_text("The limit of the AI service is reached").wait_for(); ok(True,"a refused question is explained")
        ask("break"); g.get_by_text("The answer broke off").wait_for(); ok("begun" in g.locator(".words").last.inner_text(),"an answer that breaks off does not look finished")
        page_text=g.content(); g.reload(); g.locator(".chat").first.wait_for(); ok("secret-key" not in page_text and "secret-key" not in (chat / "public/index.html").read_text(encoding="utf-8") and not bad,"talks stay, and the key never reaches the page "+str(bad))
    finally: srv.kill(); ai.shutdown()
    # links of an app, and the question in its address
    (work / "links.reed").write_text(LINKS, "utf-8"); subprocess.run([reed, "build", "links.reed"], cwd=work, check=True, stdout=subprocess.DEVNULL)
    s = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(http.server.SimpleHTTPRequestHandler, directory=str(work))); threading.Thread(target=s.serve_forever, daemon=True).start()
    g = page("links.html"); g.goto(f"http://127.0.0.1:{s.server_port}/links.html?q=tea%20%3Cb%3E&z=1"); wait(g, "document.querySelector('input') && document.querySelector('input').value === 'tea <b>'"); ok(True, "an app reads its address")
    ok(g.evaluate("document.activeElement.tagName") == "INPUT", "the cursor is in the field")
    found = g.evaluate("[...document.querySelectorAll('a')].map(a => [a.textContent, a.getAttribute('href'), a.target])"); ok(found[0] == ["doc", "sub/a.html#x", ""] and found[1] == ["web", "https://example.com", "_blank"], "links inside the site and outside " + str(found[:2]))
    ok(len(found) == 9 and all(f[1] is None for f in found[2:]), "dangerous addresses are no links " + str(found[2:]))
    # playground
    g=page("playground.html"); g.click("#run"); wait(g,"document.querySelector('#console').textContent.includes('Hello, world!')"); ok(True,"playground runs hello")
    def code(t): g.locator("#code").fill(t)
    code("trait A { }\nimpl A for Int { }"); ok(g.locator("#paint .k").all_inner_texts()==["trait","impl","for"],"every keyword has its color")
    ok(g.evaluate("document.fonts.ready.then(() => [...document.fonts].some(f => f.family.includes('IBM Plex Mono') && f.status == 'loaded'))") and "Plex Mono" in g.evaluate("getComputedStyle(document.querySelector('#code')).fontFamily"),"code is set in the bundled typeface")
    code('let x: Int = "a"\n'); g.click("#run"); g.wait_for_selector("#console a"); ok("expected Int, found Str" in g.inner_text("#console"),"compiler error is shown")
    g.screenshot(path=str(work / "err.png")); g.locator("#console a").last.click(); ok(g.evaluate("document.querySelector('#code').selectionStart")==13,"error jumps to the place")
    code("while true { }\n"); g.keyboard.press("Control+Enter"); wait(g,"document.querySelector('#status').textContent.includes('Still running')",timeout=8000); g.click("#stop"); ok("Stopped" in g.inner_text("#status"),"endless loop can be stopped")
    code('var s = [1]\nwhile true { s = s.concat(s) }\n'); g.click("#run"); g.wait_for_selector("#console .bad",timeout=60000); ok("memory" in g.inner_text("#console"),"running out of memory is explained: "+g.inner_text("#console")[:70].replace("\n"," "))
    code('while true { print("spam") }\n'); g.click("#run"); g.wait_for_timeout(4000); print("     spam status:",g.inner_text("#status")); 
    if g.is_visible("#stop"): g.click("#stop")
    code('while let some(l) = input("? ") { print("got {l}") }\n'); g.click(".feed summary"); g.fill("#stdin","one\ntwo"); g.click("#run"); wait(g,"document.querySelector('#console').textContent.includes('got two')"); ok(True,"input() reads the lines")
    code('import std.fs\nprint(fs.read_text("x"))\n'); g.click("#run"); g.wait_for_selector("#console .bad"); ok("no files in a browser" in g.inner_text("#console"),"files are explained")
    code("let  x=1\nprint( x )"); g.click("#format"); wait(g,"document.querySelector('#code').value=='let x = 1\\nprint(x)\\n'"); ok(True,"format works")
    g.locator("#code").press("Control+z"); ok(g.locator("#code").input_value()=="let  x=1\nprint( x )","undo works after format")
    g.once("dialog",lambda d:d.accept("table seven")); g.click("#save"); g.wait_for_timeout(100); ok("table seven" in g.inner_text("#open"),"program is saved")
    g.reload(); ok(g.locator("#code").input_value().startswith("let  x=1"),"draft survives a reload")
    g.on("dialog",lambda d:d.accept()); g.select_option("#open","e:App: expense dashboard"); g.click("#run"); g.wait_for_selector("#app h1"); ok(g.inner_text("#app h1")=="Expenses","app runs inside the playground")
    g.get_by_role("button",name="Add an expense").click(); g.wait_for_selector("#app form"); g.screenshot(path=str(work / "play.png"))
    with g.expect_download() as d: g.click("#page")
    d.value.save_as(str(work / "down.html")); h=page("down.html"); h.wait_for_selector("h1"); ok(h.inner_text("h1")=="Expenses" and not h.errs,"downloaded app opens by itself "+str(h.errs))
    g.select_option("#open","m:table seven"); ok(g.locator("#code").input_value().startswith("let  x=1"),"saved program opens again")
    code('import std.web\nweb.run(0, fn(n: Int) { web.column([web.text("n {n}"), web.button("bad", 0), web.button("add", 1)]) }, fn(n, m) { n + 10 / m })\n'); g.click("#run"); g.get_by_role("button",name="add").click(); g.get_by_text("n 10").wait_for(); g.get_by_role("button",name="bad").click(); g.wait_for_selector("#console .bad"); ok("division by zero" in g.inner_text("#console") and "main.reed:2" in g.inner_text("#console"),"a crash in an app shows message and place")
    deep="1"+"+(1"*190+")"*190
    code("print("+deep+")"); g.click("#run"); g.wait_for_timeout(500); ok(re.search("191|nested",g.inner_text("#console")) is not None,"deep nesting: "+g.inner_text("#console")[:60].replace("\n"," "))
    g.set_viewport_size({"width":380,"height":760}); ok(g.evaluate("document.documentElement.scrollWidth")<=380,"playground fits a phone"); g.screenshot(path=str(work / "playphone.png"))
    ok(not g.errs,"playground: no browser errors "+str(g.errs))
    # Two apps inside a page of somebody else, with a strict rule. They share one machine.
    PART='import std.web\nenum Msg { Ask(Str), More }\nfn view(s: Str) -> web.Node[Msg] { web.box("part", [web.field("Text", s, Msg.Ask), web.note("NAME {s.upper()}").announced(), web.link_around("/there", [web.cell("go")]), web.button("more", Msg.More)]).with_arrows() }\nfn update(s: Str, m: Msg) -> Str { match m { Msg.Ask(t) => t, Msg.More => s + "!" } }\nfn main() { web.run("", view, update) }\n'
    own=work / "own"; own.mkdir()
    for n in ("one","two"): (work / f"{n}.reed").write_text(PART.replace("NAME",n)); subprocess.run([reed,"build","--part","--out=own",f"{n}.reed"],cwd=work,check=True,stdout=subprocess.DEVNULL)
    (own / "index.html").write_text("""<!doctype html><meta http-equiv=Content-Security-Policy content="default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; worker-src blob:; connect-src 'self'"><title>Mine</title><p id=mine>Mine<div id=a data-reed-part=one><input aria-label=before></div><div id=b data-reed-part=two data-start=use><input aria-label=before></div><script src=one.js defer></script><script src=two.js defer></script>""")
    class Files(http.server.SimpleHTTPRequestHandler):
        def __init__(self,*a): super().__init__(*a,directory=str(own))
        def log_message(self,*_): pass
    fs=http.server.ThreadingHTTPServer(("127.0.0.1",0),Files); threading.Thread(target=fs.serve_forever,daemon=True).start()
    g=b.new_page(); g.errs=[]; seen=[]; g.on("pageerror",lambda e:g.errs.append(str(e))); g.on("console",lambda m:g.errs.append(m.text) if m.type=="error" and "favicon" not in m.text and "404" not in m.text else None); g.on("request",lambda r:seen.append(r.url))
    g.goto(f"http://127.0.0.1:{fs.server_port}/"); g.wait_for_selector("#a[data-state=ready] .part"); ok(g.locator("#b .part").count()==0 and not [u for u in seen if "two-" in u] and g.title()=="Mine","an app inside a page starts; one that waits is not loaded")
    g.locator("#b input").press_sequentially("abc",delay=5); g.wait_for_selector("#b .part"); wait(g,"document.querySelector('#b .note').textContent==='two ABC'"); ok(g.evaluate("document.activeElement===document.querySelector('#b input')") and g.inner_text("#mine")=="Mine","what was typed before it was there is not lost")
    g.get_by_role("button",name="more").first.click(); wait(g,"document.querySelector('#a .note').textContent==='one !'"); ok(g.inner_text("#b .note")=="two ABC" and len([u for u in seen if u.endswith(".wasm")])<=2 and len({u for u in seen if u.endswith(".wasm")})==1,"two apps do not disturb each other, and share one machine")
    ok(g.get_attribute("#a .note","role")=="status" and not g.errs,"no error with a strict rule for scripts "+str(g.errs))
    g.locator("#b input").press("Enter"); g.wait_for_url("**/there"); ok(True,"Enter opens the first link")
    b.close()
print("screenshots:", work)
print(len(fails),"failed"); sys.exit(bool(fails))
