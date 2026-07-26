use std::path::PathBuf;
use std::time::Duration;
use notify::{Watcher, RecursiveMode, Event, Config};
use tokio::sync::mpsc::UnboundedSender;

pub struct GitWatcher;

impl GitWatcher {
    pub fn start(watch_path: PathBuf, tx: UnboundedSender<()>) -> anyhow::Result<()> {
        std::thread::spawn(move || {
            let (event_tx, event_rx) = std::sync::mpsc::channel();

            let mut watcher = match notify::RecommendedWatcher::new(
                event_tx,
                Config::default().with_poll_interval(Duration::from_millis(500)),
            ) {
                Ok(w) => w,
                Err(e) => {
                    eprintln!("Failed to initialize file watcher: {}", e);
                    return;
                }
            };

            if let Err(e) = watcher.watch(&watch_path, RecursiveMode::Recursive) {
                eprintln!("Failed to watch path {:?}: {}", watch_path, e);
                return;
            }

            let debounce_duration = Duration::from_millis(200);
            let mut last_trigger = std::time::Instant::now();

            while let Ok(res) = event_rx.recv() {
                match res {
                    Ok(Event { kind: _, paths, attrs: _ }) => {
                        let is_relevant = paths.iter().any(|p| {
                            let s = p.to_string_lossy();
                            !s.contains("/target/") && !s.contains("/.git/logs/")
                        });

                        if is_relevant && last_trigger.elapsed() >= debounce_duration {
                            last_trigger = std::time::Instant::now();
                            let _ = tx.send(());
                        }
                    }
                    Err(_) => {}
                }
            }
        });

        Ok(())
    }
}
