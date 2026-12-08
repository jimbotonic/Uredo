//! Build through Cargo itself: an explicitly borrowed Rust ABI spans two Uredo modules.
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn run(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_uredo"))
        .current_dir(dir)
        .env("UREDO_TEST_BIN", env!("CARGO_BIN_EXE_uredo"))
        .env("CARGO_TARGET_DIR", dir.join("target"))
        .args(args)
        .output()
        .unwrap()
}

fn success(output: Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn cargo_rebuilds_callers_and_reports_the_original_source() {
    let dir = std::env::temp_dir().join(format!("uredo-cargo-test-{}", std::process::id()));
    let src = dir.join("src");
    fs::create_dir_all(&src).unwrap();
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname='audio'\nversion='0.1.0'\nedition='2024'\n[workspace]\n",
    )
    .unwrap();
    fs::write(
        dir.join("build.rs"),
        r#"fn main() {
        assert!(std::process::Command::new(std::env::var_os("UREDO_TEST_BIN").unwrap())
            .arg("emit").status().unwrap().success());
    }"#,
    )
    .unwrap();
    fs::write(
        src.join("lib.rs"),
        "include!(concat!(env!(\"OUT_DIR\"), \"/uredo/lib.rs\"));",
    )
    .unwrap();
    fs::write(src.join("lib.ure"), "mod data\nmod obsolete\npub fn read() -> usize:\n    text = String::from(\"abc\")\n    data::count(text)\n").unwrap();
    fs::write(src.join("obsolete.ure"), "# An empty module\n").unwrap();
    fs::write(
        src.join("data.ure"),
        "pub fn count(s: str) -> usize: s.len()\n",
    )
    .unwrap();
    let rust = success(run(&dir, &["rust", "src/lib.ure"]));
    assert!(rust.contains("data::count(&text)"));
    success(run(&dir, &["cargo", "check", "--offline"]));
    let build = fs::read_dir(dir.join("target/debug/build")).unwrap();
    let output = build
        .filter_map(Result::ok)
        .map(|e| e.path().join("out/uredo"))
        .find(|p| p.is_dir())
        .unwrap();
    assert_eq!(fs::read_to_string(output.join("lib.rs")).unwrap(), rust);
    assert!(output.join("obsolete.rs").exists());

    // Failed lowering must not publish a mixture of old and new module output.
    let saved_maps = fs::read(output.join("maps.json")).unwrap();
    fs::write(src.join("data.ure"), "pub fn count(:\n").unwrap();
    let failed = run(&dir, &["cargo", "check", "--offline"]);
    assert!(!failed.status.success());
    assert_eq!(fs::read(output.join("maps.json")).unwrap(), saved_maps);
    assert_eq!(fs::read_to_string(output.join("lib.rs")).unwrap(), rust);

    // Only the callee is edited. Its new owned parameter changes the caller's lowering.
    fs::write(
        src.join("data.ure"),
        "pub fn count(s: take String) -> usize: s.len()\n",
    )
    .unwrap();
    success(run(&dir, &["cargo", "check", "--offline"]));
    assert!(
        fs::read_to_string(output.join("lib.rs"))
            .unwrap()
            .contains("data::count(text)")
    );

    fs::remove_file(src.join("obsolete.ure")).unwrap();
    fs::write(
        src.join("lib.ure"),
        "mod data\npub fn wrong() -> usize:\n    text = String::from(\"abc\")\n    text\n",
    )
    .unwrap();
    let check = run(&dir, &["cargo", "check", "--offline"]);
    let diag = String::from_utf8(check.stderr).unwrap();
    assert!(!check.status.success());
    assert!(
        diag.contains("lib.ure:4:") && diag.contains("E0308"),
        "{diag}"
    );
    assert!(!output.join("obsolete.rs").exists());

    // Unknown iterator items can be mutable reborrows. Shared and owned values still fail.
    let mutable = "fn bump(part: inout [i64]):\n    part[0] += 1\n@test\nfn updates():\n    var values = [0i64; 2]\n    for part in values.chunks_mut(1):\n        bump(part)\n        bump(part)\n    assert_eq!(values, [2, 2])\n";
    fs::write(src.join("lib.ure"), mutable).unwrap();
    success(run(&dir, &["cargo", "test", "--offline"]));
    for iter in ["chunks(1)", "iter().copied()"] {
        fs::write(src.join("lib.ure"), mutable.replace("chunks_mut(1)", iter)).unwrap();
        let bad = run(&dir, &["cargo", "test", "--offline"]);
        assert!(!bad.status.success());
        let diagnostic = String::from_utf8(bad.stderr).unwrap();
        assert!(diagnostic.contains("lib.ure:7:"), "{diagnostic}");
    }
    fs::remove_dir_all(dir).unwrap();
}
