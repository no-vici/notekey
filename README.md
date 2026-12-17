<p align="center">
  <img src="assets/notekey.svg" width="96" alt="notekey logo">
</p>

# notekey

Minimalist, Keyboard-First (Vim modal), Zero-Bloat Rust TUI Markdown Editor & Typesetting Orchestrator.

## Installation

### macOS (Universal — Intel & Apple Silicon)

#### Homebrew (Recommended)

```bash
brew tap no-vici/notekey https://github.com/no-vici/notekey
brew install --cask notekey
```

#### Manual DMG Install

1. Download `notekey-v*-macos-universal.dmg` from [GitHub Releases](https://github.com/no-vici/notekey/releases).
2. Open the `.dmg` file and copy `notekey` (along with `templates/`) to a directory in your `$PATH` (e.g., `/usr/local/bin` or `~/.local/bin`):

```bash
sudo cp notekey /usr/local/bin/
mkdir -p ~/.config/notekey/templates
cp -r templates/* ~/.config/notekey/templates/
```

### Linux

#### Pre-built Binary (x86_64)

1. Download `notekey-v*-linux-x86_64.tar.gz` from [GitHub Releases](https://github.com/no-vici/notekey/releases).
2. Extract and install:

```bash
tar -xzf notekey-*-linux-x86_64.tar.gz
cd notekey-*-linux-x86_64
sudo cp notekey /usr/local/bin/
mkdir -p ~/.config/notekey/templates
cp -r templates/* ~/.config/notekey/templates/
```

#### Arch Linux / Manjaro (`makepkg`)

```bash
git clone https://github.com/no-vici/notekey.git
cd notekey
./scripts/arch-install.sh
```

### Build from Source

```bash
git clone https://github.com/no-vici/notekey.git
cd notekey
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
