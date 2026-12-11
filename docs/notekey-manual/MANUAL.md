---
title: "notekey — User Manual"
subtitle: "From Zero to Print-Quality Publishing"
author: "notekey Contributors"
engine: context
toc: true
---

# Introduction {.unnumbered}

`notekey` is a minimalist, keyboard-first (Vim modal) Terminal User Interface (TUI) Markdown/Djot editor and **typesetting orchestrator** written in Rust.

You only need to write your content in **Markdown** or **Djot** with a **YAML Frontmatter** header. `notekey` handles the rest to produce:

- **Print-quality PDFs** via **SILE (`resilient.book`)** or **ConTeXt** (including front/sub/back cover merging and PDF metadata via pure Rust `lopdf`).
- **Standard EPUB3 e-books** via **Pandoc**.

# Installation (Starting from Zero) {.unnumbered}

## Installing Required Tools {.unnumbered}

Depending on your target output format, install the following tools:

- **SILE** (default PDF book engine): install `sile` and the `resilient.sile` package via LuaRocks:
  ```bash
  luarocks --lua-version $(sile -q <<< SILE.lua_version) install resilient.sile
  ```
- **ConTeXt** (optional PDF engine for technical/math books): install ConTeXt LMTX and `pandoc`.
- **Pandoc** (required for EPUB3 and ConTeXt): install `pandoc`.
- **Poppler** (optional, recommended for EPUB3): install `poppler` (`pdftoppm`) to automatically convert `.pdf` vector images into `.png` during EPUB3 export.
- **Recommended Fonts**: `Gentium Book Plus`, `Libertinus Serif`, `TeX Gyre Pagella`, `Noto Sans`, `JetBrainsMono Nerd Font`.

## Installing `notekey` and Default Templates {.unnumbered}

1. Download a pre-built release from GitHub Releases, or build from source:
   ```bash
   git clone https://github.com/no-vici/notekey.git
   cd notekey
   cargo build --release
   sudo cp target/release/notekey /usr/local/bin/
   ```
2. Copy the default `templates/` directory to your user config:
   ```bash
   mkdir -p ~/.config/notekey/templates
   cp -r templates/* ~/.config/notekey/templates/
   ```

# Quick Start: Your First Book in 5 Minutes {.unnumbered}

1. Initialize a new book project:
   ```bash
   notekey init-book my-book --title "My First Book" --author "Your Name"
   ```
2. Open the project in `notekey`:
   ```bash
   notekey my-book
   ```
3. Write your chapters in `.md` (or `.dj`) files, then press `Space + e + p` to export PDF or `Space + e + e` to export EPUB3.

# TUI Overview & Vim Modal Keybindings {.unnumbered}

`notekey` features a clean two-pane layout: the **File Tree** on the left, the **Editor** on the right, and a **Status Bar** at the bottom.

## Normal Mode {.unnumbered}

- `j` / `k`: Move down / up.
- `h` / `l`: Move left / right, or switch focus between the File Tree and Editor.
- `i`: Enter **Insert** mode (`Esc` to return to Normal mode).
- `w` or `:w`: Save the current file.
- `q`: Quit `notekey`.

## Leader Key (`Space`) {.unnumbered}

- `Space + f`: Open the **Fuzzy Finder** to jump to any file in the project.
- `Space + e + p`: Export **PDF** (uses the engine specified in frontmatter, or SILE by default).
- `Space + e + e`: Export **EPUB3**.
- `Space + o`: Open the current file in your external `$EDITOR`.

# Book Configuration via YAML Frontmatter {.unnumbered}

Place a YAML block between `---` and `---` at the top of your main Markdown/Djot file to control the entire publishing pipeline without touching Lua or TeX:

```yaml
---
title: "Book Title"
subtitle: "Book Subtitle"
tagline: "A short descriptive tagline"
author: "Author Name"
translator: "Translator Name"
dedication: "Dedicated to..."
engine: sile          # sile | context
font: "Gentium Book Plus"
toc: true             # true | false
front_cover: assets/front.pdf
sub_cover: assets/sub.pdf
back_cover: assets/back.pdf
cover_mode: auto      # auto | replace | prepend | none
epub_cover: assets/cover.jpg
epub_css: templates/epub.css
---
```

## Field Reference {.unnumbered}

- **Book Metadata**: `title`, `subtitle`, `tagline`, `author`, `translator`, `dedication`.
- **Engine & Typography**:
  - `engine`: `sile` (default) or `context`.
  - `font`: Any installed OpenType font name (SILE defaults to `Gentium Book Plus`; ConTeXt defaults to `pagella` 12pt).
  - `toc`: Enable or disable the Table of Contents (`true` / `false`).
  - `sile_passes`: Force a specific number of SILE passes. When omitted, `notekey` automatically checks `.toc` convergence (1 pass if no TOC, up to 3 passes if TOC changes).
- **Covers & PDF Post-Processing**:
  - `front_cover`, `sub_cover`, `back_cover`: Paths to cover PDFs, merged automatically via `lopdf` for both SILE and ConTeXt.
  - `cover_mode`: `auto`, `replace`, `prepend`, or `none`.
  - `pdf_producer`: Customizes the PDF Producer metadata field.
- **EPUB3**:
  - `epub_cover`: Cover image (`.jpg` / `.png`).
  - `epub_css`: Custom CSS stylesheet for EPUB3.

# Command-Line Interface (CLI) {.unnumbered}

You can also run `notekey` directly from the terminal or scripts:

```bash
# Open TUI at the current directory or a specified path
notekey [path]

# Export PDF with SILE (default) and open it afterward
notekey export book.md --engine sile --format pdf --open

# Export PDF with ConTeXt
notekey export book.md --engine context --format pdf

# Export EPUB3
notekey export book.md --format epub
```

# Troubleshooting {.unnumbered}

- **Missing binary (`sile`, `context`, `pandoc`)**: Ensure the tool is installed and available in your `$PATH`.
- **Missing font**: List installed fonts with `fc-list : family | sort -u` and use the exact family name in `font:`.
- **Images not appearing**: Place images inside your project directory and reference them using relative paths from the project root.
