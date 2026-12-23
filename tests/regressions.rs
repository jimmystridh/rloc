use assert_cmd::Command;
use std::fs;
use std::path::Path;
use tempfile::TempDir;

fn rloc() -> Command {
    Command::cargo_bin("rloc").unwrap()
}

fn write(root: &Path, name: &str, content: &str) {
    let path = root.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn stdout(command: &mut Command) -> String {
    String::from_utf8(command.assert().success().get_output().stdout.clone()).unwrap()
}

#[test]
fn diff_matches_files_by_path_below_the_root() {
    let temp = TempDir::new().unwrap();
    for version in ["old", "new"] {
        write(temp.path(), &format!("{version}/a/mod.rs"), "fn a() {}\n");
        write(
            temp.path(),
            &format!("{version}/b/mod.rs"),
            "fn b() {}\nfn c() {}\n",
        );
    }
    write(
        temp.path(),
        "new/c/mod.rs",
        "fn d() {}\nfn e() {}\nfn f() {}\n",
    );

    let diff = stdout(
        rloc()
            .arg(temp.path().join("old"))
            .arg("--diff")
            .arg(temp.path().join("new")),
    );

    let sum: Vec<_> = diff.lines().last().unwrap().split_whitespace().collect();
    assert_eq!(sum, ["SUM", "3", "-", "3", "-"]);
}
