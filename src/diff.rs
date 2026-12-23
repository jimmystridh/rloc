use crate::counter::{FileStats, count_lines};
use crate::walker::{FileEntry, WalkerConfig, walk_files};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub struct DiffStats {
    pub same: LanguageDiff,
    pub modified: LanguageDiff,
    pub added: LanguageDiff,
    pub removed: LanguageDiff,
}

#[derive(Debug, Clone, Default)]
pub struct LanguageDiff {
    pub files: u64,
    pub code: u64,
    pub comments: u64,
    pub blanks: u64,
}

impl LanguageDiff {
    pub fn add(&mut self, stats: &FileStats) {
        self.files += 1;
        self.code += stats.code;
        self.comments += stats.comments;
        self.blanks += stats.blanks;
    }

    #[allow(dead_code)]
    pub fn total(&self) -> u64 {
        self.code + self.comments + self.blanks
    }
}

#[derive(Debug)]
pub struct DiffResult {
    pub by_language: HashMap<String, DiffStats>,
    pub totals: DiffStats,
}

pub fn compute_diff(config1: &WalkerConfig, config2: &WalkerConfig, verbose: bool) -> DiffResult {
    let files1 = walk_files(config1);
    let files2 = walk_files(config2);

    let before = collect_stats(&files1, &config1.paths, verbose);
    let after = collect_stats(&files2, &config2.paths, verbose);
    let old_paths: HashSet<&Path> = before.iter().map(|f| f.relative.as_path()).collect();
    let new_stats: HashMap<&Path, &FileStats> = after
        .iter()
        .map(|f| (f.relative.as_path(), &f.stats))
        .collect();

    let mut by_language: HashMap<String, DiffStats> = HashMap::new();
    let mut totals = DiffStats::default();

    // Process files from set 1
    for ComparedFile { relative, stats } in &before {
        let entry = by_language.entry(stats.language.clone()).or_default();

        if let Some(stats2) = new_stats.get(relative.as_path()) {
            if stats.code == stats2.code
                && stats.comments == stats2.comments
                && stats.blanks == stats2.blanks
            {
                entry.same.add(stats);
                totals.same.add(stats);
            } else {
                entry.modified.add(stats);
                totals.modified.add(stats);
            }
        } else {
            entry.removed.add(stats);
            totals.removed.add(stats);
        }
    }

    // Process files only in set 2 (added)
    for ComparedFile { relative, stats } in &after {
        if !old_paths.contains(relative.as_path()) {
            let entry = by_language.entry(stats.language.clone()).or_default();
            entry.added.add(stats);
            totals.added.add(stats);
        }
    }

    DiffResult {
        by_language,
        totals,
    }
}

struct ComparedFile {
    relative: PathBuf,
    stats: FileStats,
}

fn collect_stats(files: &[FileEntry], roots: &[PathBuf], verbose: bool) -> Vec<ComparedFile> {
    let mut result = Vec::new();

    for entry in files {
        match count_lines(&entry.path, entry.language) {
            Ok(stats) if stats.total() > 0 => {
                result.push(ComparedFile {
                    relative: path_below_root(&entry.path, roots),
                    stats,
                });
            }
            Err(e) if verbose => {
                eprintln!("warning: {}: {}", entry.path.display(), e);
            }
            _ => {}
        }
    }

    result
}

/// The part of `path` that both sides of a comparison share.
fn path_below_root(path: &Path, roots: &[PathBuf]) -> PathBuf {
    let below = roots.iter().find_map(|root| path.strip_prefix(root).ok());
    match below {
        Some(relative) if relative.as_os_str().is_empty() => {
            PathBuf::from(path.file_name().unwrap_or(path.as_os_str()))
        }
        Some(relative) => relative.to_path_buf(),
        None => path.to_path_buf(),
    }
}

pub fn render_diff(result: &DiffResult) {
    println!();
    println!(
        "{:<14} {:>10} {:>10} {:>10} {:>10}",
        "Language", "Same", "Modified", "Added", "Removed"
    );
    println!("{}", "─".repeat(58));

    let mut langs: Vec<_> = result.by_language.iter().collect();
    langs.sort_by(|a, b| {
        let total_a = a.1.same.code + a.1.modified.code + a.1.added.code + a.1.removed.code;
        let total_b = b.1.same.code + b.1.modified.code + b.1.added.code + b.1.removed.code;
        total_b.cmp(&total_a)
    });

    for (lang, stats) in langs {
        println!(
            "{:<14} {:>10} {:>10} {:>10} {:>10}",
            lang,
            format_diff_count(stats.same.code),
            format_diff_count(stats.modified.code),
            format_diff_count(stats.added.code),
            format_diff_count(stats.removed.code),
        );
    }

    println!("{}", "─".repeat(58));
    println!(
        "{:<14} {:>10} {:>10} {:>10} {:>10}",
        "SUM",
        format_diff_count(result.totals.same.code),
        format_diff_count(result.totals.modified.code),
        format_diff_count(result.totals.added.code),
        format_diff_count(result.totals.removed.code),
    );
}

fn format_diff_count(n: u64) -> String {
    if n == 0 {
        "-".to_string()
    } else {
        n.to_string()
    }
}
