use anyhow::Result;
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

pub struct App {
    pub git_service: GitRepoService,
    pub git_files: Vec<GitFile>,
    pub selected_file_idx: usize,
    pub file_list_state: ListState,
    pub diff_hunks: Vec<DiffHunk>,
    pub diff_scroll: usize,
    pub active_pane: Pane,
    pub vim_mode: VimMode,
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
            diff_hunks: Vec::new(),
            diff_scroll: 0,
            active_pane: Pane::Files,
            vim_mode: VimMode::Normal,
            search_query: String::new(),
            branch_name,
            status_msg: "Rev-Engi | Press '?' for help".to_string(),
            show_help: false,
            should_quit: false,
        };

        app.reload_git_status()?;
        Ok(app)
    }

    pub fn reload_git_status(&mut self) -> Result<()> {
        let files = self.git_service.fetch_changed_files()?;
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
