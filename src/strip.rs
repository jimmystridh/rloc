use crate::counter::{State, scan_line};
use crate::languages::Language;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::ops::Range;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StripMode {
    Comments,
    Code,
}

/// Where `strip_file` writes: `<path>.<output_ext>`, so never over `path` itself.
pub fn stripped_path(path: &Path, output_ext: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".");
    name.push(output_ext);
    PathBuf::from(name)
}

pub fn strip_file(
    path: &Path,
    language: &Language,
    mode: StripMode,
    output_ext: &str,
) -> std::io::Result<()> {
    let stripped = strip(BufReader::new(File::open(path)?), language, mode)?;
    std::fs::write(stripped_path(path, output_ext), stripped)
}

fn strip(reader: impl BufRead, language: &Language, mode: StripMode) -> std::io::Result<String> {
    let mut output = String::new();
    let mut state = State::Code;

    for line in reader.lines() {
        let line = line?;
        let trimmed = line.trim();

        if trimmed.is_empty() {
            output.push('\n');
            continue;
        }

        let indent = line.len() - line.trim_start().len();
        let mut comments = Vec::new();
        (state, _) = scan_line(trimmed, state, language, |range| {
            comments.push(range.start + indent..range.end + indent);
        });

        let kept = match mode {
            StripMode::Comments => without(&line, &comments),
            StripMode::Code => only(&line, &comments),
        };
        if !kept.trim().is_empty() {
            output.push_str(&kept);
            output.push('\n');
        }
    }

    Ok(output)
}

fn without(line: &str, comments: &[Range<usize>]) -> String {
    let mut kept = String::new();
    let mut from = 0;
    for comment in comments {
        kept.push_str(&line[from..comment.start]);
        from = comment.end;
    }
    kept.push_str(&line[from..]);

    if comments.is_empty() {
        kept
    } else {
        kept.trim_end().to_string()
    }
}

fn only(line: &str, comments: &[Range<usize>]) -> String {
    let is_whole_line = comments.len() == 1 && comments[0].len() == line.trim().len();
    if is_whole_line {
        return line.to_string();
    }
    comments
        .iter()
        .map(|comment| &line[comment.clone()])
        .collect::<Vec<_>>()
        .join(" ")
}
