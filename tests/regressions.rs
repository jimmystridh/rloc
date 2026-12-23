use assert_cmd::Command;
use predicates::prelude::*;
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

fn read(root: &Path, name: &str) -> String {
    fs::read_to_string(root.join(name)).unwrap()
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
fn stripping_into_the_source_extension_keeps_the_source() {
    for option in ["--strip-comments", "--strip-code"] {
        let temp = TempDir::new().unwrap();
        let source = "// note\nfn main() {}\n";
        write(temp.path(), "main.rs", source);

        rloc()
            .args([option, "rs"])
            .arg(temp.path())
            .assert()
            .success();

        assert_eq!(read(temp.path(), "main.rs"), source);
        assert!(temp.path().join("main.rs.rs").exists());
    }
}

#[test]
fn stripping_never_overwrites_another_source_file() {
    let temp = TempDir::new().unwrap();
    write(temp.path(), "Makefile", "# note\nall:\n");
    write(temp.path(), "Makefile.mk", "# other\nclean:\n");

    rloc()
        .args(["--strip-comments", "mk"])
        .arg(temp.path())
        .assert()
        .success()
        .stderr(predicate::str::contains("1 errors"));

    assert_eq!(read(temp.path(), "Makefile.mk"), "# other\nclean:\n");
}

#[test]
fn stripping_separates_code_from_comments() {
    let temp = TempDir::new().unwrap();
    write(
        temp.path(),
        "main.rs",
        concat!(
            "let url = \"http://example.com\"; // where\n",
            "    let a = 1; /* one */ let b = 2;\n",
            "/* starts\n",
            "   ends */ let c = 3;\n",
            "let plain = \"/* text */\";\n",
        ),
    );

    rloc()
        .args(["--strip-comments", "code"])
        .arg(temp.path())
        .assert()
        .success();
    rloc()
        .args(["--strip-code", "notes"])
        .arg(temp.path())
        .assert()
        .success();

    assert_eq!(
        read(temp.path(), "main.rs.code"),
        concat!(
            "let url = \"http://example.com\";\n",
            "    let a = 1;  let b = 2;\n",
            "    let c = 3;\n",
            "let plain = \"/* text */\";\n",
        )
    );
    assert_eq!(
        read(temp.path(), "main.rs.notes"),
        "// where\n/* one */\n/* starts\nends */\n"
    );
}

fn tar_with(path: &Path, members: &[(&str, &str)]) {
    let mut builder = tar::Builder::new(fs::File::create(path).unwrap());
    for (name, content) in members {
        let mut header = tar::Header::new_old();
        header.as_old_mut().name[..name.len()].copy_from_slice(name.as_bytes());
        header.set_size(content.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        builder.append(&header, content.as_bytes()).unwrap();
    }
    builder.finish().unwrap();
}

#[test]
fn archive_members_stay_inside_the_extraction_folder() {
    let temp = TempDir::new().unwrap();
    let scratch = temp.path().join("scratch");
    fs::create_dir(&scratch).unwrap();
    let archive = temp.path().join("crafted.tar");
    tar_with(
        &archive,
        &[
            ("../../../escaped.rs", "fn escaped() {}\n"),
            ("src/main.rs", "fn main() {}\n"),
        ],
    );

    let csv = stdout(
        rloc()
            .env("TMPDIR", &scratch)
            .args(["--extract-archives", "--csv"])
            .arg(&archive),
    );

    assert!(!temp.path().join("escaped.rs").exists());
    assert!(csv.contains("Rust,1,0,0,1"), "{csv}");
}

#[test]
fn extraction_folder_is_removed_even_without_source_files() {
    let temp = TempDir::new().unwrap();
    let scratch = temp.path().join("scratch");
    fs::create_dir(&scratch).unwrap();
    let archive = temp.path().join("notes.tar");
    tar_with(&archive, &[("picture.xyz", "nothing to count")]);

    rloc()
        .env("TMPDIR", &scratch)
        .arg("--extract-archives")
        .arg(&archive)
        .assert()
        .success();

    assert_eq!(fs::read_dir(&scratch).unwrap().count(), 0);
}

#[test]
fn archives_with_the_same_name_are_both_counted() {
    let temp = TempDir::new().unwrap();
    for (folder, body) in [("a", "fn a() {}\n"), ("b", "fn b() {}\nfn c() {}\n")] {
        fs::create_dir(temp.path().join(folder)).unwrap();
        tar_with(
            &temp.path().join(folder).join("src.tar"),
            &[("lib.rs", body)],
        );
    }

    let csv = stdout(
        rloc()
            .args(["--extract-archives", "--csv"])
            .arg(temp.path().join("a/src.tar"))
            .arg(temp.path().join("b/src.tar")),
    );

    assert!(csv.contains("Rust,2,0,0,3"), "{csv}");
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

#[test]
fn report_file_holds_what_the_terminal_would_show() {
    let temp = TempDir::new().unwrap();
    let source = temp.path().join("source");
    write(&source, "main.rs", "fn main() {}\n");
    write(&source, "lib.py", "x = 1\ny = 2\n");
    let report = temp.path().join("report");

    for options in [
        vec!["--hide-rate", "--by-file"],
        vec!["--hide-rate", "--show-total", "--sort", "language"],
        vec!["--hide-rate", "--by-percent"],
        vec!["--csv", "--csv-delimiter", ";"],
        vec!["--csv", "--summary-cutoff", "2"],
        vec!["--sql", "--by-file"],
        vec!["--md", "--hide-rate", "--show-total"],
    ] {
        let shown = stdout(rloc().args(&options).args(["--threads", "1"]).arg(&source));
        rloc()
            .args(&options)
            .args(["--threads", "1", "--out"])
            .arg(&report)
            .arg(&source)
            .assert()
            .success()
            .stdout("");
        assert_eq!(fs::read_to_string(&report).unwrap(), shown, "{options:?}");
    }
}

#[test]
fn blood_source_is_counted() {
    let temp = TempDir::new().unwrap();
    write(
        temp.path(),
        "main.blood",
        concat!(
            "/// Prints a link.\n",
            "namespace app\n",
            "\n",
            "pub fn main() needs { std.sys.Stdio } {\n",
            "    // where to go\n",
            "    let quote = '\"' // not a string\n",
            "    std.sys.Stdio.println(\"http://blood-lang.org\")\n",
            "}\n",
            "const CSS: str = \"\"\"\n",
            "    /* not a comment\n",
            "    \"\"\"\n",
        ),
    );

    let csv = stdout(rloc().arg("--csv").arg(temp.path()));
    assert!(csv.contains("Blood,1,1,2,8"), "{csv}");
}
