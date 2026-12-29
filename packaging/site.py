"""Makes the website: python packaging/site.py OUT path/to/reed [FOLDER-WITH-A-RELEASE]

Plain files for any web server; nothing is loaded from elsewhere, and there is no script.
Without a release the page for downloads says that there is none. Publishing is up to the owner.
Needs: pip install markdown
"""
import hashlib, html, pathlib, re, shutil, subprocess, sys
import pages
root = pathlib.Path(__file__).resolve().parents[1]
out, reed = pathlib.Path(sys.argv[1]).resolve(), pathlib.Path(sys.argv[2]).resolve()
release = pathlib.Path(sys.argv[3]).resolve() if len(sys.argv) > 3 else None
if out.exists() and not (out / "docs/pages.css").exists() and any(out.iterdir()):
    sys.exit(f"{out} has other files in it")
shutil.rmtree(out, ignore_errors=True)
git = lambda *a: subprocess.run(["git", *a], cwd=root, capture_output=True, text=True, check=True).stdout
for f in filter(None, git("ls-files", "docs", "brand", "examples", "README.md", "CHANGELOG.md", "CONTRIBUTING.md", "SECURITY.md", "LICENSE-MIT", "LICENSE-APACHE", "THIRD-PARTY.txt").split("\n")):
    (out / f).parent.mkdir(parents=True, exist_ok=True)
    shutil.copy(root / f, out / f)
pages.make(out, root)
subprocess.run([reed, "playground"], cwd=out, check=True, stdout=subprocess.DEVNULL)
version = subprocess.run([reed, "version"], capture_output=True, text=True, check=True).stdout.split()[1]

PROGRAM = '''struct Task {
    title: Str
    minutes: Int
}

fn read(line: Str) -> Result[Task] {
    let p = line.split(":")
    if p.len() != 2 { return fail("no time: {line}") }
    let n = p[1].to_int().or_fail("no number: {line}")?
    ok(Task { title: p[0], minutes: n })
}

var sum = 0
for line in ["docs:45", "review:20", "lunch"] {
    match read(line) {
        ok(task) => sum += task.minutes
        err(e) => print("skipped: {e.message}")
    }
}
print("{sum} minutes")
'''
# What the page shows is what really happens.
def run(name, text, *args):
    (out / name).write_text(text)
    p = subprocess.run([reed, *args, name], cwd=out, capture_output=True, text=True)
    (out / name).unlink()
    return (p.stdout + p.stderr).strip()
result = run("tasks.reed", PROGRAM, "run")
assert result == 'skipped: no time: lunch\n65 minutes', result
missing = run("name.reed", 'fn shout(name: Str?) -> Str {\n    name.upper()\n}\nprint(shout(none))\n', "check").split("\n\n")[0]
closed = run("notes.reed", 'import std.fs\nprint(fs.read_text("notes.txt"))\n', "run")
assert "?? fallback" in missing and "--allow-read" in closed

def colored(code):
    code = html.escape(code, quote=False)
    word = r"\b(struct|fn|let|var|for|in|if|return|match|ok|err|fail|print)\b"
    return re.sub(rf'("(?:[^"\\]|\\.)*")|{word}|\b([A-Z]\w*)\b', lambda m: f'<i class="s">{m[1]}</i>' if m[1] else f'<i class="k">{m[2]}</i>' if m[2] else f'<i class="t">{m[3]}</i>', code)

CSS = """
.site { display: block; background: #f5f7f2; color: #14231c; }
.site main { max-width: none; padding: 0; }
.wrap { max-width: 1180px; margin: 0 auto; padding: 0 clamp(20px, 5vw, 56px); }
.top { display: flex; align-items: center; gap: 28px; padding-top: 22px; padding-bottom: 22px; flex-wrap: wrap; }
.top img { width: 148px; display: block; margin-right: auto; }
.top a { color: inherit; text-decoration: none; font-size: 16px; padding: 6px 0; }
.top a:hover, .top a[aria-current] { text-decoration: underline; text-underline-offset: 6px; text-decoration-thickness: 2px; text-decoration-color: #36b37e; }
.site h1 { font-size: clamp(2.6rem, 6vw, 4.5rem); line-height: 1.02; letter-spacing: -.035em; margin: 0 0 24px; max-width: 13ch; }
.site h2 { font-size: clamp(1.7rem, 3vw, 2.4rem); letter-spacing: -.02em; margin: 0 0 16px; max-width: 22ch; }
.site h3 { font-size: 1.15rem; margin: 0 0 6px; }
.site p { max-width: 58ch; }
.lead { font-size: 1.2rem; line-height: 1.5; }
.hero { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1.05fr); gap: clamp(32px, 5vw, 72px); align-items: center; padding-top: clamp(40px, 7vw, 88px); padding-bottom: clamp(56px, 8vw, 104px); }
.do { display: flex; gap: 12px 24px; flex-wrap: wrap; align-items: center; margin: 32px 0 0; }
.main { display: inline-block; background: #0f6b4a; color: #fff; text-decoration: none; padding: 13px 22px; border-radius: 6px; font-weight: 600; }
.main:hover { background: #0b553a; }
.state { font-size: 15px; color: #47584f; margin: 20px 0 0; }
.site pre { background: #14231c; color: #e8efe9; border: 0; border-radius: 8px; margin: 0; padding: 22px 24px; font-size: 14px; line-height: 1.6; }
.site pre i { font-style: normal; } .site pre .k { color: #5fd3a0; } .site pre .s { color: #f0c987; } .site pre .t { color: #9cc7e8; }
.site pre.out { background: #0d1712; border-radius: 0 0 8px 8px; color: #b9c9bf; padding: 14px 24px 16px; }
.site pre.code:has(+ .out) { border-radius: 8px 8px 0 0; }
.band { border-top: 1px solid #d5ddd6; padding-top: clamp(56px, 7vw, 88px); padding-bottom: clamp(56px, 7vw, 88px); }
.two { display: grid; grid-template-columns: minmax(0, 5fr) minmax(0, 7fr); gap: 20px clamp(32px, 6vw, 80px); align-items: center; }
.two + .two { margin-top: clamp(44px, 6vw, 72px); }
.two p { margin: 0; } .two .do { margin-top: 24px; }
.rows { border-top: 1px solid #d5ddd6; }
.rows > * { display: grid; grid-template-columns: 220px minmax(0, 1fr) auto; gap: 4px 28px; padding: 16px 0; border-bottom: 1px solid #d5ddd6; align-items: baseline; color: inherit; text-decoration: none; }
.rows a:hover strong { text-decoration: underline; text-underline-offset: 4px; }
.rows span { color: #47584f; } .rows em { font-style: normal; font-weight: 600; } .rows .no { color: #8a3b12; } .rows .yes { color: #0f6b4a; }
.site .hash { background: none; padding: 0; font-family: "IBM Plex Mono", monospace; font-size: 13px; overflow-wrap: anywhere; grid-column: 1 / -1; }
.foot { border-top: 1px solid #d5ddd6; padding-top: 32px; padding-bottom: 56px; display: flex; flex-wrap: wrap; gap: 8px 28px; font-size: 15px; }
.site .foot p { flex-basis: 100%; max-width: none; color: #47584f; } .foot a { color: inherit; }
.site a:focus-visible, .site pre:focus-visible { outline: 3px solid #0f6b4a; outline-offset: 3px; }
@media (max-width: 860px) { .hero, .two { grid-template-columns: minmax(0, 1fr); } .rows > * { grid-template-columns: minmax(0, 1fr) auto; } .rows span { grid-column: 1 / -1; grid-row: 2; } .top { gap: 8px 20px; } .top img { flex-basis: auto; margin-right: 100%; } }
"""
(out / "site.css").write_text(CSS, newline="\n")

def page(name, title, about, body):
    menu = [("download", "Download"), ("docs/getting-started", "Learn"), ("docs/library", "Library"), ("playground", "Try it"), ("docs/roadmap", "Roadmap")]
    nav = "".join(f'<a href="{n}.html"{" aria-current=page" if n == name else ""}>{t}</a>' for n, t in menu)
    foot = "".join(f'<a href="{n}">{t}</a>' for n, t in [("CHANGELOG.html", "Changes"), ("docs/release-notes.html", "Release notes"), ("SECURITY.html", "Security policy"), ("docs/known-limitations.html", "Limitations"), ("docs/test-report.html", "Test report"), ("CONTRIBUTING.html", "Contributing"), ("THIRD-PARTY.txt", "Licences")])
    (out / f"{name}.html").write_text(f"""<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{html.escape(title)}</title>
<meta name="description" content="{html.escape(about)}">
<link rel="icon" href="brand/favicon.svg">
<link rel="stylesheet" href="docs/pages.css">
<link rel="stylesheet" href="site.css">
</head>
<body class="site">
<header class="wrap top"><a href="index.html" style="margin-right:auto"><img src="brand/logo.svg" alt="SoftReed, start page"></a>{nav}</header>
<main>
{body}
</main>
<footer class="wrap foot"><p>SoftReed is free: MIT or Apache-2.0. This site sets no cookies, loads nothing from elsewhere and counts nobody.</p>{foot}</footer>
</body>
</html>
""", encoding="utf-8", newline="\n")

row = lambda name, text, state, good, link=None: f'<{"a href=" + chr(34) + link + chr(34) if link else "div"}><strong>{name}</strong><span>{text}</span><em class="{"yes" if good else "no"}">{state}</em></{"a" if link else "div"}>'
code = lambda t, kind="code", label="Code": f'<pre class="{kind}" tabindex="0" aria-label="{label}">{t}</pre>'
page("index", "SoftReed: one small language for programs, web apps and services", "A statically typed language with one program for everything: run, check, test, format, debug, build pages, serve them.", f"""
<section class="wrap hero"><div>
<h1>One language, from terminal to web page.</h1>
<p class="lead">SoftReed is small and typed. One program, <code>reed</code>, runs, tests and debugs your code, turns it into a page for the browser, and serves it with a database.</p>
<p class="do"><a class="main" href="download.html">Get SoftReed</a><a href="playground.html">Try it in the browser</a></p>
<p class="state">{version}: a release candidate. Not reviewed by security experts yet.</p>
</div><div>{code(colored(PROGRAM.strip()))}{code("$ reed run tasks.reed" + chr(10) + html.escape(result, quote=False), "out", "Output")}</div></section>
<section class="wrap band">
<div class="two"><div><h2>What may be missing says so.</h2><p>There is no null. <code>Str?</code> may be empty and <code>Result[Str]</code> may have failed; the compiler does not let you forget either. The message tells you what to do.</p></div>{code(html.escape(missing, quote=False), "code", "Message of the compiler")}</div>
<div class="two"><div><h2>Nothing without permission.</h2><p>Files, network, settings and other programs are closed until you open them, one folder or one server at a time.</p></div>{code(html.escape("$ reed run notes.reed" + chr(10) + closed, quote=False), "code", "Message at run time")}</div>
</section>
<section class="wrap band"><h2>What you can build today</h2><div class="rows">
{row("Tools for the terminal", "one file that runs without SoftReed", "works", True, "docs/tutorials.html")}
{row("Apps in the browser", "one HTML file; your own design in CSS", "works", True, "docs/web-apps.html")}
{row("Web services", "routes, SQLite, accounts, answers piece by piece", "works", True, "docs/backend.html")}
{row("Chats with an AI", "the key stays on your server", "works", True, "examples/chat/README.html")}
{row("Windows on the desktop, phone apps", "what it would take is written down", "not yet", False, "docs/adr/0030-desktop-and-phones.html")}
{row("Heavy computing", "it is an interpreter, 10 to 40 times slower than Go or Rust", "not yet", False, "docs/benchmarks.html")}
</div></section>
<section class="wrap band two"><div><h2>Five minutes to the first program.</h2><p>No Rust, no Node.js, no account. It works without the internet once you have the file.</p><p class="do"><a href="docs/getting-started.html">Getting started</a><a href="docs/commands.html">All commands</a></p></div>{code("$ reed new myapp" + chr(10) + "$ cd myapp" + chr(10) + "$ reed run" + chr(10) + "Hello, world!", "code", "First commands")}</section>
""")

size = lambda f: f"{f.stat().st_size / 1e6:.1f} MB" if f.stat().st_size > 1e5 else f"{f.stat().st_size / 1e3:.0f} KB"
if release:
    files = {f.name: f for f in release.iterdir() if f.is_file()}
    find = lambda end: next((n for n in files if n.endswith(end)), None)
    rows = ""
    for end, name, text in [("-setup.exe", "Windows 10, 11", "installer, for your account"), ("windows-x86_64-portable.zip", "Windows, portable", "changes nothing on the computer"), ("linux-x86_64.deb", "Debian, Ubuntu", "64-bit Intel and AMD"), ("linux-x86_64.rpm", "Fedora, RHEL", "64-bit Intel and AMD"),
                            ("linux-x86_64.tar.gz", "Linux, any", "without root, or portable"), ("linux-aarch64.tar.gz", "Linux, ARM", "tested under emulation only"), ("macos-aarch64.tar.gz", "macOS", "Apple Silicon"), ("-vscode.vsix", "VS Code", "the extension alone"), ("-source.zip", "Sources", "with the whole history")]:
        n = find(end)
        if n:
            (out / "files").mkdir(exist_ok=True)
            shutil.copy(files[n], out / "files" / n)
            rows += f'<a href="files/{n}" download><strong>{name}</strong><span>{text}</span><em>{size(files[n])}</em><code class="hash">{hashlib.sha256(files[n].read_bytes()).hexdigest()}</code></a>'
    shutil.copy(files["SHA256SUMS.txt"], out / "files")
    first = f'<p class="lead">Version {version}. The long numbers are SHA-256: compare them before you start a file.</p><div class="rows" style="margin-top:40px">{rows}</div>'
else:
    first = '<p class="lead">There is no public release yet, so there is nothing to download here. When there is one, this page will have the files and their SHA-256.</p>'
page("download", "Download SoftReed", "Installers and packages of SoftReed for Windows and Linux.", f"""
<section class="wrap hero" style="display:block"><h1>Download</h1>{first}</section>
<section class="wrap band"><h2>Which systems?</h2><div class="rows">
{row("Windows 10, 11", "64-bit Intel and AMD; the files are not signed yet, so Windows warns. An older candidate passed on one PC, this one ran under Wine only", "partly tested", False, "docs/install.html#windows")}
{row("Linux", "64-bit Intel and AMD, systems since 2018", "tested", True, "docs/install.html#linux")}
{row("Linux on ARM", "under emulation, never on a real one", "partly tested", False, "docs/install.html")}
{row("macOS", "compiles, but nobody has run it", "no package yet", False, "docs/install.html#build-it-yourself")}
</div><p class="do"><a href="docs/install.html">Installation guide</a><a href="docs/install.html#troubleshooting">Troubleshooting</a><a href="docs/migrating.html">Moving to a new version</a></p></section>
""")
print(f"made {out}: open index.html")
