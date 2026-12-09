# Project Architecture: `notekey`

> **Core Philosophy:** Minimalist, Keyboard-First (Vim modal), Zero-Bloat Rust TUI Markdown Editor & Typesetting Orchestrator.
> **Ecosystem:** Integrates with `dirkey` (file manager), `clipkey` (clipboard), and `foliokey` (PDF reader).

---

## 1. Directory Structure

```text
notekey/
├── .antigravity/
│   ├── RULES.md                # Coding rules, Vim keybindings & performance constraints
│   └── SKILLS.md               # Technical context for resilient.sile, ConTeXt & Pandoc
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

## 2. Antigravity IDE Configuration (`.antigravity/`)

- `.antigravity/RULES.md`: Keyboard-First & Modal rules, Separation of Concerns, Non-Blocking UI (`std::thread` + `mpsc::channel`), Rust error handling (`anyhow` + `thiserror`, no `.unwrap()`).
- `.antigravity/SKILLS.md`: SILE + `resilient.book`, ConTeXt, and Pandoc EPUB3 pipelines, plus typography rules (UTF-8, `\language[main=vi]`, `\mainlanguage[vn]`, OpenType fonts).

---

## 3. Default Templates (`templates/`)

- `templates/default.sil`: SILE + `resilient.sile` (`resilient.book`, `packages.markdown`, `packages.djot`, `\language[main=vi]`, `\style:load[file=styles.yml]`).
- `templates/styles.yml`: Fonts `Gentium Plus`, `Noto Sans`, `JetBrains Mono`.
- `templates/default.tex`: ConTeXt `\mainlanguage[vn]`, A5, `Libertinus Serif` / `Noto Sans` / `JetBrains Mono`.
- `templates/epub.css`: Minimalist reading CSS for Pandoc EPUB3.
