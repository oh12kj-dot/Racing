//! ADR-0007 §3 — cbindgen で生成した C ヘッダが `include/sim_ffi.h` と一致することを
//! 検証する。手動でヘッダを書き換えても、この `cargo test` が次回実行時に検出する
//! （ヘッダドリフトを CI / `cargo test` で捕まえる。ビルドのたびには再生成しない）。
//!
//! ヘッダを更新する必要があるとき（`ffi` モジュールの公開シグネチャを変えたとき）は:
//!
//! ```text
//! cargo test -p sim-ffi -- --ignored write_header
//! ```
//!
//! を実行してから、通常の `cargo test -p sim-ffi` で `header_matches_checked_in_file`
//! が通ることを確認する。

use std::path::PathBuf;

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn generate() -> String {
    let bindings = cbindgen::Builder::new()
        .with_crate(crate_dir())
        .with_config(
            cbindgen::Config::from_file(crate_dir().join("cbindgen.toml"))
                .expect("cbindgen.toml must parse"),
        )
        .generate()
        .expect("cbindgen must generate the header from crates/sim-ffi/src/lib.rs");
    let mut buf = Vec::new();
    bindings.write(&mut buf);
    String::from_utf8(buf).expect("cbindgen output must be valid UTF-8")
}

/// 通常テスト: commit 済みのヘッダが最新であることだけを確認する（ファイルは書かない）。
#[test]
fn header_matches_checked_in_file() {
    let generated = generate();
    let checked_in_path = crate_dir().join("include").join("sim_ffi.h");
    let checked_in = std::fs::read_to_string(&checked_in_path).unwrap_or_default();

    assert_eq!(
        generated.replace("\r\n", "\n"),
        checked_in.replace("\r\n", "\n"),
        "\ncrates/sim-ffi/include/sim_ffi.h is stale.\n\
         Regenerate with: cargo test -p sim-ffi -- --ignored write_header\n\
         then re-run `cargo test -p sim-ffi` and commit the updated header.\n"
    );
}

/// ヘッダを実際に書き出す。既定では実行しない（`cargo test` に含めると
/// 意図せずファイルを書き換えてしまうため `#[ignore]`）。
#[test]
#[ignore = "writes crates/sim-ffi/include/sim_ffi.h — run explicitly to regenerate"]
fn write_header() {
    let generated = generate();
    let out_path = crate_dir().join("include").join("sim_ffi.h");
    std::fs::write(&out_path, generated).expect("must be able to write include/sim_ffi.h");
    println!("wrote {}", out_path.display());
}
