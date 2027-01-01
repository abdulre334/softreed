"""Puts all files of a release together.

    python packaging/make.py OUT windows-x86_64=reed.exe linux-x86_64=reed [linux-aarch64=reed] [macos-aarch64=reed]

Needs: pip install markdown; makensis for the Windows installer, dpkg-deb and rpmbuild for the
Linux packages. What is missing on this computer is left out and named at the end.
Needs the program for this computer among them: it makes the pages. Same input, same output,
except for the installer and the .rpm, which contain a time.
"""
import gzip, hashlib, io, os, pathlib, platform, re, shutil, subprocess, sys, tarfile, tempfile, zipfile
import pages
root = pathlib.Path(__file__).resolve().parents[1]
out = pathlib.Path(sys.argv[1]).resolve()
programs = {k: pathlib.Path(v).resolve() for k, v in (a.split("=", 1) for a in sys.argv[2:])}
here = {"Linux": "linux", "Windows": "windows", "Darwin": "macos"}[platform.system()] + "-" + {"AMD64": "x86_64", "arm64": "aarch64"}.get(platform.machine(), platform.machine())
reed = programs[here]
run = lambda *a, **k: subprocess.run([str(x) for x in a], check=True, **k)
version = run(reed, "version", capture_output=True, text=True).stdout.split()[1]
numbers = re.match(r"[\d.]+", version)[0] + "." + (re.search(r"\d+$", version)[0] if "-" in version else "65535")
stamp = int(run("git", "log", "-1", "--format=%ct", cwd=root, capture_output=True, text=True).stdout)
os.environ["SOURCE_DATE_EPOCH"] = str(stamp)
declared = re.search(r'^version = "(.*)"', (root / "Cargo.toml").read_text("utf-8"), re.M)[1]
if declared != version:
    sys.exit(f"the program is {version}, but Cargo.toml says {declared}")
if run("git", "status", "--porcelain", cwd=root, capture_output=True, text=True).stdout.strip():
    sys.exit("commit your changes first: a release is made from what Git knows")
for p in programs.values():
    # Each program carries its version, so an old one is noticed also if it cannot run here.
    if f"This program is SoftReed {version}, made for its packages.".encode() not in p.read_bytes():
        sys.exit(f"{p} is not {version}")
work = pathlib.Path(tempfile.mkdtemp(prefix="reed-release-"))
out.mkdir(parents=True, exist_ok=True)
made, missing = [], []
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
channel = "preview" if "-" in version else "stable"
base = f"softreed-{version}"

def releases(to, items):
    """The list that `reed upgrade` reads: system -> file next to it."""
    lines = [f"{channel} {version} {system} {sha(to / name)} {name}" for system, name in items.items()]
    (to / "releases.txt").write_text("softreed-releases 1\n" + "\n".join(lines) + "\n", newline="\n")

def finished(name):
    made.append(name)
    print("made", name, f"{(out / name).stat().st_size / 1e6:.1f} MB")

# ---- what every package has ----
# Only what Git knows: no databases, reports or finished pages of a test run.
common = work / "common"
names = ["examples", "docs", "brand", "README.md", "CHANGELOG.md", "CONTRIBUTING.md", "SECURITY.md", "LICENSE-MIT", "LICENSE-APACHE", "THIRD-PARTY.txt"]
# The reports about the time before the first version are for the project, not for users.
for f in filter(None, run("git", "ls-files", *names, ":!docs/internal", cwd=root, capture_output=True, text=True).stdout.split("\n")):
    (common / f).parent.mkdir(parents=True, exist_ok=True)
    shutil.copy(root / f, common / f)
pages.make(common, root)
run(reed, "playground", cwd=common, stdout=subprocess.DEVNULL)
for app in ("notes", "chat"):
    run(reed, "build", "web/app.reed", "--allow-net=self", "--out=public/index.html", cwd=common / "examples" / app, stdout=subprocess.DEVNULL)
# From the program itself, so that a release cannot carry an old one.
run(reed, "vscode", f"--out={common / 'softreed.vsix'}", stdout=subprocess.DEVNULL)

def private(to):
    """Stops the release if something private lies in a package."""
    for f in to.rglob("*"):
        if f.name.startswith(".env") and f.name != ".env.example" or f.suffix in (".db", ".sqlite", ".pem", ".key", ".pfx", ".log"):
            sys.exit(f"{f.relative_to(to)} does not belong into a release")
        # Not in the middle of Base64, where such letters stand by chance.
        if f.is_file() and re.search(rb"(?<![A-Za-z0-9+/])(gsk_[A-Za-z0-9]{30}|sk-[A-Za-z0-9_-]{30}|ghp_[A-Za-z0-9]{30}|AKIA[A-Z0-9]{16}(?![A-Za-z0-9+/])|-----BEGIN [A-Z ]*PRIVATE KEY-----\n)", f.read_bytes()):
            sys.exit(f"{f.relative_to(to)} contains something like a key")
private(common)

def folder(system, extra):
    """An unpacked package for one system."""
    to = work / f"{base}-{system}"
    shutil.copytree(common, to)
    shutil.copytree(root / "packaging" / extra, to, dirs_exist_ok=True, ignore=shutil.ignore_patterns("*.nsi", "*.bmp", "*.spec", "__pycache__", "test_*", "build.sh"))
    program = "reed.exe" if system.startswith("windows") else "reed"
    shutil.copy(programs[system], to / program)
    start = to / "START-HERE.txt"
    start.write_text(start.read_text(encoding="utf-8").replace("VERSION", version), encoding="utf-8")
    (to / "SHA256SUMS.txt").write_text("".join(f"{sha(to / f)}  {f}\n" for f in (program, "softreed.vsix", "playground.html")), newline="\n")
    releases(to, {system: program})
    return to

def clean(info):
    info.uid = info.gid = 0
    info.uname = info.gname = ""
    info.mtime = stamp
    info.mode = 0o755 if info.isdir() or info.mode & 0o100 else 0o644
    return info

def tar(name, to):
    raw = io.BytesIO()
    with tarfile.open(fileobj=raw, mode="w") as t:
        for f in [to, *sorted(to.rglob("*"))]:
            t.add(f, f"{to.name}/{f.relative_to(to)}".rstrip("/."), recursive=False, filter=clean)
    with open(out / name, "wb") as f, gzip.GzipFile(filename="", fileobj=f, mode="wb", mtime=stamp) as z:
        z.write(raw.getvalue())
    finished(name)

def zipped(name, to):
    with zipfile.ZipFile(out / name, "w", zipfile.ZIP_DEFLATED) as z:
        for f in sorted(to.rglob("*")):
            if f.is_file():
                z.writestr(zipfile.ZipInfo(f"{to.name}/{f.relative_to(to).as_posix()}", (2026, 1, 1, 0, 0, 0)), f.read_bytes(), zipfile.ZIP_DEFLATED)
    finished(name)

for system, program in programs.items():
    if system.startswith("windows"):
        to = folder(system, "windows")
        for f in ("install.cmd", "self-check.cmd"):
            # cmd.exe misreads jump labels in files with the line ends of Unix.
            (to / f).write_bytes((to / f).read_bytes().replace(b"\r\n", b"\n").replace(b"\n", b"\r\n"))
        shutil.copytree(root / "tests/reed/std", to / "self-check/library")
        shutil.copy(root / "brand/file-icon.ico", to)
        zipped(f"{base}-{system}-portable.zip", to)
        if shutil.which("makensis"):
            files = work / "setup"
            files.mkdir()
            for f in ("reed.exe", "releases.txt"):
                shutil.copy(to / f, files)
            # The documents and what they link to; projects are made with `reed new`.
            shutil.copytree(common, files / "offline", ignore=shutil.ignore_patterns("softreed.vsix"))
            name = f"{base}-{system}-setup.exe"
            run("makensis", "-V2", f"-DVERSION={version}", f"-DNUMBERS={numbers}", f"-DFILES={files}", f"-DOUT={out / name}", root / "packaging/windows/setup.nsi")
            finished(name)
        else:
            missing.append("the Windows installer (makensis)")
    elif system.startswith("linux"):
        to = folder(system, "linux")
        shutil.copytree(root / "packaging/windows/self-check", to / "self-check")
        shutil.copytree(root / "tests/reed/std", to / "self-check/library")
        tar(f"{base}-{system}.tar.gz", to)
        arch = system.split("-")[1]
        tree = work / f"tree-{arch}"
        (tree / "usr/bin").mkdir(parents=True)
        shutil.copy(program, tree / "usr/bin/reed")
        (tree / "usr/bin/reed").chmod(0o755)
        shutil.copytree(common, tree / "usr/share/doc/softreed")
        shutil.copy(root / "LICENSE-MIT", tree / "usr/share/doc/softreed/copyright")
        for p in [tree, *tree.rglob("*")]:
            if p.is_dir() or p.name != "reed":
                p.chmod(0o755 if p.is_dir() else 0o644)
            os.utime(p, (stamp, stamp))
        # `~` sorts a candidate before the finished version.
        later = version.replace("-", "~")
        if shutil.which("rpmbuild"):
            top = work / f"rpm-{arch}"
            run("rpmbuild", "-bb", "--quiet", f"--target={arch}", f"--define=_topdir {top}", f"--define=ver {later}", f"--define=tree {tree}", root / "packaging/linux/softreed.spec")
            for f in top.rglob("*.rpm"):
                shutil.copy(f, out / f"{base}-{system}.rpm")
                finished(f"{base}-{system}.rpm")
        else:
            missing.append("the .rpm package (rpmbuild)")
        if shutil.which("dpkg-deb"):
            debian = {"x86_64": "amd64", "aarch64": "arm64"}[arch]
            size = sum(f.stat().st_size for f in tree.rglob("*") if f.is_file()) // 1024
            (tree / "DEBIAN").mkdir()
            (tree / "DEBIAN/control").write_text(f"""Package: softreed
Version: {later}
Architecture: {debian}
Maintainer: ARSoft Labs <noreply@localhost>
Installed-Size: {size}
Depends: libc6 (>= 2.28)
Recommends: ca-certificates, git
Section: devel
Priority: optional
Description: programming language for programs, web apps and services
 SoftReed is statically typed and memory-safe. The program reed runs, checks,
 tests, formats, documents and debugs code, makes pages for the browser, and
 serves web services with a database. This is an early version.
""")
            name = f"{base}-{system}.deb"
            run("dpkg-deb", "--root-owner-group", "-Zxz", "--build", tree, out / name, stdout=subprocess.DEVNULL)
            finished(name)
        else:
            missing.append("the .deb package (dpkg-deb)")
    else:
        to = folder(system, "macos")
        shutil.copytree(root / "packaging/windows/self-check", to / "self-check")
        shutil.copytree(root / "tests/reed/std", to / "self-check/library")
        tar(f"{base}-{system}.tar.gz", to)

# ---- for everybody ----
shutil.copy(common / "softreed.vsix", out / f"{base}-vscode.vsix")
finished(f"{base}-vscode.vsix")
# The programs with one list: put this folder on a server or a stick, and `reed upgrade` finds it.
up = work / f"{base}-upgrade"
up.mkdir()
items = {s: f"reed-{version}-{s}" + (".exe" if s.startswith("windows") else "") for s in programs}
for s, n in items.items():
    shutil.copy(programs[s], up / n)
releases(up, items)
zipped(f"{base}-upgrade.zip", up)
# The sources with the whole history, and without the address they were copied from.
copy = work / "source" / base
run("git", "clone", "--quiet", "--no-hardlinks", root, copy)
run("git", "remote", "remove", "origin", cwd=copy)
if run("git", "rev-list", "HEAD", "--count", cwd=copy, capture_output=True, text=True).stdout != run("git", "rev-list", "HEAD", "--count", cwd=root, capture_output=True, text=True).stdout:
    sys.exit("the copy of the sources does not have the whole history")
(out / f"{base}-source.zip").unlink(missing_ok=True)
shutil.make_archive(str(out / f"{base}-source"), "zip", copy.parent)
finished(f"{base}-source.zip")
run("git", "bundle", "create", "--quiet", out / f"{base}-history.bundle", "--all", cwd=root)
finished(f"{base}-history.bundle")
for f in ("CHANGELOG.md", "THIRD-PARTY.txt"):
    shutil.copy(root / f, out)
    made.append(f)
(out / "SHA256SUMS.txt").write_text("".join(f"{sha(out / f)}  {f}\n" for f in sorted(made)), newline="\n")
shutil.rmtree(work)
print(version, "is complete" if not missing else "is missing: " + "; ".join(missing))
