use anyhow::Result;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use ratatui::widgets::ListState;
use crate::git::{GitRepoService, GitFile, DiffHunk, LineType};

/// Diff context radius per zoom level; zooming out past the last level
/// switches to full-file view.
const ZOOM_LEVELS: [u32; 8] = [0, 1, 3, 5, 10, 20, 40, 80];
const DEFAULT_ZOOM_IDX: usize = 2; // 3 context lines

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
    pub diff_hscroll: usize,
    pub full_file: bool,
    pub zoom_idx: usize,
    pub active_pane: Pane,
    pub vim_mode: VimMode,
    pub diff_mode: DiffViewMode,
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
            vim_mode: VimMode::Normal,
            diff_mode: DiffViewMode::Unified,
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
            self.diff_hscroll = 0;
            return Ok(());
        }

        let context = if self.full_file { 1_000_000 } else { ZOOM_LEVELS[self.zoom_idx] };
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
                self.set_status(format!("✓ Reviewed {}", path));
                self.move_down(); // Advance automatically to next file
            } else {
                self.set_status(format!("Unmarked {}", path));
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
            let msg = match next_status {
                ReviewStatus::Flagged => format!("! Flagged {} for attention", path),
                _ => format!("Unflagged {}", path),
            };
            self.set_status(msg);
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
            self.set_status(format!("→ {}", path));
        } else {
            self.set_status("All files reviewed 🎉");
        }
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

    pub fn toggle_diff_mode(&mut self) {
        self.diff_mode = match self.diff_mode {
            DiffViewMode::Unified => DiffViewMode::Split,
            DiffViewMode::Split => DiffViewMode::Unified,
        };
        self.set_status(format!("Diff view: {}", self.diff_mode.display_name()));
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
        self.active_pane = match self.active_pane {
            Pane::Files => Pane::Diff,
            Pane::Diff => Pane::Files,
        };
    }

    // --- Mouse Support ---

    /// Maps a terminal column onto the pane underneath it (file sidebar is the left 30%).
    pub fn pane_at(&self, column: u16, terminal_width: u16) -> Pane {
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
