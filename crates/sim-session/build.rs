//! Build-time identity, only for the native snapshot file tools.
#[path = "../sim-snapshot/src/fingerprint.rs"]
mod fingerprint;

use std::{collections::BTreeSet, env, fs, path::Path, process::Command};

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn command(root: &Path, program: &str, args: &[&str]) -> Vec<u8> {
    let out = Command::new(program)
        .args(args)
        .current_dir(root)
        .output()
        .unwrap_or_else(|e| panic!("snapshot build identity: {program}: {e}"));
    assert!(
        out.status.success(),
        "snapshot build identity: {program} {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    out.stdout
}

fn add(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
    out.extend_from_slice(bytes);
}

fn manifest(root: &Path, paths: &[&str]) -> [u8; 32] {
    let mut args = vec![
        "ls-files",
        "--cached",
        "--others",
        "--exclude-standard",
        "-z",
        "--",
    ];
    args.extend_from_slice(paths);
    let names = command(root, "git", &args);
    let names = std::str::from_utf8(&names).expect("UTF-8 manifest paths");
    let names: BTreeSet<_> = names.split_terminator('\0').collect();
    assert!(!names.is_empty(), "empty snapshot manifest");
    let mut stream = b"RACING-BUILD-MANIFEST-v1\0".to_vec();
    for name in names {
        let path = root.join(name);
        let bytes = fs::read(&path).unwrap_or_else(|e| panic!("manifest {name}: {e}"));
        println!("cargo:rerun-if-changed={}", path.display());
        add(&mut stream, name.as_bytes());
        stream.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
        stream.extend_from_slice(&fingerprint::sha256(&bytes));
    }
    fingerprint::sha256(&stream)
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var_os("CARGO_FEATURE_SNAPSHOT_FILE_TOOLS").is_none() {
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let code_paths = ["crates", "Cargo.toml", "Cargo.lock", ".cargo"];
    // Watch directories as well as known files, so newly added sources are included.
    for name in ["crates", "assets", ".cargo"] {
        let path = root.join(name);
        if path.exists() {
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }
    let head_path = command(&root, "git", &["rev-parse", "--git-path", "HEAD"]);
    let head_path = root.join(std::str::from_utf8(&head_path).unwrap().trim());
    println!("cargo:rerun-if-changed={}", head_path.display());
    for git_path in ["index", "packed-refs"] {
        let raw = command(&root, "git", &["rev-parse", "--git-path", git_path]);
        let p = root.join(std::str::from_utf8(&raw).unwrap().trim());
        println!("cargo:rerun-if-changed={}", p.display());
    }
    let sym = Command::new("git")
        .args(["symbolic-ref", "-q", "HEAD"])
        .current_dir(&root)
        .output()
        .expect("symbolic HEAD");
    if sym.status.success() {
        let name = std::str::from_utf8(&sym.stdout).unwrap().trim();
        let raw = command(&root, "git", &["rev-parse", "--git-path", name]);
        let p = root.join(std::str::from_utf8(&raw).unwrap().trim());
        println!("cargo:rerun-if-changed={}", p.display());
    } else {
        assert_eq!(sym.status.code(), Some(1), "cannot resolve symbolic HEAD");
    }
    for name in [
        "RUSTC",
        "RUSTC_WRAPPER",
        "RUSTC_WORKSPACE_WRAPPER",
        "RUSTFLAGS",
        "CARGO_ENCODED_RUSTFLAGS",
        "CARGO_HOME",
    ] {
        println!("cargo:rerun-if-env-changed={name}");
    }
    // Cargo's effective external configuration can influence compilation.
    // Watch its files, record their content digest in build settings below.
    let mut external_config = Vec::new();
    if let Some(home) = env::var_os("CARGO_HOME").or_else(|| {
        env::var_os("USERPROFILE").map(|p| Path::new(&p).join(".cargo").into_os_string())
    }) {
        for name in ["config", "config.toml"] {
            let path = Path::new(&home).join(name);
            if path.is_file() {
                println!("cargo:rerun-if-changed={}", path.display());
                add(&mut external_config, name.as_bytes());
                external_config.extend_from_slice(&fingerprint::sha256(
                    &fs::read(path).expect("Cargo config"),
                ));
            }
        }
    }
    let revision = command(&root, "git", &["rev-parse", "HEAD"]);
    let revision = std::str::from_utf8(&revision).unwrap().trim();
    let dirty = !command(
        &root,
        "git",
        &[
            "status",
            "--porcelain",
            "--",
            "crates",
            "assets",
            "Cargo.toml",
            "Cargo.lock",
            ".cargo",
        ],
    )
    .is_empty();
    let mut build = b"RACING-BUILD-CONFIG-v1\0".to_vec();
    let rustc = env::var("RUSTC").expect("RUSTC unavailable");
    add(&mut build, &command(&root, &rustc, &["-vV"]));
    add(&mut build, &external_config);
    let mut flags: Vec<_> = env::vars()
        .filter(|(k, _)| {
            [
                "TARGET",
                "HOST",
                "PROFILE",
                "OPT_LEVEL",
                "DEBUG",
                "RUSTC_WRAPPER",
                "RUSTC_WORKSPACE_WRAPPER",
                "CARGO_ENCODED_RUSTFLAGS",
                "RUSTFLAGS",
            ]
            .contains(&k.as_str())
                || k.starts_with("CARGO_CFG_")
                || k.starts_with("CARGO_FEATURE_")
                || k.starts_with("CARGO_PROFILE_")
        })
        .collect();
    flags.sort();
    for (name, value) in flags {
        add(&mut build, name.as_bytes());
        add(&mut build, value.as_bytes());
    }
    println!("cargo:rustc-env=SNAPSHOT_BUILD_REVISION={revision}");
    println!("cargo:rustc-env=SNAPSHOT_BUILD_DIRTY={dirty}");
    println!(
        "cargo:rustc-env=SNAPSHOT_BUILD_CODE={}",
        hex(&manifest(&root, &code_paths))
    );
    println!(
        "cargo:rustc-env=SNAPSHOT_BUILD_ASSETS={}",
        hex(&manifest(&root, &["assets"]))
    );
    println!(
        "cargo:rustc-env=SNAPSHOT_BUILD_CONFIG={}",
        hex(&fingerprint::sha256(&build))
    );
}
