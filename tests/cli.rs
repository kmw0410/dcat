use std::{
    io::Write,
    process::{Command, Stdio},
};
fn run(args: &[&str], input: &str) -> std::process::Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_dcat"))
        .args(args)
        .env(
            "XDG_CONFIG_HOME",
            std::env::temp_dir().join(format!("dcat-test-{}", std::process::id())),
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}
#[test]
fn stdin_is_plain() {
    let r = run(&[], "# Hello\n");
    assert!(r.status.success());
    assert_eq!(r.stdout, b"# Hello\n");
}
#[test]
fn source_preserves_markdown() {
    let r = run(
        &["--source", "--language", "markdown", "--no-color"],
        "# Hello\n\n**bold**\n",
    );
    assert!(r.status.success());
    assert_eq!(r.stdout, b"# Hello\n\n**bold**\n");
}
#[test]
fn renders_markdown() {
    let r = run(
        &["--render", "--language", "markdown"],
        "# Hello\n\n**bold**\n",
    );
    assert!(r.status.success());
    let text = String::from_utf8(r.stdout).unwrap();
    assert!(text.contains("Hello"));
    assert!(!text.contains("**"));
    assert!(!text.contains("# Hello"));
}
#[test]
fn modes_conflict() {
    assert!(!run(&["--render", "--source"], "").status.success());
}
#[test]
fn missing_file() {
    assert!(!run(&["/nonexistent/dcat-test-file"], "").status.success());
}
#[test]
fn configure_requires_terminal() {
    assert!(!run(&["configure"], "").status.success());
}
