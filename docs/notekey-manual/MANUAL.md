# `notekey` — User Manual

> **Minimalist, Keyboard-First Markdown Editor & Typesetting Orchestrator.**  
> Built in Rust. Designed for distraction-free writing and print-quality publishing via **SILE (`resilient.book`)**, **ConTeXt**, and **Pandoc EPUB3**.

---

## Table of Contents
0. [Quick Start (Zero to Published Book)](#0-quick-start-zero-to-published-book)
1. [Installation & System Requirements](#1-installation--system-requirements)
2. [Initial Configuration & Template Overrides](#2-initial-configuration--template-overrides)
3. [YAML Frontmatter](#3-yaml-frontmatter)
4. [Using the TUI](#4-using-the-tui)
5. [Keybindings (Vim Modal)](#5-keybindings-vim-modal)
6. [Command-Line Interface (CLI)](#6-command-line-interface-cli)
7. [Customizing Templates](#7-customizing-templates)
8. [Troubleshooting](#8-troubleshooting)

---

## 0. Quick Start (Zero to Published Book)

If you are new to `notekey` or SILE, follow these **5 steps**:

1. **Install external tools:**
   - Install `sile`, `pandoc`, `pdftk` (for cover merging & PDF metadata), and `foliokey` (default PDF viewer).
   - Install `resilient.sile` for SILE:
     ```bash
     luarocks --lua-version $(sile -q <<< SILE.lua_version) install resilient.sile
     ```
   - Install fonts: `Gentium Book Plus`, `Libertinus Serif`, `JetBrainsMono Nerd Font`.
2. **Copy default templates:**
   ```bash
   mkdir -p ~/.config/notekey/templates
   cp templates/* ~/.config/notekey/templates/
   ```
3. **Initialize a book project:**
   ```bash
   notekey init-book my-book --title "My Book" --author "Your Name"
   ```
   This creates:
   - `book.md`: book metadata, cover paths, and export settings.
   - `chapters/`: chapter files (`01_...`, `02_...`, sorted naturally).
   - `graphics/`: place `front_cover.pdf` (A5), `back_cover.pdf`, `front_cover.png` (EPUB), and `qr_code.pdf` here.
   - `templates/`: optional per-project template overrides.
   - `dist/`: output folder for compiled PDF and EPUB3 files.
4. **Write in the TUI:**
   ```bash
   notekey my-book
   ```
5. **Export:**
   - In the TUI: press `Space + e + b` (export entire book from any chapter) or `Space + e + p` (export current file).
   - Or via CLI:
     ```bash
     notekey export my-book --out my-book/dist
     ```

---

## 1. Installation & System Requirements

### 1.1. Build from Source
Requires Rust (`cargo` >= 1.75):
```bash
git clone https://github.com/honghien/notekey
cd notekey
cargo build --release
cp target/release/notekey ~/.local/bin/
```

### 1.2. Typesetting Engines
`notekey` orchestrates external typesetting tools:
* **SILE + `resilient.sile`** *(Recommended default for PDF)*:
  ```bash
  luarocks --lua-version $(sile -q <<< SILE.lua_version) install resilient.sile
  ```
* **Pandoc** *(Required for EPUB3 and ConTeXt conversion)*: Install via `pacman`, `brew`, or `apt`.
* **ConTeXt** *(Optional for academic/technical PDFs)*: Install `texlive-context` or ConTeXt Standalone.
* **PDFtk** *(Recommended for cover merging & PDF Producer metadata)*.
* **PDF Viewer**: Defaults to **`foliokey`** (override with `NOTEKEY_PDF_VIEWER`).

---

## 2. Initial Configuration & Template Overrides

Copy the default templates to your config directory:
```bash
mkdir -p ~/.config/notekey/templates
cp templates/* ~/.config/notekey/templates/
```

```text
~/.config/notekey/templates/
├── book.sil         # Master SILE book template (resilient.book)
├── book-styles.yml  # Typography & Vietnamese labels for resilient.book
├── default.sil      # Article/note SILE template
├── default.tex      # ConTeXt template
└── epub.css         # EPUB3 stylesheet
```

`notekey` resolves templates in the following priority order:
1. `templates_dir` in YAML frontmatter (relative to the project directory).
2. `<project_dir>/templates/` if it exists.
3. `--templates <dir>` CLI flag or `~/.config/notekey/templates/`.

---

## 3. YAML Frontmatter

`notekey` supports **Markdown (`.md`)** and **Djot (`.dj`)**. Add a YAML block at the top of your file (or `book.md` for multi-chapter books):

```yaml
---
title: "Book Title"
subtitle: "Optional Subtitle"
tagline: "Optional Tagline"
author: "Author Name"
translator: "Optional Translator"
dedication: "Optional Dedication"
engine: sile              # 'sile' (default) or 'context'
template: book.sil        # 'book.sil' or 'default.sil'
sile_passes: 2
chapters_dir: "chapters"
templates_dir: "templates"
front_cover: "graphics/front_cover.pdf"
back_cover: "graphics/back_cover.pdf"
epub_cover: "graphics/front_cover.png"
qr_pdf: "graphics/qr_code.pdf"
download_url: "https://example.com"
pdf_producer: "OpenOffice 2002"
open_after: true
---
```

> **Tip:** If a file has no frontmatter, `notekey` uses the filename as the title and defaults to `engine: sile`.

---

## 4. Using the TUI

Launch `notekey` in the current directory or point it to a notes/book folder:
```bash
notekey ~/notes
```

The interface has 3 panes:
1. **File Tree (Left):** Lists `.md`, `.dj`, and `.markdown` files in natural sort order.
2. **Editor (Right):** Displays the active file with line numbers, scrolling, and a `[+]` dirty indicator.
3. **Status Bar (Bottom):** Shows the current mode (`NORMAL`, `INSERT`, `LEADER`, `FUZZY`) and background export progress.

---

## 5. Keybindings (Vim Modal)

### 5.1. Normal Mode
| Key | Action |
| :--- | :--- |
| `j` / `k` | Move down / up |
| `h` / `l` or `Enter` | Switch pane / Open file |
| `g` / `G` | Jump to top / bottom |
| `Tab` | Toggle focus between File Tree and Editor |
| `/` or `Space + f` | Fuzzy Finder (`nucleo-matcher`) |
| `n` / `r` / `d` | New file / Rename file / Delete file (with confirmation) |
| `i` | Enter `INSERT` mode (`Esc` to return, `Ctrl+w` to save) |
| `e` | Open current file in `$EDITOR` and reload on exit |
| `q` | Quit |

### 5.2. Export & Viewer (`Leader = Space`)
| Keys | Action |
| :--- | :--- |
| `Space + e + b` | Export entire book (`book.md` + `chapters/`) to PDF |
| `Space + e + p` | Export current file to PDF (uses frontmatter `engine`) |
| `Space + e + s` | Force PDF export with SILE |
| `Space + e + c` | Force PDF export with ConTeXt |
| `Space + e + e` | Export to EPUB3 via Pandoc |
| `Space + o` | Open latest exported PDF/EPUB in `foliokey` (`NOTEKEY_PDF_VIEWER`) |

---

## 6. Command-Line Interface (CLI)

```bash
notekey [path]
notekey init-book <name> [--title "Title"] [--author "Author"]
notekey export <file|dir> [--engine sile|context] [--format pdf|epub] [--out <dir>] [--templates <dir>] [--open]
```

---

## 7. Customizing Templates

* **Fonts & sizes (SILE):** Edit `~/.config/notekey/templates/book-styles.yml` (or your project's `templates/book-styles.yml`). Verify installed fonts with `fc-list | grep -i "Gentium"`.
* **Paper size:** In `book.sil` or `default.sil`, change `papersize=a5` to `papersize=a4` or any custom book size.
* **EPUB styling:** Edit `epub.css`.

---

## 8. Troubleshooting

* **Missing tool (`sile`, `pandoc`, `pdftk`):** Make sure the binary is in your shell `PATH`.
* **SILE cannot find `resilient.book`:** Check `luarocks list | grep resilient` and reinstall `resilient.sile` if missing.
* **Missing Vietnamese diacritics:** Ensure your files are saved as **UTF-8** and that `Gentium Book Plus` / `Libertinus Serif` are installed.
