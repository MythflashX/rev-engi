mod app;
mod diff;
mod events;
mod git;
mod ui;

use std::io;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::Result;
use clap::Parser;
use crossterm::{
    event::{
        self, DisableMouseCapture, EnableMouseCapture, Event as CrossEvent, KeyCode, KeyModifiers,
        MouseButton, MouseEventKind,
    },
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};
use tokio::sync::mpsc;

use app::App;
use events::handle_key_event;
use git::GitWatcher;
use ui::diff_view::DiffHighlighter;

#[derive(Parser, Debug)]
#[command(author, version, about = "Smart Git Diff Review TUI with Vim Motions")]
struct Args {
    /// Target repository path (defaults to current directory)
    #[arg(default_value = ".")]
    path: PathBuf,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    let repo_path = std::fs::canonicalize(&args.path)
        .unwrap_or(args.path);

    // Initialize raw terminal
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // Channel for background filesystem watcher events
    let (watcher_tx, mut watcher_rx) = mpsc::unbounded_channel::<()>();

    // Start background file watcher
    if let Err(e) = GitWatcher::start(repo_path.clone(), watcher_tx) {
        eprintln!("Warning: Failed to start background file watcher: {}", e);
    }

    // Initialize App & Syntax Highlighter
    let mut app = match App::new(repo_path) {
        Ok(app) => app,
        Err(e) => {
            disable_raw_mode()?;
            execute!(io::stdout(), LeaveAlternateScreen, DisableMouseCapture)?;
            eprintln!("Error initializing git repository: {}", e);
            std::process::exit(1);
        }
    };

    let highlighter = DiffHighlighter::new();

    // Main TUI Render & Event Loop
    while !app.should_quit {
        app.tick = app.tick.wrapping_add(1);
        let term_size = terminal.size()?;
        // Inner height of the diff pane: total minus header (3), footer (2) and pane borders (2)
        app.viewport_height = term_size.height.saturating_sub(7);

        terminal.draw(|f| {
            ui::render(f, &app, &highlighter);
        })?;

        // Check for terminal events or background watcher updates
        if event::poll(Duration::from_millis(50))? {
            match event::read()? {
                CrossEvent::Key(key) => {
                    if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
                        app.should_quit = true;
                    } else {
                        handle_key_event(&mut app, key);
                    }
                }
                CrossEvent::Mouse(mouse) => {
                    let pane = app.pane_at(mouse.column, term_size.width);
                    match mouse.kind {
                        MouseEventKind::ScrollDown => app.scroll_pane(pane, true, 3),
                        MouseEventKind::ScrollUp => app.scroll_pane(pane, false, 3),
                        MouseEventKind::Down(MouseButton::Left) => app.active_pane = pane,
                        _ => {}
                    }
                }
                _ => {}
            }
        }

        // Drain watcher notifications to trigger live auto-refresh
        if watcher_rx.try_recv().is_ok() {
            let _ = app.reload_git_status();
            app.set_status("Auto-refreshed from file change");
        }
    }

    // Restore terminal settings
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen, DisableMouseCapture)?;
    terminal.show_cursor()?;

    println!("Exited Rev-Engi.");
    Ok(())
}
