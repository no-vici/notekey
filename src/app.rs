use anyhow::Result;
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyModifiers};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config as MatcherConfig, Matcher, Utf32Str};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;
use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

use crate::editor::EditorState;
use crate::exporter::{spawn_export, ExportConfig, ExportEvent, ExportFormat, PdfEngine};
use crate::frontmatter::Frontmatter;
use crate::ui;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Normal,
    Insert,
    Visual,
    Command,
    InFileSearch,
    Leader,
    LeaderExport,
    FuzzyFinder,
    NewFile,
    RenameFile,
    ConfirmDelete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    FileTree,
    Editor,
}

pub struct App {
    pub root_dir: PathBuf,
    pub template_dir: PathBuf,
    pub files: Vec<PathBuf>,
    pub selected_file_idx: usize,
    pub mode: Mode,
    pub focus: Focus,
    pub editor: EditorState,
    pub status_message: String,
    pub fuzzy_query: String,
    pub fuzzy_results: Vec<PathBuf>,
    pub fuzzy_selected: usize,
    pub prompt_input: String,
    pub search_query: String,
    pub pending_op: Option<char>,
    pub visual_anchor: Option<(usize, usize)>,
    pub word_wrap: bool,
    pub last_exported: Option<PathBuf>,
    pub should_quit: bool,
    export_tx: Sender<ExportEvent>,
    export_rx: Receiver<ExportEvent>,
}

impl App {
    pub fn new(root_dir: PathBuf, template_dir: PathBuf) -> Result<Self> {
        let (export_tx, export_rx) = mpsc::channel();
        let files = collect_markdown_files(&root_dir);
        let mut editor = EditorState::default();
        if let Some(first) = files.first() {
            let _ = editor.load(first);
        }

        Ok(Self {
            root_dir,
            template_dir,
            files: files.clone(),
            selected_file_idx: 0,
            mode: Mode::Normal,
            focus: Focus::FileTree,
            editor,
            status_message: "Ready | Space: Leader | i: Insert | q: Quit".to_string(),
            fuzzy_query: String::new(),
            fuzzy_results: files,
            fuzzy_selected: 0,
            prompt_input: String::new(),
            search_query: String::new(),
            pending_op: None,
            visual_anchor: None,
            word_wrap: true,
            last_exported: None,
            should_quit: false,
            export_tx,
            export_rx,
        })
    }

    pub fn poll_export_events(&mut self) {
        while let Ok(ev) = self.export_rx.try_recv() {
            match ev {
                ExportEvent::Started(msg) => self.status_message = msg,
                ExportEvent::Finished(path) => {
                    self.status_message = format!("Exported: {}", path.display());
                    self.last_exported = Some(path);
                }
                ExportEvent::Failed(err) => {
                    self.status_message = format!("Export error: {}", err.lines().next().unwrap_or(""));
                }
            }
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent, terminal: &mut Terminal<CrosstermBackend<io::Stdout>>) -> Result<()> {
        match self.mode {
            Mode::Normal => self.handle_normal(key, terminal),
            Mode::Insert => self.handle_insert(key),
            Mode::Visual => self.handle_visual(key),
            Mode::Command => self.handle_command(key),
            Mode::InFileSearch => self.handle_in_file_search(key),
            Mode::Leader => self.handle_leader(key),
            Mode::LeaderExport => self.handle_leader_export(key),
            Mode::FuzzyFinder => self.handle_fuzzy(key),
            Mode::NewFile => self.handle_new_file(key),
            Mode::RenameFile => self.handle_rename_file(key),
            Mode::ConfirmDelete => self.handle_confirm_delete(key),
        }
    }

    fn handle_normal(
        &mut self,
        key: KeyEvent,
        terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    ) -> Result<()> {
        if let Some(op) = self.pending_op.take() {
            match (op, key.code) {
                ('d', KeyCode::Char('d')) => {
                    self.editor.push_undo();
                    self.editor.delete_line();
                }
                ('d', KeyCode::Char('w')) => {
                    self.editor.push_undo();
                    self.editor.delete_word();
                }
                ('d', KeyCode::Char('$')) => self.editor.delete_to_end(),
                ('c', KeyCode::Char('w')) => {
                    self.editor.push_undo();
                    self.editor.delete_word();
                    self.mode = Mode::Insert;
                    self.status_message = "-- INSERT -- (Esc to exit)".to_string();
                }
                ('c', KeyCode::Char('c')) => {
                    self.editor.push_undo();
                    self.editor.delete_line();
                    self.editor.open_line_above();
                    self.mode = Mode::Insert;
                    self.status_message = "-- INSERT -- (Esc to exit)".to_string();
                }
                ('r', KeyCode::Char(ch)) => self.editor.replace_char(ch),
                ('>', KeyCode::Char('>')) => self.editor.indent_line(),
                ('<', KeyCode::Char('<')) => self.editor.outdent_line(),
                ('y', KeyCode::Char('y')) => {
                    self.editor.yank_line();
                    self.status_message = "Line yanked.".to_string();
                }
                ('f', KeyCode::Char(ch)) => self.editor.find_char(ch, false),
                ('t', KeyCode::Char(ch)) => self.editor.find_char(ch, true),
                _ => {}
            }
            return Ok(());
        }

        match key.code {
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Char(' ') => {
                self.mode = Mode::Leader;
                self.status_message = "Leader: [p] Paste Web | [f] Tìm file | [e] Xuất | [o] Mở PDF".to_string();
            }
            KeyCode::Char('/') => {
                self.mode = Mode::FuzzyFinder;
                self.fuzzy_query.clear();
                self.update_fuzzy_results();
            }
            KeyCode::Tab => {
                self.focus = match self.focus {
                    Focus::FileTree => Focus::Editor,
                    Focus::Editor => Focus::FileTree,
                };
            }
            KeyCode::Char('h') if key.modifiers.contains(KeyModifiers::ALT) => {
                self.focus = Focus::FileTree;
            }
            KeyCode::Char('l') if key.modifiers.contains(KeyModifiers::ALT) => {
                self.focus = Focus::Editor;
            }
            KeyCode::Char('z') if key.modifiers.contains(KeyModifiers::ALT) => {
                self.word_wrap = !self.word_wrap;
                self.status_message = if self.word_wrap {
                    "Word Wrap: ON".to_string()
                } else {
                    "Word Wrap: OFF".to_string()
                };
            }
            KeyCode::Char('g') => match self.focus {
                Focus::FileTree => self.selected_file_idx = 0,
                Focus::Editor => {
                    self.editor.cursor_row = 0;
                    self.editor.cursor_col = 0;
                }
            },
            KeyCode::Char('G') => match self.focus {
                Focus::FileTree => {
                    if !self.files.is_empty() {
                        self.selected_file_idx = self.files.len() - 1;
                    }
                }
                Focus::Editor => {
                    if !self.editor.lines.is_empty() {
                        self.editor.cursor_row = self.editor.lines.len() - 1;
                        self.editor.cursor_col = 0;
                    }
                }
            },
            KeyCode::Char('e') => {
                disable_raw_mode()?;
                execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
                let res = self.editor.open_in_external_editor();
                execute!(terminal.backend_mut(), EnterAlternateScreen)?;
                enable_raw_mode()?;
                terminal.clear()?;
                res?;
                self.status_message = "Đã đồng bộ từ $EDITOR.".to_string();
            }
            KeyCode::Char('i') => {
                self.focus = Focus::Editor;
                self.mode = Mode::Insert;
                self.status_message = "-- INSERT -- (Esc to exit)".to_string();
            }
            KeyCode::Char('a') => {
                self.focus = Focus::Editor;
                self.editor.move_right();
                self.mode = Mode::Insert;
                self.status_message = "-- INSERT -- (Esc to exit)".to_string();
            }
            KeyCode::Char('A') => {
                self.focus = Focus::Editor;
                self.editor.move_line_end();
                self.mode = Mode::Insert;
                self.status_message = "-- INSERT -- (Esc to exit)".to_string();
            }
            KeyCode::Char('o') => {
                self.focus = Focus::Editor;
                self.editor.open_line_below();
                self.mode = Mode::Insert;
                self.status_message = "-- INSERT -- (Esc to exit)".to_string();
            }
            KeyCode::Char('O') => {
                self.focus = Focus::Editor;
                self.editor.open_line_above();
                self.mode = Mode::Insert;
                self.status_message = "-- INSERT -- (Esc to exit)".to_string();
            }
            KeyCode::Char('0') if self.focus == Focus::Editor => {
                self.editor.move_line_start();
            }
            KeyCode::Char('$') if self.focus == Focus::Editor => {
                self.editor.move_line_end();
            }
            KeyCode::Char('x') if self.focus == Focus::Editor => {
                self.editor.delete_char();
            }
            KeyCode::Char('?') if self.focus == Focus::Editor => {
                self.prompt_input.clear();
                self.mode = Mode::InFileSearch;
                self.status_message = "Tìm trong file: ".to_string();
            }
            KeyCode::Char('n') if self.focus == Focus::Editor => {
                let q = self.search_query.clone();
                if !self.editor.find_in_file(&q, true) {
                    self.status_message = "Không tìm thấy kết quả tiếp theo.".to_string();
                }
            }
            KeyCode::Char('N') if self.focus == Focus::Editor => {
                let q = self.search_query.clone();
                if !self.editor.find_in_file(&q, false) {
                    self.status_message = "Không tìm thấy kết quả trước đó.".to_string();
                }
            }
            KeyCode::Char('n') => {
                self.prompt_input.clear();
                self.mode = Mode::NewFile;
            }
            KeyCode::Char('d') if key.modifiers.contains(KeyModifiers::CONTROL) && self.focus == Focus::Editor => {
                self.editor.page_down(15);
            }
            KeyCode::Char('r') if key.modifiers.contains(KeyModifiers::CONTROL) && self.focus == Focus::Editor => {
                if !self.editor.redo() {
                    self.status_message = "Nothing to Redo.".to_string();
                }
            }
            KeyCode::Char('r') if self.focus == Focus::Editor => {
                self.pending_op = Some('r');
            }
            KeyCode::Char('r') => {
                if let Some(path) = self.files.get(self.selected_file_idx) {
                    self.prompt_input = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("")
                        .to_string();
                    self.mode = Mode::RenameFile;
                }
            }
            KeyCode::Char('d') => {
                if self.focus == Focus::Editor {
                    self.pending_op = Some('d');
                } else if self.files.get(self.selected_file_idx).is_some() {
                    self.mode = Mode::ConfirmDelete;
                }
            }
            KeyCode::Char('c') if self.focus == Focus::Editor => {
                self.pending_op = Some('c');
            }
            KeyCode::Char('w') if self.focus == Focus::Editor => {
                self.editor.move_word_forward();
            }
            KeyCode::Char('b') if self.focus == Focus::Editor => {
                self.editor.move_word_backward();
            }
            KeyCode::Char('f') if self.focus == Focus::Editor => {
                self.pending_op = Some('f');
            }
            KeyCode::Char('t') if self.focus == Focus::Editor => {
                self.pending_op = Some('t');
            }
            KeyCode::Char('y') if self.focus == Focus::Editor => {
                self.pending_op = Some('y');
            }
            KeyCode::Char('p') if self.focus == Focus::Editor => {
                self.editor.paste_below();
            }
            KeyCode::Char(':') => {
                self.prompt_input.clear();
                self.mode = Mode::Command;
            }
            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) && self.focus == Focus::Editor => {
                self.editor.page_up(15);
            }
            KeyCode::Char('u') if self.focus == Focus::Editor => {
                if !self.editor.undo() {
                    self.status_message = "Nothing to Undo.".to_string();
                }
            }
            KeyCode::Char('I') if self.focus == Focus::Editor => {
                self.editor.move_first_non_blank();
                self.mode = Mode::Insert;
                self.status_message = "-- INSERT -- (Esc to exit)".to_string();
            }
            KeyCode::Char('^') if self.focus == Focus::Editor => {
                self.editor.move_first_non_blank();
            }
            KeyCode::Char('D') if self.focus == Focus::Editor => {
                self.editor.delete_to_end();
            }
            KeyCode::Char('P') if self.focus == Focus::Editor => {
                self.editor.paste_above();
            }
            KeyCode::Char('{') if self.focus == Focus::Editor => {
                self.editor.prev_paragraph();
            }
            KeyCode::Char('}') if self.focus == Focus::Editor => {
                self.editor.next_paragraph();
            }
            KeyCode::Char('J') if self.focus == Focus::Editor => {
                self.editor.join_lines();
            }
            KeyCode::Char('>') if self.focus == Focus::Editor => {
                self.pending_op = Some('>');
            }
            KeyCode::Char('<') if self.focus == Focus::Editor => {
                self.pending_op = Some('<');
            }
            KeyCode::Char('v') if self.focus == Focus::Editor => {
                self.visual_anchor = Some((self.editor.cursor_row, self.editor.cursor_col));
                self.mode = Mode::Visual;
                self.status_message = "-- VISUAL -- (d/y/c/Esc)".to_string();
            }
            KeyCode::Char('w') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.editor.save()?;
                self.status_message = "Đã lưu file.".to_string();
            }
            KeyCode::Char('j') | KeyCode::Down => match self.focus {
                Focus::FileTree => {
                    if self.selected_file_idx + 1 < self.files.len() {
                        self.selected_file_idx += 1;
                    }
                }
                Focus::Editor => self.editor.move_down(),
            },
            KeyCode::Char('k') | KeyCode::Up => match self.focus {
                Focus::FileTree => {
                    if self.selected_file_idx > 0 {
                        self.selected_file_idx -= 1;
                    }
                }
                Focus::Editor => self.editor.move_up(),
            },
            KeyCode::Char('h') | KeyCode::Left => {
                if self.focus == Focus::Editor {
                    if self.editor.cursor_col == 0 {
                        self.focus = Focus::FileTree;
                    } else {
                        self.editor.move_left();
                    }
                }
            }
            KeyCode::Char('l') | KeyCode::Right => match self.focus {
                Focus::FileTree => self.focus = Focus::Editor,
                Focus::Editor => self.editor.move_right(),
            },
            KeyCode::Enter => {
                if self.focus == Focus::FileTree {
                    if let Some(path) = self.files.get(self.selected_file_idx).cloned() {
                        self.editor.load(&path)?;
                        self.focus = Focus::Editor;
                        self.status_message = format!("Opening {}", path.display());
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn handle_in_file_search(&mut self, key: KeyEvent) -> Result<()> {
        match key.code {
            KeyCode::Esc => {
                self.mode = Mode::Normal;
                self.status_message = "-- NORMAL --".to_string();
            }
            KeyCode::Backspace => {
                self.prompt_input.pop();
                self.status_message = format!("Tìm trong file: {}", self.prompt_input);
            }
            KeyCode::Char(c) => {
                self.prompt_input.push(c);
                self.status_message = format!("Tìm trong file: {}", self.prompt_input);
            }
            KeyCode::Enter => {
                self.search_query = self.prompt_input.trim().to_string();
                self.mode = Mode::Normal;
                let q = self.search_query.clone();
                if self.editor.find_in_file(&q, true) {
                    self.status_message = format!("Tìm thấy '{}' (n/N để nhảy)", q);
                } else {
                    self.status_message = format!("Không tìm thấy '{}'", q);
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn handle_command(&mut self, key: KeyEvent) -> Result<()> {
        match key.code {
            KeyCode::Esc => {
                self.mode = Mode::Normal;
                self.status_message = "-- NORMAL --".to_string();
            }
            KeyCode::Backspace => {
                self.prompt_input.pop();
            }
            KeyCode::Char(c) => self.prompt_input.push(c),
            KeyCode::Enter => {
                let cmd = self.prompt_input.trim().to_string();
                self.mode = Mode::Normal;
                match cmd.as_str() {
                    "w" => {
                        self.editor.save()?;
                        self.status_message = "File saved.".to_string();
                    }
                    "q" => {
                        if self.editor.dirty {
                            self.status_message = "Unsaved changes! Use :q! to force quit or :wq to save.".to_string();
                        } else {
                            self.should_quit = true;
                        }
                    }
                    "q!" => self.should_quit = true,
                    "wq" | "x" => {
                        self.editor.save()?;
                        self.should_quit = true;
                    }
                    "set wrap" => {
                        self.word_wrap = true;
                        self.status_message = "Word Wrap: ON".to_string();
                    }
                    "set nowrap" => {
                        self.word_wrap = false;
                        self.status_message = "Word Wrap: OFF".to_string();
                    }
                    _ if cmd.starts_with("%s/") => {
                        let rest = cmd.strip_prefix("%s/").unwrap_or("");
                        let parts: Vec<&str> = rest.split('/').collect();
                        if parts.len() >= 2 {
                            let count = self.editor.replace_all(parts[0], parts[1]);
                            self.status_message = format!("Replaced {} occurrence(s).", count);
                        } else {
                            self.status_message = "Syntax: :%s/old/new/g".to_string();
                        }
                    }
                    _ => {
                        if let Ok(line_num) = cmd.parse::<usize>() {
                            if !self.editor.lines.is_empty() {
                                self.editor.cursor_row = line_num
                                    .saturating_sub(1)
                                    .min(self.editor.lines.len() - 1);
                                self.editor.cursor_col = 0;
                                self.focus = Focus::Editor;
                                self.status_message = format!("Line {}", self.editor.cursor_row + 1);
                            }
                        } else {
                            self.status_message = format!("Invalid command: :{}", cmd);
                        }
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn handle_visual(&mut self, key: KeyEvent) -> Result<()> {
        match key.code {
            KeyCode::Esc => {
                self.visual_anchor = None;
                self.mode = Mode::Normal;
                self.status_message = "-- NORMAL --".to_string();
            }
            KeyCode::Char('h') | KeyCode::Left => self.editor.move_left(),
            KeyCode::Char('l') | KeyCode::Right => self.editor.move_right(),
            KeyCode::Char('j') | KeyCode::Down => self.editor.move_down(),
            KeyCode::Char('k') | KeyCode::Up => self.editor.move_up(),
            KeyCode::Char('w') => self.editor.move_word_forward(),
            KeyCode::Char('b') => self.editor.move_word_backward(),
            KeyCode::Char('0') => self.editor.move_line_start(),
            KeyCode::Char('$') => self.editor.move_line_end(),
            KeyCode::Char('d') | KeyCode::Char('x') => {
                if let Some(anchor) = self.visual_anchor.take() {
                    self.editor.delete_selection(anchor);
                }
                self.mode = Mode::Normal;
                self.status_message = "-- NORMAL --".to_string();
            }
            KeyCode::Char('c') => {
                if let Some(anchor) = self.visual_anchor.take() {
                    self.editor.delete_selection(anchor);
                }
                self.mode = Mode::Insert;
                self.status_message = "-- INSERT -- (Esc to exit)".to_string();
            }
            KeyCode::Char('y') => {
                if let Some(anchor) = self.visual_anchor.take() {
                    self.editor.yank_selection(anchor);
                }
                self.mode = Mode::Normal;
                self.status_message = "Selection yanked.".to_string();
            }
            _ => {}
        }
        Ok(())
    }

    fn handle_insert(&mut self, key: KeyEvent) -> Result<()> {
        match key.code {
            KeyCode::Esc => {
                self.mode = Mode::Normal;
                self.status_message = "-- NORMAL --".to_string();
            }
            KeyCode::Enter => self.editor.insert_newline(),
            KeyCode::Backspace => self.editor.backspace(),
            KeyCode::Left => self.editor.move_left(),
            KeyCode::Right => self.editor.move_right(),
            KeyCode::Up => self.editor.move_up(),
            KeyCode::Down => self.editor.move_down(),
            KeyCode::Char(c) => self.editor.insert_char(c),
            _ => {}
        }
        Ok(())
    }

    fn handle_leader(&mut self, key: KeyEvent) -> Result<()> {
        match key.code {
            KeyCode::Char('p') => {
                self.mode = Mode::Normal;
                if self.editor.file_path.is_none() {
                    self.status_message = "No file open to paste into.".to_string();
                    return Ok(());
                }
                match crate::clipboard::paste_web_as_markdown() {
                    Ok(md) => {
                        let line_count = md.lines().count();
                        self.editor.insert_text(&md);
                        self.focus = Focus::Editor;
                        self.status_message = format!("Pasted {} line(s) of clean Markdown from web.", line_count);
                    }
                    Err(e) => {
                        self.status_message = format!("Clipboard paste error: {}", e);
                    }
                }
            }
            KeyCode::Char('f') => {
                self.mode = Mode::FuzzyFinder;
                self.fuzzy_query.clear();
                self.update_fuzzy_results();
            }
            KeyCode::Char('e') => {
                self.mode = Mode::LeaderExport;
                self.status_message = "Export: [p] PDF | [b] Full Book | [s] SILE | [c] ConTeXt | [e] EPUB3".to_string();
            }
            KeyCode::Char('o') => {
                self.mode = Mode::Normal;
                self.open_latest_export();
            }
            _ => {
                self.mode = Mode::Normal;
                self.status_message = "-- NORMAL --".to_string();
            }
        }
        Ok(())
    }

    fn open_latest_export(&mut self) {
        let Some(input_path) = &self.editor.file_path else {
            self.status_message = "No file open.".to_string();
            return;
        };
        let stem = input_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("output");
        let parent = input_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));

        let parent_dist = parent.join("dist");
        let candidates = [
            self.last_exported.clone().unwrap_or_default(),
            parent_dist.join(format!("{}.pdf", stem)),
            parent_dist.join(format!("{}.epub", stem)),
            PathBuf::from("./dist").join(format!("{}.pdf", stem)),
            PathBuf::from("./dist").join(format!("{}.epub", stem)),
            parent.join(format!("{}.pdf", stem)),
            parent.join(format!("{}.epub", stem)),
        ];

        if let Some(found) = candidates.into_iter().find(|p| p.exists()) {
            let viewer = env::var("NOTEKEY_PDF_VIEWER").unwrap_or_else(|_| "foliokey".to_string());
            let _ = std::process::Command::new(&viewer)
                .arg(&found)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn();
            self.status_message = format!("Opening {} with {}", found.display(), viewer);
        } else {
            self.status_message = format!("No exported PDF/EPUB found for '{}'.", stem);
        }
    }

    fn handle_new_file(&mut self, key: KeyEvent) -> Result<()> {
        match key.code {
            KeyCode::Esc => self.mode = Mode::Normal,
            KeyCode::Backspace => {
                self.prompt_input.pop();
            }
            KeyCode::Char(c) => self.prompt_input.push(c),
            KeyCode::Enter => {
                let name = self.prompt_input.trim();
                if !name.is_empty() {
                    let filename = if name.ends_with(".md") || name.ends_with(".dj") {
                        name.to_string()
                    } else {
                        format!("{}.md", name)
                    };
                    let new_path = self.root_dir.join(filename);
                    if !new_path.exists() {
                        fs::write(&new_path, "")?;
                    }
                    self.refresh_files();
                    let _ = self.editor.load(&new_path);
                    self.focus = Focus::Editor;
                    self.status_message = format!("Created {}", new_path.display());
                }
                self.mode = Mode::Normal;
            }
            _ => {}
        }
        Ok(())
    }

    fn handle_rename_file(&mut self, key: KeyEvent) -> Result<()> {
        match key.code {
            KeyCode::Esc => self.mode = Mode::Normal,
            KeyCode::Backspace => {
                self.prompt_input.pop();
            }
            KeyCode::Char(c) => self.prompt_input.push(c),
            KeyCode::Enter => {
                let new_name = self.prompt_input.trim();
                if !new_name.is_empty() {
                    if let Some(old_path) = self.files.get(self.selected_file_idx).cloned() {
                        let parent = old_path.parent().unwrap_or(&self.root_dir);
                        let new_path = parent.join(new_name);
                        fs::rename(&old_path, &new_path)?;
                        self.refresh_files();
                        let _ = self.editor.load(&new_path);
                        self.status_message = format!("Renamed to {}", new_path.display());
                    }
                }
                self.mode = Mode::Normal;
            }
            _ => {}
        }
        Ok(())
    }

    fn handle_confirm_delete(&mut self, key: KeyEvent) -> Result<()> {
        match key.code {
            KeyCode::Char('y') | KeyCode::Char('Y') | KeyCode::Enter => {
                if let Some(path) = self.files.get(self.selected_file_idx).cloned() {
                    fs::remove_file(&path)?;
                    self.refresh_files();
                    if self.selected_file_idx >= self.files.len() && !self.files.is_empty() {
                        self.selected_file_idx = self.files.len() - 1;
                    }
                    self.status_message = format!("Deleted {}", path.display());
                }
                self.mode = Mode::Normal;
            }
            KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                self.mode = Mode::Normal;
                self.status_message = "Delete cancelled.".to_string();
            }
            _ => {}
        }
        Ok(())
    }

    fn refresh_files(&mut self) {
        self.files = collect_markdown_files(&self.root_dir);
        self.fuzzy_results = self.files.clone();
    }

    fn handle_leader_export(&mut self, key: KeyEvent) -> Result<()> {
        self.mode = Mode::Normal;
        let Some(input_path) = self.editor.file_path.clone() else {
            self.status_message = "No file open to export.".to_string();
            return Ok(());
        };
        if self.editor.dirty {
            self.editor.save()?;
        }

        let (target_path, metadata, format) = match key.code {
            KeyCode::Char('b') => {
                let book_md = if self.root_dir.join("book.md").is_file() {
                    self.root_dir.join("book.md")
                } else if let Some(p) = input_path.parent().and_then(|d| d.parent()).map(|d| d.join("book.md")).filter(|p| p.is_file()) {
                    p
                } else {
                    input_path.clone()
                };
                let meta = Frontmatter::from_path(&book_md).unwrap_or_default();
                let eng = meta.pdf_engine();
                (book_md, meta, ExportFormat::Pdf(eng))
            }
            KeyCode::Char('p') => {
                let meta = Frontmatter::from_path(&input_path).unwrap_or_default();
                let eng = meta.pdf_engine();
                (input_path.clone(), meta, ExportFormat::Pdf(eng))
            }
            KeyCode::Char('s') => (
                input_path.clone(),
                Frontmatter::from_path(&input_path).unwrap_or_default(),
                ExportFormat::Pdf(PdfEngine::Sile),
            ),
            KeyCode::Char('c') => (
                input_path.clone(),
                Frontmatter::from_path(&input_path).unwrap_or_default(),
                ExportFormat::Pdf(PdfEngine::Context),
            ),
            KeyCode::Char('e') => (
                input_path.clone(),
                Frontmatter::from_path(&input_path).unwrap_or_default(),
                ExportFormat::Epub,
            ),
            _ => {
                self.status_message = "-- NORMAL --".to_string();
                return Ok(());
            }
        };

        let output_dir = target_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."))
            .join("dist");

        let config = ExportConfig {
            input_path: target_path,
            output_dir,
            template_dir: self.template_dir.clone(),
            format,
            open_after: metadata.open_after.unwrap_or(true),
            metadata,
            pdf_viewer: env::var("NOTEKEY_PDF_VIEWER").unwrap_or_else(|_| "foliokey".to_string()),
        };

        spawn_export(config, self.export_tx.clone());
        Ok(())
    }

    fn handle_fuzzy(&mut self, key: KeyEvent) -> Result<()> {
        match key.code {
            KeyCode::Esc => {
                self.mode = Mode::Normal;
                self.status_message = "-- NORMAL --".to_string();
            }
            KeyCode::Enter => {
                if let Some(path) = self.fuzzy_results.get(self.fuzzy_selected).cloned() {
                    self.editor.load(&path)?;
                    self.focus = Focus::Editor;
                    self.status_message = format!("Opening {}", path.display());
                }
                self.mode = Mode::Normal;
            }
            KeyCode::Down => {
                if self.fuzzy_selected + 1 < self.fuzzy_results.len() {
                    self.fuzzy_selected += 1;
                }
            }
            KeyCode::Up => {
                if self.fuzzy_selected > 0 {
                    self.fuzzy_selected -= 1;
                }
            }
            KeyCode::Backspace => {
                self.fuzzy_query.pop();
                self.update_fuzzy_results();
            }
            KeyCode::Char(c) => {
                self.fuzzy_query.push(c);
                self.update_fuzzy_results();
            }
            _ => {}
        }
        Ok(())
    }

    fn update_fuzzy_results(&mut self) {
        if self.fuzzy_query.is_empty() {
            self.fuzzy_results = self.files.clone();
            self.fuzzy_selected = 0;
            return;
        }

        let mut matcher = Matcher::new(MatcherConfig::DEFAULT);
        let pattern = Pattern::parse(&self.fuzzy_query, CaseMatching::Ignore, Normalization::Smart);
        let mut buf = Vec::new();

        let mut scored: Vec<(u32, PathBuf)> = self
            .files
            .iter()
            .filter_map(|p| {
                let text = p.to_string_lossy();
                let hay = Utf32Str::new(&text, &mut buf);
                pattern.score(hay, &mut matcher).map(|s| (s, p.clone()))
            })
            .collect();

        scored.sort_by(|a, b| b.0.cmp(&a.0));
        self.fuzzy_results = scored.into_iter().map(|(_, p)| p).collect();
        self.fuzzy_selected = 0;
    }
}

fn collect_markdown_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if !name.starts_with('.') && name != "target" {
                    out.extend(collect_markdown_files(&path));
                }
            } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                if matches!(ext, "md" | "dj" | "markdown") {
                    out.push(path);
                }
            }
        }
    }
    out.sort_by(|a, b| {
        let na = a.to_string_lossy();
        let nb = b.to_string_lossy();
        crate::exporter::natural_cmp(&na, &nb)
    });
    out
}

struct TerminalGuard;

impl TerminalGuard {
    fn new() -> Result<Self> {
        let orig_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let _ = disable_raw_mode();
            let _ = execute!(io::stdout(), LeaveAlternateScreen);
            orig_hook(info);
        }));
        enable_raw_mode()?;
        execute!(io::stdout(), EnterAlternateScreen)?;
        Ok(Self)
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen);
    }
}

pub fn run_tui(root_dir: PathBuf, template_dir: PathBuf) -> Result<()> {
    let _guard = TerminalGuard::new()?;
    let backend = CrosstermBackend::new(io::stdout());
    let mut terminal = Terminal::new(backend)?;

    let mut app = App::new(root_dir, template_dir)?;

    while !app.should_quit {
        app.poll_export_events();
        terminal.draw(|f| ui::render(f, &mut app))?;

        if event::poll(Duration::from_millis(50))? {
            if let Event::Key(key) = event::read()? {
                app.handle_key(key, &mut terminal)?;
            }
        }
    }

    terminal.show_cursor()?;
    Ok(())
}
