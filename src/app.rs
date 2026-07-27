use anyhow::Result;
use std::collections::HashMap;
use std::path::PathBuf;
use ratatui::widgets::ListState;
use crate::git::{GitRepoService, GitFile, DiffHunk};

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

impl VimMode {
    pub fn display_name(&self) -> &'static str {
        match self {
            VimMode::Normal => "NORMAL",
            VimMode::Search => "SEARCH",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewStatus {
    Unreviewed,
    Reviewed,
    Flagged,
}

impl ReviewStatus {
    #[allow(dead_code)]
    pub fn badge(&self) -> &'static str {
        match self {
            ReviewStatus::Unreviewed => "o",
            ReviewStatus::Reviewed => "v",
            ReviewStatus::Flagged => "!",
        }
    }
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

pub struct App {
    pub git_service: GitRepoService,
    pub git_files: Vec<GitFile>,
    pub selected_file_idx: usize,
    pub file_list_state: ListState,
    pub review_statuses: HashMap<String, ReviewStatus>,
    pub diff_hunks: Vec<DiffHunk>,
    pub diff_scroll: usize,
    pub active_pane: Pane,
    pub vim_mode: VimMode,
    pub diff_mode: DiffViewMode,
    pub search_query: String,
    pub branch_name: String,
    pub status_msg: String,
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
            active_pane: Pane::Files,
            vim_mode: VimMode::Normal,
            diff_mode: DiffViewMode::Unified,
            search_query: String::new(),
            branch_name,
            status_msg: "Rev-Engi Review Mode | Press '?' for keybindings".to_string(),
            show_help: false,
            should_quit: false,
        };

        app.reload_git_status()?;
        Ok(app)
    }

    pub fn reload_git_status(&mut self) -> Result<()> {
        let files = self.git_service.fetch_changed_files()?;
        
        // Retain existing review statuses for files that are still changed
        for file in &files {
            self.review_statuses.entry(file.path.clone()).or_insert(ReviewStatus::Unreviewed);
        }
        
        self.git_files = files;

        if self.selected_file_idx >= self.git_files.len() {
            self.selected_file_idx = if self.git_files.is_empty() { 0 } else { self.git_files.len() - 1 };
        }

        self.update_list_state();
        self.load_selected_file_diff()?;
        Ok(())
    }

    pub fn update_list_state(&mut self) {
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

    pub fn load_selected_file_diff(&mut self) -> Result<()> {
        if self.git_files.is_empty() || self.selected_file_idx >= self.git_files.len() {
            self.diff_hunks.clear();
            self.diff_scroll = 0;
            return Ok(());
        }

        let file = &self.git_files[self.selected_file_idx];
        match self.git_service.fetch_file_diff(&file.path) {
            Ok(hunks) => {
                self.diff_hunks = hunks;
            }
            Err(e) => {
                self.diff_hunks.clear();
                self.status_msg = format!("Failed to load diff: {}", e);
            }
        }
        self.diff_scroll = 0;
        Ok(())
    }

    pub fn filtered_files(&self) -> Vec<(usize, &GitFile)> {
        if self.search_query.is_empty() {
            self.git_files.iter().enumerate().collect()
        } else {
            let q = self.search_query.to_lowercase();
            self.git_files
                .iter()
                .enumerate()
                .filter(|(_, f)| f.path.to_lowercase().contains(&q))
                .collect()
        }
    }

    pub fn selected_file(&self) -> Option<&GitFile> {
        if self.git_files.is_empty() || self.selected_file_idx >= self.git_files.len() {
            None
        } else {
            Some(&self.git_files[self.selected_file_idx])
        }
    }

    pub fn get_review_status(&self, path: &str) -> ReviewStatus {
        self.review_statuses.get(path).copied().unwrap_or(ReviewStatus::Unreviewed)
    }

    // --- Review Workflow Actions ---

    pub fn toggle_mark_reviewed(&mut self) {
        if let Some(file) = self.selected_file() {
            let path = file.path.clone();
            let current = self.get_review_status(&path);
            let next_status = match current {
                ReviewStatus::Reviewed => ReviewStatus::Unreviewed,
                _ => ReviewStatus::Reviewed,
            };
            self.review_statuses.insert(path.clone(), next_status);

            if next_status == ReviewStatus::Reviewed {
                self.status_msg = format!("Marked {} as reviewed", path);
                self.move_down(); // Advance automatically to next file
            } else {
                self.status_msg = format!("Unmarked {}", path);
            }
        }
    }

    pub fn toggle_flag_file(&mut self) {
        if let Some(file) = self.selected_file() {
            let path = file.path.clone();
            let current = self.get_review_status(&path);
            let next_status = match current {
                ReviewStatus::Flagged => ReviewStatus::Unreviewed,
                _ => ReviewStatus::Flagged,
            };
            self.review_statuses.insert(path.clone(), next_status);
            self.status_msg = match next_status {
                ReviewStatus::Flagged => format!("Flagged {} for review", path),
                _ => format!("Unflagged {}", path),
            };
        }
    }

    pub fn jump_next_unreviewed(&mut self) {
        let filtered = self.filtered_files();
        if filtered.is_empty() { return; }

        let current_pos = filtered
            .iter()
            .position(|(idx, _)| *idx == self.selected_file_idx)
            .unwrap_or(0);

        let mut target = None;
        for i in 1..=filtered.len() {
            let idx = (current_pos + i) % filtered.len();
            let (file_idx, file) = filtered[idx];
            if self.get_review_status(&file.path) == ReviewStatus::Unreviewed {
                target = Some((idx, file_idx, file.path.clone()));
                break;
            }
        }

        if let Some((pos, file_idx, path)) = target {
            self.selected_file_idx = file_idx;
            self.file_list_state.select(Some(pos));
            let _ = self.load_selected_file_diff();
            self.status_msg = format!("Jumped to next unreviewed: {}", path);
        } else {
            self.status_msg = "All files have been reviewed!".to_string();
        }
    }

    pub fn toggle_diff_mode(&mut self) {
        self.diff_mode = match self.diff_mode {
            DiffViewMode::Unified => DiffViewMode::Split,
            DiffViewMode::Split => DiffViewMode::Unified,
        };
        self.status_msg = format!("Diff view set to: {}", self.diff_mode.display_name());
    }

    pub fn review_stats(&self) -> (usize, usize, usize, usize) {
        let total = self.git_files.len();
        let mut reviewed = 0;
        let mut flagged = 0;

        for file in &self.git_files {
            match self.get_review_status(&file.path) {
                ReviewStatus::Reviewed => reviewed += 1,
                ReviewStatus::Flagged => flagged += 1,
                ReviewStatus::Unreviewed => {}
            }
        }
        let remaining = total.saturating_sub(reviewed + flagged);
        (total, reviewed, flagged, remaining)
    }

    // --- Vim Movements ---

    pub fn move_down(&mut self) {
        match self.active_pane {
            Pane::Files => {
                let filtered = self.filtered_files();
                if !filtered.is_empty() {
                    let current_pos = filtered
                        .iter()
                        .position(|(idx, _)| *idx == self.selected_file_idx)
                        .unwrap_or(0);
                    let next_pos = (current_pos + 1).min(filtered.len() - 1);
                    self.selected_file_idx = filtered[next_pos].0;
                    self.file_list_state.select(Some(next_pos));
                    let _ = self.load_selected_file_diff();
                }
            }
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
            Pane::Files => {
                let filtered = self.filtered_files();
                if !filtered.is_empty() {
                    let current_pos = filtered
                        .iter()
                        .position(|(idx, _)| *idx == self.selected_file_idx)
                        .unwrap_or(0);
                    let prev_pos = current_pos.saturating_sub(1);
                    self.selected_file_idx = filtered[prev_pos].0;
                    self.file_list_state.select(Some(prev_pos));
                    let _ = self.load_selected_file_diff();
                }
            }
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
                let filtered = self.filtered_files();
                if let Some((first_idx, _)) = filtered.first() {
                    self.selected_file_idx = *first_idx;
                    self.file_list_state.select(Some(0));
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
                let filtered = self.filtered_files();
                if let Some((last_idx, _)) = filtered.last() {
                    let last_pos = filtered.len() - 1;
                    self.selected_file_idx = *last_idx;
                    self.file_list_state.select(Some(last_pos));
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
        for _ in 0..10 {
            self.move_down();
        }
    }

    pub fn half_page_up(&mut self) {
        for _ in 0..10 {
            self.move_up();
        }
    }

    pub fn toggle_pane(&mut self) {
        self.active_pane = match self.active_pane {
            Pane::Files => Pane::Diff,
            Pane::Diff => Pane::Files,
        };
    }
}
