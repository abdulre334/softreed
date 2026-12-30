"""Turns the Markdown documents of a release into pages, because Windows opens .md files in Notepad.

Used by packaging/make.py. Needs: pip install markdown
"""
import base64, html, os, pathlib, re
import markdown

NAV = [("README", "Overview"), ("docs/beginners", "Your first language"), ("docs/install", "Install"), ("docs/getting-started", "Getting started"), ("docs/tutorials", "Three small projects"), ("docs/syntax", "Syntax"),
       ("docs/web-apps", "Browser applications"), ("docs/backend", "Backend applications"), ("docs/testing", "Testing"), ("docs/concurrency", "Several things at once"), ("docs/tools", "Debugger and tools"), ("docs/commands", "All commands"), ("docs/packages", "Packages"),
       ("docs/spec", "Specification"), ("docs/library", "Standard library"), ("docs/errors", "Messages explained"), ("docs/known-limitations", "Known limitations"),
       ("SECURITY", "Security"), ("docs/quality", "How it is tested"), ("docs/versions", "Versions"), ("docs/release-notes", "What is in it")]

def slug(text, _separator="-"):
    """The names that GitHub gives to headings, which the links use."""
    return re.sub(r"[^\w\- ]", "", text.strip().lower()).replace(" ", "-")

CSS = """
:root { color-scheme: light; --page: #fbfcfa; --panel: #f1f4ef; --edge: #d5ddd6; --text: #14231c; --dim: #5b6b63; --main: #0f6b4a; }
@media (prefers-color-scheme: dark) { :root { color-scheme: dark; --page: #101a15; --panel: #18251e; --edge: #2e3e35; --text: #e8efe9; --dim: #9db0a5; --main: #5fd3a0; } }
* { box-sizing: border-box; }
html { scroll-padding-top: 24px; }
body { margin: 0; background: var(--page); color: var(--text); font: 17px/1.6 "IBM Plex Sans", "Segoe UI", system-ui, sans-serif; display: grid; grid-template-columns: 250px minmax(0, 1fr); }
nav { padding: 28px 12px 28px 24px; border-right: 1px solid var(--edge); position: sticky; top: 0; height: 100vh; overflow: auto; font-size: 15px; }
nav img { display: block; width: 150px; margin: 0 0 20px; }
nav .night { display: none; }
@media (prefers-color-scheme: dark) { nav .day { display: none; } nav .night { display: block; } }
nav a { display: block; padding: 6px 10px; border-radius: 6px; color: var(--dim); text-decoration: none; }
nav a:hover { color: var(--text); }
nav a[aria-current] { color: var(--text); background: var(--panel); font-weight: 600; }
main { padding: 40px clamp(16px, 5vw, 72px) 96px; max-width: 1080px; min-width: 0; }
h1, h2, h3, h4 { font-weight: 600; line-height: 1.25; letter-spacing: -.01em; margin: 2em 0 .6em; text-wrap: balance; }
h1 { font-size: 2.25rem; margin-top: 0; } h2 { font-size: 1.5rem; } h3 { font-size: 1.2rem; } h4 { font-size: 1.05rem; }
p, ul, ol { max-width: 70ch; margin: 0 0 1em; overflow-wrap: break-word; }
li { margin: .25em 0; }
a { color: var(--main); text-underline-offset: 3px; }
a:focus-visible { outline: 3px solid var(--main); outline-offset: 2px; }
strong, th { font-weight: 600; }
code, pre { font-family: "IBM Plex Mono", Consolas, monospace; font-size: .9em; }
:not(pre) > code { background: var(--panel); border-radius: 4px; padding: .1em .35em; overflow-wrap: anywhere; }
pre { background: var(--panel); border: 1px solid var(--edge); border-radius: 8px; padding: 14px 18px; overflow-x: auto; line-height: 1.6; font-size: 15px; margin: 0 0 1.2em; }
pre code { font-size: 1em; }
.table { overflow-x: auto; margin: 0 0 1.4em; }
table { border-collapse: collapse; font-size: 16px; }
th, td { text-align: left; vertical-align: top; padding: 8px 20px 8px 0; border-bottom: 1px solid var(--edge); }
blockquote { margin: 0 0 1em; padding-left: 16px; border-left: 3px solid var(--edge); color: var(--dim); }
main img { max-width: 100%; height: auto; }
@media (max-width: 820px) { body { display: block; } nav { position: static; height: auto; border-right: 0; border-bottom: 1px solid var(--edge); padding: 16px; } nav a { display: inline-block; } }
"""

def make(to, root):
    """Replaces every .md file below `to` by an .html page."""
    b64 = lambda p: base64.b64encode((root / p).read_bytes()).decode()
    fonts = "".join(f'@font-face {{ font-family: "IBM Plex {k}"; font-weight: {w}; src: url(data:font/woff2;base64,{b64(f"web/fonts/{k.lower()}-{w}.woff2")}); }}\n' for k in ("Sans", "Mono") for w in (400, 600))
    style = "/* " + (root / "web/fonts/LICENSE.txt").read_text().strip() + " */\n" + fonts + CSS
    (to / "docs/pages.css").write_text(style, encoding="utf-8", newline="\n")
    files = {p.relative_to(to).with_suffix("").as_posix() for p in to.rglob("*.md")}
    for name in sorted(files):
        source = to / (name + ".md")
        text = source.read_text(encoding="utf-8")
        up = "../" * name.count("/")
        title = re.search(r"^# (.*)$", text, re.M)
        title = title[1] if title else "SoftReed"
        text = re.sub(r"^```reed [a-z]+$", "```reed", text, flags=re.M)
        if name == "README":
            text = re.sub(r"(?s)^<p align.*?</picture>\n</p>\n", "# SoftReed\n", text).replace('<p align="center">', "<p>")
        body = markdown.markdown(text, extensions=["fenced_code", "tables", "toc", "sane_lists"], extension_configs={"toc": {"slugify": slug}})
        body = body.replace("<table>", '<div class="table"><table>').replace("</table>", "</table></div>")
        def link(m):
            path, _, at = m[1].partition("#")
            if "://" in path or not path.endswith(".md"):
                return m[0]
            return f'href="{path[:-3]}.html{"#" + at if at else ""}"'
        body = re.sub(r'href="([^"]+)"', link, body)
        body = re.sub(r'<a href="(?:\.\./lib|(?:\.\./)?download\.html|(?:docs|\.)?/?internal[^"]*|docs/internal[^"]*)">(.*?)</a>', r"\1", body)  # not in this package
        nav = "".join(f'<a href="{up}{n}.html"{" aria-current=page" if n == name else ""}>{html.escape(t)}</a>' for n, t in NAV if n in files)
        page = f"""<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{html.escape(title)}{"" if title == "SoftReed" else " - SoftReed"}</title>
<link rel="icon" href="{up}brand/favicon.svg">
<link rel="stylesheet" href="{up}docs/pages.css">
</head>
<body>
<nav aria-label="Documents"><img class="day" src="{up}brand/logo.svg" alt="SoftReed"><img class="night" src="{up}brand/logo-dark.svg" alt="">{nav}</nav>
<main>
{body}
</main>
</body>
</html>
"""
        source.with_suffix(".html").write_text(page, encoding="utf-8", newline="\n")
        source.unlink()
