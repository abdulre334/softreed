#!/usr/bin/env python3
"""Puts the Windows check together from finished release files; it changes none of them.
make.py FOLDER-OF-VERSION FOLDER-OF-VERSION-BEFORE OUT.zip"""
import hashlib, os, re, sys, zipfile
new, old, out = sys.argv[1:4]
here = os.path.dirname(os.path.abspath(__file__))
def version(folder): return next(m[1] for f in os.listdir(folder) if (m := re.match(r"softreed-(.+)-windows-x86_64-setup\.exe$", f)))
V, OLD = version(new), version(old); top = f"SoftReed-{V}-Windows-Check"
files = {}
for folder, name in ((new, f"softreed-{V}-windows-x86_64-setup.exe"), (new, f"softreed-{V}-windows-x86_64-portable.zip"), (old, f"softreed-{OLD}-windows-x86_64-setup.exe")):
    data = open(f"{folder}/{name}", "rb").read(); sha = hashlib.sha256(data).hexdigest()
    assert f"{sha}  {name}" in open(f"{folder}/SHA256SUMS.txt").read().replace(" *", "  "), name + " is not the released file"
    files["files/" + name] = data
files["files/SHA256SUMS.txt"] = "".join(f"{hashlib.sha256(d).hexdigest()}  {n[6:]}\n" for n, d in files.items()).encode()
for d, _, fs in os.walk(here):
    for f in fs:
        n = os.path.relpath(os.path.join(d, f), here).replace(os.sep, "/")
        if n == "make.py": continue
        t = open(os.path.join(d, f), encoding="utf-8").read().replace("VERSION", V).replace("OLDER", OLD)
        files[n] = (t.replace("\n", "\r\n") if f.endswith(".cmd") else t).encode()
with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
    for n in sorted(files):
        i = zipfile.ZipInfo(f"{top}/{n}", (2026, 12, 29, 12, 0, 0)); i.compress_type = zipfile.ZIP_DEFLATED; i.external_attr = 0o644 << 16
        z.writestr(i, files[n])
print(out, len(files), "files,", os.path.getsize(out) // 1024, "KB")
