include!("fingerprint.rs");

fn main() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf();
    for d in ["src", "lib", "web/src"] {
        println!("cargo:rerun-if-changed={}", root.join(d).display());
    }
    println!("cargo:rustc-env=SOFTREED_FINGERPRINT={}", fingerprint(&root));
}
