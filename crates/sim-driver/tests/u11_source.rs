//! U11 (Phase 6A-4, `docs/phase-6-tyres-fuel.md` §1 Note 2, §5): the Driver must never read the
//! true consumable state for its grip estimate. A source test over `crates/sim-driver/src`:
//! comments and `#[cfg(test)]` items (and the test-only files `tests.rs` / `*_tests.rs`) are
//! removed, then the forbidden names are searched.
//!
//! - `consumables` (`VehicleState::consumables`) and `friction_limit` must not appear at all.
//! - `grip_usage` already has one legitimate non-estimate reader that predates Phase 6: the
//!   confidence update in `Driver::assemble_truth` (`grip_usage_max`, "was this a clean
//!   tick"; `perception.rs` only defines the field of `PerceivedSelf`). It is allow-listed by
//!   exact file and count, and the belief module `grip_belief.rs` is additionally scanned
//!   with no allowance at all.

use std::fs;
use std::path::{Path, PathBuf};

/// Removes `//` and `/* */` comments, keeping string and char literals intact.
fn strip_comments(src: &str) -> String {
    let b: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        let next = b.get(i + 1).copied();
        match (c, next) {
            ('/', Some('/')) => {
                while i < b.len() && b[i] != '\n' {
                    i += 1;
                }
            }
            ('/', Some('*')) => {
                i += 2;
                while i + 1 < b.len() && !(b[i] == '*' && b[i + 1] == '/') {
                    i += 1;
                }
                i += 2;
            }
            ('"', _) => {
                out.push(c);
                i += 1;
                while i < b.len() && b[i] != '"' {
                    if b[i] == '\\' && i + 1 < b.len() {
                        out.push(b[i]);
                        i += 1;
                    }
                    out.push(b[i]);
                    i += 1;
                }
                if i < b.len() {
                    out.push('"');
                    i += 1;
                }
            }
            ('\'', Some(n)) if n != '\\' && b.get(i + 2) == Some(&'\'') => {
                // 'x' char literal (so '{' / '"' do not confuse the scanners).
                out.push_str(&b[i..i + 3].iter().collect::<String>());
                i += 3;
            }
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// Removes every item annotated `#[cfg(test)]` / `#[cfg(all(test, ...))]` (a `mod x;`
/// declaration up to `;`, or a block up to its matching `}`). Input has no comments.
fn strip_cfg_test(src: &str) -> String {
    let mut out = String::new();
    let mut rest = src;
    while let Some(pos) = find_cfg_test(rest) {
        out.push_str(&rest[..pos]);
        let after = &rest[pos..];
        let brace = after.find('{');
        let semi = after.find(';');
        let end = match (brace, semi) {
            (Some(bp), Some(sp)) if sp < bp => sp + 1,
            (Some(bp), _) => bp + matching_brace(&after[bp..]),
            (None, Some(sp)) => sp + 1,
            (None, None) => after.len(),
        };
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}

fn find_cfg_test(s: &str) -> Option<usize> {
    let a = s.find("#[cfg(test)]");
    let b = s.find("#[cfg(all(test");
    match (a, b) {
        (Some(x), Some(y)) => Some(x.min(y)),
        (x, y) => x.or(y),
    }
}

/// Byte length from the `{` at the start of `s` to just past its matching `}`.
fn matching_brace(s: &str) -> usize {
    let mut depth = 0usize;
    let mut in_str = false;
    let mut prev = '\0';
    let chars: Vec<(usize, char)> = s.char_indices().collect();
    let mut k = 0;
    while k < chars.len() {
        let (idx, c) = chars[k];
        if in_str {
            if c == '\\' {
                k += 1;
            } else if c == '"' {
                in_str = false;
            }
        } else if c == '"' {
            in_str = true;
        } else if c == '\''
            && k + 2 < chars.len()
            && chars[k + 2].1 == '\''
            && chars[k + 1].1 != '\\'
        {
            k += 2; // 'x' char literal
        } else if c == '{' {
            depth += 1;
        } else if c == '}' {
            depth -= 1;
            if depth == 0 {
                return idx + 1;
            }
        }
        prev = c;
        k += 1;
    }
    let _ = prev;
    s.len()
}

fn rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).expect("src dir readable") {
        let p = e.expect("entry").path();
        if p.is_dir() {
            rs_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            let test_only = name == "tests.rs" || name.ends_with("_tests.rs");
            if !test_only {
                out.push(p);
            }
        }
    }
}

fn production_source(p: &Path) -> String {
    let raw = fs::read_to_string(p).expect("source readable");
    strip_cfg_test(&strip_comments(&raw))
}

fn count(hay: &str, needle: &str) -> usize {
    hay.matches(needle).count()
}

#[test]
fn the_driver_does_not_read_the_true_consumable_state() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rs_files(&src, &mut files);
    assert!(files.len() >= 20, "found {} source files", files.len());
    assert!(
        files.iter().any(|f| f.ends_with("grip_belief.rs")),
        "the belief module is part of the scan"
    );

    let mut grip_usage_hits: Vec<(String, usize)> = Vec::new();
    for f in &files {
        let code = production_source(f);
        let name = f
            .strip_prefix(&src)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        assert_eq!(count(&code, "consumables"), 0, "{name} reads `consumables`");
        assert_eq!(
            count(&code, "friction_limit"),
            0,
            "{name} reads `friction_limit`"
        );
        // The snapshot-only owner schema serializes this already-perceived confidence
        // sample. It is not an additional truth reader or grip-estimation input.
        if name == "perception/checkpoint_schema.rs" {
            assert_eq!(
                count(&code, "7 => grip_usage_max"),
                1,
                "checkpoint may encode only the named PerceivedSelf field"
            );
        }
        let n = count(&code, "grip_usage");
        if n > 0 {
            grip_usage_hits.push((name, n));
        }
    }

    // `grip_usage`: only the pre-Phase-6 confidence input, nowhere near the belief.
    // `driver.rs`: `grip_usage_max` (x2: the truth assembly, the `clean` test) + the
    // `.grip_usage` wheel field read; `perception.rs`: the `PerceivedSelf` field.
    grip_usage_hits.sort();
    let names: Vec<&str> = grip_usage_hits.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        [
            "driver.rs",
            "perception.rs",
            "perception/checkpoint_schema.rs"
        ],
        "unexpected `grip_usage` users: {grip_usage_hits:?}"
    );
    let driver_hits = grip_usage_hits[0].1;
    assert_eq!(driver_hits, 4, "driver.rs grip_usage sites changed");
    assert_eq!(
        grip_usage_hits[1].1, 2,
        "perception.rs grip_usage sites changed"
    );
    assert_eq!(
        grip_usage_hits[2].1, 1,
        "perception checkpoint grip_usage sites changed"
    );
}

#[test]
fn the_belief_module_is_clean_of_every_forbidden_name() {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/grip_belief.rs");
    let code = production_source(&p);
    assert!(
        code.contains("g_prior"),
        "the scan sees the production code"
    );
    for name in [
        "consumables",
        "friction_limit",
        "grip_usage",
        "grip_factor",
        "wear",
    ] {
        assert_eq!(count(&code, name), 0, "grip_belief.rs mentions `{name}`");
    }
}

#[test]
fn the_scanner_strips_comments_and_cfg_test_items() {
    let src = "let a = 1; // consumables\n/* friction_limit */ fn f() { let s = \"{\"; }\n\
               #[cfg(test)]\nmod t { fn g() { let x = state.consumables; } }\nfn h() {}\n";
    let code = strip_cfg_test(&strip_comments(src));
    assert!(!code.contains("consumables") && !code.contains("friction_limit"));
    assert!(code.contains("fn f()") && code.contains("fn h()"));
    // A violation in production code is seen.
    let bad = strip_cfg_test(&strip_comments("fn p(s: &S) -> f64 { s.consumables }"));
    assert_eq!(count(&bad, "consumables"), 1);
}
