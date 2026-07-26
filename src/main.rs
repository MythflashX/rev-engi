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
    event::{self, Event as CrossEvent, KeyCode, KeyModifiers},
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
    execute!(stdout, EnterAlternateScreen)?;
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
            execute!(io::stdout(), LeaveAlternateScreen)?;
            eprintln!("Error initializing git repository: {}", e);
            std::process::exit(1);
        }
    };

    let highlighter = DiffHighlighter::new();

    // Main TUI Render & Event Loop
    while !app.should_quit {
        terminal.draw(|f| {
            ui::render(f, &app, &highlighter);
        })?;

        // Check for terminal events or background watcher updates
        if event::poll(Duration::from_millis(50))? {
            if let CrossEvent::Key(key) = event::read()? {
                if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
                    app.should_quit = true;
                } else {
                    handle_key_event(&mut app, key);
                }
            }
        }

        // Drain watcher notifications to trigger live auto-refresh
        if watcher_rx.try_recv().is_ok() {
            let _ = app.reload_git_status();
            app.status_msg = "Auto-refreshed from file change".to_string();
        }
    }

    // Restore terminal settings
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    println!("Exited Rev-Engi.");
    Ok(())
}
