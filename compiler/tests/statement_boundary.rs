//! A statement ends at the line after an indented block (§6.3).
//!
//! After `x = if c:` … `else:` … the next line, at the statement's own indentation, starts a new
//! statement. The parser kept parsing the expression across that boundary: a following
//! `(a, b)` became a call on the `if`-block (`} else { 5 }(a, b);`), and a following
//! `*value = u` or `[a, b][i]` became a multiplication or an index, failing to parse. The
//! formatter produces exactly this layout when it expands an over-wide single-line `if`, so a
//! formatted program stopped compiling. The checks are on the generated Rust and on rustc
//! accepting it, since a lowering that merely parses is what let the first shape through.

use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static NONCE: AtomicUsize = AtomicUsize::new(0);

fn lower(src: &str) -> String {
    let out = uredo::compile(src, true);
    assert!(!out.has_errors(), "compile errors for:\n{}\n--- raw ---\n{}", src, out.raw);
    out.rust
}

fn rustc_accepts(rust: &str) {
    let n = NONCE.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("uredo_boundary_{}_{}", std::process::id(), n));
    std::fs::create_dir_all(&dir).expect("scratch");
    let file = dir.join("t.rs");
    std::fs::write(&file, format!("#![allow(dead_code)]\n{}", rust)).expect("write");
    let out = Command::new("rustc")
        .args(["--edition", "2024", "--crate-type", "lib", "--emit", "metadata", "-o"])
        .arg(dir.join("t.rmeta"))
        .arg(&file)
        .output()
        .expect("run rustc");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(out.status.success(), "rustc rejected:\n{}\n{}", rust, String::from_utf8_lossy(&out.stderr));
}

const BLOCK_IF_THEN_TUPLE: &str = "\
fn parameters(average: u64) -> (u8, usize):
    big = 3u8
    index = if average <= 1u64 << big:
        0
    else:
        5usize
    (big, index)
";

#[test]
fn a_tuple_after_a_block_if_is_a_new_statement() {
    let rust = lower(BLOCK_IF_THEN_TUPLE);
    assert!(rust.contains("let index = if average <= 1u64 << big { 0 } else { 5usize };"), "{}", rust);
    assert!(rust.contains("\n    (big, index)\n"), "{}", rust);
    rustc_accepts(&rust);
}

#[test]
fn a_deref_assignment_after_a_block_if_is_a_new_statement() {
    let rust = lower(
        "\
fn deref(value: &mut i64, a: i64):
    u = if a > 0:
        1i64
    else:
        2i64
    *value = u
",
    );
    assert!(rust.contains("*value = u;"), "{}", rust);
    rustc_accepts(&rust);
}

#[test]
fn an_array_literal_after_a_block_if_is_a_new_statement() {
    let rust = lower(
        "\
fn index(v: [i64], a: i64) -> i64:
    u = if a > 0:
        1usize
    else:
        2usize
    [v[0], v[1]][u - 1]
",
    );
    assert!(rust.contains("\n    [v[0], v[1]][u - 1]\n"), "{}", rust);
    rustc_accepts(&rust);
}

#[test]
fn a_tuple_after_a_match_block_is_a_new_statement() {
    let rust = lower(
        "\
fn matched(a: i64) -> (i64, i64):
    u = match a:
        0: 1
        _: 2
    (u, a)
",
    );
    assert!(rust.contains("\n    (u, a)\n"), "{}", rust);
    rustc_accepts(&rust);
}

/// Continuations that do cross a block must keep working: a trailing block argument closed by
/// `)` and continued by `.collect()` or `?`, and a method call on the next statement.
#[test]
fn continuations_after_a_closing_parenthesis_are_unchanged() {
    let rust = lower(
        "\
fn trailing(v: [i64]) -> Vec<i64>:
    v.iter().map((x =>
        y = *x + 1
        y * 2
    )).collect()

fn matched_arg(v: Option<i64>) -> Result<i64, String>:
    r = Ok::<i64, String>(match v:
        Some(x): x
        None: 0
    )?
    Ok(r)
",
    );
    assert!(rust.contains(".collect()"), "{}", rust);
    assert!(rust.contains("})?;"), "{}", rust);
    rustc_accepts(&rust);
}

/// The formatter expands an over-wide single-line `if` into the block layout above; the result
/// must still compile to the same Rust as the single-line source.
#[test]
fn formatting_an_over_wide_if_expression_keeps_it_compiling() {
    let wide = "\
fn parameters(average: u64) -> (u8, usize):
    big = (63 - average.max(1).leading_zeros()).min(31) as u8
    index = if average <= 1u64 << big: 0 else: (((average - (1u64 << big)) * 16) >> big).min(15) as usize
    (big.saturating_sub(2), index)
";
    let n = NONCE.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("uredo_boundary_fmt_{}_{}", std::process::id(), n));
    std::fs::create_dir_all(&dir).expect("scratch");
    let file = dir.join("t.ure");
    std::fs::write(&file, wide).expect("write");
    let status = Command::new(env!("CARGO_BIN_EXE_uredo")).args(["fmt", file.to_str().unwrap()]).status().expect("run uredo fmt");
    assert!(status.success());
    let formatted = std::fs::read_to_string(&file).expect("read");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(formatted.contains("    else:\n"), "formatter no longer expands; test needs a wider line:\n{}", formatted);
    let before = lower(wide);
    let after = lower(&formatted);
    assert_eq!(before, after);
    rustc_accepts(&after);
}
