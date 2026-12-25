// Shared by web/build.rs and tests/web.rs through `include!`.
/// A number that changes when any source of the browser build changes (FNV-1a).
fn fingerprint(root: &std::path::Path) -> String {
    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|e| e == "rs" || e == "reed") {
                out.push(p);
            }
        }
    }
    let mut files = vec![];
    for d in ["src", "lib", "web/src"] {
        walk(&root.join(d), &mut files);
    }
    let mut named: Vec<(String, Vec<u8>)> = files
        .iter()
        .map(|f| (f.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"), std::fs::read(f).unwrap()))
        // These are only in the `reed` command.
        .filter(|(n, _)| !["src/main.rs", "src/page.rs", "src/doc.rs", "src/lsp.rs"].contains(&n.as_str()))
        .collect();
    named.sort();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for (name, text) in named {
        for b in name.bytes().chain(text.into_iter().filter(|b| *b != b'\r')) {
            h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    format!("softreed-sources-{h:016x}")
}
