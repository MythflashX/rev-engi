use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use crate::app::{App, VimMode};

pub fn handle_key_event(app: &mut App, key: KeyEvent) {
    if app.show_help {
        if key.code == KeyCode::Char('?') || key.code == KeyCode::Esc || key.code == KeyCode::Char('q') {
            app.show_help = false;
        }
        return;
    }

    match app.vim_mode {
        VimMode::Normal => match key.code {
            KeyCode::Char('q') => {
                app.should_quit = true;
            }
            KeyCode::Char('?') => {
                app.show_help = true;
            }
            KeyCode::Char('j') | KeyCode::Down => {
                app.move_down();
            }
            KeyCode::Char('k') | KeyCode::Up => {
                app.move_up();
            }
            KeyCode::Char(';') | KeyCode::Tab => {
                app.toggle_pane();
            }
            KeyCode::Char('g') => {
                app.show_sidebar();
                app.toggle_history();
            }
            KeyCode::Char('h') | KeyCode::Left => {
                app.hscroll_left();
            }
            KeyCode::Char('l') | KeyCode::Right => {
                app.hscroll_right();
            }
            KeyCode::Char('0') => {
                app.hscroll_reset();
            }
            KeyCode::Char('-') => {
                app.font_zoom(-1);
            }
            KeyCode::Char('+') | KeyCode::Char('=') => {
                app.font_zoom(1);
            }
            KeyCode::Char('<') => {
                app.zoom_out();
            }
            KeyCode::Char('>') => {
                app.zoom_in();
            }
            KeyCode::Char(']') => {
                app.jump_next_hunk();
            }
            KeyCode::Char('[') => {
                app.jump_prev_hunk();
            }
            KeyCode::Home => {
                app.jump_top();
            }
            KeyCode::Char('G') | KeyCode::End => {
                app.jump_bottom();
            }
            KeyCode::Char(' ') | KeyCode::Char('m') => {
                app.toggle_mark_reviewed();
            }
            KeyCode::Char('F') => {
                app.toggle_flag_file();
            }
            KeyCode::Char('f') => {
                app.toggle_full_file();
            }
            KeyCode::Char('n') => {
                app.jump_next_unreviewed();
            }
            KeyCode::Char('L') => {
                app.show_sidebar();
                app.toggle_history();
            }
            KeyCode::Enter => {
                app.show_sidebar();
                app.enter_commit();
            }
            KeyCode::Char('v') => {
                app.toggle_diff_mode();
            }
            KeyCode::Char('t') => {
                app.toggle_background();
            }
            KeyCode::Char('b') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                app.toggle_sidebar();
            }
            KeyCode::Char('d') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                app.half_page_down();
            }
            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                app.half_page_up();
            }
            KeyCode::Char('/') => {
                // Filtering a sidebar you cannot see is useless: unfold it first.
                app.show_sidebar();
                app.vim_mode = VimMode::Search;
                app.search_query.clear();
                app.update_list_state();
                let _ = app.load_selected_file_diff();
            }
            KeyCode::Char('r') => {
                app.refresh();
                app.set_status("Refreshed");
            }
            KeyCode::Esc => {
                if !app.search_query.is_empty() {
                    app.search_query.clear();
                    app.update_list_state();
                    let _ = app.load_selected_file_diff();
                } else {
                    app.back_to_commits();
                }
            }
            _ => {}
        },
        VimMode::Search => match key.code {
            KeyCode::Esc | KeyCode::Enter => {
                app.vim_mode = VimMode::Normal;
            }
            KeyCode::Backspace => {
                app.search_query.pop();
                app.update_list_state();
                let _ = app.load_selected_file_diff();
            }
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                app.search_query.push(c);
                app.update_list_state();
                let _ = app.load_selected_file_diff();
            }
            _ => {}
        },
    }
}
