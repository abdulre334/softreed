"""Tests the Windows installer: fresh, Path, removal, upgrade while the old one runs, and going back.

    python packaging/windows/test_setup.py setup.exe [older-reed.exe]

On Windows it uses this account for real: only for computers that are thrown away, like those of
GitHub. Elsewhere it uses Wine with a folder of its own, which proves less.
"""
import json, os, re, shutil, subprocess, sys, tempfile, time
S = os.path.abspath(sys.argv[1]); OLD = os.path.abspath(sys.argv[2]) if len(sys.argv) > 2 else None
WIN = os.name == "nt"
if WIN:
    if os.environ.get("CI") != "true":
        sys.exit("this changes the Path of your account and removes SoftReed; it is only for CI")
    P, W, env = "C:", [], dict(os.environ)
    user = os.path.basename(os.environ["USERPROFILE"]); home = os.environ["USERPROFILE"]
else:
    P = tempfile.mkdtemp(prefix="reed-wine-")
    W = [shutil.which("wine64") or "/usr/lib/wine/wine64"]
    env = {"PATH": "/usr/bin:/bin", "HOME": os.environ["HOME"], "WINEPREFIX": P, "WINEDEBUG": "-all", "LANG": "C.UTF-8", "LC_ALL": "C.UTF-8"}
    subprocess.run([*W, "wineboot", "-i"], env=env, capture_output=True)
    subprocess.run([*W, "winecfg", "-v", "win10"], env=env, capture_output=True)
    P += "/drive_c"
    user = [d for d in os.listdir(P + "/users") if d != "Public"][0]; home = f"{P}/users/{user}"
def w(*a): return subprocess.run([*W, *a], env=env, capture_output=True, text=True, errors="replace", timeout=300)
loc = home + "/AppData/Local"; I = loc + "/Programs/SoftReed"
def path():
    w("reg", "export", "HKCU\\Environment", "C:\\reed-env.reg", "/y")
    t = open(P + "/reed-env.reg", encoding="utf-16").read().replace("\\\n  ", "")
    m = re.search(r'^"Path"=(.*)$', t, re.M | re.I)
    if not m: return None
    v = m[1]
    if v.startswith("hex(2):"): return ("expand", bytes(int(x, 16) for x in v[7:].split(",")).decode("utf-16-le").rstrip("\0"))
    return ("sz", json.loads(v))
def setpath(v, kind):
    value = "hex(2):" + ",".join("%02x" % b for b in (v + "\0").encode("utf-16-le")) if kind == "expand" else json.dumps(v, ensure_ascii=False)
    open(P + "/reed-set.reg", "w", encoding="utf-16").write('Windows Registry Editor Version 5.00\n\n[HKEY_CURRENT_USER\\Environment]\n"Path"=' + value + "\n")
    w("reg", "import", "C:\\reed-set.reg")
bad = 0
def ok(c, what, more=""):
    global bad; bad += not c; print("ok   " if c else "FAIL ", what, more if not c else "", flush=True)
dir_ = f"C:\\users\\{user}\\AppData\\Local\\Programs\\SoftReed" if not WIN else os.path.join(os.environ["LOCALAPPDATA"], "Programs", "SoftReed")
exe = lambda *a: w(I + "/reed.exe", *a)
setup = lambda: w(S, "/S")
remove = lambda: w(I + "/uninstall.exe", "/S", f"_?={dir_}")
listed = lambda: w("reg", "query", "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\SoftReed").stdout
V = re.search(r'^version = "(.*)"', open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../Cargo.toml"), encoding="utf-8").read(), re.M)[1]
own = path()
if not WIN: assert own is None
r = setup(); ok(r.returncode == 0, "fresh installation", str(r))
ok(path() == (("expand", dir_) if own is None else (own[0], own[1].rstrip(";") + ";" + dir_)), "the folder is in the Path", str(path()))
ok(V in exe("version").stdout, "version")
# On a real Windows at 150% the picture covered letters, and the last lines of the last page were cut off.
here = os.path.dirname(os.path.abspath(__file__)); head = open(here + "/wizard.bmp", "rb").read(26); wide, high = (int.from_bytes(head[i:i + 4], "little") for i in (18, 22))
ok(wide / high <= 0.44, "the picture leaves the text free on every scaling", f"{wide} x {high}")
ok(re.search(r'FINISHPAGE_TEXT "(.*)"', open(here + "/setup.nsi", encoding="utf-8").read())[1].count("$\\r$\\n") <= 6, "the last page has room for its text")
ok(os.path.exists(I + "/docs/docs/install.html") and os.path.exists(I + "/docs/README.html"), "documents")
ok(V in listed() and "uninstall.exe" in listed(), "list of programs", listed())
# What a new terminal has.
env["PATH" if not WIN else "Path"] = env["PATH"] if not WIN else os.environ["Path"] + ";" + dir_
r = w("cmd", "/c", f"cd /d {home if WIN else 'C:/users/' + user} && reed new reedtest && cd reedtest && reed run && reed test".replace("/users/", "\\users\\"))
ok("Hello, world!" in r.stdout and "0 failed" in r.stdout, "new, run, test in a terminal", str(r))
r = exe("doctor"); print(r.stdout)
ok(r.returncode == 0 and "is the one that was installed" in r.stdout and "\\" + user + "\\" not in r.stdout, "doctor", r.stderr)
remove()
ok(not os.path.exists(I + "/reed.exe") and not os.path.exists(I + "/versions") and not os.path.exists(I + "/docs") and (path() or ("", ""))[1] == ("" if own is None else own[1].rstrip(";")), "removed", str(path()))
ok(os.path.exists(home + "/reedtest/src/main.reed"), "the project is still there"); shutil.rmtree(home + "/reedtest", ignore_errors=True)
# A long Path with foreign letters, names, and an entry that only begins like ours.
long = ";".join(f"%USERPROFILE%\\ä اردو\\{i}\\{'x' * 40}" for i in range(80))
for kind in ("expand", "sz"):
    for before in (long, long + ";", "C:\\a", f"C:\\a;{dir_}Other", f"C:\\a;{dir_.upper()}\\;C:\\b"):
        setpath(before, kind); setup(); p = path(); there = dir_.upper() + "\\;" in before
        want = before if there else before.rstrip(";") + ";" + dir_
        ok(p == (kind, want), f"Path kept: {kind}, {len(before)} letters", str(p)[-200:])
        setup(); ok(path() == p, "  twice changes nothing")
        remove(); p = path(); want = "C:\\a;C:\\b" if there else before.rstrip(";")
        ok(p == (kind, want), "  and taken out again", str(p)[-200:]); shutil.rmtree(I, ignore_errors=True)
if OLD:
    was = w(OLD, "version").stdout.split()[1]
    os.makedirs(I, exist_ok=True); shutil.copy(OLD, I + "/reed.exe"); ok(was in exe("version").stdout, was + " is there")
    run = subprocess.Popen([*W, I + "/reed.exe", "lsp"], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE); time.sleep(2)
    r = setup(); ok(r.returncode == 0 and V in exe("version").stdout, "upgrade while the old one runs", str(r)); run.kill()
    r = exe("upgrade", "--back"); ok("now " + was in r.stdout and was in exe("version").stdout, "back to " + was, str(r))
    ok(was in listed(), "the list of programs knows it", listed())
    setup(); ok(V in exe("version").stdout, "and forward again")
    ok(sorted(os.listdir(I + "/versions")) == sorted([was, V, "previous"]), "both versions are kept", str(os.listdir(I + "/versions")))
    remove(); shutil.rmtree(I, ignore_errors=True)
if own: setpath(own[1], own[0])
if not WIN: shutil.rmtree(os.path.dirname(P), ignore_errors=True)
print(bad, "failed"); sys.exit(bad > 0)
