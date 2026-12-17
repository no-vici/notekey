use anyhow::Result;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone)]
pub struct Snapshot {
    pub lines: Vec<String>,
    pub cursor_row: usize,
    pub cursor_col: usize,
}

#[derive(Debug, Default)]
pub struct EditorState {
    pub file_path: Option<PathBuf>,
    pub lines: Vec<String>,
    pub cursor_row: usize,
    pub cursor_col: usize,
    pub scroll_offset: usize,
    pub dirty: bool,
    pub yank_buffer: String,
    pub undo_stack: Vec<Snapshot>,
    pub redo_stack: Vec<Snapshot>,
}

impl EditorState {
    pub fn load(&mut self, path: &Path) -> Result<()> {
        let content = fs::read_to_string(path)?;
        let mut lines: Vec<String> = content.lines().map(String::from).collect();
        if lines.is_empty() {
            lines.push(String::new());
        }
        self.file_path = Some(path.to_path_buf());
        self.lines = lines;
        self.cursor_row = 0;
        self.cursor_col = 0;
        self.scroll_offset = 0;
        self.dirty = false;
        self.undo_stack.clear();
        self.redo_stack.clear();
        Ok(())
    }

    pub fn save(&mut self) -> Result<()> {
        if let Some(path) = &self.file_path {
            let mut content = self.lines.join("\n");
            if !content.ends_with('\n') {
                content.push('\n');
            }
            fs::write(path, content)?;
            self.dirty = false;
        }
        Ok(())
    }

    pub fn move_up(&mut self) {
        if self.cursor_row > 0 {
            self.cursor_row -= 1;
            self.clamp_col();
        }
    }

    pub fn move_down(&mut self) {
        if self.cursor_row + 1 < self.lines.len() {
            self.cursor_row += 1;
            self.clamp_col();
        }
    }

    pub fn move_left(&mut self) {
        if self.cursor_col > 0 {
            self.cursor_col -= 1;
        }
    }

    pub fn move_right(&mut self) {
        let len = self.current_line_chars();
        if self.cursor_col < len {
            self.cursor_col += 1;
        }
    }

    pub fn move_line_start(&mut self) {
        self.cursor_col = 0;
    }

    pub fn move_line_end(&mut self) {
        self.cursor_col = self.current_line_chars();
    }

    pub fn open_line_below(&mut self) {
        self.push_undo();
        if self.lines.is_empty() {
            self.lines.push(String::new());
        } else {
            self.cursor_row += 1;
            self.lines.insert(self.cursor_row, String::new());
        }
        self.cursor_col = 0;
        self.dirty = true;
    }

    pub fn open_line_above(&mut self) {
        self.push_undo();
        if self.lines.is_empty() {
            self.lines.push(String::new());
        } else {
            self.lines.insert(self.cursor_row, String::new());
        }
        self.cursor_col = 0;
        self.dirty = true;
    }

    pub fn delete_char(&mut self) {
        if self.lines.is_empty() {
            return;
        }
        let len = self.current_line_chars();
        if self.cursor_col < len {
            self.push_undo();
            let line = &mut self.lines[self.cursor_row];
            let start = char_to_byte_idx(line, self.cursor_col);
            let end = char_to_byte_idx(line, self.cursor_col + 1);
            line.replace_range(start..end, "");
            self.dirty = true;
        }
    }

    pub fn delete_line(&mut self) {
        if self.lines.is_empty() {
            return;
        }
        if self.lines.len() == 1 {
            self.lines[0].clear();
            self.cursor_col = 0;
        } else {
            self.lines.remove(self.cursor_row);
            if self.cursor_row >= self.lines.len() {
                self.cursor_row = self.lines.len() - 1;
            }
            self.clamp_col();
        }
        self.dirty = true;
    }

    pub fn delete_word(&mut self) {
        if self.lines.is_empty() {
            return;
        }
        let line = &mut self.lines[self.cursor_row];
        let chars: Vec<char> = line.chars().collect();
        let len = chars.len();
        if self.cursor_col >= len {
            return;
        }
        let mut end = self.cursor_col;
        while end < len && !chars[end].is_whitespace() {
            end += 1;
        }
        while end < len && chars[end].is_whitespace() {
            end += 1;
        }
        let start_b = char_to_byte_idx(line, self.cursor_col);
        let end_b = char_to_byte_idx(line, end);
        line.replace_range(start_b..end_b, "");
        self.dirty = true;
    }

    pub fn move_word_forward(&mut self) {
        let Some(line) = self.lines.get(self.cursor_row) else {
            return;
        };
        let chars: Vec<char> = line.chars().collect();
        let len = chars.len();
        let mut col = self.cursor_col;
        while col < len && !chars[col].is_whitespace() {
            col += 1;
        }
        while col < len && chars[col].is_whitespace() {
            col += 1;
        }
        self.cursor_col = col.min(len);
    }

    pub fn move_word_backward(&mut self) {
        let Some(line) = self.lines.get(self.cursor_row) else {
            return;
        };
        let chars: Vec<char> = line.chars().collect();
        let mut col = self.cursor_col.min(chars.len());
        if col == 0 {
            return;
        }
        col -= 1;
        while col > 0 && chars[col].is_whitespace() {
            col -= 1;
        }
        while col > 0 && !chars[col - 1].is_whitespace() {
            col -= 1;
        }
        self.cursor_col = col;
    }

    pub fn find_char(&mut self, target: char, till: bool) {
        let Some(line) = self.lines.get(self.cursor_row) else {
            return;
        };
        let chars: Vec<char> = line.chars().collect();
        for (idx, &ch) in chars.iter().enumerate().skip(self.cursor_col + 1) {
            if ch == target {
                self.cursor_col = if till { idx.saturating_sub(1) } else { idx };
                return;
            }
        }
    }

    pub fn yank_line(&mut self) {
        if let Some(line) = self.lines.get(self.cursor_row) {
            self.yank_buffer = line.clone();
        }
    }

    pub fn push_undo(&mut self) {
        self.undo_stack.push(Snapshot {
            lines: self.lines.clone(),
            cursor_row: self.cursor_row,
            cursor_col: self.cursor_col,
        });
        if self.undo_stack.len() > 200 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    pub fn undo(&mut self) -> bool {
        let Some(snap) = self.undo_stack.pop() else {
            return false;
        };
        self.redo_stack.push(Snapshot {
            lines: self.lines.clone(),
            cursor_row: self.cursor_row,
            cursor_col: self.cursor_col,
        });
        self.lines = snap.lines;
        self.cursor_row = snap.cursor_row;
        self.cursor_col = snap.cursor_col;
        self.dirty = true;
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(snap) = self.redo_stack.pop() else {
            return false;
        };
        self.undo_stack.push(Snapshot {
            lines: self.lines.clone(),
            cursor_row: self.cursor_row,
            cursor_col: self.cursor_col,
        });
        self.lines = snap.lines;
        self.cursor_row = snap.cursor_row;
        self.cursor_col = snap.cursor_col;
        self.dirty = true;
        true
    }

    pub fn move_first_non_blank(&mut self) {
        if let Some(line) = self.lines.get(self.cursor_row) {
            self.cursor_col = line.chars().take_while(|c| c.is_whitespace()).count();
        }
    }

    pub fn page_up(&mut self, half_page: usize) {
        self.cursor_row = self.cursor_row.saturating_sub(half_page);
        self.clamp_col();
    }

    pub fn page_down(&mut self, half_page: usize) {
        if !self.lines.is_empty() {
            self.cursor_row = (self.cursor_row + half_page).min(self.lines.len() - 1);
            self.clamp_col();
        }
    }

    pub fn delete_to_end(&mut self) {
        if self.cursor_row < self.lines.len() {
            self.push_undo();
            if let Some(line) = self.lines.get_mut(self.cursor_row) {
                let byte_idx = char_to_byte_idx(line, self.cursor_col);
                line.truncate(byte_idx);
                self.dirty = true;
            }
        }
    }

    pub fn replace_char(&mut self, ch: char) {
        let len = self.lines.get(self.cursor_row).map(|l| l.chars().count()).unwrap_or(0);
        if self.cursor_col < len {
            self.push_undo();
            if let Some(line) = self.lines.get_mut(self.cursor_row) {
                let start = char_to_byte_idx(line, self.cursor_col);
                let end = char_to_byte_idx(line, self.cursor_col + 1);
                let mut buf = [0u8; 4];
                line.replace_range(start..end, ch.encode_utf8(&mut buf));
                self.dirty = true;
            }
        }
    }

    pub fn paste_above(&mut self) {
        if self.yank_buffer.is_empty() {
            return;
        }
        self.push_undo();
        if self.lines.is_empty() {
            self.lines.push(self.yank_buffer.clone());
        } else {
            self.lines.insert(self.cursor_row, self.yank_buffer.clone());
        }
        self.cursor_col = 0;
        self.dirty = true;
    }

    pub fn find_in_file(&mut self, query: &str, forward: bool) -> bool {
        if query.is_empty() || self.lines.is_empty() {
            return false;
        }
        let total = self.lines.len();
        for step in 1..=total {
            let r = if forward {
                (self.cursor_row + step) % total
            } else {
                (self.cursor_row + total - (step % total)) % total
            };
            if let Some(byte_idx) = self.lines[r].find(query) {
                self.cursor_row = r;
                self.cursor_col = self.lines[r][..byte_idx].chars().count();
                return true;
            }
        }
        false
    }

    pub fn replace_all(&mut self, old: &str, new: &str) -> usize {
        if old.is_empty() {
            return 0;
        }
        self.push_undo();
        let mut count = 0;
        for line in &mut self.lines {
            let matches = line.matches(old).count();
            if matches > 0 {
                *line = line.replace(old, new);
                count += matches;
            }
        }
        if count > 0 {
            self.dirty = true;
        }
        count
    }

    pub fn prev_paragraph(&mut self) {
        if self.cursor_row == 0 {
            return;
        }
        let mut r = self.cursor_row.saturating_sub(1);
        while r > 0 && self.lines[r].trim().is_empty() {
            r -= 1;
        }
        while r > 0 && !self.lines[r - 1].trim().is_empty() {
            r -= 1;
        }
        self.cursor_row = r;
        self.clamp_col();
    }

    pub fn next_paragraph(&mut self) {
        let len = self.lines.len();
        if self.cursor_row + 1 >= len {
            return;
        }
        let mut r = self.cursor_row + 1;
        while r < len && !self.lines[r].trim().is_empty() {
            r += 1;
        }
        while r + 1 < len && self.lines[r].trim().is_empty() {
            r += 1;
        }
        self.cursor_row = r.min(len - 1);
        self.clamp_col();
    }

    pub fn join_lines(&mut self) {
        if self.cursor_row + 1 >= self.lines.len() {
            return;
        }
        self.push_undo();
        let next = self.lines.remove(self.cursor_row + 1);
        let trimmed = next.trim_start();
        let line = &mut self.lines[self.cursor_row];
        if !line.is_empty() && !trimmed.is_empty() {
            line.push(' ');
        }
        line.push_str(trimmed);
        self.dirty = true;
    }

    pub fn indent_line(&mut self) {
        if self.cursor_row < self.lines.len() {
            self.push_undo();
            if let Some(line) = self.lines.get_mut(self.cursor_row) {
                line.insert_str(0, "  ");
                self.cursor_col += 2;
                self.dirty = true;
            }
        }
    }

    pub fn outdent_line(&mut self) {
        let spaces = self
            .lines
            .get(self.cursor_row)
            .map(|l| l.chars().take(2).take_while(|&c| c == ' ').count())
            .unwrap_or(0);
        if spaces > 0 {
            self.push_undo();
            if let Some(line) = self.lines.get_mut(self.cursor_row) {
                line.drain(..spaces);
                self.cursor_col = self.cursor_col.saturating_sub(spaces);
                self.dirty = true;
            }
        }
    }

    pub fn paste_below(&mut self) {
        if self.yank_buffer.is_empty() {
            return;
        }
        self.push_undo();
        if self.lines.is_empty() {
            self.lines.push(self.yank_buffer.clone());
            self.cursor_row = 0;
        } else {
            self.cursor_row += 1;
            self.lines.insert(self.cursor_row, self.yank_buffer.clone());
        }
        self.cursor_col = 0;
        self.dirty = true;
    }

    pub fn yank_selection(&mut self, anchor: (usize, usize)) {
        let ((r1, c1), (r2, c2)) = ordered_range(anchor, (self.cursor_row, self.cursor_col));
        if r1 == r2 {
            if let Some(line) = self.lines.get(r1) {
                let s = char_to_byte_idx(line, c1);
                let e = char_to_byte_idx(line, c2 + 1);
                self.yank_buffer = line[s..e.min(line.len())].to_string();
            }
        } else {
            let mut buf = Vec::new();
            for r in r1..=r2.min(self.lines.len().saturating_sub(1)) {
                buf.push(self.lines[r].as_str());
            }
            self.yank_buffer = buf.join("\n");
        }
    }

    pub fn delete_selection(&mut self, anchor: (usize, usize)) {
        self.push_undo();
        self.yank_selection(anchor);
        let ((r1, c1), (r2, c2)) = ordered_range(anchor, (self.cursor_row, self.cursor_col));
        if r1 == r2 {
            if let Some(line) = self.lines.get_mut(r1) {
                let s = char_to_byte_idx(line, c1);
                let e = char_to_byte_idx(line, c2 + 1).min(line.len());
                line.replace_range(s..e, "");
                self.cursor_row = r1;
                self.cursor_col = c1;
            }
        } else if r2 < self.lines.len() {
            self.lines.drain(r1..=r2);
            if self.lines.is_empty() {
                self.lines.push(String::new());
            }
            self.cursor_row = r1.min(self.lines.len() - 1);
            self.cursor_col = 0;
        }
        self.dirty = true;
    }

    pub fn insert_char(&mut self, ch: char) {
        self.push_undo();
        if self.lines.is_empty() {
            self.lines.push(String::new());
        }
        let line = &mut self.lines[self.cursor_row];
        let byte_idx = char_to_byte_idx(line, self.cursor_col);
        line.insert(byte_idx, ch);
        self.cursor_col += 1;
        self.dirty = true;
    }

    pub fn insert_text(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        self.push_undo();
        if self.lines.is_empty() {
            self.lines.push(String::new());
        }
        let normalized = text.replace("\r\n", "\n");
        let parts: Vec<&str> = normalized.split('\n').collect();
        let current_line = &mut self.lines[self.cursor_row];
        let byte_idx = char_to_byte_idx(current_line, self.cursor_col);
        let tail = current_line.split_off(byte_idx);

        if parts.len() == 1 {
            current_line.push_str(parts[0]);
            self.cursor_col += parts[0].chars().count();
            current_line.push_str(&tail);
        } else {
            current_line.push_str(parts[0]);
            for (i, mid) in parts[1..parts.len() - 1].iter().enumerate() {
                self.lines.insert(self.cursor_row + 1 + i, (*mid).to_string());
            }
            let last_part = parts[parts.len() - 1];
            let last_row = self.cursor_row + parts.len() - 1;
            let mut last_line = last_part.to_string();
            last_line.push_str(&tail);
            self.lines.insert(last_row, last_line);
            self.cursor_row = last_row;
            self.cursor_col = last_part.chars().count();
        }
        self.dirty = true;
    }

    pub fn insert_newline(&mut self) {
        self.push_undo();
        if self.lines.is_empty() {
            self.lines.push(String::new());
        }
        let line = &mut self.lines[self.cursor_row];
        let byte_idx = char_to_byte_idx(line, self.cursor_col);
        let rest = line.split_off(byte_idx);
        self.cursor_row += 1;
        self.lines.insert(self.cursor_row, rest);
        self.cursor_col = 0;
        self.dirty = true;
    }

    pub fn backspace(&mut self) {
        if self.lines.is_empty() {
            return;
        }
        if self.cursor_col > 0 || self.cursor_row > 0 {
            self.push_undo();
        }
        if self.cursor_col > 0 {
            let line = &mut self.lines[self.cursor_row];
            let end_byte = char_to_byte_idx(line, self.cursor_col);
            let start_byte = char_to_byte_idx(line, self.cursor_col - 1);
            line.replace_range(start_byte..end_byte, "");
            self.cursor_col -= 1;
            self.dirty = true;
        } else if self.cursor_row > 0 {
            let current = self.lines.remove(self.cursor_row);
            self.cursor_row -= 1;
            let prev_len = self.current_line_chars();
            self.lines[self.cursor_row].push_str(&current);
            self.cursor_col = prev_len;
            self.dirty = true;
        }
    }

    pub fn open_in_external_editor(&mut self) -> Result<()> {
        let Some(path) = self.file_path.clone() else {
            return Ok(());
        };
        if self.dirty {
            self.save()?;
        }
        let editor = env::var("EDITOR").unwrap_or_else(|_| "vi".to_string());
        Command::new(editor).arg(&path).status()?;
        self.load(&path)?;
        Ok(())
    }

    fn current_line_chars(&self) -> usize {
        self.lines
            .get(self.cursor_row)
            .map(|l| l.chars().count())
            .unwrap_or(0)
    }

    fn clamp_col(&mut self) {
        let len = self.current_line_chars();
        if self.cursor_col > len {
            self.cursor_col = len;
        }
    }
}

fn char_to_byte_idx(s: &str, char_idx: usize) -> usize {
    s.char_indices()
        .nth(char_idx)
        .map(|(idx, _)| idx)
        .unwrap_or_else(|| s.len())
}

fn ordered_range(a: (usize, usize), b: (usize, usize)) -> ((usize, usize), (usize, usize)) {
    if a <= b { (a, b) } else { (b, a) }
}
