use std::{env, fs, path::PathBuf};
fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed=skills");
    let mut names: Vec<_> = fs::read_dir("skills")
        .unwrap()
        .flatten()
        .filter(|entry| entry.path().join("SKILL.md").is_file())
        .map(|entry| entry.file_name().into_string().unwrap())
        .collect();
    names.sort();
    let mut code = String::from("&[");
    for name in names {
        assert!(name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-'));
        code.push_str(&format!("(\"{name}\",include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"),\"/skills/{name}/SKILL.md\"))),"));
    }
    fs::write(out.join("skills.rs"), code + "]").unwrap();

    // Fedora desktops can have the XKB runtime without the development symlink.
    #[cfg(target_os = "linux")]
    if env::var("HOST") == env::var("TARGET") {
        let lib = PathBuf::from("/usr/lib64/libxkbcommon-x11.so.0");
        if lib.exists() && !lib.with_extension("").exists() {
            let link = out.join("libxkbcommon-x11.so");
            if !link.exists() {
                std::os::unix::fs::symlink(lib, link).unwrap();
            }
            println!("cargo:rustc-link-search=native={}", out.display());
        }
    }
}
