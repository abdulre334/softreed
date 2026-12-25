//! Gives reed.exe its icon. Needs `windres`, which comes with MinGW; without it the
//! program is the same, only without a picture.
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=brand/softreed.ico");
    let var = |n: &str| std::env::var(n).unwrap_or_default();
    if var("CARGO_CFG_TARGET_OS") != "windows" || var("CARGO_CFG_TARGET_ENV") != "gnu" {
        return;
    }
    let out = PathBuf::from(var("OUT_DIR"));
    let (rc, object) = (out.join("icon.rc"), out.join("icon.o"));
    if std::fs::write(&rc, "1 ICON \"brand/softreed.ico\"\n").is_err() {
        return;
    }
    for tool in ["x86_64-w64-mingw32-windres", "windres"] {
        if Command::new(tool).arg("-i").arg(&rc).arg("-o").arg(&object).status().is_ok_and(|s| s.success()) {
            println!("cargo:rustc-link-arg-bins={}", object.display());
            return;
        }
    }
    println!("cargo:warning=windres was not found; reed.exe gets no icon");
}
