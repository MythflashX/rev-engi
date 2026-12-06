<div align="center">

```text
██████╗ ███████╗██╗   ██╗      ███████╗███╗   ██╗ ██████╗ ██╗
██╔══██╗██╔════╝██║   ██║      ██╔════╝████╗  ██║██╔════╝ ██║
██████╔╝█████╗  ██║   ██║█████╗█████╗  ██╔██╗ ██║██║  ███╗██║
██╔══██╗██╔══╝  ╚██╗ ██╔╝╚════╝██╔══╝  ██║╚██╗██║██║   ██║██║
██║  ██║███████╗ ╚████╔╝       ███████╗██║ ╚████║╚██████╔╝██║
╚═╝  ╚═╝╚══════╝  ╚═══╝        ╚══════╝╚═╝  ╚═══╝ ╚═════╝ ╚═╝
```

### **Rev-Engi**
*Smart, Keyboard-Driven Git Code Review & Diff Inspector Terminal User Interface in Rust*

[![Rust](https://img.shields.io/badge/Language-Rust_2021-orange.svg?style=flat-square&logo=rust)](https://www.rust-lang.org/)
[![Ratatui](https://img.shields.io/badge/TUI-Ratatui_v0.29-cyan.svg?style=flat-square)](https://ratatui.rs/)
[![libgit2](https://img.shields.io/badge/Backend-libgit2_v0.19-blue.svg?style=flat-square&logo=git)](https://libgit2.org/)
[![License](https://img.shields.io/badge/License-MIT-green.svg?style=flat-square)](LICENSE)

---

</div>

## 🌟 Key Features

- 🕘 **Commit History Review Engine**:
  - Press **`L`** to browse the entire commit log (lazily paged — fast even on huge repos).
  - Select a commit to see its **whole patch grouped by file banners**; press `Enter` to drill into its changed files one by one, `Esc` to back out.
  - Mark commits (or individual files within a commit) **reviewed / flagged**, with the progress bar tracking your pass through history.
  - Strictly **read-only** — a review engine, not a git client. No push, pull, commit, or checkout.

- 🎯 **Interactive Code Review Workflow**:
  - Track file review states: **`[✓] Reviewed`**, **`[!] Flagged`**, and **`[o] Remaining`**.
  - **Single-key actions**: Mark reviewed (`Space` / `m`), flag files needing attention (`f`), and jump to the next unreviewed file (`n`).
  - **Live Progress Bar**: Visual progress bar (`[████████░░░░] 66%`) and file counter directly in the header.

- 🔀 **Side-by-Side Split Diff View**:
  - Press **`v`** to toggle instantly between **Unified Diff Mode** and **Side-by-Side Split Diff Mode**.
  - Synchronized vertical scrolling for left (HEAD/Old) and right (Working Tree/New) diff panes.

- 🧠 **Word-Level (Intraline) Diff Highlighting**:
  - Paired changed lines are diffed word-by-word — only the words that actually changed get the strong highlight, GitHub-style.

- 🎨 **Syntax Highlighting & Modern Aesthetics**:
  - Compact single-bar header, rounded borders, and a black & red theme. Press `t` to switch between a transparent background and a solid black one.
  - Language-aware syntax highlighting via `syntect`, scrollbars on overflowing panes, and an animated sync spinner.

- 🖱️ **Mouse Support**:
  - Wheel-scroll either pane under the cursor; click a pane to focus it.

- ⚡ **Live Auto-Refresh Watcher**:
  - Asynchronous background file watcher (`notify` crate) automatically reloads Git statuses and diffs when files are saved.

- ⌨️ **Intuitive Vim Motion Controls**:
  - Full support for Vim movement keys (`j`, `k`, `g`, `G`, `Ctrl+d`, `Ctrl+u`, `/` search filter).

---

## ⌨️ Keyboard Shortcuts

| Shortcut | Description |
| :--- | :--- |
| **`g`** / **`L`** | **Toggle History Mode** (browse and review the commit log) |
| **`Enter`** / **`Esc`** | **Drill into a commit's files / back to the commit list** |
| **`Space`** / **`m`** | **Mark as Reviewed** (file or commit; toggles & advances automatically) |
| **`F`** | **Flag / Unflag File** (marks file for further attention) |
| **`n`** | **Next Unreviewed File** (jumps directly to the next pending file) |
| **`f`** | **Toggle Full File View** (entire file with inline changes, or changed hunks only) |
| **`-`** / **`+`** | **Font Size Down / Up** (kitty terminal; requires `allow_remote_control yes`) |
| **`<`** / **`>`** | **Widen / Tighten Diff Context** (zooming out ends at full file) |
| **`[`** / **`]`** | **Previous / Next Change Hunk** in the diff |
| **`v`** | **Toggle Diff View** (switch between **Unified** and **Side-by-Side Split**) |
| **`t`** | **Toggle Background** (solid black by default, or transparent terminal background) |
| **`j`** / **`k`** | Navigate down / up in active pane |
| **`h`** / **`l`** (or **`←`** / **`→`**) | Scroll the diff horizontally (**`0`** resets to the left edge) |
| **`Home`** / **`G`** (or **`End`**) | Jump to top / bottom of current view |
| **`Ctrl+d`** / **`Ctrl+u`** | Scroll half page down / up |
| **`;`** / **`Tab`** | Switch focus between File Sidebar and Diff Viewer |
| **`Ctrl+b`** | **Collapse / Expand the File Sidebar** (folds it away so the diff gets the full width) |
| **`/`** | Enter **Search Mode** (filter changed files by path substring) |
| **`r`** | Force refresh Git repository status |
| **`?`** | Toggle keybindings help dialog |
| **`q`** / **`Esc`** | Quit application or close modal dialog |
| **Mouse wheel / click** | Scroll the pane under the cursor / focus a pane |

---

## 🚀 Quick Start

### Prerequisites
- [Rust & Cargo](https://www.rust-lang.org/tools/install) (Edition 2021+)
- `libgit2` development headers (included via `git2-rs`)

### Installation & Execution

```bash
# Clone the repository
git clone https://github.com/your-username/rev-engi-tui.git
cd rev-engi-tui

# Run directly inside any Git repository
cargo run

# Or build an optimized release binary
cargo build --release
./target/release/rev-engi-tui
```

---

## 🏗️ Architecture & Subsystems

```text
┌─────────────────────────────────────────────────────────────────┐
│                        Crossterm Terminal                       │
└────────────────────────────────┬────────────────────────────────┘
                                 │ Event Loop
                                 ▼
┌─────────────────────────────────────────────────────────────────┐
│                          App Controller                         │
│   • Pane & Vim Mode State       • Review Progress Calculator   │
│   • ListState Scroll Offset     • Side-by-Side Line Pairer      │
└───────────────┬─────────────────────────────────┬───────────────┘
                │                                 │
                ▼                                 ▼
┌───────────────────────────────┐ ┌───────────────────────────────┐
│        GitRepoService         │ │        Background Watcher     │
│  • libgit2 C bindings         │ │  • notify crate               │
│  • Tree-to-Workdir Diff       │ │  • Debounced MPSC channel     │
│  • Staged/Untracked Delta     │ │  • Hot live-reload            │
└───────────────────────────────┘ └───────────────────────────────┘
```

---

## 📦 Project Structure

```text
rev-engi-tui/
├── Cargo.toml                  # Package manifest & dependencies
├── src/
│   ├── main.rs                 # CLI entrypoint, raw terminal setup & Tokio loop
│   ├── app.rs                  # App state container, Vim motions & review workflow logic
│   ├── events.rs               # Key event dispatcher & shortcut bindings
│   ├── git/
│   │   ├── mod.rs              # Git module exports
│   │   ├── repository.rs       # libgit2 repository wrapper & diff engine
│   │   └── watcher.rs          # Background filesystem watcher
│   ├── diff/
│   │   ├── mod.rs              # Diff utilities
│   │   └── parser.rs           # Line change statistics parser
│   └── ui/
│       ├── mod.rs              # Master UI layout renderer
│       ├── theme.rs            # Shared color palette & panel styling
│       ├── header.rs           # Compact status bar (repo, branch, spinner, mode)
│       ├── file_list.rs        # Sidebar list, review badges & scrollbar
│       ├── diff_view.rs        # Unified & split diff renderer + word-level diff
│       ├── footer.rs           # Status toast, progress bar & keybinding hints
│       └── help.rs             # Help popup modal renderer
└── README.md                   # Documentation
```

---

## 📄 License

Distributed under the **MIT License**. See `LICENSE` for more information.
