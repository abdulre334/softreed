"""Real-browser test of the pages that `reed build` and `reed playground` make.

    pip install playwright
    python tests/browser/chrome.py path/to/reed [path/to/chrome]

Uses the Chrome that Playwright finds unless a path is given.
"""
import sys, re, json, os, subprocess, tempfile, time, pathlib
from playwright.sync_api import sync_playwright
reed = os.path.abspath(sys.argv[1])
chrome = sys.argv[2] if len(sys.argv) > 2 else None
root = pathlib.Path(__file__).resolve().parents[2]
work = pathlib.Path(tempfile.mkdtemp(prefix="reed-browser-"))
base = work.as_uri() + "/"
subprocess.run([reed, "playground"], cwd=work, check=True, stdout=subprocess.DEVNULL)
for f in ["web/calculator", "web/expenses", "web/signup_form", "tour"]:
    subprocess.run([reed, "build", str(root / "examples" / (f + ".reed"))], cwd=work, check=True, stdout=subprocess.DEVNULL)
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
with sync_playwright() as p:
    b=p.chromium.launch(executable_path=chrome) if chrome else p.chromium.launch(channel="chrome")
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
    # expenses
    g=page("expenses.html"); g.get_by_role("button",name="Add an expense").click()
    g.get_by_role("button",name="Add expense").click(); g.wait_for_selector(".alert"); ok("what the money" in g.inner_text(".alert"),"empty form is refused")
    evil='<img src=x onerror="window.pwned=1"><script>window.pwned=1</script>'
    for t,a,c in [("Chai","50","Food"),("Bus","120","Travel"),("Electricity","4200","Bills"),(evil,"10","Fun")]:
        g.get_by_label("What for").fill(t); g.get_by_label("Amount in Rs").fill(a); g.get_by_label("Group").select_option(c); g.keyboard.press("Tab")
        g.get_by_label("Amount in Rs").press("Enter"); wait(g,"n=>document.querySelectorAll('tbody tr').length==n",arg=["Chai","Bus","Electricity",evil].index(t)+1)
    ok(g.evaluate("window.pwned")is None and evil in g.inner_text("table"),"HTML typed by a user stays text")
    g.get_by_role("button",name="Overview").click(); g.wait_for_selector(".bars"); ok("Rs 4380" in g.inner_text(".grid"),"dashboard total")
    g.screenshot(path=str(work / "dash.png"))
    g.reload(); g.wait_for_selector(".bars"); ok("Rs 4380" in g.inner_text(".grid"),"data is still there after a reload")
    g.get_by_role("button",name="Expenses").click(); g.get_by_role("button",name="Remove").first.click(); wait(g,"document.querySelectorAll('tbody tr').length==3")
    g.reload(); g.wait_for_selector(".bars"); ok("Rs 4370" in g.inner_text(".grid"),"removing is saved too")
    g.set_viewport_size({"width":380,"height":760}); ok(g.evaluate("document.documentElement.scrollWidth")<=380,"no sideways scrolling on a phone"); g.screenshot(path=str(work / "phone.png"))
    ok(not g.errs,"expenses: no browser errors "+str(g.errs))
    # signup
    g=page("signup_form.html"); g.get_by_label("Email").fill("a@b.pk"); g.get_by_label("Password",exact=True).fill("long enough here"); g.get_by_label("Password again").fill("long enough her")
    g.get_by_label("Password again").press("Enter"); g.wait_for_selector(".alert"); ok(g.locator(".alert").count()==2,"form lists both problems")
    ok(g.get_by_label("Password",exact=True).get_attribute("type")=="password","password is hidden")
    g.get_by_label("Password again").fill("long enough here"); g.get_by_label("I accept the rules").check(); g.get_by_role("button",name="Create account").click(); g.get_by_text("The form is complete").wait_for(); ok(True,"complete form is accepted")
    ok("long enough" not in json.dumps(g.evaluate("({...localStorage})")),"password is not stored")
    # console program as page
    g=page("tour.html"); wait(g,"document.querySelector('#console').textContent.includes('the  ###')"); ok(True,"terminal program runs as a page")
    # network is closed
    r=g.evaluate("fetch('https://example.com').then(()=>'open').catch(()=>'closed')"); ok(r=="closed","the page cannot use the network")
    # playground
    g=page("playground.html"); g.click("#run"); wait(g,"document.querySelector('#console').textContent.includes('Hello, world!')"); ok(True,"playground runs hello")
    def code(t): g.locator("#code").fill(t)
    code('let x: Int = "a"\n'); g.click("#run"); g.wait_for_selector("#console .bad a"); ok("expected Int, found Str" in g.inner_text("#console"),"compiler error is shown")
    g.screenshot(path=str(work / "err.png")); g.locator("#console .bad a").last.click(); ok(g.evaluate("document.querySelector('#code').selectionStart")==13,"error jumps to the place")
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
    b.close()
print("screenshots:", work)
print(len(fails),"failed"); sys.exit(bool(fails))
