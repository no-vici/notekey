# Project Architecture: `notekey`

> **Core Philosophy:** Minimalist, Keyboard-First (Vim modal), Zero-Bloat Rust TUI Markdown Editor & Typesetting Orchestrator.
> **Ecosystem:** Integrates with `dirkey` (file manager), `clipkey` (clipboard), and `foliokey` (PDF reader).

---

## 1. Directory Structure

```text
notekey/
├── Cargo.toml                  # Dependencies: ratatui, crossterm, serde_yaml, nucleo-matcher, anyhow, thiserror
├── README.md                   # Installation guide, dependencies & keybindings
├── templates/                  # Default templates (copied to ~/.config/notekey/templates/)
│   ├── default.sil             # SILE template using resilient.book class
│   ├── styles.yml              # Typography configuration for resilient.sile
│   ├── default.tex             # ConTeXt template for typesetting
│   └── epub.css                # Minimalist CSS for Pandoc EPUB3
└── src/
    ├── main.rs                 # Entry point & CLI flags (`notekey [path]`, `notekey export <file>`)
    ├── app.rs                  # State machine: file tree, fuzzy finder, background export status
    ├── editor.rs               # Minimalist TUI Markdown editor + external $EDITOR launcher
    ├── frontmatter.rs          # YAML Frontmatter parser (title, author, engine, template, font)
    ├── exporter.rs             # Background process orchestrator for SILE (resilient) / ConTeXt / Pandoc
    └── ui.rs                   # 2-3 pane TUI renderer (File tree | Editor | Status bar)
```

---

## 2. Default Templates (`templates/`)

- `templates/default.sil` & `templates/book.sil`: SILE + `resilient.sile` (`resilient.book`, `packages.markdown`, `packages.djot`, smart multi-pass convergence).
- `templates/styles.yml` / `book-styles.yml`: Fonts `Gentium Plus`, `Noto Sans`, `JetBrains Mono`.
- `templates/default.tex`: ConTeXt `\mainlanguage[vn]`, A5, `pagella` 12pt (or custom `$font$`), PDF metadata (`\setupinteraction`), frontmatter title block.
- `templates/epub.css`: Minimalist reading CSS for Pandoc EPUB3 (with `--resource-path`, `subtitle`, `translator`, `epub_cover`, `toc` support).
- Post-processing (`lopdf`): Both SILE and ConTeXt PDFs pass through `post_process_pdf_rust` for cover merging (`front_cover`, `sub_cover`, `back_cover`) and `pdf_producer` metadata.
