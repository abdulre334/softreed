//! Packages from Git. `reed fetch` and `reed add` are the only commands that download, and
//! nothing from a package ever runs while it is installed: files are read straight out of
//! the Git objects, without checkout, hooks, filters, links or submodules.
//!
//! A package is named by its full commit. `reed.lock` keeps a SHA-256 of its files, and every
//! compile compares it, so neither the server nor the copy on the disk can change unnoticed.
//!
//! If several packages need versions of one line (1.x) of another, the newest of the versions
//! that they name is used for all. Never a newer one: what is built depends only on files of
//! the project, not on the day.
use crate::driver::{parse_manifest, read_source, Manifest, Source, Version};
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
    pub version: Option<Version>,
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
        let p: Vec<&str> = l.split(' ').collect();
        let version = p.get(3).map(|v| Version::read(v));
        let ([rev, hash, url] | [rev, hash, url, _], Some(Some(_)) | None) = (&p[..], version) else {
            return Err(format!("{LOCK} line {} is damaged; delete the file and run `reed fetch`", i + 1));
        };
        out.push(Locked { rev: rev.to_string(), hash: hash.to_string(), url: url.to_string(), version: version.flatten() });
    }
    Ok(out)
}

fn write_lock(project: &Path, all: &[Locked]) -> Result<(), String> {
    let mut all = all.to_vec();
    all.sort_by(|a, b| (&a.url, &a.rev).cmp(&(&b.url, &b.rev)));
    let mut text = String::from("# Made by `reed fetch`. Keep it with your project, so that everybody gets the same packages.\n");
    text += "# commit, SHA-256 of the files, address, version\n";
    for l in all {
        text += &format!("{} {} {}{}\n", l.rev, l.hash, l.url, l.version.map_or(String::new(), |v| format!(" {v}")));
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

/// May this package stand in for the one that is asked for?
fn fits(l: &Locked, url: &str, rev: &str, version: Option<Version>) -> bool {
    l.url == url
        && match (l.version, version) {
            (Some(have), Some(want)) => have.line() == want.line() && have >= want,
            _ => l.rev == rev,
        }
}

/// The folder of a package that was fetched before, checked against `reed.lock`.
pub fn find(project: &Path, name: &str, url: &str, rev: &str, version: Option<Version>) -> Result<PathBuf, String> {
    let lock = read_lock(project)?;
    let Some(l) = lock.iter().find(|l| fits(l, url, rev, version)) else {
        return Err(format!("the package `{name}` is not downloaded yet; run `reed fetch`"));
    };
    let dir = folder(project, &l.rev);
    if !dir.is_dir() {
        return Err(format!("the package `{name}` is not downloaded yet; run `reed fetch`"));
    }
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

/// Tags and branches of an address, with the commits that they mean right now.
fn names(url: &str) -> Result<Vec<(String, String)>, String> {
    let out = git(None, &["ls-remote", "--", url]).map_err(|e| format!("cannot reach {url}: {e}"))?;
    let out = String::from_utf8_lossy(&out).into_owned();
    Ok(out.lines().filter_map(|l| l.split_once('\t')).filter(|x| is_rev(x.0)).map(|x| (x.1.into(), x.0.into())).collect())
}

/// Tags like `v1.4.0` or `1.4.0`, oldest first.
fn versions(names: &[(String, String)]) -> Vec<(Version, String)> {
    let mut out: Vec<(Version, String)> = vec![];
    for (name, rev) in names {
        let Some(tag) = name.strip_prefix("refs/tags/") else { continue };
        // Git lists a tag with a message twice; the line with `^{}` has the commit.
        let real = tag.strip_suffix("^{}");
        let tag = real.unwrap_or(tag);
        let Some(v) = Version::read(tag.strip_prefix('v').unwrap_or(tag)) else { continue };
        match out.iter_mut().find(|o| o.0 == v) {
            Some(o) if real.is_some() => o.1.clone_from(rev),
            Some(_) => {}
            None => out.push((v, rev.clone())),
        }
    }
    out.sort();
    out
}

/// Finds a commit: for `1.4.0`, `1.4` or `1` the newest version that starts so, else a tag, a
/// branch or a full commit. Without a name the newest version, or the newest state if there are none.
pub fn resolve(url: &str, name: Option<&str>) -> Result<(String, Option<Version>), String> {
    if let Some(n) = name.filter(|n| is_rev(n)) {
        return Ok((n.into(), None));
    }
    let names = names(url)?;
    let versions = versions(&names);
    let look = |want: &str| names.iter().find(|n| n.0 == want).map(|n| (n.1.clone(), versions.iter().find(|v| v.1 == n.1).map(|v| v.0)));
    let newest = |start: &str| {
        let fits = |v: &&(Version, String)| start.is_empty() || format!("{}.", v.0).starts_with(&format!("{start}."));
        versions.iter().rev().find(fits).map(|(v, rev)| (rev.clone(), Some(*v)))
    };
    let found = match name {
        None => newest("").or_else(|| look("HEAD")),
        Some(n) => {
            let number = n.strip_prefix('v').unwrap_or(n);
            let exact = Version::read(number).is_some();
            let tag = || look(&format!("refs/tags/{n}^{{}}")).or_else(|| look(&format!("refs/tags/{n}")));
            // A tag called `v1` is taken as it is.
            if exact { newest(number) } else { tag().or_else(|| newest(number)) }.or_else(tag).or_else(|| look(&format!("refs/heads/{n}")))
        }
    };
    found.ok_or_else(|| match name {
        Some(n) => format!("{url} has no version, tag or branch `{n}`"),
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

/// Packages that were downloaded before, for all projects of this person. The name of a
/// folder holds the SHA-256 of its files, which is compared before they are used.
fn cache() -> Option<PathBuf> {
    let var = |n: &str| std::env::var_os(n).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = var("REED_CACHE").or_else(|| {
        if cfg!(windows) {
            var("LOCALAPPDATA").map(|p| p.join("SoftReed").join("cache"))
        } else {
            var("XDG_CACHE_HOME").or_else(|| var("HOME").map(|h| h.join(".cache"))).map(|p| p.join("softreed"))
        }
    })?;
    base.is_absolute().then(|| base.join("packages"))
}

/// How many packages in the cache are as they were, and how many are not.
pub fn cache_state() -> Option<(usize, usize)> {
    let (mut good, mut bad) = (0, 0);
    for e in std::fs::read_dir(cache()?).ok()?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let Some((_, want)) = name.split_once('-').filter(|(rev, _)| is_rev(rev)) else { continue };
        let mut files = vec![];
        let same = files_in(&e.path(), "", &mut files).is_ok() && hash(&files) == want;
        *if same { &mut good } else { &mut bad } += 1;
    }
    Some((good, bad))
}

type Files = Vec<(String, Vec<u8>)>;

/// The files of a commit from the cache, if they are still as they were. `known` is the hash
/// in the lock file, if there is one.
fn cached(rev: &str, known: Option<&str>) -> Option<(Files, String)> {
    let start = format!("{rev}-");
    for e in std::fs::read_dir(cache()?).ok()?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let Some(want) = name.strip_prefix(&start).filter(|h| known.is_none_or(|k| k == *h)) else { continue };
        let mut files = vec![];
        files_in(&e.path(), "", &mut files).ok()?;
        if hash(&files) == want {
            return Some((files, want.into()));
        }
    }
    None
}

fn write_files(dir: &Path, files: &[(String, Vec<u8>)]) -> std::io::Result<()> {
    // Only a complete package gets its final name.
    let part = dir.with_extension(format!("part{}", std::process::id()));
    std::fs::remove_dir_all(&part).ok();
    for (name, data) in files {
        let to = part.join(name);
        std::fs::create_dir_all(to.parent().unwrap_or(&part))?;
        std::fs::write(to, data)?;
    }
    std::fs::remove_dir_all(dir).ok();
    std::fs::rename(&part, dir)
}

/// Puts one package into the project: from the cache, or else from its address.
/// Returns its hash and where it came from.
fn get(project: &Path, name: &str, url: &str, rev: &str, known: Option<&str>) -> Result<(String, &'static str), String> {
    let (files, h, from) = match cached(rev, known) {
        Some((files, h)) => (files, h, "from the cache"),
        None => {
            let files = download(url, rev).map_err(|e| format!("package `{name}`: {e}"))?;
            let h = hash(&files);
            (files, h, "downloaded")
        }
    };
    if !files.iter().any(|f| f.0 == "reed.toml") {
        return Err(format!("package `{name}`: {url} is not a SoftReed package; it has no reed.toml"));
    }
    if known.is_some_and(|k| k != h) {
        return Err(format!("package `{name}`: the files of {url} are not the ones in {LOCK}. Somebody changed them, or the lock file"));
    }
    let dir = folder(project, rev);
    write_files(&dir, &files).map_err(|e| format!("cannot write `{}`: {e}", dir.display()))?;
    if from == "downloaded" {
        // Without a cache everything works too, only slower.
        if let Some(c) = cache() {
            write_files(&c.join(format!("{rev}-{h}")), &files).ok();
        }
    }
    Ok((h, from))
}

/// Gets every package that the project needs, also through other packages.
/// Returns what was new, and what is worth knowing.
pub fn fetch(project: &Path) -> Result<Vec<String>, String> {
    let old = read_lock(project)?;
    let mut news: Vec<String> = vec![];
    // The packages that are ready, and among them for each line of versions the newest one asked for.
    let mut ready: Vec<Locked> = vec![];
    let mut picks: Vec<(String, String, Version)> = vec![];
    // Asking for a newer version starts again: the older one may have needed other packages.
    let lock = 'again: loop {
        let mut lock: Vec<Locked> = vec![];
        // (user, used), as commits; the program itself and folders have an empty name
        let mut uses: Vec<(String, String)> = vec![];
        let mut todo: Vec<(PathBuf, String, usize)> = vec![(project.to_path_buf(), String::new(), 0)];
        while let Some((dir, own, depth)) = todo.pop() {
            if depth > 16 {
                return Err(format!("packages use each other in a circle: {}", dir.display()));
            }
            let m = parse_manifest(&read_source(&dir.join("reed.toml"))?).map_err(|e| format!("{}: {e}", dir.display()))?;
            for (name, from) in &m.dependencies {
                let (url, mut rev, version) = match from {
                    Source::Folder(_) if !own.is_empty() => {
                        // It would mean a folder of this computer that has nothing to do with the package.
                        return Err(format!("a package from Git needs `{name}` from a folder; only its author has that folder"));
                    }
                    Source::Folder(f) => {
                        todo.push((dir.join(f), String::new(), depth + 1));
                        continue;
                    }
                    Source::Git { url, rev, version } => (url, rev, *version),
                };
                let mut version = version;
                if let Some(v) = version {
                    match picks.iter().position(|p| p.0 == *url && p.2.line() == v.line()) {
                        Some(i) if picks[i].2 < v => {
                            picks[i] = (url.clone(), rev.clone(), v);
                            continue 'again;
                        }
                        Some(i) => (rev, version) = (&picks[i].1, Some(picks[i].2)),
                        None => picks.push((url.clone(), rev.clone(), v)),
                    }
                }
                uses.push((own.clone(), rev.clone()));
                if lock.iter().any(|l| l.rev == *rev && l.url == *url) {
                    continue;
                }
                if let Some(l) = ready.iter().find(|l| l.rev == *rev && l.url == *url) {
                    lock.push(l.clone());
                } else {
                    let known = old.iter().find(|l| l.rev == *rev && l.url == *url);
                    let hash = match known {
                        Some(l) if find(project, name, url, rev, l.version).is_ok() => l.hash.clone(),
                        _ => {
                            let (h, from) = get(project, name, url, rev, known.map(|l| l.hash.as_str()))?;
                            let shown = version.map_or(rev[..12].to_string(), |v| v.to_string());
                            news.push(format!("{from} {name}  {shown}  {url}"));
                            h
                        }
                    };
                    let l = Locked { rev: rev.clone(), hash, url: url.clone(), version };
                    ready.push(l.clone());
                    lock.push(l);
                }
                todo.push((folder(project, rev), rev.clone(), 0));
            }
        }
        // Whoever needs nobody any more goes first; what is left at the end is a circle.
        let mut left: Vec<&Locked> = lock.iter().collect();
        while !left.is_empty() {
            let free = |l: &&Locked| !uses.iter().any(|u| u.0 == l.rev && left.iter().any(|o| o.rev == u.1));
            let rest: Vec<&Locked> = left.iter().filter(|l| !free(l)).copied().collect();
            if rest.len() == left.len() {
                let all: Vec<&str> = rest.iter().map(|l| l.url.as_str()).collect();
                return Err(format!("packages use each other in a circle: {}", all.join(", ")));
            }
            left = rest;
        }
        break lock;
    };
    for (i, l) in lock.iter().enumerate() {
        let lines: Vec<String> =
            lock.iter().filter(|o| o.url == l.url).map(|o| o.version.map_or(o.rev[..12].into(), |v| v.to_string())).collect();
        if lines.len() > 1 && !lock[..i].iter().any(|o| o.url == l.url) {
            news.push(format!("note: {} is there {} times ({}); their types are different types", l.url, lines.len(), lines.join(", ")));
        }
    }
    if lock.is_empty() && old.is_empty() {
        return Ok(news);
    }
    write_lock(project, &lock)?;
    Ok(news)
}

/// The line for `reed.toml`.
pub fn line(url: &str, rev: &str, version: Option<Version>) -> String {
    let version = version.map_or(String::new(), |v| format!(", version = \"{v}\""));
    format!("{{ git = \"{url}\"{version}, rev = \"{rev}\" }}")
}

/// For one package of `reed.toml`: the newest version of its line, and the newest of all.
pub fn newest(url: &str, now: Version) -> Result<[Option<(Version, String)>; 2], String> {
    let all = versions(&names(url)?);
    let own = all.iter().rev().find(|v| v.0.line() == now.line()).cloned();
    Ok([own, all.last().cloned()])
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
    fn versions_and_lines() {
        let v = |s: &str| Version::read(s).unwrap();
        for bad in ["1", "1.2", "1.2.3.4", "v1.2.3", "1.2.x", "01.2.3", "1.2.3-beta", "", "1.2.99999999999"] {
            assert_eq!(Version::read(bad), None, "{bad}");
        }
        assert!(v("1.10.0") > v("1.9.9") && v("1.0.0").line() == v("1.9.0").line() && v("2.0.0").line() != v("1.0.0").line());
        assert!(v("0.1.5").line() == v("0.1.0").line() && v("0.2.0").line() != v("0.1.0").line());
        let n = |a: &str, b: &str| (a.to_string(), b.repeat(40));
        let all = versions(&[
            n("refs/tags/v1.2.0", "a"),
            n("refs/tags/v1.2.0^{}", "b"),
            n("refs/tags/1.10.0", "c"),
            n("refs/tags/v2", "d"),
            n("refs/heads/v9.0.0", "e"),
        ]);
        assert_eq!(all, [(v("1.2.0"), "b".repeat(40)), (v("1.10.0"), "c".repeat(40))]);
    }

    #[test]
    fn a_hash_covers_names_and_borders() {
        let f = |n: &str, d: &str| (n.to_string(), d.as_bytes().to_vec());
        assert_ne!(hash(&[f("a", "bc")]), hash(&[f("ab", "c")]));
        assert_ne!(hash(&[f("a", "b"), f("c", "d")]), hash(&[f("a", "bcd")]));
        assert_eq!(hash(&[f("a", "b"), f("c", "d")]), hash(&[f("c", "d"), f("a", "b")]));
    }
}
