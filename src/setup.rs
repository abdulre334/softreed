//! `reed upgrade`, `reed doctor` and `reed vscode`: looking after the installation.
//!
//! An installation is one folder with the program that the terminal finds, and a folder
//! `versions` with a copy of each version that was installed. The installers use the same
//! code: the new program puts itself in place (`reed upgrade FOLDER --into=PLACE`).
use serde_json::Value as J;
use sha2::{Digest, Sha256};
use softreed::driver::{compile, execute, parse_manifest, read_source, Root, Source, Unit};
use softreed::natives::{Host, Perms, Program};
use softreed::package;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const VERSION: &str = env!("CARGO_PKG_VERSION");
/// `packaging/make.py` looks for this text, also in programs that cannot run on its computer.
/// Short texts are turned into numbers by the compiler, and the linker of Microsoft leaves out what
/// nothing uses; so `upgrade` uses it.
static MARK: &[u8] = concat!("This program is SoftReed ", env!("CARGO_PKG_VERSION"), ", made for its packages.").as_bytes();
const EXE: &str = if cfg!(windows) { "reed.exe" } else { "reed" };
/// The list in every package: channel, version, platform, SHA-256 and file name in each line.
const LIST: &str = "releases.txt";
const LIST_HEAD: &str = "softreed-releases 1";
const MAX_PROGRAM: u64 = 100 << 20;

fn platform() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

fn sha(data: &[u8]) -> String {
    Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

fn var(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from).filter(|p| p.is_absolute())
}

fn home() -> Option<PathBuf> {
    var(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
}

/// Where the installers put the program that the terminal finds.
fn usual_place() -> Option<PathBuf> {
    if cfg!(windows) {
        var("LOCALAPPDATA").map(|p| p.join("Programs").join("SoftReed"))
    } else {
        var("XDG_BIN_HOME").or_else(|| home().map(|h| h.join(".local").join("bin")))
    }
}

/// Where the versions of an installation are kept.
fn versions(place: &Path) -> Option<PathBuf> {
    if cfg!(windows) {
        return Some(place.join("versions"));
    }
    let data = var("XDG_DATA_HOME").or_else(|| home().map(|h| h.join(".local").join("share")))?;
    Some(data.join("softreed").join("versions"))
}

fn same(a: &Path, b: &Path) -> bool {
    a.canonicalize().ok().zip(b.canonicalize().ok()).is_some_and(|(a, b)| a == b)
}

/// 1.0.0-rc.10 as numbers that can be compared; a finished version is higher than its candidates.
/// The first part is false for the builds that were numbered 1.0.0-rc.1 to rc.9 inside
/// the project, before the first public version: whoever still has one gets 0.1.0 as an upgrade.
type Order = (bool, u32, u32, u32, bool, String, u32);

fn order(v: &str) -> Option<Order> {
    if v.len() > 40 || !v.bytes().all(|b| b.is_ascii_alphanumeric() || b".-".contains(&b)) {
        return None;
    }
    let (main, pre) = v.split_once('-').map_or((v, None), |(m, p)| (m, Some(p)));
    let n: Vec<u32> = main.split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    let [a, b, c] = n[..] else { return None };
    let (word, number) = match pre {
        None => ("", 0),
        Some(p) => {
            let (w, n) = p.split_once('.')?;
            (w, n.parse().ok()?)
        }
    };
    let internal = (a, b, c) == (1, 0, 0) && word == "rc" && number < 10;
    (pre.is_none() || !word.is_empty()).then(|| (!internal, a, b, c, pre.is_none(), word.to_string(), number))
}

// ---- upgrade ----

struct Release {
    version: String,
    stable: bool,
    sha: String,
    file: String,
}

/// The programs in a list that fit this computer.
fn read_list(text: &str) -> Result<Vec<Release>, String> {
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'));
    if lines.next() != Some(LIST_HEAD) {
        return Err(format!("this is not a list of SoftReed releases (its first line must be `{LIST_HEAD}`)"));
    }
    let mut out = vec![];
    for l in lines {
        let p: Vec<&str> = l.split_whitespace().collect();
        let [channel @ ("stable" | "preview"), version, system, sha, file] = p[..] else {
            return Err(format!("{LIST} has a damaged line: {l}"));
        };
        // Only a name: the program always lies next to its list.
        let name = !file.starts_with('.') && file.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
        if order(version).is_none() || sha.len() != 64 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) || !name {
            return Err(format!("{LIST} has a damaged line: {l}"));
        }
        if system == platform() {
            out.push(Release { version: version.into(), stable: channel == "stable", sha: sha.to_lowercase(), file: file.into() });
        }
    }
    Ok(out)
}

/// A file from a folder or from a server.
fn get(from: &str, name: &str, limit: u64) -> Result<Vec<u8>, String> {
    if !from.contains("://") {
        let file = Path::new(from).join(name);
        let size = std::fs::metadata(&file).map_err(|e| format!("cannot read `{}`: {e}", file.display()))?.len();
        if size > limit {
            return Err(format!("`{}` is too large", file.display()));
        }
        return std::fs::read(&file).map_err(|e| format!("cannot read `{}`: {e}", file.display()));
    }
    // Plain http only on this computer, for tests.
    let local = ["http://127.0.0.1:", "http://localhost:"].iter().any(|l| from.starts_with(l));
    if !from.starts_with("https://") && !local {
        return Err("the address must start with https://".into());
    }
    let url = format!("{}/{name}", from.trim_end_matches('/'));
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(!local)
        .timeout_connect(Some(std::time::Duration::from_secs(20)))
        .timeout_global(Some(std::time::Duration::from_secs(900)))
        .user_agent(concat!("SoftReed/", env!("CARGO_PKG_VERSION")))
        .tls_config(ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build())
        .build()
        .into();
    let work = || agent.get(&url).call()?.into_body().into_with_config().limit(limit).read_to_vec();
    work().map_err(|e| format!("cannot get {url}: {e}"))
}

/// What a program says about itself, or why it does not start.
fn asks_version(program: &Path) -> Result<String, String> {
    let o = Command::new(program).arg("version").stdin(Stdio::null()).output().map_err(|e| format!("it does not start: {e}"))?;
    let text = String::from_utf8_lossy(&o.stdout);
    match text.trim().strip_prefix("SoftReed ") {
        Some(v) if o.status.success() && order(v).is_some() => Ok(v.into()),
        _ => Err(format!("it does not start: {}", String::from_utf8_lossy(&o.stderr).trim())),
    }
}

/// Lets a program make, test and run a project of its own before anybody relies on it.
fn try_out(program: &Path, version: &str) -> Result<(), String> {
    let found = asks_version(program)?;
    if found != version {
        return Err(format!("it says that it is {found}, not {version}"));
    }
    let dir = std::env::temp_dir().join(format!("reed-try-{}", std::process::id()));
    std::fs::create_dir(&dir).map_err(|e| format!("cannot write `{}`: {e}", dir.display()))?;
    let step = |at: &Path, args: &[&str], want: &str| -> Result<(), String> {
        let o = Command::new(program).args(args).current_dir(at).stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
        let text = String::from_utf8_lossy(&o.stdout);
        if o.status.success() && text.contains(want) {
            return Ok(());
        }
        Err(format!("`reed {}` does not work: {}{}", args.join(" "), text.trim(), String::from_utf8_lossy(&o.stderr).trim()))
    };
    let app = dir.join("app");
    let r = step(&dir, &["new", "app"], "created")
        .and_then(|()| step(&app, &["test"], "0 failed"))
        .and_then(|()| step(&app, &["run"], "Hello"));
    std::fs::remove_dir_all(&dir).ok();
    r
}

fn write_program(to: &Path, data: &[u8]) -> Result<(), String> {
    let work = || {
        std::fs::create_dir_all(to.parent().unwrap_or(Path::new(".")))?;
        std::fs::write(to, data)?;
        #[cfg(unix)]
        std::fs::set_permissions(to, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
        std::io::Result::Ok(())
    };
    work().map_err(|e| format!("cannot write `{}`: {e}", to.display()))
}

/// Old programs that could not be deleted while they ran.
fn sweep(place: &Path) {
    for e in std::fs::read_dir(place).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with("reed.old-") || name.starts_with("reed.new-") {
            std::fs::remove_file(e.path()).ok();
        }
    }
}

/// Keeps a copy of a version, so that it can come back.
fn keep(store: &Path, version: &str, data: &[u8]) -> Result<PathBuf, String> {
    let dir = store.join(version);
    let program = dir.join(EXE);
    if !std::fs::read(&program).is_ok_and(|d| d == data) {
        write_program(&program, data)?;
    }
    std::fs::write(dir.join("sha256"), sha(data) + "\n").map_err(|e| format!("cannot write `{}`: {e}", dir.display()))?;
    Ok(program)
}

/// Makes `program` the one that the terminal finds. If it does not start there, the old one comes back.
fn switch(place: &Path, program: &Path, version: &str) -> Result<(), String> {
    let data = std::fs::read(program).map_err(|e| format!("cannot read `{}`: {e}", program.display()))?;
    let now = place.join(EXE);
    sweep(place);
    let mark = std::process::id();
    // The ending stays: Windows starts only .exe files.
    let (new, old) = (
        place.join(format!("reed.new-{mark}{}", std::env::consts::EXE_SUFFIX)),
        place.join(format!("reed.old-{mark}{}", std::env::consts::EXE_SUFFIX)),
    );
    write_program(&new, &data)?;
    let had = now.exists();
    if had {
        // Windows allows a new name for a program that runs, but not to write over it.
        std::fs::rename(&now, &old).map_err(|e| {
            std::fs::remove_file(&new).ok();
            format!("cannot replace `{}`: {e}", now.display())
        })?;
    }
    let placed = std::fs::rename(&new, &now).map_err(|e| e.to_string()).and_then(|()| match asks_version(&now)? {
        v if v == version => Ok(()),
        v => Err(format!("it says that it is {v}")),
    });
    if let Err(e) = placed {
        std::fs::remove_file(&new).ok();
        if had {
            // Out of the way first; it may be locked.
            std::fs::rename(&now, place.join(format!("reed.old-{mark}-bad"))).ok();
            std::fs::rename(&old, &now).map_err(|e| format!("the old version could not be put back; it is `{}`: {e}", old.display()))?;
        }
        sweep(place);
        return Err(format!("{version} did not start in `{}` ({e}). Nothing has changed", place.display()));
    }
    sweep(place);
    #[cfg(windows)]
    note_version(version);
    Ok(())
}

/// Tells the list of installed programs of Windows, if the installer made an entry there.
#[cfg(windows)]
fn note_version(version: &str) {
    const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\SoftReed";
    let quiet = |args: &[&str]| Command::new("reg").args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    if quiet(&["query", KEY]).is_ok_and(|s| s.success()) {
        quiet(&["add", KEY, "/v", "DisplayVersion", "/d", version, "/f"]).ok();
    }
}

struct Kept {
    version: String,
    program: PathBuf,
}

fn kept(store: &Path) -> Vec<Kept> {
    let mut out: Vec<Kept> = std::fs::read_dir(store)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Some(Kept { version: e.file_name().into_string().ok()?, program: e.path().join(EXE) }))
        .filter(|k| order(&k.version).is_some() && k.program.is_file())
        .collect();
    out.sort_by_key(|k| order(&k.version));
    out
}

/// How this program came here, if it was not our installer.
fn foreign(exe: &Path) -> Option<String> {
    let place = usual_place()?;
    if exe.parent().is_some_and(|d| same(d, &place)) {
        return None;
    }
    if cfg!(unix) && exe.starts_with("/usr/bin") {
        return Some("this SoftReed belongs to your system; install the new .deb or .rpm package as you installed this one".into());
    }
    Some(format!(
        "this is a portable copy (`{}`); unpack the new package instead, or install SoftReed",
        exe.parent().unwrap_or(exe).display()
    ))
}

pub fn upgrade(args: &[String]) -> i32 {
    std::hint::black_box(MARK);
    match do_upgrade(args) {
        Ok(()) => 0,
        Err((true, e)) => super::usage(&e),
        Err((false, e)) => super::fail(&tidy(&e)),
    }
}

fn do_upgrade(args: &[String]) -> Result<(), (bool, String)> {
    let (options, plain): (Vec<&str>, Vec<&str>) = args.iter().map(String::as_str).partition(|a| a.starts_with("--"));
    let value = |name: &str| options.iter().find_map(|o| o.strip_prefix(name));
    if let Some(o) = options
        .iter()
        .find(|o| !["--yes", "--check", "--preview", "--back"].contains(o) && !o.starts_with("--to=") && !o.starts_with("--into="))
    {
        return Err((true, format!("unknown option `{o}`")));
    }
    let bad = |e: String| (false, e);
    let has = |o: &str| options.contains(&o);
    let exe = std::env::current_exe().map_err(|e| bad(e.to_string()))?;
    let place = match value("--into=") {
        Some(p) => PathBuf::from(p),
        None => match foreign(&exe) {
            Some(why) if !plain.is_empty() && !has("--check") || has("--back") || value("--to=").is_some() => return Err(bad(why)),
            _ => usual_place().ok_or_else(|| bad("this account has no home folder".into()))?,
        },
    };
    let store = versions(&place).ok_or_else(|| bad("this account has no home folder".into()))?;
    let current = place.join(EXE);
    let now = asks_version(&current).ok();
    let sure = |question: &str| -> Result<bool, (bool, String)> {
        if has("--yes") {
            return Ok(true);
        }
        if !std::io::stdin().is_terminal() {
            return Err((false, format!("{question} Nobody can answer here; add --yes if you want it")));
        }
        print!("{question} [y/N] ");
        std::io::stdout().flush().ok();
        let mut line = String::new();
        std::io::stdin().read_line(&mut line).ok();
        Ok(["y", "yes"].contains(&line.trim().to_lowercase().as_str()))
    };

    // Back to a version that is here.
    if has("--back") || value("--to=").is_some() {
        let all = kept(&store);
        let to = match value("--to=") {
            Some(v) => v.to_string(),
            None => std::fs::read_to_string(store.join("previous"))
                .map_err(|_| bad("there is no earlier version here".into()))?
                .trim()
                .to_string(),
        };
        let Some(k) = all.iter().find(|k| k.version == to) else {
            let names: Vec<&str> = all.iter().map(|k| k.version.as_str()).collect();
            return Err(bad(format!("version {to} is not here; there are: {}", names.join(", "))));
        };
        if now.as_ref() == Some(&to) {
            println!("{to} is in use already");
            return Ok(());
        }
        let data = std::fs::read(&k.program).map_err(|e| bad(e.to_string()))?;
        if std::fs::read_to_string(k.program.with_file_name("sha256")).is_ok_and(|h| h.trim() != sha(&data)) {
            return Err(bad(format!("the kept copy of {to} is damaged; install it again from its package")));
        }
        switch(&place, &k.program, &to).map_err(bad)?;
        if let Some(n) = &now {
            std::fs::write(store.join("previous"), n).ok();
        }
        println!("now {to}{}", now.map_or(String::new(), |n| format!(" (before: {n})")));
        return Ok(());
    }

    let from = match plain[..] {
        [f] => f,
        [] if has("--check") => return Err((true, "`--check` needs the folder or address that has the releases".into())),
        [] => {
            println!("SoftReed {VERSION}");
            for k in kept(&store) {
                println!("  kept: {}{}", k.version, if now.as_ref() == Some(&k.version) { "  (in use)" } else { "" });
            }
            println!("\nreed upgrade FOLDER       install the version in an unpacked package\nreed upgrade ADDRESS      the same from a server (https)\nreed upgrade --back       return to the version before\nreed upgrade --to=VERSION use a version that is kept here");
            println!("\nSoftReed never looks for new versions by itself, and has no official address yet.");
            return Ok(());
        }
        _ => return Err((true, "`upgrade` takes one folder or address".into())),
    };
    let text = String::from_utf8(get(from, LIST, 1 << 20).map_err(bad)?).map_err(|_| bad(format!("{LIST} is not text")))?;
    // Candidates are only offered to people who use one, or who ask.
    let preview = has("--preview") || value("--into=").is_some() || VERSION.contains('-');
    let list = read_list(&text).map_err(bad)?;
    if list.is_empty() {
        return Err(bad(format!("there is nothing for this computer ({})", platform())));
    }
    let Some(best) = list.iter().filter(|r| r.stable || preview).max_by_key(|r| order(&r.version)) else {
        println!("only previews there; add --preview to use one");
        return Ok(());
    };
    let to = &best.version;
    let was = now.clone().unwrap_or_else(|| "nothing".into());
    let newer = now.as_deref().and_then(order).is_none_or(|n| order(to).is_some_and(|t| t > n));
    if has("--check") {
        match newer {
            true => println!("{to} is there (installed: {was}). To install it: reed upgrade {from}"),
            false => println!("{was} is the newest"),
        }
        return Ok(());
    }
    if value("--into=").is_none() {
        if !newer {
            println!("{was} is installed already, and {to} is not newer");
            return Ok(());
        }
        if from.contains("://") {
            println!("Note: nobody has signed this list. You trust the server {from}");
        }
        if !sure(&format!("Replace SoftReed {was} by {to}? {was} stays here, `reed upgrade --back` returns to it."))? {
            println!("nothing has changed");
            return Ok(());
        }
    }
    let data = get(from, &best.file, MAX_PROGRAM).map_err(bad)?;
    if sha(&data) != best.sha {
        return Err(bad(format!(
            "the SHA-256 of {} is not the one in {LIST}; the file is damaged or was changed. Nothing has changed",
            best.file
        )));
    }
    // The version that works now is safe before anything is touched.
    if let (Some(n), Ok(d)) = (&now, std::fs::read(&current)) {
        keep(&store, n, &d).map_err(bad)?;
    }
    let known = store.join(to).exists();
    let program = keep(&store, to, &data).map_err(bad)?;
    let done = try_out(&program, to)
        .map_err(|e| format!("{to} does not work on this computer: {e}. Nothing has changed"))
        .and_then(|()| switch(&place, &program, to));
    if let Err(e) = done {
        if !known {
            std::fs::remove_dir_all(store.join(to)).ok();
        }
        return Err(bad(e));
    }
    if let Some(n) = now.as_ref().filter(|n| *n != to) {
        std::fs::write(store.join("previous"), n).ok();
    }
    println!(
        "installed SoftReed {to}{}",
        now.filter(|n| n != to).map_or(String::new(), |n| format!(" (before: {n}; `reed upgrade --back` returns to it)"))
    );
    Ok(())
}

// ---- the extension for VS Code ----

/// The files of editors/vscode, under their names in the package.
const EXTENSION: &[(&str, &[u8])] = &[
    ("extension/package.json", include_bytes!("../editors/vscode/package.json")),
    ("extension/extension.js", include_bytes!("../editors/vscode/extension.js")),
    ("extension/language-configuration.json", include_bytes!("../editors/vscode/language-configuration.json")),
    ("extension/reed.tmLanguage.json", include_bytes!("../editors/vscode/reed.tmLanguage.json")),
    ("extension/file-icon.svg", include_bytes!("../editors/vscode/file-icon.svg")),
    ("extension/icon.png", include_bytes!("../editors/vscode/icon.png")),
    ("extension/readme.md", include_bytes!("../editors/vscode/README.md")),
    ("extension/LICENSE.txt", include_bytes!("../editors/vscode/LICENSE")),
];

fn extension_info() -> J {
    serde_json::from_slice(EXTENSION[0].1).unwrap_or(J::Null)
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// A .vsix is a zip with two lists in it. The same files give the same bytes.
fn vsix() -> Vec<u8> {
    let p = extension_info();
    let t = |k: &str| escape(p[k].as_str().unwrap_or(""));
    let categories: Vec<&str> = p["categories"].as_array().into_iter().flatten().filter_map(J::as_str).collect();
    let kind = "Microsoft.VisualStudio.Code";
    let asset = |name: &str, path: &str| format!("<Asset Type=\"{name}\" Path=\"extension/{path}\" Addressable=\"true\"/>\n");
    let manifest = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>
<PackageManifest Version=\"2.0.0\" xmlns=\"http://schemas.microsoft.com/developer/vsx-schema/2011\">
<Metadata>
<Identity Language=\"en-US\" Id=\"{}\" Version=\"{}\" Publisher=\"{}\"/>
<DisplayName>{}</DisplayName>
<Description xml:space=\"preserve\">{}</Description>
<Tags>softreed,debuggers,__ext_reed</Tags>
<Categories>{}</Categories>
<Properties>
<Property Id=\"{kind}.Engine\" Value=\"{}\"/>
<Property Id=\"{kind}.ExtensionKind\" Value=\"workspace\"/>
<Property Id=\"{kind}.ExecutesCode\" Value=\"true\"/>
</Properties>
<License>extension/LICENSE.txt</License>
<Icon>extension/icon.png</Icon>
</Metadata>
<Installation><InstallationTarget Id=\"{kind}\"/></Installation>
<Dependencies/>
<Assets>
{}{}{}{}</Assets>
</PackageManifest>
",
        t("name"),
        t("version"),
        t("publisher"),
        t("displayName"),
        t("description"),
        escape(&categories.join(",")),
        escape(p["engines"]["vscode"].as_str().unwrap_or("*")),
        asset(&format!("{kind}.Manifest"), "package.json"),
        asset("Microsoft.VisualStudio.Services.Content.Details", "readme.md"),
        asset("Microsoft.VisualStudio.Services.Content.License", "LICENSE.txt"),
        asset("Microsoft.VisualStudio.Services.Icons.Default", "icon.png"),
    );
    let kinds = [
        ("js", "application/javascript"),
        ("json", "application/json"),
        ("md", "text/markdown"),
        ("png", "image/png"),
        ("svg", "image/svg+xml"),
        ("txt", "text/plain"),
        ("vsixmanifest", "text/xml"),
    ];
    let types = kinds.map(|(e, t)| format!("<Default Extension=\".{e}\" ContentType=\"{t}\"/>")).concat();
    let types = format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">{types}</Types>");
    let mut files = vec![("extension.vsixmanifest", manifest.as_bytes()), ("[Content_Types].xml", types.as_bytes())];
    files.extend(EXTENSION);
    zip(&files)
}

/// A zip without compression; the extension has only some 60 KB.
fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let crc = |data: &[u8]| {
        !data.iter().fold(!0u32, |mut c, b| {
            c ^= u32::from(*b);
            for _ in 0..8 {
                c = if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 };
            }
            c
        })
    };
    let (mut out, mut list) = (vec![], vec![]);
    for (name, data) in files {
        let at = out.len() as u32;
        // Version 2.0, names in UTF-8, stored, 1 January 2026, checksum, sizes, length of the name.
        let mut head = vec![20, 0, 0, 8, 0, 0, 0, 0, 0x21, 0x5C];
        head.extend(crc(data).to_le_bytes());
        head.extend([data.len() as u32; 2].iter().flat_map(|n| n.to_le_bytes()));
        head.extend((name.len() as u32).to_le_bytes());
        out.extend(b"PK\x03\x04");
        out.extend(&head);
        out.extend(name.as_bytes());
        out.extend(*data);
        list.extend(b"PK\x01\x02\x14\x00");
        list.extend(&head);
        list.extend([0; 10]);
        list.extend(at.to_le_bytes());
        list.extend(name.as_bytes());
    }
    let at = out.len() as u32;
    let count = (files.len() as u16).to_le_bytes();
    out.extend(&list);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend([count, count].concat());
    out.extend((list.len() as u32).to_le_bytes());
    out.extend(at.to_le_bytes());
    out.extend([0, 0]);
    out
}

/// The command `code`, also when it is not in the Path.
fn code_command() -> Option<PathBuf> {
    let name = if cfg!(windows) { "code.cmd" } else { "code" };
    let mut places: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    if cfg!(windows) {
        places.extend(var("LOCALAPPDATA").map(|p| p.join(r"Programs\Microsoft VS Code\bin")));
        places.extend(var("ProgramFiles").map(|p| p.join(r"Microsoft VS Code\bin")));
    } else if cfg!(target_os = "macos") {
        places.push("/Applications/Visual Studio Code.app/Contents/Resources/app/bin".into());
    }
    places.into_iter().filter(|p| p.is_absolute()).map(|p| p.join(name)).find(|p| p.is_file())
}

pub fn vscode(args: &[String]) -> i32 {
    let version = extension_info()["version"].as_str().unwrap_or("?").to_string();
    let write = |to: &Path| std::fs::write(to, vsix()).map_err(|e| format!("cannot write `{}`: {e}", to.display()));
    let work = || -> Result<(), String> {
        if let [o] = args {
            let Some(file) = o.strip_prefix("--out=").filter(|f| !f.is_empty()) else {
                return Err(format!("unknown option `{o}`; use --out=FILE"));
            };
            write(Path::new(file))?;
            println!("made {file}, the extension {version} for SoftReed {VERSION}\n\nIn VS Code: Extensions > ... > Install from VSIX");
            return Ok(());
        }
        let code = code_command().ok_or(
            "VS Code was not found. Install it from https://code.visualstudio.com, or write the extension to a file with `reed vscode --out=softreed.vsix`",
        )?;
        let file = std::env::temp_dir().join(format!("softreed-{}.vsix", std::process::id()));
        write(&file)?;
        let r = Command::new(&code).arg("--install-extension").arg(&file).arg("--force").stdin(Stdio::null()).output();
        std::fs::remove_file(&file).ok();
        let o = r.map_err(|e| format!("cannot start `{}`: {e}", code.display()))?;
        if !o.status.success() {
            return Err(format!(
                "VS Code refused: {}{}",
                String::from_utf8_lossy(&o.stdout).trim(),
                String::from_utf8_lossy(&o.stderr).trim()
            ));
        }
        println!("VS Code has the extension {version} now. If it is open: Ctrl+Shift+P, Developer: Reload Window");
        Ok(())
    };
    work().map_or_else(|e| super::fail(&tidy(&e)), |()| 0)
}

/// The version of the extension that VS Code has, from its own list. Starts nothing.
fn extension_installed() -> Option<String> {
    let dir = home()?.join(".vscode").join("extensions");
    let list: J = serde_json::from_slice(&std::fs::read(dir.join("extensions.json")).ok()?).ok()?;
    let ours =
        list.as_array()?.iter().find(|e| e["identifier"]["id"].as_str().is_some_and(|i| i.eq_ignore_ascii_case("arsoft-labs.softreed")))?;
    ours["version"].as_str().filter(|v| order(v).is_some()).map(String::from)
}

// ---- doctor ----

/// Reports are made to be shared, so the name of the person does not belong in them.
fn tidy(text: &str) -> String {
    let mut out = text.to_string();
    if let Some(h) = home().map(|h| h.display().to_string()).filter(|h| h.len() > 3) {
        out = out.replace(&h, "~").replace(&h.replace('\\', "/"), "~");
    }
    out
}

enum Mark {
    Passed,
    Info,
    Warning,
    Failed,
}
use Mark::{Failed, Info, Passed, Warning};

#[derive(Default)]
struct Report {
    text: String,
    warnings: usize,
    failures: usize,
}

impl Report {
    fn add(&mut self, mark: Mark, what: &str, fix: &str) {
        let word = match mark {
            Passed => "passed ",
            Info => "info   ",
            Warning => "WARNING",
            Failed => "FAILED ",
        };
        self.warnings += usize::from(matches!(mark, Warning));
        self.failures += usize::from(matches!(mark, Failed));
        self.text += &format!("{word}  {}\n", tidy(what));
        if !fix.is_empty() {
            self.text += &format!("         fix: {}\n", tidy(fix));
        }
    }
}

/// Compiles and runs a small program inside this process: every stage, and all of the library.
fn engine_works() -> Result<(), String> {
    let mut text: String =
        softreed::driver::STD.iter().map(|(name, _)| format!("import std.{}\n", name.trim_start_matches("std."))).collect();
    text += "struct P { a: Int }\nprint(json.to(json.parse(\"\\{\\\"a\\\":41\\}\")?.at(\"a\")).map(fn(n: Int) { P { a: n }.a + 1 })?)\n";
    let mut src = softreed::diag::Sources::default();
    let unit = Unit { name: "doctor.reed", module: "doctor", text: &text, root: Root::None, mode: Default::default() };
    let (code, _) = compile(&mut src, &unit).map_err(|d| d.iter().filter(|d| !d.warning).map(|d| src.render(d)).collect::<String>())?;
    let mut host = Host::new(Perms::default(), vec![], false);
    let (status, err) = execute(&Program::new(src, code), &mut host);
    match (status, String::from_utf8_lossy(&host.out).trim()) {
        (0, "42") => Ok(()),
        (_, out) => Err(format!("expected 42, found {out} {err}")),
    }
}

fn can_write(dir: &Path) -> Result<(), String> {
    let file = dir.join(format!(".reed-doctor-{}", std::process::id()));
    let r = std::fs::write(&file, b"x").map_err(|e| e.to_string());
    std::fs::remove_file(&file).ok();
    r
}

fn check_path(r: &mut Report, exe: &Path) {
    let mut found: Vec<PathBuf> = vec![];
    for dir in std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).unwrap_or_default() {
        let p = dir.join(EXE);
        if p.is_file() && !found.iter().any(|f| same(f, &p)) {
            found.push(p);
        }
    }
    let how = if cfg!(windows) {
        "run the installer, then open a NEW terminal"
    } else {
        "run ./install.sh, or add the folder of reed to PATH in ~/.profile, then log in again"
    };
    match &found[..] {
        [] => r.add(Warning, "PATH: a terminal does not find `reed`", how),
        [first, rest @ ..] => {
            if same(first, exe) {
                r.add(Passed, &format!("PATH: a terminal starts {}", first.display()), "");
            } else {
                let v = asks_version(first).unwrap_or_else(|e| e);
                r.add(
                    Warning,
                    &format!("PATH: a terminal starts another reed: {} ({v})", first.display()),
                    "remove the one that you do not need",
                );
            }
            for p in rest.iter().filter(|p| !same(p, exe) || !same(first, exe)) {
                r.add(Info, &format!("PATH: there is one more reed, which is not used: {}", p.display()), "");
            }
        }
    }
}

fn check_program(r: &mut Report, exe: &Path) {
    let place = exe.parent().unwrap_or(Path::new("."));
    let store = usual_place().filter(|p| same(p, place)).and_then(|p| versions(&p));
    let how = match (&store, exe.starts_with("/usr/bin")) {
        (Some(_), _) => "installed for this account",
        (_, true) => "installed by the system",
        _ => "a portable copy",
    };
    r.add(Passed, &format!("program: {how}, {}", exe.display()), "");
    if let Some(store) = store {
        let known = std::fs::read_to_string(store.join(VERSION).join("sha256"));
        let now = std::fs::read(exe).map(|d| sha(&d));
        match (known, now) {
            (Ok(k), Ok(n)) if k.trim() == n => r.add(Passed, "integrity: the program is the one that was installed", ""),
            (Ok(_), Ok(_)) => r.add(
                Failed,
                "integrity: the program has changed since it was installed",
                "install SoftReed again from a package whose SHA-256 you have compared",
            ),
            (Ok(_), Err(e)) => r.add(Warning, &format!("integrity: could not be checked: {e}"), ""),
            (Err(_), _) => r.add(Info, "integrity: unknown, because an older installer or a copy by hand was used", ""),
        }
        let others: Vec<String> = kept(&store).into_iter().map(|k| k.version).filter(|v| v != VERSION).collect();
        if !others.is_empty() {
            r.add(Info, &format!("other versions here: {} (`reed upgrade --back`)", others.join(", ")), "");
        }
    }
}

fn check_project(r: &mut Report) {
    let mut dir = match std::env::current_dir() {
        Ok(d) => d,
        Err(e) => return r.add(Failed, &format!("this folder cannot be used: {e}"), "go to another folder"),
    };
    match can_write(&dir) {
        Ok(()) => r.add(Passed, "this folder: files can be written", ""),
        Err(e) => r.add(Warning, &format!("this folder: no files can be written ({e})"), "work in a folder of your own"),
    }
    while !dir.join("reed.toml").is_file() {
        if !dir.pop() {
            return r.add(Info, "project: none in this folder", "");
        }
    }
    let m = match read_source(&dir.join("reed.toml")).and_then(|t| parse_manifest(&t)) {
        Ok(m) => m,
        Err(e) => return r.add(Failed, &format!("project: {e}"), "correct reed.toml"),
    };
    // Names of servers and folders may be private, so only the kinds are shown.
    let mut kinds: Vec<&str> = m.allow.iter().map(|a| a.split('=').next().unwrap_or(a)).collect();
    kinds.dedup();
    let may = if kinds.is_empty() { "nothing outside".to_string() } else { kinds.join(", ") };
    r.add(Passed, &format!("project: reed.toml is good; the program may use: {may}"), "");
    let main = ["main.reed", "lib.reed"].iter().any(|f| dir.join("src").join(f).is_file());
    if !main {
        r.add(Failed, "project: there is no src/main.reed or src/lib.reed", "write one of them");
    }
    let mut bad = 0;
    for (name, from) in &m.dependencies {
        let problem = match from {
            Source::Folder(f) if dir.join(f).join("reed.toml").is_file() => None,
            Source::Folder(_) => Some(format!("the folder of the package `{name}` is not there")),
            Source::Git { url, rev, version } => package::find(&dir, name, url, rev, *version).err(),
        };
        if let Some(p) = problem {
            bad += 1;
            r.add(Failed, &format!("packages: {p}"), "reed fetch");
        }
    }
    if bad == 0 && !m.dependencies.is_empty() {
        r.add(Passed, &format!("packages: all {} are here and unchanged", m.dependencies.len()), "");
    }
    // Only whether the file exists, never what is in it.
    let ignored = std::fs::read_to_string(dir.join(".gitignore"))
        .is_ok_and(|t| t.lines().any(|l| [".env", "/.env", ".env*", "*.env"].contains(&l.trim())));
    if dir.join(".env").exists() && !ignored {
        r.add(
            Warning,
            "secrets: there is a file .env, and .gitignore does not name it",
            "add the line `.env` to .gitignore before you share this folder",
        );
    }
}

fn check_tools(r: &mut Report) {
    let ours = extension_info()["version"].as_str().unwrap_or("?").to_string();
    match (extension_installed(), code_command()) {
        (Some(v), _) if v == ours => r.add(Passed, &format!("VS Code: the extension {v} fits"), ""),
        (Some(v), _) => r.add(Warning, &format!("VS Code: the extension is {v}, this SoftReed comes with {ours}"), "reed vscode"),
        (None, Some(_)) => r.add(Info, "VS Code: is here, without the extension (`reed vscode` installs it)", ""),
        (None, None) => r.add(Info, "VS Code: not found; any editor works", ""),
    }
    match Command::new("git").arg("--version").stdin(Stdio::null()).output() {
        Ok(o) if o.status.success() => r.add(Passed, &format!("git: {}", String::from_utf8_lossy(&o.stdout).trim()), ""),
        _ => r.add(Info, "git: not found; only needed for packages from the internet (https://git-scm.com)", ""),
    }
    match package::cache_state() {
        None => r.add(Info, "package cache: none; packages are downloaded each time", ""),
        Some((good, 0)) => r.add(Passed, &format!("package cache: {good} package(s), all unchanged"), ""),
        Some((good, bad)) => r.add(
            Warning,
            &format!("package cache: {good} good, {bad} damaged; damaged ones are never used"),
            "delete the folder of the cache; `reed fetch` fills it again",
        ),
    }
}

pub fn doctor(args: &[String]) -> i32 {
    if !args.is_empty() {
        return super::usage("`doctor` takes nothing else");
    }
    let mut r = Report::default();
    let exe = std::env::current_exe().unwrap_or_default();
    // The exact sources, if whoever built it said so. For reports; it is not a version.
    let build = option_env!("SOFTREED_BUILD").map_or(String::new(), |b| format!(" (build {b})"));
    r.text = format!("SoftReed {VERSION}{build} on {}\n\n", platform());
    check_program(&mut r, &exe);
    check_path(&mut r, &exe);
    match engine_works() {
        Ok(()) => r.add(Passed, &format!("compiler, runtime and library: work, {} modules", softreed::driver::STD.len()), ""),
        Err(e) => r.add(Failed, &format!("compiler, runtime and library: {e}"), "install SoftReed again"),
    }
    match can_write(&std::env::temp_dir()) {
        Ok(()) => r.add(Passed, "browser apps: `reed build` needs nothing else", ""),
        Err(e) => r.add(
            Warning,
            &format!("the folder for temporary files cannot be written: {e}"),
            "set TEMP (Windows) or TMPDIR to a folder of your own",
        ),
    }
    check_project(&mut r);
    check_tools(&mut r);
    let end = match (r.failures, r.warnings) {
        (0, 0) => "Everything is fine.".into(),
        (f, w) => format!("{f} failed, {w} warning(s)."),
    };
    println!("{}\n{end} This report has no names, keys or settings in it; nothing was sent.", r.text);
    i32::from(r.failures > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_have_an_order() {
        let sorted = [
            "1.0.0-rc.3",
            "1.0.0-rc.9",
            "0.1.0",
            "0.1.1",
            "0.9.9",
            "1.0.0-beta.3",
            "1.0.0-rc.10",
            "1.0.0",
            "1.0.1-rc.1",
            "1.0.1",
            "1.10.0",
        ];
        for w in sorted.windows(2) {
            assert!(order(w[0]).unwrap() < order(w[1]).unwrap(), "{w:?}");
        }
        for bad in ["", "1", "1.0", "1.0.0-", "1.0.0-rc", "1.0.0-.1", "../x", "1.0.0/..", "1.0.0-rc.1.2"] {
            assert!(order(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn a_damaged_list_is_refused() {
        let h = "a".repeat(64);
        let p = platform();
        let list = |l: &str| read_list(&format!("{LIST_HEAD}\n{l}\n"));
        assert_eq!(list(&format!("stable 1.0.0 {p} {h} reed")).unwrap().len(), 1);
        assert_eq!(list(&format!("stable 1.0.0 other-computer {h} reed")).unwrap().len(), 0);
        for bad in ["../reed", "a/reed", ".reed", "a\\reed", "C:reed"] {
            assert!(list(&format!("stable 1.0.0 {p} {h} {bad}")).is_err(), "{bad}");
        }
        assert!(list(&format!("daily 1.0.0 {p} {h} reed")).is_err());
        assert!(list(&format!("stable ../.. {p} {h} reed")).is_err());
        assert!(list(&format!("stable 1.0.0 {p} abc reed")).is_err());
        assert!(read_list("<html>").is_err());
    }

    #[test]
    fn the_extension_is_made_for_this_version() {
        assert_eq!(extension_info()["softreed"].as_str(), Some(VERSION));
        // The published example of the CRC-32 of zip files.
        let z = zip(&[("a.txt", b"123456789")]);
        assert_eq!(z[14..18], 0xCBF4_3926u32.to_le_bytes());
    }
}
