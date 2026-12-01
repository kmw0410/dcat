use std::{
    io::{BufRead, BufReader, Write},
    process::{Command, Stdio},
    sync::mpsc,
    time::Duration,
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
#[test]
fn language_list_and_validation() {
    let list = run(&["--list-languages"], "");
    assert!(list.status.success());
    let text = String::from_utf8(list.stdout).unwrap();
    for language in ["TOML:", "TypeScript:", "TypeScriptReact:", "Nix:"] {
        assert!(text.contains(language), "missing {language}");
    }
    let invalid = run(&["--language", "not-a-language"], "text\n");
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("--list-languages"));
}
#[test]
fn direct_images_are_rejected_with_guidance() {
    let path = std::env::temp_dir().join(format!("dcat-test-{}.png", std::process::id()));
    std::fs::write(&path, b"not an actual image").unwrap();
    let result = run(&[path.to_str().unwrap()], "");
    std::fs::remove_file(path).unwrap();
    assert!(!result.status.success());
    let error = String::from_utf8_lossy(&result.stderr);
    assert!(error.contains("direct image viewing is unsupported"));
    assert!(error.contains("Markdown"));
}
#[test]
fn markdown_tasks_strike_and_links_render() {
    let result = run(
        &["--render", "--language", "markdown"],
        "- [x] done\n- [ ] pending\n\n~~old~~ [site](https://example.com)\n",
    );
    assert!(result.status.success());
    let text = String::from_utf8(result.stdout).unwrap();
    for expected in ["☑", "☐", "old", "site (https://example.com)"] {
        assert!(text.contains(expected), "missing {expected}: {text}");
    }
    assert!(!text.contains("~~old~~"));
}
#[test]
fn source_pipe_flushes_before_eof() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_dcat"))
        .env(
            "XDG_CONFIG_HOME",
            std::env::temp_dir().join(format!("dcat-test-{}", std::process::id())),
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let stdout = child.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut line = String::new();
        BufReader::new(stdout).read_line(&mut line).unwrap();
        tx.send(line).unwrap();
    });
    child.stdin.as_mut().unwrap().write_all(b"first\n").unwrap();
    let first = rx.recv_timeout(Duration::from_secs(3));
    drop(child.stdin.take());
    child.wait().unwrap();
    assert_eq!(first.unwrap(), "first\n");
}
#[test]
fn multiple_files_follow_input_order() {
    let dir = std::env::temp_dir().join(format!("dcat-multi-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let first = dir.join("first.txt");
    let second = dir.join("second.txt");
    std::fs::write(&first, "first\n").unwrap();
    std::fs::write(&second, "second\n").unwrap();
    let result = run(&[first.to_str().unwrap(), second.to_str().unwrap()], "");
    std::fs::remove_dir_all(dir).unwrap();
    assert!(result.status.success());
    assert_eq!(result.stdout, b"first\nsecond\n");
}
