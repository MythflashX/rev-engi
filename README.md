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

- 🎯 **Interactive Code Review Workflow**:
  - Track file review states: **`[✓] Reviewed`**, **`[!] Flagged`**, and **`[o] Remaining`**.
  - **Single-key actions**: Mark reviewed (`Space` / `m`), flag files needing attention (`f`), and jump to the next unreviewed file (`n`).
  - **Live Progress Bar**: Visual progress bar (`[████████░░░░] 66%`) and file counter directly in the header.

- 🔀 **Side-by-Side Split Diff View**:
  - Press **`v`** to toggle instantly between **Unified Diff Mode** and **Side-by-Side Split Diff Mode**.
  - Synchronized vertical scrolling for left (HEAD/Old) and right (Working Tree/New) diff panes.

- 🎨 **Syntax Highlighting & Modern Aesthetics**:
  - Language-aware syntax highlighting via `syntect` (Base16 Ocean color palette).
  - High-contrast, clean TUI design with dark charcoal grey addition highlights and clear badge indicators.

- ⚡ **Live Auto-Refresh Watcher**:
  - Asynchronous background file watcher (`notify` crate) automatically reloads Git statuses and diffs when files are saved.

- ⌨️ **Intuitive Vim Motion Controls**:
  - Full support for Vim movement keys (`j`, `k`, `g`, `G`, `Ctrl+d`, `Ctrl+u`, `/` search filter).

---

## ⌨️ Keyboard Shortcuts

| Shortcut | Description |
| :--- | :--- |
| **`Space`** / **`m`** | **Mark as Reviewed** (toggles state & advances to next file automatically) |
| **`f`** | **Flag / Unflag File** (marks file for further attention) |
| **`n`** | **Next Unreviewed File** (jumps directly to the next pending file) |
| **`v`** | **Toggle Diff View** (switch between **Unified** and **Side-by-Side Split**) |
| **`j`** / **`k`** | Navigate down / up in active pane |
| **`g`** / **`G`** | Jump to top / bottom of current view |
| **`Ctrl+d`** / **`Ctrl+u`** | Scroll half page down / up |
| **`h`** / **`l`** / **`Tab`** | Switch focus between File Sidebar and Diff Viewer |
| **`/`** | Enter **Search Mode** (filter changed files by path substring) |
| **`r`** | Force refresh Git repository status |
| **`?`** | Toggle keybindings help dialog |
| **`q`** / **`Esc`** | Quit application or close modal dialog |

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
│       ├── header.rs           # ASCII banner & review progress bar renderer
│       ├── file_list.rs        # Sidebar list & review status badge renderer
│       ├── diff_view.rs        # Unified & Side-by-Side split diff renderer
│       ├── footer.rs           # Keybinding hints bar renderer
│       └── help.rs             # Help popup modal renderer
└── README.md                   # Documentation
```

---

## 📄 License

Distributed under the **MIT License**. See `LICENSE` for more information.
