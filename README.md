<p align="center">
  <img src="assets/notekey.svg" width="96" alt="notekey logo">
</p>

# notekey

Minimalist, Keyboard-First (Vim modal), Zero-Bloat Rust TUI Markdown Editor & Typesetting Orchestrator.

## Installation & Quick Start

```bash
cargo build --release
```

### CLI Usage

```bash
# Open TUI at the current directory or a specified path
notekey [path]

# Export a Markdown/Djot file directly to PDF (default: SILE) or EPUB
notekey export <file.md> [--engine sile|context] [--format pdf|epub] [--open]
```

## Default Keybindings (Vim Modal)

- `Normal` mode:
  - `j` / `k`: Move down / up
  - `h` / `l`: Move left / right (or switch focus between File tree and Editor)
  - `i`: Switch to `Insert` mode
  - `w` / `:w`: Save current file
  - `Space`: Leader key
    - `Space + f`: Fuzzy finder
    - `Space + e + p`: Export PDF (per frontmatter or default SILE)
    - `Space + e + e`: Export EPUB3
    - `Space + o`: Open file in `$EDITOR`
  - `q`: Quit
- `Insert` mode:
  - `Esc`: Return to `Normal` mode
