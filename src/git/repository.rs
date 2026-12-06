use std::collections::HashMap;
use std::path::{Path, PathBuf};
use git2::{Repository, StatusOptions, DiffOptions, Tree};
use anyhow::{Result, anyhow};

#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)]
pub enum FileStatus {
    Modified,
    Added,
    Deleted,
    Renamed,
    Untracked,
}

impl FileStatus {
    pub fn badge(&self) -> &'static str {
        match self {
            FileStatus::Modified => "M",
            FileStatus::Added => "A",
            FileStatus::Deleted => "D",
            FileStatus::Renamed => "R",
            FileStatus::Untracked => "?",
        }
    }
}

#[derive(Debug, Clone)]
pub struct GitFile {
    pub path: String,
    pub status: FileStatus,
    pub additions: usize,
    pub deletions: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LineType {
    Header,
    Context,
    Addition,
    Deletion,
}

#[derive(Debug, Clone)]
pub struct DiffLine {
    pub line_type: LineType,
    pub old_lineno: Option<u32>,
    pub new_lineno: Option<u32>,
    pub content: String,
}

#[derive(Debug, Clone)]
pub struct DiffHunk {
    pub header: String,
    pub lines: Vec<DiffLine>,
}

pub struct GitRepoService {
    repo_path: PathBuf,
}

impl GitRepoService {
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self> {
        let repo = Repository::discover(path.as_ref())
            .map_err(|e| anyhow!("Failed to locate git repository: {}", e))?;
        let workdir = repo.workdir()
            .ok_or_else(|| anyhow!("Bare repositories are not supported"))?
            .to_path_buf();
        Ok(Self { repo_path: workdir })
    }

    pub fn repo_path(&self) -> &Path {
        &self.repo_path
    }

    pub fn current_branch(&self) -> Result<String> {
        let repo = Repository::open(&self.repo_path)?;
        if let Ok(head) = repo.head() {
            if let Some(name) = head.shorthand() {
                return Ok(name.to_string());
            }
        }
        Ok("HEAD (detached)".to_string())
    }

    fn get_head_tree(repo: &Repository) -> Option<Tree<'_>> {
        repo.head().ok()?.peel_to_tree().ok()
    }

    pub fn fetch_changed_files(&self) -> Result<Vec<GitFile>> {
        let repo = Repository::open(&self.repo_path)?;
        let mut opts = StatusOptions::new();
        opts.include_untracked(true)
            .recurse_untracked_dirs(true)
            .include_ignored(false);

        let statuses = repo.statuses(Some(&mut opts))?;
        let stats = self.per_file_diff_stats(&repo).unwrap_or_default();
        let mut files = Vec::new();

        for entry in statuses.iter() {
            let status = entry.status();
            let path = entry.path().unwrap_or("unknown").to_string();

            let file_status = if status.is_index_new() {
                FileStatus::Added
            } else if status.is_wt_new() {
                FileStatus::Untracked
            } else if status.is_wt_deleted() || status.is_index_deleted() {
                FileStatus::Deleted
            } else if status.is_wt_renamed() || status.is_index_renamed() {
                FileStatus::Renamed
            } else {
                FileStatus::Modified
            };

            let (additions, deletions) = stats.get(&path).copied().unwrap_or((0, 0));

            files.push(GitFile {
                path,
                status: file_status,
                additions,
                deletions,
            });
        }

        files.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(files)
    }

    /// Computes additions/deletions for every changed file in a single diff pass,
    /// instead of running one full workdir diff per file.
    fn per_file_diff_stats(&self, repo: &Repository) -> Result<HashMap<String, (usize, usize)>> {
        let mut diff_opts = DiffOptions::new();
        diff_opts.include_untracked(true);
        diff_opts.show_untracked_content(true);
        diff_opts.recurse_untracked_dirs(true);

        let head_tree = Self::get_head_tree(repo);
        let diff = repo.diff_tree_to_workdir_with_index(head_tree.as_ref(), Some(&mut diff_opts))?;

        let mut counts: HashMap<String, (usize, usize)> = HashMap::new();
        diff.foreach(
            &mut |_, _| true,
            None,
            None,
            Some(&mut |delta, _hunk, line| {
                let path = delta
                    .new_file()
                    .path()
                    .or_else(|| delta.old_file().path())
                    .map(|p| p.to_string_lossy().to_string());
                if let Some(path) = path {
                    let entry = counts.entry(path).or_insert((0, 0));
                    match line.origin() {
                        '+' | '>' => entry.0 += 1,
                        '-' | '<' => entry.1 += 1,
                        _ => {}
                    }
                }
                true
            }),
        )?;

        Ok(counts)
    }

    pub fn fetch_file_diff(&self, path: &str, context_lines: u32) -> Result<Vec<DiffHunk>> {
        let repo = Repository::open(&self.repo_path)?;
        let mut diff_opts = DiffOptions::new();
        diff_opts.pathspec(path);
        diff_opts.context_lines(context_lines);
        diff_opts.include_untracked(true);
        diff_opts.show_untracked_content(true);
        diff_opts.recurse_untracked_dirs(true);

        let head_tree = Self::get_head_tree(&repo);
        let diff = repo.diff_tree_to_workdir_with_index(head_tree.as_ref(), Some(&mut diff_opts))?;
        Self::collect_hunks(&diff, path, false)
    }

    /// Converts a libgit2 diff into renderable hunks. With `file_separators`,
    /// a banner pseudo-hunk (`● path`) is inserted whenever the file changes,
    /// so multi-file patches stay readable.
    fn collect_hunks(diff: &git2::Diff, fallback_header: &str, file_separators: bool) -> Result<Vec<DiffHunk>> {
        let mut hunks: Vec<DiffHunk> = Vec::new();
        let mut current_hunk: Option<DiffHunk> = None;
        let mut current_file: Option<String> = None;

        diff.print(git2::DiffFormat::Patch, |delta, hunk, line| {
            let line_origin = line.origin();
            // Skip raw patch metadata: file headers ('F') and hunk headers ('H')
            // are already surfaced via DiffHunk::header.
            if line_origin == 'F' || line_origin == 'H' {
                return true;
            }

            if file_separators {
                let path = delta
                    .new_file()
                    .path()
                    .or_else(|| delta.old_file().path())
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_default();
                if current_file.as_deref() != Some(path.as_str()) {
                    if let Some(completed) = current_hunk.take() {
                        hunks.push(completed);
                    }
                    hunks.push(DiffHunk {
                        header: format!("● {}", path),
                        lines: Vec::new(),
                    });
                    current_file = Some(path);
                }
            }

            if let Some(h) = hunk {
                let header = String::from_utf8_lossy(h.header()).trim().to_string();
                if current_hunk.is_none() || current_hunk.as_ref().unwrap().header != header {
                    if let Some(completed) = current_hunk.take() {
                        hunks.push(completed);
                    }
                    current_hunk = Some(DiffHunk {
                        header,
                        lines: Vec::new(),
                    });
                }
            } else if current_hunk.is_none() {
                current_hunk = Some(DiffHunk {
                    header: format!("@@ {} @@", fallback_header),
                    lines: Vec::new(),
                });
            }

            let line_type = match line_origin {
                '+' | '>' => LineType::Addition,
                '-' | '<' => LineType::Deletion,
                ' ' => LineType::Context,
                'B' => LineType::Header,
                _ => LineType::Context,
            };

            let content = sanitize_content(&String::from_utf8_lossy(line.content()));

            let diff_line = DiffLine {
                line_type,
                old_lineno: line.old_lineno(),
                new_lineno: line.new_lineno(),
                content,
            };

            if let Some(ref mut h) = current_hunk {
                h.lines.push(diff_line);
            }

            true
        })?;

        if let Some(completed) = current_hunk {
            hunks.push(completed);
        }

        Ok(hunks)
    }

    // --- Commit History (read-only review engine) ---

    /// A page of commit metadata walking back from HEAD.
    pub fn fetch_commit_log(&self, skip: usize, limit: usize) -> Result<Vec<CommitInfo>> {
        let repo = Repository::open(&self.repo_path)?;
        let mut walk = repo.revwalk()?;
        walk.push_head()?;

        let mut out = Vec::new();
        for oid in walk.skip(skip).take(limit) {
            let oid = oid?;
            let commit = repo.find_commit(oid)?;
            let id = oid.to_string();
            out.push(CommitInfo {
                short_id: id[..7.min(id.len())].to_string(),
                id,
                summary: commit.summary().unwrap_or("(no message)").to_string(),
                author: commit.author().name().unwrap_or("unknown").to_string(),
                age: relative_age(commit.time().seconds()),
            });
        }
        Ok(out)
    }

    fn commit_diff<'r>(
        repo: &'r Repository,
        id: &str,
        opts: Option<&mut DiffOptions>,
    ) -> Result<git2::Diff<'r>> {
        let oid = git2::Oid::from_str(id)?;
        let commit = repo.find_commit(oid)?;
        let tree = commit.tree()?;
        let parent_tree = commit.parent(0).ok().and_then(|p| p.tree().ok());
        Ok(repo.diff_tree_to_tree(parent_tree.as_ref(), Some(&tree), opts)?)
    }

    /// Files touched by a commit (vs its first parent), with +/− stats.
    pub fn fetch_commit_files(&self, id: &str) -> Result<Vec<GitFile>> {
        let repo = Repository::open(&self.repo_path)?;
        let diff = Self::commit_diff(&repo, id, None)?;

        let mut files: Vec<GitFile> = diff
            .deltas()
            .map(|delta| {
                let path = delta
                    .new_file()
                    .path()
                    .or_else(|| delta.old_file().path())
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_default();
                let status = match delta.status() {
                    git2::Delta::Added => FileStatus::Added,
                    git2::Delta::Deleted => FileStatus::Deleted,
                    git2::Delta::Renamed => FileStatus::Renamed,
                    _ => FileStatus::Modified,
                };
                GitFile { path, status, additions: 0, deletions: 0 }
            })
            .collect();

        let mut counts: HashMap<String, (usize, usize)> = HashMap::new();
        diff.foreach(
            &mut |_, _| true,
            None,
            None,
            Some(&mut |delta, _hunk, line| {
                let path = delta
                    .new_file()
                    .path()
                    .or_else(|| delta.old_file().path())
                    .map(|p| p.to_string_lossy().to_string());
                if let Some(path) = path {
                    let entry = counts.entry(path).or_insert((0, 0));
                    match line.origin() {
                        '+' | '>' => entry.0 += 1,
                        '-' | '<' => entry.1 += 1,
                        _ => {}
                    }
                }
                true
            }),
        )?;

        for file in &mut files {
            if let Some(&(a, d)) = counts.get(&file.path) {
                file.additions = a;
                file.deletions = d;
            }
        }
        Ok(files)
    }

    /// Diff of a commit vs its parent — the whole patch (path: None, with
    /// per-file banners) or a single file's changes.
    pub fn fetch_commit_diff(&self, id: &str, path: Option<&str>, context_lines: u32) -> Result<Vec<DiffHunk>> {
        let repo = Repository::open(&self.repo_path)?;
        let mut opts = DiffOptions::new();
        opts.context_lines(context_lines);
        if let Some(p) = path {
            opts.pathspec(p);
        }
        let diff = Self::commit_diff(&repo, id, Some(&mut opts))?;
        Self::collect_hunks(&diff, path.unwrap_or("commit"), path.is_none())
    }
}

#[derive(Debug, Clone)]
pub struct CommitInfo {
    pub id: String,
    pub short_id: String,
    pub summary: String,
    pub author: String,
    pub age: String,
}

/// Makes raw diff text safe for terminal cells: strips CR/LF and any other
/// control characters (which desync the terminal cursor and corrupt the whole
/// frame — e.g. CRLF files), and expands tabs to spaces.
fn sanitize_content(raw: &str) -> String {
    let trimmed = raw.trim_end_matches(['\n', '\r']);
    let mut out = String::with_capacity(trimmed.len());
    for ch in trimmed.chars() {
        match ch {
            '\t' => out.push_str("    "),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// Compact relative age like "5m", "3h", "2d", "4mo", "1y".
fn relative_age(commit_secs: i64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let delta = (now - commit_secs).max(0);
    match delta {
        d if d < 60 => "now".to_string(),
        d if d < 3_600 => format!("{}m", d / 60),
        d if d < 86_400 => format!("{}h", d / 3_600),
        d if d < 86_400 * 30 => format!("{}d", d / 86_400),
        d if d < 86_400 * 365 => format!("{}mo", d / (86_400 * 30)),
        d => format!("{}y", d / (86_400 * 365)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn test_git_diff_fetching() -> Result<()> {
        let temp_dir = std::env::temp_dir().join(format!("rev_engi_test_{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos()));
        fs::create_dir_all(&temp_dir)?;

        let repo = Repository::init(&temp_dir)?;

        // Initial file commit
        let test_file = temp_dir.join("test.txt");
        fs::write(&test_file, "line 1\nline 2\n")?;

        let mut index = repo.index()?;
        index.add_path(Path::new("test.txt"))?;
        index.write()?;
        let tree_id = index.write_tree()?;
        let tree = repo.find_tree(tree_id)?;
        let sig = git2::Signature::now("Test", "test@example.com")?;
        repo.commit(Some("HEAD"), &sig, &sig, "Initial commit", &tree, &[])?;

        // Modify test.txt
        fs::write(&test_file, "line 1\nline 2 modified\n")?;

        // Create untracked file
        let untracked_file = temp_dir.join("untracked.txt");
        fs::write(&untracked_file, "untracked content line\n")?;

        let service = GitRepoService::open(&temp_dir)?;
        let files = service.fetch_changed_files()?;
        assert!(files.len() >= 2);

        let mod_diff = service.fetch_file_diff("test.txt", 3)?;
        assert!(!mod_diff.is_empty(), "Modified file diff should not be empty");

        let untracked_diff = service.fetch_file_diff("untracked.txt", 3)?;
        assert!(!untracked_diff.is_empty(), "Untracked file diff should not be empty");

        let full_diff = service.fetch_file_diff("test.txt", 1_000_000)?;
        let full_lines: usize = full_diff.iter().map(|h| h.lines.len()).sum();
        assert!(full_lines >= 3, "Full-context diff should include unchanged lines");

        // History: log, per-commit files, and commit patch
        let log = service.fetch_commit_log(0, 10)?;
        assert_eq!(log.len(), 1, "Log should contain the initial commit");
        assert_eq!(log[0].author, "Test");

        let commit_files = service.fetch_commit_files(&log[0].id)?;
        assert_eq!(commit_files.len(), 1);
        assert_eq!(commit_files[0].path, "test.txt");
        assert_eq!(commit_files[0].additions, 2);

        // CRLF + tab content must be sanitized (raw \r/\t corrupt the terminal)
        fs::write(temp_dir.join("crlf.xml"), "<a>\r\n\t<b attr=\"x\"/>\r\n</a>\r\n")?;
        let crlf_diff = service.fetch_file_diff("crlf.xml", 3)?;
        for hunk in &crlf_diff {
            for line in &hunk.lines {
                assert!(
                    !line.content.chars().any(|c| c.is_control()),
                    "diff content must not contain control chars: {:?}",
                    line.content
                );
            }
        }

        let commit_patch = service.fetch_commit_diff(&log[0].id, None, 3)?;
        assert!(commit_patch.iter().any(|h| h.header.starts_with("● ")), "Full patch should carry file banners");
        let file_patch = service.fetch_commit_diff(&log[0].id, Some("test.txt"), 3)?;
        assert!(!file_patch.is_empty());

        let _ = fs::remove_dir_all(&temp_dir);
        Ok(())
    }
}
