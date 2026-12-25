"""Writes THIRD-PARTY.txt: the licence of every crate that is inside the program.

    python tools/third_party.py
"""
import json, pathlib, subprocess
root = pathlib.Path(__file__).resolve().parents[1]
inside = set()
for target in ["x86_64-unknown-linux-gnu", "x86_64-pc-windows-gnu", "x86_64-pc-windows-msvc", "aarch64-apple-darwin"]:
    tree = subprocess.run(["cargo", "tree", "-e", "normal", "--prefix", "none", "--target", target], cwd=root, capture_output=True, text=True, check=True).stdout
    inside |= {tuple(l.split()[:2]) for l in tree.splitlines() if l.strip()}
meta = json.loads(subprocess.run(["cargo", "metadata", "--format-version", "1"], cwd=root, capture_output=True, text=True, check=True).stdout)
texts, rows = {}, []
for p in sorted(meta["packages"], key=lambda p: p["name"]):
    if (p["name"], "v" + p["version"]) not in inside or p["source"] is None:
        continue
    rows.append(f"{p['name']} {p['version']}: {p['license']} ({p['repository'] or 'no address'})")
    for f in sorted(pathlib.Path(p["manifest_path"]).parent.iterdir()):
        if f.is_file() and f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE")):
            texts.setdefault(f.read_text(errors="replace").strip(), []).append(f"{p['name']} {p['version']} ({f.name})")
out = "SoftReed contains the following crates and two typefaces (at the end). Many offer a choice of licences.\nSQLite itself, inside libsqlite3-sys, is in the public domain.\n\n" + "\n".join(rows) + "\n"
for text, who in sorted(texts.items(), key=lambda t: t[1][0]):
    out += "\n" + "=" * 80 + "\n" + ", ".join(who) + "\n" + "-" * 80 + "\n" + text + "\n"
out += "\n" + "=" * 80 + "\nIBM Plex Sans and IBM Plex Mono, the typefaces inside the pages (web/fonts)\n" + "-" * 80 + "\n" + (root / "web/fonts/LICENSE.txt").read_text().strip() + "\n"
(root / "THIRD-PARTY.txt").write_text(out, encoding="utf-8", newline="\n")
print(len(rows), "crates,", len(out) // 1024, "KB")
