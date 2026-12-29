"""Takes the pictures of example apps for the website: python tests/browser/shots.py path/to/reed [path/to/chrome]"""
import pathlib, subprocess, sys, tempfile
from playwright.sync_api import sync_playwright
root = pathlib.Path(__file__).resolve().parents[2]; reed = str(pathlib.Path(sys.argv[1]).resolve()); out = root / "site/assets/shots"
work = pathlib.Path(tempfile.mkdtemp())
def built(source, name): subprocess.run([reed, "build", str(root / source), f"--out={work / name}.html"], check=True, stdout=subprocess.DEVNULL); return (work / f"{name}.html").as_uri()
with sync_playwright() as p:
    b = p.chromium.launch(executable_path=sys.argv[2] if len(sys.argv) > 2 else None)
    def page(source, name, w, h):
        g = b.new_page(viewport={"width": w, "height": h}, device_scale_factor=1.5); g.goto(built(source, name)); g.wait_for_selector("h1"); return g
    g = page("site/content/one/browser.reed", "tea", 760, 340); g.locator("input").fill("REED"); g.keyboard.press("Tab"); g.screenshot(path=out / "tea.png")
    g = page("examples/web/calculator.reed", "calculator", 720, 450); f = g.locator("input"); f.nth(0).fill("19.5"); f.nth(1).fill("4"); g.screenshot(path=out / "calculator.png")
    g = page("examples/web/expenses.reed", "expenses", 720, 450); g.click("text=Add an expense")
    for title, amount, group in [("Rice and lentils", "1850", 0), ("Bus", "420", 1), ("Electricity", "5200", 2), ("Books", "1300", 3)]:
        f = g.locator("input"); f.nth(0).fill(title); f.nth(1).fill(amount); g.locator("select").select_option(index=group); g.keyboard.press("Tab"); g.locator("form button").click()
    g.click("text=Overview"); g.wait_for_timeout(300); g.screenshot(path=out / "expenses.png")
    g = page("examples/web/signup_form.reed", "signup", 720, 450); g.locator("input").nth(0).fill("Sana"); g.locator("button").last.click(); g.wait_for_timeout(200); g.screenshot(path=out / "signup.png")
    b.close()
