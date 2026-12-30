"""Writes docs/internal/security-review/dependencies.md: every crate inside the program, its licence and its unsafe code.

    python tools/inventory.py

Counts `unsafe {`, `unsafe fn`, `unsafe impl`, `unsafe trait` and `unsafe extern` in the text of the
sources, without comments, tests and examples. A count is not a judgement: a binding to a system
has thousands, and one wrong line is enough.
"""
import json, pathlib, re, subprocess
root = pathlib.Path(__file__).resolve().parents[1]
m=json.loads(subprocess.run(["cargo","metadata","--format-version","1","--locked"],cwd=root,capture_output=True,text=True).stdout)
inside=set()
for t in ["x86_64-unknown-linux-gnu","x86_64-pc-windows-gnu","x86_64-pc-windows-msvc","aarch64-apple-darwin"]:
    for l in subprocess.run(["cargo","tree","-e","normal","--prefix","none","--target",t],cwd=root,capture_output=True,text=True).stdout.splitlines():
        if l.strip(): inside.add(tuple(l.split()[:2]))
direct={d['name'] for p in m['packages'] if p['name']=='softreed' for d in p['dependencies'] if d['kind'] is None}
rows=[]
for p in sorted(m['packages'],key=lambda p:p['name']):
    if (p['name'],'v'+p['version']) not in inside or p['source'] is None: continue
    d=pathlib.Path(p['manifest_path']).parent; n=lines=0
    for f in d.rglob('*.rs'):
        if any(x in f.relative_to(d).parts for x in ('tests','benches','examples')): continue
        t=re.sub(r'//[^\n]*','',f.read_text(errors='replace')); t=re.sub(r'/\*.*?\*/','',t,flags=re.S); lines+=t.count('\n'); n+=len(re.findall(r'\bunsafe\s*(?:\{|fn|impl|extern|trait)',t))
    c=sum(f.stat().st_size for f in d.rglob('*') if f.suffix in('.c','.h','.S','.s','.asm','.inl'))
    forbid=any('forbid(unsafe_code)' in f.read_text(errors='replace') for f in [d/'src/lib.rs'] if f.exists())
    rows.append((p['name'],p['version'],p['license'],p['name'] in direct,lines,n,c//1024,forbid))

out = f"""# Dependencies and unsafe code

Made by `tools/inventory.py` from `Cargo.lock`. {len(rows)} crates are inside the programs for Windows, Linux and macOS together; each program has fewer.

**The compiler, the machine and the server have no unsafe Rust.** `Cargo.toml` forbids it for `src/`. The small crate `meter/` counts memory; its four `unsafe` blocks hand a call on to the allocator of the system ([why](../adr/0035-limits-for-requests.md)). The small crate `web/` only denies it, because exporting function names for the browser needs the attribute `no_mangle`; it has no `unsafe` block.

{sum(r[5] > 0 for r in rows)} of the crates have unsafe code. The column counts places in the text, not mistakes. *C* is the size of C and assembly sources in the crate, not all of which is built.

| Crate | Version | Licence | Asked for by us | Unsafe places | C, KB |
|---|---|---|---|---:|---:|
"""
for name, version, licence, ours, lines, n, c, forbid in rows:
    out += f"| {name} | {version} | {licence} | {'yes' if ours else ''} | {n or ('0, forbidden' if forbid else 0)} | {c or ''} |\n"
(root / "docs/internal/security-review/dependencies.md").write_text(out, encoding="utf-8", newline="\n")
print(len(rows), "crates")
