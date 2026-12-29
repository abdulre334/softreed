"""Puts the files of a release together.

    python packaging/make.py path/to/reed.exe path/to/linux/reed out-folder

Needs: pip install markdown. The Linux program makes the pages and checks that it has the same version.
"""
import hashlib, pathlib, shutil, subprocess, sys, tarfile, tempfile, zipfile
import pages, vsix as extension
root = pathlib.Path(__file__).resolve().parents[1]
exe, reed, out = (pathlib.Path(a).resolve() for a in sys.argv[1:4])
# Made here from the sources, so that a release cannot carry an old one.
vsix = out / "softreed.vsix"
extension.make(vsix)
version = subprocess.run([reed, "version"], capture_output=True, text=True, check=True).stdout.split()[1]
# Only what Git knows: no databases, reports or finished pages of a test run.
known = subprocess.run(["git", "ls-files", "examples", "docs", "brand", "README.md", "CHANGELOG.md", "CONTRIBUTING.md", "SECURITY.md", "LICENSE-MIT", "LICENSE-APACHE", "THIRD-PARTY.txt"], cwd=root, capture_output=True, text=True, check=True).stdout.split("\n")

def folder(system, program):
    """Everything that a package for one system holds."""
    to = out / f"softreed-{version}-{system}"
    shutil.rmtree(to, ignore_errors=True)
    shutil.copytree(root / "packaging" / system, to)
    shutil.copy(program, to)
    start = to / "START-HERE.txt"
    start.write_text(start.read_text(encoding="utf-8").replace("VERSION", version), encoding="utf-8")
    shutil.copy(vsix, to / "softreed.vsix")
    for f in filter(None, known):
        (to / f).parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(root / f, to / f)
    pages.make(to, root)
    subprocess.run([reed, "playground"], cwd=to, check=True, stdout=subprocess.DEVNULL)
    for app in ("notes", "chat"):
        subprocess.run([reed, "build", "web/app.reed", "--allow-net=self", "--out=public/index.html"], cwd=to / "examples" / app, check=True, stdout=subprocess.DEVNULL)
    sums = "".join(f"{hashlib.sha256((to / f).read_bytes()).hexdigest()}  {f}\n" for f in (program.name, "softreed.vsix", "playground.html"))
    (to / "SHA256SUMS.txt").write_text(sums, newline="\n")
    return to

to = folder("windows", exe)
for f in ("install.cmd", "self-check.cmd"):
    # cmd.exe misreads jump labels in files with the line ends of Unix.
    (to / f).write_bytes((to / f).read_bytes().replace(b"\r\n", b"\n").replace(b"\n", b"\r\n"))
shutil.copytree(root / "tests/reed/std", to / "self-check/library")
shutil.copy(root / "brand/file-icon.ico", to)
with zipfile.ZipFile(out / "softreed-windows.zip", "w", zipfile.ZIP_DEFLATED) as z:
    for f in sorted(to.rglob("*")):
        if f.is_file():
            z.write(f, f"{to.name}/{f.relative_to(to).as_posix()}")

to = folder("linux", reed)
with tarfile.open(out / "softreed-linux.tar.gz", "w:gz") as t:
    t.add(to, to.name, filter=lambda i: i.replace(uid=0, gid=0, uname="", gname="", deep=False))
# With the whole history, and without the address it was copied from.
with tempfile.TemporaryDirectory() as t:
    copy = pathlib.Path(t) / f"softreed-{version}"
    subprocess.run(["git", "clone", "--quiet", "--no-hardlinks", str(root), str(copy)], check=True)
    subprocess.run(["git", "remote", "remove", "origin"], cwd=copy, check=True)
    (out / "softreed-source.zip").unlink(missing_ok=True)
    shutil.make_archive(str(out / "softreed-source"), "zip", t)
files = ["softreed.vsix", "softreed-windows.zip", "softreed-linux.tar.gz", "softreed-source.zip"]
(out / "SHA256SUMS.txt").write_text("".join(f"{hashlib.sha256((out / f).read_bytes()).hexdigest()}  {f}\n" for f in files), newline="\n")
print(version, "made")
