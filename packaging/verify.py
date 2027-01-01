#!/usr/bin/env python3
"""Looks at finished release files without changing them: verify.py FOLDER"""
import hashlib, io, json, os, re, subprocess, sys, tarfile, zipfile
D = sys.argv[1]; bad = 0
def ok(good, what, more=""):
    global bad; bad += not good; print("ok   " if good else "FAIL ", what, "" if good else more)
names = sorted(os.listdir(D)); read = lambda n: open(f"{D}/{n}", "rb").read()
sums = dict(reversed(l.replace("*", "").split(maxsplit=1)) for l in read("SHA256SUMS.txt").decode().splitlines())
wrong = [n for n, s in sums.items() if n not in names or hashlib.sha256(read(n)).hexdigest() != s]
ok(not wrong, f"{len(sums)} sums fit", wrong)
extra = [n for n in names if n not in sums and n != "SHA256SUMS.txt"]; ok(not extra, "every file has a sum", extra)
SECRET = re.compile(rb"-----BEGIN [A-Z ]*PRIVATE KEY-----\s+[A-Za-z0-9+/]{40}|\bgh[pousr]_[A-Za-z0-9]{36}|\bsk-(?=[A-Za-z_-]*[0-9])[A-Za-z0-9_-]{32,}|\bAKIA[0-9A-Z]{16}\b|\bAIza[0-9A-Za-z_-]{35}")
NEVER = re.compile(r"(^|/)(\.env(\.(?!example$).*)?|.*\.(pem|key|pfx|p12|db|sqlite|log))(/|$)")
for n in names:
    inside = None
    if n.endswith((".zip", ".vsix")):
        z = zipfile.ZipFile(io.BytesIO(read(n))); ok(z.testzip() is None, n + " is whole"); inside = [(i.filename, z.read(i)) for i in z.infolist() if not i.is_dir()]
    elif n.endswith(".tar.gz"):
        t = tarfile.open(fileobj=io.BytesIO(read(n))); inside = [(m.name, t.extractfile(m).read()) for m in t if m.isfile()]; ok(True, n + " is whole")
        ok(all(not m.name.startswith("/") and ".." not in m.name.split("/") for m in t.getmembers()), "  stays in its folder")
    if inside is None: continue
    ok(inside, "  has files"); ok(not [f for f, _ in inside if NEVER.search(f)], "  no settings, keys, databases", [f for f, _ in inside if NEVER.search(f)])
    found = [f for f, d in inside if SECRET.search(d)]; ok(not found, "  nothing that looks like a key", found)
    if n.endswith(".vsix"):
        have = dict(inside); p = json.loads(have["extension/package.json"])
        ok("extension/" + p["main"].lstrip("./") in have or "extension/" + p["main"].lstrip("./") + ".js" in have, f"  extension {p['publisher']}.{p['name']} {p['version']} has its program")
for n in names:
    if n.endswith(".bundle"):
        r = subprocess.run(["git", "bundle", "list-heads", f"{D}/{n}"], capture_output=True, text=True); ok(r.returncode == 0 and "refs/heads/main" in r.stdout, n + " has main", r.stderr)
print(bad, "failed"); sys.exit(bad > 0)
