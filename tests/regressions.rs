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

fn git(dir: &Path, args: &[&str]) {
    let status = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .status()
        .unwrap();
    assert!(status.success());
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

#[test]
fn git_mode_lists_the_given_folder() {
    let temp = TempDir::new().unwrap();
    let repo = temp.path().join("repo");
    write(&repo, "src/main.rs", "fn main() {}\n");
    write(&repo, "src/smörgås.rs", "fn lunch() {}\nfn dinner() {}\n");
    write(&repo, "other/lib.py", "x = 1\n");
    write(&repo, "src/ignored.rs", "fn ignored() {}\n");
    write(&repo, ".gitignore", "ignored.rs\n");
    git(&repo, &["init", "--quiet"]);
    write(temp.path(), "elsewhere/app.js", "var x = 1;\n");
    git(&temp.path().join("elsewhere"), &["init", "--quiet"]);

    for mode in ["git", "auto"] {
        let csv = stdout(rloc().current_dir(temp.path().join("elsewhere")).args([
            "--vcs",
            mode,
            "--csv",
            "../repo/src",
        ]));
        assert!(csv.contains("SUM,2,0,0,3"), "{mode}: {csv}");
    }
}
