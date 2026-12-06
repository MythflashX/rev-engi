use anyhow::Result;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use ratatui::widgets::ListState;
use crate::git::{GitRepoService, GitFile, DiffHunk, LineType, CommitInfo};

/// Diff context radius per zoom level; zooming out past the last level
/// switches to full-file view.
const ZOOM_LEVELS: [u32; 8] = [0, 1, 3, 5, 10, 20, 40, 80];
const DEFAULT_ZOOM_IDX: usize = 2; // 3 context lines
const COMMIT_PAGE: usize = 300;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    Files,
    Diff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VimMode {
    Normal,
    Search,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewStatus {
    Unreviewed,
    Reviewed,
    Flagged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffViewMode {
    Unified,
    Split,
}

impl DiffViewMode {
    pub fn display_name(&self) -> &'static str {
        match self {
            DiffViewMode::Unified => "UNIFIED",
            DiffViewMode::Split => "SPLIT",
        }
    }
}

/// What the sidebar is reviewing: the working tree, or the commit history.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    WorkingTree,
    History,
}

/// Drill-down depth while in history mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryLevel {
    Commits,
    Files,
}

pub struct App {
    pub git_service: GitRepoService,
    pub git_files: Vec<GitFile>,
    pub selected_file_idx: usize,
    pub file_list_state: ListState,
    pub review_statuses: HashMap<String, ReviewStatus>,
    pub diff_hunks: Vec<DiffHunk>,
    pub diff_scroll: usize,
    pub diff_hscroll: usize,
    pub full_file: bool,
    pub zoom_idx: usize,
    pub active_pane: Pane,
    /// Sidebar folded away (ctrl+b) so the diff gets the full width.
    pub sidebar_collapsed: bool,
    /// Pane that had focus when the sidebar was folded, restored on unfold.
    pane_before_collapse: Option<Pane>,
    pub vim_mode: VimMode,
    pub diff_mode: DiffViewMode,
    pub view_mode: ViewMode,
    pub history_level: HistoryLevel,
    pub commits: Vec<CommitInfo>,
    pub selected_commit_idx: usize,
    pub commit_list_state: ListState,
    pub commits_exhausted: bool,
    pub commit_files: Vec<GitFile>,
    pub selected_commit_file_idx: usize,
    pub commit_file_state: ListState,
    pub search_query: String,
    pub branch_name: String,
    pub status_msg: String,
    pub status_set_at: Instant,
    pub last_refresh: Instant,
    pub tick: u64,
    pub viewport_height: u16,
    pub opaque_bg: bool,
    pub show_help: bool,
    pub should_quit: bool,
}

impl App {
    pub fn new(repo_path: PathBuf) -> Result<Self> {
        let git_service = GitRepoService::open(repo_path)?;
        let branch_name = git_service.current_branch().unwrap_or_else(|_| "HEAD".into());
        let mut app = Self {
            git_service,
            git_files: Vec::new(),
            selected_file_idx: 0,
            file_list_state: ListState::default(),
            review_statuses: HashMap::new(),
            diff_hunks: Vec::new(),
            diff_scroll: 0,
            diff_hscroll: 0,
            full_file: false,
            zoom_idx: DEFAULT_ZOOM_IDX,
            active_pane: Pane::Files,
            sidebar_collapsed: false,
            pane_before_collapse: None,
            vim_mode: VimMode::Normal,
            diff_mode: DiffViewMode::Unified,
            view_mode: ViewMode::WorkingTree,
            history_level: HistoryLevel::Commits,
            commits: Vec::new(),
            selected_commit_idx: 0,
            commit_list_state: ListState::default(),
            commits_exhausted: false,
            commit_files: Vec::new(),
            selected_commit_file_idx: 0,
            commit_file_state: ListState::default(),
            search_query: String::new(),
            branch_name,
            status_msg: "Ready · press ? for keybindings".to_string(),
            status_set_at: Instant::now(),
            last_refresh: Instant::now(),
            tick: 0,
            viewport_height: 20,
            opaque_bg: true,
            show_help: false,
            should_quit: false,
        };

        app.reload_git_status()?;
        Ok(app)
    }

    pub fn set_status(&mut self, msg: impl Into<String>) {
        self.status_msg = msg.into();
        self.status_set_at = Instant::now();
    }

    /// Recent status messages render highlighted, then fade to dim.
    pub fn status_is_fresh(&self) -> bool {
        self.status_set_at.elapsed() < Duration::from_secs(4)
    }

    /// Drives the header spinner for a short burst after any git reload.
    pub fn is_refreshing(&self) -> bool {
        self.last_refresh.elapsed() < Duration::from_millis(700)
    }

    fn context_lines(&self) -> u32 {
        if self.full_file { 1_000_000 } else { ZOOM_LEVELS[self.zoom_idx] }
    }

    pub fn reload_git_status(&mut self) -> Result<()> {
        self.last_refresh = Instant::now();
        let files = self.git_service.fetch_changed_files()?;

        // Retain existing review statuses for files that are still changed
        for file in &files {
            self.review_statuses.entry(file.path.clone()).or_insert(ReviewStatus::Unreviewed);
        }

        self.git_files = files;

        if self.selected_file_idx >= self.git_files.len() {
            self.selected_file_idx = if self.git_files.is_empty() { 0 } else { self.git_files.len() - 1 };
        }

        if self.view_mode == ViewMode::WorkingTree {
            self.update_list_state();
            self.load_selected_file_diff()?;
        }
        Ok(())
    }

    /// Mode-aware refresh ('r' and watcher events).
    pub fn refresh(&mut self) {
        match self.view_mode {
            ViewMode::WorkingTree => {
                let _ = self.reload_git_status();
            }
            ViewMode::History => {
                self.last_refresh = Instant::now();
                self.commits.clear();
                self.commits_exhausted = false;
                self.ensure_commits_loaded();
                if self.selected_commit_idx >= self.commits.len() {
                    self.selected_commit_idx = self.commits.len().saturating_sub(1);
                }
                self.update_list_state();
                let _ = self.load_selected_file_diff();
            }
        }
    }

    pub fn update_list_state(&mut self) {
        match (self.view_mode, self.history_level) {
            (ViewMode::WorkingTree, _) => {
                let filtered = self.filtered_files();
                if filtered.is_empty() {
                    self.file_list_state.select(None);
                } else {
                    let pos = filtered
                        .iter()
                        .position(|(idx, _)| *idx == self.selected_file_idx)
                        .unwrap_or(0);
                    self.selected_file_idx = filtered[pos].0;
                    self.file_list_state.select(Some(pos));
                }
            }
            (ViewMode::History, HistoryLevel::Commits) => {
                let filtered = self.filtered_commit_indices();
                if filtered.is_empty() {
                    self.commit_list_state.select(None);
                } else {
                    let pos = filtered
                        .iter()
                        .position(|idx| *idx == self.selected_commit_idx)
                        .unwrap_or(0);
                    self.selected_commit_idx = filtered[pos];
                    self.commit_list_state.select(Some(pos));
                }
            }
            (ViewMode::History, HistoryLevel::Files) => {
                let filtered = self.filtered_commit_file_indices();
                if filtered.is_empty() {
                    self.commit_file_state.select(None);
                } else {
                    let pos = filtered
                        .iter()
                        .position(|idx| *idx == self.selected_commit_file_idx)
                        .unwrap_or(0);
                    self.selected_commit_file_idx = filtered[pos];
                    self.commit_file_state.select(Some(pos));
                }
            }
        }
    }

    /// Loads the diff for whatever is currently selected (mode-aware).
    #[allow(clippy::result_unit_err)]
    pub fn load_selected_file_diff(&mut self) -> Result<()> {
        match self.view_mode {
            ViewMode::WorkingTree => self.load_worktree_diff(),
            ViewMode::History => {
                self.load_history_diff();
                Ok(())
            }
        }
    }

    fn load_worktree_diff(&mut self) -> Result<()> {
        if self.git_files.is_empty() || self.selected_file_idx >= self.git_files.len() {
            self.diff_hunks.clear();
            self.diff_scroll = 0;
            self.diff_hscroll = 0;
            return Ok(());
        }

        let context = self.context_lines();
        let file = &self.git_files[self.selected_file_idx];
        match self.git_service.fetch_file_diff(&file.path, context) {
            Ok(hunks) => {
                self.diff_hunks = hunks;
            }
            Err(e) => {
                self.diff_hunks.clear();
                self.set_status(format!("Failed to load diff: {}", e));
            }
        }
        self.diff_scroll = 0;
        self.diff_hscroll = 0;
        Ok(())
    }

    fn load_history_diff(&mut self) {
        self.diff_scroll = 0;
        self.diff_hscroll = 0;
        self.diff_hunks.clear();

        let Some(commit) = self.current_commit() else { return };
        let commit_id = commit.id.clone();
        let context = self.context_lines();

        let path = match self.history_level {
            HistoryLevel::Commits => None,
            HistoryLevel::Files => self
                .commit_files
                .get(self.selected_commit_file_idx)
                .map(|f| f.path.clone()),
        };

        match self.git_service.fetch_commit_diff(&commit_id, path.as_deref(), context) {
            Ok(hunks) => self.diff_hunks = hunks,
            Err(e) => self.set_status(format!("Failed to load commit diff: {}", e)),
        }
    }

    // --- Filtering ---

    pub fn filtered_files(&self) -> Vec<(usize, &GitFile)> {
        Self::filter_paths(&self.git_files, &self.search_query)
    }

    pub fn filtered_commit_files(&self) -> Vec<(usize, &GitFile)> {
        Self::filter_paths(&self.commit_files, &self.search_query)
    }

    fn filter_paths<'a>(files: &'a [GitFile], query: &str) -> Vec<(usize, &'a GitFile)> {
        if query.is_empty() {
            files.iter().enumerate().collect()
        } else {
            let q = query.to_lowercase();
            files
                .iter()
                .enumerate()
                .filter(|(_, f)| f.path.to_lowercase().contains(&q))
                .collect()
        }
    }

    pub fn filtered_commits(&self) -> Vec<(usize, &CommitInfo)> {
        if self.search_query.is_empty() {
            self.commits.iter().enumerate().collect()
        } else {
            let q = self.search_query.to_lowercase();
            self.commits
                .iter()
                .enumerate()
                .filter(|(_, c)| {
                    c.summary.to_lowercase().contains(&q)
                        || c.author.to_lowercase().contains(&q)
                        || c.short_id.starts_with(&q)
                })
                .collect()
        }
    }

    fn filtered_commit_indices(&self) -> Vec<usize> {
        self.filtered_commits().iter().map(|(i, _)| *i).collect()
    }

    fn filtered_commit_file_indices(&self) -> Vec<usize> {
        self.filtered_commit_files().iter().map(|(i, _)| *i).collect()
    }

    // --- Selection accessors ---

    pub fn selected_file(&self) -> Option<&GitFile> {
        match (self.view_mode, self.history_level) {
            (ViewMode::WorkingTree, _) => self.git_files.get(self.selected_file_idx),
            (ViewMode::History, HistoryLevel::Files) => self.commit_files.get(self.selected_commit_file_idx),
            (ViewMode::History, HistoryLevel::Commits) => None,
        }
    }

    pub fn current_commit(&self) -> Option<&CommitInfo> {
        if self.view_mode == ViewMode::History {
            self.commits.get(self.selected_commit_idx)
        } else {
            None
        }
    }

    /// Review-status key for whatever the cursor is on (file path, commit id,
    /// or commit-scoped file path).
    fn review_key(&self) -> Option<String> {
        match (self.view_mode, self.history_level) {
            (ViewMode::WorkingTree, _) => self.git_files.get(self.selected_file_idx).map(|f| f.path.clone()),
            (ViewMode::History, HistoryLevel::Commits) => self.current_commit().map(|c| c.id.clone()),
            (ViewMode::History, HistoryLevel::Files) => {
                let commit = self.current_commit()?;
                let file = self.commit_files.get(self.selected_commit_file_idx)?;
                Some(format!("{}:{}", commit.short_id, file.path))
            }
        }
    }

    /// Human label for the current review target, used in status messages.
    fn review_label(&self) -> Option<String> {
        match (self.view_mode, self.history_level) {
            (ViewMode::WorkingTree, _) => self.git_files.get(self.selected_file_idx).map(|f| f.path.clone()),
            (ViewMode::History, HistoryLevel::Commits) => self.current_commit().map(|c| c.short_id.clone()),
            (ViewMode::History, HistoryLevel::Files) => {
                self.commit_files.get(self.selected_commit_file_idx).map(|f| f.path.clone())
            }
        }
    }

    pub fn get_review_status(&self, key: &str) -> ReviewStatus {
        self.review_statuses.get(key).copied().unwrap_or(ReviewStatus::Unreviewed)
    }

    /// Review-status key for a commit (used by the sidebar renderer).
    pub fn commit_review_status(&self, commit: &CommitInfo) -> ReviewStatus {
        self.get_review_status(&commit.id)
    }

    /// Review-status key for a file inside the current commit.
    pub fn commit_file_review_status(&self, file: &GitFile) -> ReviewStatus {
        match self.current_commit() {
            Some(c) => self.get_review_status(&format!("{}:{}", c.short_id, file.path)),
            None => ReviewStatus::Unreviewed,
        }
    }

    // --- History mode ---

    pub fn toggle_history(&mut self) {
        match self.view_mode {
            ViewMode::WorkingTree => {
                self.view_mode = ViewMode::History;
                self.history_level = HistoryLevel::Commits;
                self.search_query.clear();
                self.ensure_commits_loaded();
                self.update_list_state();
                self.load_history_diff();
                self.set_status(format!("History · {} commits loaded", self.commits.len()));
            }
            ViewMode::History => {
                self.view_mode = ViewMode::WorkingTree;
                self.search_query.clear();
                self.update_list_state();
                let _ = self.load_worktree_diff();
                self.set_status("Working tree review");
            }
        }
    }

    fn ensure_commits_loaded(&mut self) {
        if !self.commits.is_empty() || self.commits_exhausted {
            return;
        }
        self.load_more_commits();
    }

    fn load_more_commits(&mut self) {
        if self.commits_exhausted {
            return;
        }
        match self.git_service.fetch_commit_log(self.commits.len(), COMMIT_PAGE) {
            Ok(batch) => {
                if batch.len() < COMMIT_PAGE {
                    self.commits_exhausted = true;
                }
                self.commits.extend(batch);
            }
            Err(e) => {
                self.commits_exhausted = true;
                self.set_status(format!("Failed to read history: {}", e));
            }
        }
    }

    /// Enter on a commit: drill into its changed files.
    pub fn enter_commit(&mut self) {
        if self.view_mode != ViewMode::History || self.history_level != HistoryLevel::Commits {
            return;
        }
        let Some(commit) = self.current_commit() else { return };
        let (id, short) = (commit.id.clone(), commit.short_id.clone());

        match self.git_service.fetch_commit_files(&id) {
            Ok(files) => {
                if files.is_empty() {
                    self.set_status(format!("{} touches no files", short));
                    return;
                }
                self.commit_files = files;
                self.selected_commit_file_idx = 0;
                self.commit_file_state.select(Some(0));
                self.history_level = HistoryLevel::Files;
                self.search_query.clear();
                self.load_history_diff();
                self.set_status(format!("{} · {} files", short, self.commit_files.len()));
            }
            Err(e) => self.set_status(format!("Failed to open commit: {}", e)),
        }
    }

    /// Esc at commit-file level: back up to the commit list.
    pub fn back_to_commits(&mut self) -> bool {
        if self.view_mode == ViewMode::History && self.history_level == HistoryLevel::Files {
            self.history_level = HistoryLevel::Commits;
            self.search_query.clear();
            self.update_list_state();
            self.load_history_diff();
            return true;
        }
        false
    }

    // --- Review Workflow Actions ---

    pub fn toggle_mark_reviewed(&mut self) {
        let (Some(key), Some(label)) = (self.review_key(), self.review_label()) else { return };
        let next_status = match self.get_review_status(&key) {
            ReviewStatus::Reviewed => ReviewStatus::Unreviewed,
            _ => ReviewStatus::Reviewed,
        };
        self.review_statuses.insert(key, next_status);

        if next_status == ReviewStatus::Reviewed {
            self.set_status(format!("✓ Reviewed {}", label));
            self.move_down(); // Advance automatically to next item
        } else {
            self.set_status(format!("Unmarked {}", label));
        }
    }

    pub fn toggle_flag_file(&mut self) {
        let (Some(key), Some(label)) = (self.review_key(), self.review_label()) else { return };
        let next_status = match self.get_review_status(&key) {
            ReviewStatus::Flagged => ReviewStatus::Unreviewed,
            _ => ReviewStatus::Flagged,
        };
        self.review_statuses.insert(key, next_status);
        let msg = match next_status {
            ReviewStatus::Flagged => format!("! Flagged {} for attention", label),
            _ => format!("Unflagged {}", label),
        };
        self.set_status(msg);
    }

    pub fn jump_next_unreviewed(&mut self) {
        // Walk the active filtered list looking for the next unreviewed entry.
        let entries: Vec<(usize, String, String)> = match (self.view_mode, self.history_level) {
            (ViewMode::WorkingTree, _) => self
                .filtered_files()
                .iter()
                .map(|(i, f)| (*i, f.path.clone(), f.path.clone()))
                .collect(),
            (ViewMode::History, HistoryLevel::Commits) => self
                .filtered_commits()
                .iter()
                .map(|(i, c)| (*i, c.id.clone(), c.short_id.clone()))
                .collect(),
            (ViewMode::History, HistoryLevel::Files) => {
                let prefix = self.current_commit().map(|c| c.short_id.clone()).unwrap_or_default();
                self.filtered_commit_files()
                    .iter()
                    .map(|(i, f)| (*i, format!("{}:{}", prefix, f.path), f.path.clone()))
                    .collect()
            }
        };
        if entries.is_empty() {
            return;
        }

        let current_idx = self.active_selection_idx();
        let current_pos = entries.iter().position(|(i, _, _)| *i == current_idx).unwrap_or(0);

        let mut target = None;
        for step in 1..=entries.len() {
            let pos = (current_pos + step) % entries.len();
            let (idx, key, label) = &entries[pos];
            if self.get_review_status(key) == ReviewStatus::Unreviewed {
                target = Some((pos, *idx, label.clone()));
                break;
            }
        }

        if let Some((pos, idx, label)) = target {
            self.set_active_selection(idx, pos);
            let _ = self.load_selected_file_diff();
            self.set_status(format!("→ {}", label));
        } else {
            self.set_status("Everything here is reviewed 🎉");
        }
    }

    fn active_selection_idx(&self) -> usize {
        match (self.view_mode, self.history_level) {
            (ViewMode::WorkingTree, _) => self.selected_file_idx,
            (ViewMode::History, HistoryLevel::Commits) => self.selected_commit_idx,
            (ViewMode::History, HistoryLevel::Files) => self.selected_commit_file_idx,
        }
    }

    fn set_active_selection(&mut self, idx: usize, pos: usize) {
        match (self.view_mode, self.history_level) {
            (ViewMode::WorkingTree, _) => {
                self.selected_file_idx = idx;
                self.file_list_state.select(Some(pos));
            }
            (ViewMode::History, HistoryLevel::Commits) => {
                self.selected_commit_idx = idx;
                self.commit_list_state.select(Some(pos));
            }
            (ViewMode::History, HistoryLevel::Files) => {
                self.selected_commit_file_idx = idx;
                self.commit_file_state.select(Some(pos));
            }
        }
    }

    pub fn toggle_diff_mode(&mut self) {
        self.diff_mode = match self.diff_mode {
            DiffViewMode::Unified => DiffViewMode::Split,
            DiffViewMode::Split => DiffViewMode::Unified,
        };
        self.set_status(format!("Diff view: {}", self.diff_mode.display_name()));
    }

    /// Changes the terminal font size via kitty remote control.
    /// The TUI itself cannot alter fonts; this shells out to `kitten @`.
    pub fn font_zoom(&mut self, delta: i32) {
        if std::env::var("KITTY_WINDOW_ID").is_err() {
            self.set_status("Font zoom needs the kitty terminal (use your terminal's own zoom keys)");
            return;
        }
        let step = if delta > 0 { "+1" } else { "-1" };
        let args = ["@", "set-font-size", "--no-response", "--", step];
        let status = std::process::Command::new("kitten")
            .args(args)
            .status()
            .or_else(|_| std::process::Command::new("kitty").args(args).status());
        match status {
            Ok(s) if s.success() => {
                self.set_status(format!(
                    "Font size {} (if nothing changed: set 'allow_remote_control yes' in kitty.conf)",
                    step
                ));
            }
            _ => {
                self.set_status("Font zoom failed — set 'allow_remote_control yes' in kitty.conf");
            }
        }
    }

    /// Zoom out: widen the diff context, ending at full-file view.
    pub fn zoom_out(&mut self) {
        if self.full_file {
            self.set_status("Already at full file");
            return;
        }
        if self.zoom_idx + 1 < ZOOM_LEVELS.len() {
            self.zoom_idx += 1;
            let _ = self.load_selected_file_diff();
            self.set_status(format!("Context: {} lines", ZOOM_LEVELS[self.zoom_idx]));
        } else {
            self.full_file = true;
            let _ = self.load_selected_file_diff();
            self.set_status("View: full file with inline changes");
        }
    }

    /// Zoom in: tighten the diff context around the changes.
    pub fn zoom_in(&mut self) {
        if self.full_file {
            self.full_file = false;
            self.zoom_idx = ZOOM_LEVELS.len() - 1;
            let _ = self.load_selected_file_diff();
            self.set_status(format!("Context: {} lines", ZOOM_LEVELS[self.zoom_idx]));
        } else if self.zoom_idx > 0 {
            self.zoom_idx -= 1;
            let _ = self.load_selected_file_diff();
            self.set_status(format!("Context: {} lines", ZOOM_LEVELS[self.zoom_idx]));
        } else {
            self.set_status("Changes only — fully zoomed in");
        }
    }

    /// Start offsets of every change block (contiguous run of -/+ lines) in
    /// rendered-line coordinates, mirroring the active diff layout.
    fn change_block_targets(&self) -> Vec<usize> {
        let mut targets = Vec::new();
        let mut rendered = 0usize;
        for hunk in &self.diff_hunks {
            rendered += 1; // hunk header line
            let mut i = 0;
            while i < hunk.lines.len() {
                match hunk.lines[i].line_type {
                    LineType::Deletion | LineType::Addition => {
                        targets.push(rendered);
                        let (mut dels, mut adds) = (0usize, 0usize);
                        while i < hunk.lines.len() {
                            match hunk.lines[i].line_type {
                                LineType::Deletion => dels += 1,
                                LineType::Addition => adds += 1,
                                _ => break,
                            }
                            i += 1;
                        }
                        rendered += match self.diff_mode {
                            DiffViewMode::Unified => dels + adds,
                            DiffViewMode::Split => dels.max(adds),
                        };
                    }
                    _ => {
                        rendered += 1;
                        i += 1;
                    }
                }
            }
        }
        targets
    }

    pub fn jump_next_hunk(&mut self) {
        let targets = self.change_block_targets();
        if let Some(pos) = targets.iter().position(|&t| t > self.diff_scroll) {
            self.diff_scroll = targets[pos];
            self.set_status(format!("Change {}/{}", pos + 1, targets.len()));
        } else {
            self.set_status("No further changes");
        }
    }

    pub fn jump_prev_hunk(&mut self) {
        let targets = self.change_block_targets();
        if let Some(pos) = targets.iter().rposition(|&t| t < self.diff_scroll) {
            self.diff_scroll = targets[pos];
            self.set_status(format!("Change {}/{}", pos + 1, targets.len()));
        } else {
            self.set_status("At first change");
        }
    }

    pub fn hscroll_right(&mut self) {
        self.diff_hscroll = (self.diff_hscroll + 4).min(1000);
    }

    pub fn hscroll_left(&mut self) {
        self.diff_hscroll = self.diff_hscroll.saturating_sub(4);
    }

    pub fn hscroll_reset(&mut self) {
        self.diff_hscroll = 0;
    }

    pub fn toggle_background(&mut self) {
        self.opaque_bg = !self.opaque_bg;
        self.set_status(if self.opaque_bg {
            "Background: black"
        } else {
            "Background: transparent"
        });
    }

    pub fn toggle_full_file(&mut self) {
        self.full_file = !self.full_file;
        let _ = self.load_selected_file_diff();
        self.set_status(if self.full_file {
            "View: full file with inline changes"
        } else {
            "View: changed hunks only"
        });
    }

    /// (total, reviewed, flagged, remaining) for the active review list.
    pub fn review_stats(&self) -> (usize, usize, usize, usize) {
        let keys: Vec<String> = match (self.view_mode, self.history_level) {
            (ViewMode::WorkingTree, _) => self.git_files.iter().map(|f| f.path.clone()).collect(),
            (ViewMode::History, HistoryLevel::Commits) => self.commits.iter().map(|c| c.id.clone()).collect(),
            (ViewMode::History, HistoryLevel::Files) => {
                let prefix = self.current_commit().map(|c| c.short_id.clone()).unwrap_or_default();
                self.commit_files.iter().map(|f| format!("{}:{}", prefix, f.path)).collect()
            }
        };

        let total = keys.len();
        let mut reviewed = 0;
        let mut flagged = 0;
        for key in &keys {
            match self.get_review_status(key) {
                ReviewStatus::Reviewed => reviewed += 1,
                ReviewStatus::Flagged => flagged += 1,
                ReviewStatus::Unreviewed => {}
            }
        }
        let remaining = total.saturating_sub(reviewed + flagged);
        (total, reviewed, flagged, remaining)
    }

    // --- Vim Movements ---

    /// Moves the active sidebar selection by list position.
    fn move_selection(&mut self, down: bool) {
        let indices: Vec<usize> = match (self.view_mode, self.history_level) {
            (ViewMode::WorkingTree, _) => self.filtered_files().iter().map(|(i, _)| *i).collect(),
            (ViewMode::History, HistoryLevel::Commits) => self.filtered_commit_indices(),
            (ViewMode::History, HistoryLevel::Files) => self.filtered_commit_file_indices(),
        };
        if indices.is_empty() {
            return;
        }

        let current_idx = self.active_selection_idx();
        let current_pos = indices.iter().position(|i| *i == current_idx).unwrap_or(0);
        let next_pos = if down {
            (current_pos + 1).min(indices.len() - 1)
        } else {
            current_pos.saturating_sub(1)
        };

        self.set_active_selection(indices[next_pos], next_pos);
        let _ = self.load_selected_file_diff();

        // Lazily page in more history as the cursor nears the end of the log.
        if self.view_mode == ViewMode::History
            && self.history_level == HistoryLevel::Commits
            && self.search_query.is_empty()
            && !self.commits_exhausted
            && next_pos + 10 >= indices.len()
        {
            self.load_more_commits();
        }
    }

    pub fn move_down(&mut self) {
        match self.active_pane {
            Pane::Files => self.move_selection(true),
            Pane::Diff => {
                let total_lines: usize = self.diff_hunks.iter().map(|h| h.lines.len() + 1).sum();
                if total_lines > 0 && self.diff_scroll < total_lines.saturating_sub(1) {
                    self.diff_scroll += 1;
                }
            }
        }
    }

    pub fn move_up(&mut self) {
        match self.active_pane {
            Pane::Files => self.move_selection(false),
            Pane::Diff => {
                if self.diff_scroll > 0 {
                    self.diff_scroll -= 1;
                }
            }
        }
    }

    pub fn jump_top(&mut self) {
        match self.active_pane {
            Pane::Files => {
                let indices: Vec<usize> = match (self.view_mode, self.history_level) {
                    (ViewMode::WorkingTree, _) => self.filtered_files().iter().map(|(i, _)| *i).collect(),
                    (ViewMode::History, HistoryLevel::Commits) => self.filtered_commit_indices(),
                    (ViewMode::History, HistoryLevel::Files) => self.filtered_commit_file_indices(),
                };
                if let Some(&first) = indices.first() {
                    self.set_active_selection(first, 0);
                    let _ = self.load_selected_file_diff();
                }
            }
            Pane::Diff => {
                self.diff_scroll = 0;
            }
        }
    }

    pub fn jump_bottom(&mut self) {
        match self.active_pane {
            Pane::Files => {
                let indices: Vec<usize> = match (self.view_mode, self.history_level) {
                    (ViewMode::WorkingTree, _) => self.filtered_files().iter().map(|(i, _)| *i).collect(),
                    (ViewMode::History, HistoryLevel::Commits) => self.filtered_commit_indices(),
                    (ViewMode::History, HistoryLevel::Files) => self.filtered_commit_file_indices(),
                };
                if let Some(&last) = indices.last() {
                    self.set_active_selection(last, indices.len() - 1);
                    let _ = self.load_selected_file_diff();
                }
            }
            Pane::Diff => {
                let total_lines: usize = self.diff_hunks.iter().map(|h| h.lines.len() + 1).sum();
                self.diff_scroll = total_lines.saturating_sub(1);
            }
        }
    }

    pub fn half_page_down(&mut self) {
        for _ in 0..self.half_page_step() {
            self.move_down();
        }
    }

    pub fn half_page_up(&mut self) {
        for _ in 0..self.half_page_step() {
            self.move_up();
        }
    }

    fn half_page_step(&self) -> usize {
        (self.viewport_height / 2).max(5) as usize
    }

    pub fn toggle_pane(&mut self) {
        // With the sidebar folded there is only one pane to focus.
        if self.sidebar_collapsed {
            self.active_pane = Pane::Diff;
            return;
        }
        self.active_pane = match self.active_pane {
            Pane::Files => Pane::Diff,
            Pane::Diff => Pane::Files,
        };
    }

    /// ctrl+b — fold the file sidebar away, or bring it back.
    pub fn toggle_sidebar(&mut self) {
        if self.sidebar_collapsed {
            self.show_sidebar();
        } else {
            self.sidebar_collapsed = true;
            self.pane_before_collapse = Some(self.active_pane);
            self.active_pane = Pane::Diff;
            self.set_status("Sidebar hidden · ctrl+b to show");
        }
    }

    /// Unfolds the sidebar and restores the focus it had before, if it is folded.
    pub fn show_sidebar(&mut self) {
        if !self.sidebar_collapsed {
            return;
        }
        self.sidebar_collapsed = false;
        self.active_pane = self.pane_before_collapse.take().unwrap_or(Pane::Files);
        self.set_status("Sidebar shown");
    }

    // --- Mouse Support ---

    /// Maps a terminal column onto the pane underneath it (file sidebar is the left 30%).
    pub fn pane_at(&self, column: u16, terminal_width: u16) -> Pane {
        if self.sidebar_collapsed {
            return Pane::Diff;
        }
        if column < terminal_width * 3 / 10 {
            Pane::Files
        } else {
            Pane::Diff
        }
    }

    /// Scrolls the pane under the mouse wheel without stealing keyboard focus.
    pub fn scroll_pane(&mut self, pane: Pane, down: bool, lines: usize) {
        let prev = self.active_pane;
        self.active_pane = pane;
        for _ in 0..lines {
            if down {
                self.move_down();
            } else {
                self.move_up();
            }
        }
        self.active_pane = prev;
    }
}
