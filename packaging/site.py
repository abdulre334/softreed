#!/usr/bin/env python3
"""Packs the finished website for Netlify and for Vercel, unpacks both again and looks at them.

    cd site; reed run; cd ..; python3 packaging/site.py site/out OUT-FOLDER [name, like live or test]
"""
import pathlib, re, sys, tempfile, zipfile
out, to = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]); name = sys.argv[3] if len(sys.argv) > 3 else "live"
to.mkdir(parents=True, exist_ok=True); bad = 0
def ok(good, what, more=""):
    global bad; bad += not good; print("ok   " if good else "FAIL ", what, "" if good else more)
for service, own, other in (("netlify", {"_headers", "_redirects"}, {"vercel.json"}), ("vercel", {"vercel.json"}, {"_headers", "_redirects"})):
    file = to / f"softreed-website-{name}-{service}.zip"
    with zipfile.ZipFile(file, "w", zipfile.ZIP_DEFLATED) as z:
        for p in sorted(out.rglob("*")):
            n = p.relative_to(out).as_posix()
            if p.is_file() and n not in other: z.write(p, n)
    # What the service will see.
    with tempfile.TemporaryDirectory() as d:
        zipfile.ZipFile(file).extractall(d); d = pathlib.Path(d); have = {p.relative_to(d).as_posix() for p in d.rglob("*") if p.is_file()}
        print(f"{file.name}: {len(have)} files, {file.stat().st_size // 1024} KB")
        need = {"index.html", "404.html", "site.css", "search.html", "playground.html", "download.html", "docs.html", "learn.html", "docs/types.html", "robots.txt", "sitemap.xml", "fonts/text.woff2", "parts/search.js"} | own
        ok(need <= have, "the start page and all it needs lie at the top, not in a folder", need - have); ok(not other & have, f"without {' and '.join(sorted(other))}, for the other service")
        odd = [n for n in have - {".well-known/security.txt"} if n.startswith(".") or "/." in n or re.search(r"\.(map|env|log|db|ts|reed|py|pem|key|zip|exe)$|^(node_modules|package)", n)]; ok(not odd, "no source maps, settings, databases or files of the workshop", odd)
        # An address has no ending: `/docs/types` is the file `docs/types.html`.
        there = lambda l: l == "/" or l[1:] in have or l[1:] + ".html" in have
        lost = [(p, l) for p in have if p.endswith(".html") and not p.startswith("apps/") for l in re.findall(r"\s(?:href|src|action)='([^'#?]+)", (d / p).read_text("utf-8")) if not re.match(r"https?:|mailto:|data:", l) and not (l.startswith("/") and there(l))]
        ok(not lost, "every link and picture leads to a file, from the start of the site", lost[:3])
print(bad, "failed"); sys.exit(bad > 0)
