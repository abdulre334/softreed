//! Packages from Git. `reed fetch` and `reed add` are the only commands that download, and
//! nothing from a package ever runs while it is installed: files are read straight out of
//! the Git objects, without checkout, hooks, filters, links or submodules.
//!
//! A package is named by its full commit. `reed.lock` keeps a SHA-256 of its files, and every
//! compile compares it, so neither the server nor the copy on the disk can change unnoticed.
use crate::driver::{parse_manifest, read_source, Manifest, Source};
use crate::EXT;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const LOCK: &str = "reed.lock";
const MAX_FILES: usize = 10_000;
const MAX_SIZE: usize = 50 << 20;

pub fn folder(project: &Path, rev: &str) -> PathBuf {
    project.join(".reed").join("packages").join(rev)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Locked {
    pub rev: String,
    pub hash: String,
    pub url: String,
}

pub fn read_lock(project: &Path) -> Result<Vec<Locked>, String> {
    let file = project.join(LOCK);
    if !file.is_file() {
        return Ok(vec![]);
    }
    let mut out = vec![];
    for (i, l) in read_source(&file)?.lines().enumerate() {
        let l = l.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let p: Vec<&str> = l.splitn(3, ' ').collect();
        let [rev, hash, url] = p[..] else { return Err(format!("{LOCK} line {} is damaged; delete the file and run `reed fetch`", i + 1)) };
        out.push(Locked { rev: rev.into(), hash: hash.into(), url: url.into() });
    }
    Ok(out)
}

fn write_lock(project: &Path, all: &[Locked]) -> Result<(), String> {
    let mut all = all.to_vec();
    all.sort_by(|a, b| (&a.url, &a.rev).cmp(&(&b.url, &b.rev)));
    let mut text = String::from("# Made by `reed fetch`. Keep it with your project, so that everybody gets the same packages.\n");
    text += "# commit, SHA-256 of the files, address\n";
    for l in all {
        text += &format!("{} {} {}\n", l.rev, l.hash, l.url);
    }
    std::fs::write(project.join(LOCK), text).map_err(|e| format!("cannot write `{LOCK}`: {e}"))
}

/// One hash for all files: names and lengths are part of it, so files cannot be shifted
/// into each other.
fn hash(files: &[(String, Vec<u8>)]) -> String {
    let mut h = Sha256::new();
    let mut sorted: Vec<&(String, Vec<u8>)> = files.iter().collect();
    sorted.sort();
    for (name, data) in sorted {
        for part in [name.as_bytes(), data] {
            h.update((part.len() as u64).to_le_bytes());
            h.update(part);
        }
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn files_in(dir: &Path, name: &str, out: &mut Vec<(String, Vec<u8>)>) -> std::io::Result<()> {
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        let own = format!("{name}{}", e.file_name().to_string_lossy());
        if e.file_type()?.is_dir() {
            files_in(&e.path(), &format!("{own}/"), out)?;
        } else {
            out.push((own, std::fs::read(e.path())?));
        }
        if out.len() > MAX_FILES {
            break;
        }
    }
    Ok(())
}

/// The folder of a package that was fetched before, checked against `reed.lock`.
pub fn find(project: &Path, name: &str, url: &str, rev: &str) -> Result<PathBuf, String> {
    let dir = folder(project, rev);
    let lock = read_lock(project)?;
    let Some(l) = lock.iter().find(|l| l.rev == rev && l.url == url).filter(|_| dir.is_dir()) else {
        return Err(format!("the package `{name}` is not downloaded yet; run `reed fetch`"));
    };
    let mut files = vec![];
    files_in(&dir, "", &mut files).map_err(|e| format!("cannot read `{}`: {e}", dir.display()))?;
    if hash(&files) != l.hash {
        return Err(format!(
            "the files of the package `{name}` are not the ones in {LOCK}; if you did not change them, delete `{}` and run `reed fetch`",
            dir.display()
        ));
    }
    Ok(dir)
}

pub fn is_rev(s: &str) -> bool {
    matches!(s.len(), 40 | 64) && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Why an address is not one that we give to Git; some kinds would start other programs.
pub fn bad_address(url: &str) -> Option<&'static str> {
    let good = ["https://", "ssh://", "git@", "file://"].iter().any(|p| url.starts_with(p));
    if !good {
        return Some("an address starts with https://, ssh:// or git@");
    }
    let odd = url.bytes().any(|b| b <= b' ' || b == 127 || b"\"'`\\;|<>$".contains(&b)) || url.contains("://-") || url.starts_with("git@-");
    odd.then_some("this address has a character that is not allowed")
}

fn git(dir: Option<&Path>, args: &[&str]) -> Result<Vec<u8>, String> {
    let mut c = Command::new("git");
    if let Some(d) = dir {
        c.arg("-C").arg(d);
    }
    // Only these ways to reach a server, and never a question on the terminal.
    c.args(["-c", "protocol.allow=never", "-c", "protocol.https.allow=always", "-c", "protocol.ssh.allow=always"]);
    c.args(["-c", "protocol.file.allow=always", "-c", "core.hooksPath=/dev/null"]);
    c.args(args).env("GIT_TERMINAL_PROMPT", "0").stdin(Stdio::null());
    let o = c.output().map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => "packages from the internet need the program `git`; get it from https://git-scm.com".into(),
        _ => format!("cannot start git: {e}"),
    })?;
    if o.status.success() {
        Ok(o.stdout)
    } else {
        let text = String::from_utf8_lossy(&o.stderr);
        let why: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
        Err(why.last().map_or("git failed".into(), |l| l.trim_start_matches("fatal: ").to_string()))
    }
}

/// What a name such as `v1.2`, or nothing, means at this address right now.
pub fn resolve(url: &str, name: Option<&str>) -> Result<String, String> {
    if let Some(n) = name.filter(|n| is_rev(n)) {
        return Ok(n.into());
    }
    let out = git(None, &["ls-remote", "--", url]).map_err(|e| format!("cannot reach {url}: {e}"))?;
    let out = String::from_utf8_lossy(&out).into_owned();
    let look = |want: &str| out.lines().find_map(|l| l.split_once('\t').filter(|x| x.1 == want).map(|x| x.0.to_string()));
    let found = match name {
        None => look("HEAD"),
        Some(n) => {
            look(&format!("refs/tags/{n}^{{}}")).or_else(|| look(&format!("refs/tags/{n}"))).or_else(|| look(&format!("refs/heads/{n}")))
        }
    };
    found.filter(|r| is_rev(r)).ok_or_else(|| match name {
        Some(n) => format!("{url} has no tag or branch `{n}`"),
        None => format!("{url} has no commits"),
    })
}

/// Names that every system can store and that stay inside their folder.
fn safe(name: &str) -> bool {
    name.len() < 200
        && name.split('/').all(|p| {
            let stem = p.split('.').next().unwrap_or("").to_ascii_lowercase();
            !p.is_empty()
                && !p.starts_with('.')
                && !p.ends_with(['.', ' '])
                && !p.chars().any(|c| c.is_control() || "\\:*?\"<>|".contains(c))
                && !["con", "prn", "aux", "nul"].contains(&stem.as_str())
        })
}

fn wanted(name: &str) -> bool {
    let licence = !name.contains('/') && ["LICENSE", "LICENCE", "COPYING", "NOTICE"].iter().any(|l| name.to_uppercase().starts_with(l));
    name == "reed.toml" || licence || name.starts_with("src/") && name.ends_with(&format!(".{EXT}"))
}

/// Downloads one commit and gives back the files that matter.
fn download(url: &str, rev: &str) -> Result<Vec<(String, Vec<u8>)>, String> {
    let temp = std::env::temp_dir().join(format!("reed-fetch-{}-{rev}", std::process::id()));
    std::fs::remove_dir_all(&temp).ok();
    std::fs::create_dir_all(&temp).map_err(|e| format!("cannot create `{}`: {e}", temp.display()))?;
    let work = || {
        git(Some(&temp), &["init", "--bare", "--quiet"])?;
        // Some servers refuse a bare commit number; then everything is needed.
        git(Some(&temp), &["fetch", "--quiet", "--depth", "1", "--no-tags", "--", url, rev])
            .or_else(|_| git(Some(&temp), &["fetch", "--quiet", "--tags", "--", url, "+refs/heads/*:refs/heads/*"]))
            .map_err(|e| format!("cannot download {url}: {e}"))?;
        let list = git(Some(&temp), &["ls-tree", "-r", "-l", "-z", rev]).map_err(|_| format!("{url} has no commit {rev}"))?;
        let (mut files, mut size) = (vec![], 0);
        for e in list.split(|b| *b == 0).filter(|e| !e.is_empty()) {
            let e = std::str::from_utf8(e).map_err(|_| "a file name in the package is not UTF-8 text".to_string())?;
            let Some((head, name)) = e.split_once('\t') else { continue };
            let head: Vec<&str> = head.split_whitespace().collect();
            // Ordinary files only: no links, no other repositories.
            if !(head[0].starts_with("100") && wanted(name)) {
                continue;
            }
            if !safe(name) {
                return Err(format!("the package has a file with a name that is not allowed: {name:?}"));
            }
            size += head.get(3).and_then(|n| n.parse::<usize>().ok()).unwrap_or(0);
            if files.len() >= MAX_FILES || size > MAX_SIZE {
                return Err(format!("the package is too large (more than {MAX_FILES} files or {} MB)", MAX_SIZE >> 20));
            }
            files.push((name.to_string(), git(Some(&temp), &["cat-file", "blob", head[2]])?));
        }
        Ok(files)
    };
    let r = work();
    std::fs::remove_dir_all(&temp).ok();
    r
}

fn install(project: &Path, rev: &str, files: &[(String, Vec<u8>)]) -> Result<(), String> {
    let (dir, part) = (folder(project, rev), folder(project, &format!("{rev}.part")));
    let work = || -> std::io::Result<()> {
        std::fs::remove_dir_all(&part).ok();
        for (name, data) in files {
            let to = part.join(name);
            std::fs::create_dir_all(to.parent().unwrap_or(&part))?;
            std::fs::write(to, data)?;
        }
        // Only a complete package gets its final name.
        std::fs::remove_dir_all(&dir).ok();
        std::fs::rename(&part, &dir)
    };
    work().map_err(|e| format!("cannot write `{}`: {e}", dir.display()))
}

/// Gets every package that the project needs, also through other packages.
/// Returns what was downloaded.
pub fn fetch(project: &Path) -> Result<Vec<String>, String> {
    let old = read_lock(project)?;
    let (mut lock, mut news): (Vec<Locked>, Vec<String>) = (vec![], vec![]);
    let mut todo: Vec<(PathBuf, usize)> = vec![(project.to_path_buf(), 0)];
    while let Some((dir, depth)) = todo.pop() {
        if depth > 16 {
            return Err(format!("packages use each other in a circle: {}", dir.display()));
        }
        let m = parse_manifest(&read_source(&dir.join("reed.toml"))?).map_err(|e| format!("{}: {e}", dir.display()))?;
        for (name, from) in &m.dependencies {
            match from {
                Source::Folder(f) => todo.push((dir.join(f), depth + 1)),
                Source::Git { url, rev } => {
                    if lock.iter().any(|l| l.rev == *rev && l.url == *url) {
                        continue;
                    }
                    let known = old.iter().find(|l| l.rev == *rev && l.url == *url);
                    let to = folder(project, rev);
                    let good = known.is_some() && find(project, name, url, rev).is_ok();
                    if !good {
                        let files = download(url, rev).map_err(|e| format!("package `{name}`: {e}"))?;
                        if !files.iter().any(|f| f.0 == "reed.toml") {
                            return Err(format!("package `{name}`: {url} is not a SoftReed package; it has no reed.toml"));
                        }
                        let h = hash(&files);
                        if known.is_some_and(|l| l.hash != h) {
                            return Err(format!(
                                "package `{name}`: the files of {url} are not the ones in {LOCK}. Somebody changed them, or the lock file"
                            ));
                        }
                        install(project, rev, &files)?;
                        lock.push(Locked { rev: rev.clone(), hash: h, url: url.clone() });
                        news.push(format!("{name}  {url}  {}", &rev[..12]));
                    } else if let Some(l) = known {
                        lock.push(l.clone());
                    }
                    todo.push((to, depth + 1));
                }
            }
        }
    }
    if lock.is_empty() && old.is_empty() {
        return Ok(news);
    }
    write_lock(project, &lock)?;
    Ok(news)
}

/// The manifest with one dependency added, changed (`Some`) or removed (`None`).
/// Everything else stays as it was written.
pub fn edit(text: &str, name: &str, to: Option<&str>) -> String {
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    let start = lines.iter().position(|l| l.trim() == "[dependencies]");
    let same = |l: &String| l.split_once('=').is_some_and(|(k, _)| k.trim() == name);
    let old = start.and_then(|s| lines[s..].iter().position(same).map(|i| s + i));
    match (old, to, start) {
        (Some(i), Some(t), _) => lines[i] = format!("{name} = {t}"),
        (Some(i), None, _) => _ = lines.remove(i),
        (None, None, _) => {}
        (None, Some(t), Some(_)) => {
            while lines.last().is_some_and(|l| l.trim().is_empty()) {
                lines.pop();
            }
            lines.push(format!("{name} = {t}"));
        }
        (None, Some(t), None) => lines.extend([String::new(), "[dependencies]".into(), format!("{name} = {t}")]),
    }
    lines.join(nl) + nl
}

/// `https://x/reed-shapes.git` is called `shapes`.
pub fn name_from(address: &str) -> String {
    let last = address.trim_end_matches(['/', '\\']).rsplit(['/', '\\', ':']).next().unwrap_or("");
    let last = last.trim_end_matches(".git").to_ascii_lowercase();
    let last = last.strip_prefix("reed-").unwrap_or(&last);
    last.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect()
}

/// Does `m` name this package already?
pub fn has(m: &Manifest, name: &str) -> bool {
    m.dependencies.iter().any(|d| d.0 == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_addresses() {
        assert_eq!(name_from("https://example.com/x/reed-color-tools.git"), "color_tools");
        assert_eq!(name_from("git@example.com:x/Shapes/"), "shapes");
        assert_eq!(bad_address("https://example.com/x"), None);
        for bad in ["ext::sh -c x", "http://example.com/x", "--upload-pack=x", "https://-x", "https://a b", "/tmp/x", "https://x/`id`"] {
            assert!(bad_address(bad).is_some(), "{bad}");
        }
        assert!(safe("src/a.reed") && wanted("src/a/b.reed") && wanted("LICENSE-MIT") && !wanted("src/x.sh") && !wanted("build.rs"));
        for bad in ["src/../x.reed", "src//x.reed", "src/a:b.reed", "src/aux.reed", "src/.x.reed", "src/a\\b.reed"] {
            assert!(!safe(bad), "{bad}");
        }
        assert!(is_rev(&"a".repeat(40)) && !is_rev("main") && !is_rev(&"A".repeat(40)));
    }

    #[test]
    fn the_manifest_keeps_its_form() {
        let t = "name = \"a\"\r\n# note\r\n";
        let one = edit(t, "x", Some("\"../x\""));
        assert_eq!(one, "name = \"a\"\r\n# note\r\n\r\n[dependencies]\r\nx = \"../x\"\r\n");
        let two = edit(&one, "x", Some("\"../y\""));
        assert!(two.contains("x = \"../y\"") && !two.contains("../x"));
        assert_eq!(edit(&two, "x", None), "name = \"a\"\r\n# note\r\n\r\n[dependencies]\r\n");
        // `name` above the section is no package.
        assert!(edit(t, "name", None).contains("name = \"a\""));
    }

    #[test]
    fn a_hash_covers_names_and_borders() {
        let f = |n: &str, d: &str| (n.to_string(), d.as_bytes().to_vec());
        assert_ne!(hash(&[f("a", "bc")]), hash(&[f("ab", "c")]));
        assert_ne!(hash(&[f("a", "b"), f("c", "d")]), hash(&[f("a", "bcd")]));
        assert_eq!(hash(&[f("a", "b"), f("c", "d")]), hash(&[f("c", "d"), f("a", "b")]));
    }
}
