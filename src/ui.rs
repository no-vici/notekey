use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap};
use ratatui::Frame;

use crate::app::{App, Focus, Mode};

pub fn render(f: &mut Frame, app: &mut App) {
    let root_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(1), Constraint::Length(1)])
        .split(f.area());

    let main_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(26), Constraint::Percentage(74)])
        .split(root_chunks[0]);

    render_file_tree(f, app, main_chunks[0]);
    render_editor(f, app, main_chunks[1]);
    render_status_bar(f, app, root_chunks[1]);

    if app.mode == Mode::FuzzyFinder {
        render_fuzzy_popup(f, app);
    } else if matches!(app.mode, Mode::NewFile | Mode::RenameFile) {
        render_prompt_popup(f, app);
    } else if app.mode == Mode::ConfirmDelete {
        render_confirm_delete_popup(f, app);
    }
}

fn render_file_tree(f: &mut Frame, app: &App, area: Rect) {
    let border_style = if app.focus == Focus::FileTree {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default().fg(Color::DarkGray)
    };

    let items: Vec<ListItem> = app
        .files
        .iter()
        .enumerate()
        .map(|(idx, path)| {
            let label = path
                .strip_prefix(&app.root_dir)
                .unwrap_or(path)
                .to_string_lossy()
                .to_string();
            let style = if idx == app.selected_file_idx {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Cyan)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };
            ListItem::new(label).style(style)
        })
        .collect();

    let list = List::new(items).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(border_style)
            .title(" Files "),
    );
    let mut state = ListState::default();
    if !app.files.is_empty() {
        state.select(Some(app.selected_file_idx));
    }
    f.render_stateful_widget(list, area, &mut state);
}

fn render_editor(f: &mut Frame, app: &mut App, area: Rect) {
    let border_style = if app.focus == Focus::Editor {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default().fg(Color::DarkGray)
    };

    let title = app
        .editor
        .file_path
        .as_ref()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .map(|n| {
            if app.editor.dirty {
                format!(" {} [+] ", n)
            } else {
                format!(" {} ", n)
            }
        })
        .unwrap_or_else(|| " Editor ".to_string());

    let visual_range = if app.mode == Mode::Visual {
        app.visual_anchor.map(|anchor| {
            let cur = (app.editor.cursor_row, app.editor.cursor_col);
            if anchor <= cur { (anchor.0, cur.0) } else { (cur.0, anchor.0) }
        })
    } else {
        None
    };

    let mut in_frontmatter = false;
    let lines: Vec<Line> = app
        .editor
        .lines
        .iter()
        .enumerate()
        .map(|(idx, line)| {
            let trimmed = line.trim();
            let mut is_closing_fm = false;
            if idx == 0 && trimmed == "---" {
                in_frontmatter = true;
            } else if in_frontmatter && trimmed == "---" {
                in_frontmatter = false;
                is_closing_fm = true;
            }

            let base_style = if in_frontmatter || is_closing_fm {
                Style::default().fg(Color::DarkGray)
            } else if trimmed.starts_with('#') {
                Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)
            } else if trimmed.starts_with('>') {
                Style::default().fg(Color::Green).add_modifier(Modifier::ITALIC)
            } else if trimmed.starts_with("- ") || trimmed.starts_with("* ") {
                Style::default().fg(Color::Yellow)
            } else {
                Style::default()
            };

            let style = if let Some((r1, r2)) = visual_range {
                if idx >= r1 && idx <= r2 {
                    base_style.bg(Color::DarkGray)
                } else {
                    base_style
                }
            } else {
                base_style
            };

            Line::from(vec![
                Span::styled(
                    format!("{:>3} ", idx + 1),
                    Style::default().fg(Color::DarkGray),
                ),
                Span::styled(line.as_str(), style),
            ])
        })
        .collect();

    let inner_height = area.height.saturating_sub(2) as usize;
    let inner_width = area.width.saturating_sub(6).max(1) as usize; // 2 borders + 4 line-number cols

    let (visual_row, visual_col, h_scroll) = if app.word_wrap {
        let mut v_row = 0usize;
        for r in 0..app.editor.cursor_row.min(app.editor.lines.len()) {
            let char_len = app.editor.lines[r].chars().count();
            v_row += (char_len / inner_width) + 1;
        }
        v_row += app.editor.cursor_col / inner_width;
        let v_col = app.editor.cursor_col % inner_width;
        (v_row, v_col, 0)
    } else {
        let h = if app.editor.cursor_col >= inner_width {
            app.editor.cursor_col + 1 - inner_width
        } else {
            0
        };
        (app.editor.cursor_row, app.editor.cursor_col, h)
    };

    if visual_row < app.editor.scroll_offset {
        app.editor.scroll_offset = visual_row;
    } else if inner_height > 0 && visual_row >= app.editor.scroll_offset + inner_height {
        app.editor.scroll_offset = visual_row + 1 - inner_height;
    }

    let mut paragraph = Paragraph::new(lines)
        .scroll((app.editor.scroll_offset as u16, h_scroll as u16))
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(border_style)
                .title(title),
        );
    if app.word_wrap {
        paragraph = paragraph.wrap(Wrap { trim: false });
    }
    f.render_widget(paragraph, area);

    if app.focus == Focus::Editor && app.mode != Mode::FuzzyFinder {
        let cursor_x = area.x + 1 + 4 + (visual_col.saturating_sub(h_scroll) as u16);
        let cursor_y = area.y + 1 + (visual_row.saturating_sub(app.editor.scroll_offset) as u16);
        if cursor_x < area.x + area.width - 1 && cursor_y < area.y + area.height - 1 {
            f.set_cursor_position((cursor_x, cursor_y));
        }
    }
}

fn render_status_bar(f: &mut Frame, app: &App, area: Rect) {
    if app.mode == Mode::Command {
        let cmd_line = Line::from(vec![
            Span::styled(
                " : ",
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(&app.prompt_input),
        ]);
        f.render_widget(Paragraph::new(cmd_line), area);
        return;
    }

    let mode_label = match app.mode {
        Mode::Normal => " NORMAL ",
        Mode::Insert => " INSERT ",
        Mode::Visual => " VISUAL ",
        Mode::Command => " CMD    ",
        Mode::InFileSearch => " FIND   ",
        Mode::Leader | Mode::LeaderExport => " LEADER ",
        Mode::FuzzyFinder => " FUZZY  ",
        Mode::NewFile => " NEW    ",
        Mode::RenameFile => " RENAME ",
        Mode::ConfirmDelete => " DELETE ",
    };

    let word_count: usize = app
        .editor
        .lines
        .iter()
        .map(|l| l.split_whitespace().count())
        .sum();
    let stats = format!(
        " {} words | Ln {}, Col {} ",
        word_count,
        app.editor.cursor_row + 1,
        app.editor.cursor_col + 1
    );

    let line = Line::from(vec![
        Span::styled(
            mode_label,
            Style::default()
                .fg(Color::Black)
                .bg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
        Span::raw(&app.status_message),
        Span::styled(stats, Style::default().fg(Color::Cyan)),
    ]);
    f.render_widget(Paragraph::new(line), area);
}

fn render_fuzzy_popup(f: &mut Frame, app: &App) {
    let area = centered_rect(60, 50, f.area());
    f.render_widget(Clear, area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(1)])
        .split(area);

    let input = Paragraph::new(app.fuzzy_query.as_str()).block(
        Block::default()
            .borders(Borders::ALL)
            .title(" Find File (Fuzzy) "),
    );
    f.render_widget(input, chunks[0]);

    let items: Vec<ListItem> = app
        .fuzzy_results
        .iter()
        .enumerate()
        .map(|(idx, path)| {
            let style = if idx == app.fuzzy_selected {
                Style::default().fg(Color::Black).bg(Color::Cyan)
            } else {
                Style::default()
            };
            ListItem::new(path.to_string_lossy().to_string()).style(style)
        })
        .collect();

    let list = List::new(items).block(Block::default().borders(Borders::ALL));
    let mut state = ListState::default();
    if !app.fuzzy_results.is_empty() {
        state.select(Some(app.fuzzy_selected));
    }
    f.render_stateful_widget(list, chunks[1], &mut state);
}

fn render_prompt_popup(f: &mut Frame, app: &App) {
    let area = centered_rect(50, 15, f.area());
    f.render_widget(Clear, area);
    let title = if app.mode == Mode::NewFile {
        " New File (Enter to save, Esc to cancel) "
    } else {
        " Rename File (Enter to save, Esc to cancel) "
    };
    let input = Paragraph::new(app.prompt_input.as_str()).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Yellow))
            .title(title),
    );
    f.render_widget(input, area);
}

fn render_confirm_delete_popup(f: &mut Frame, app: &App) {
    let area = centered_rect(50, 15, f.area());
    f.render_widget(Clear, area);
    let name = app
        .files
        .get(app.selected_file_idx)
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("this file");
    let text = format!("Delete '{}'? [y/Enter] Yes  |  [n/Esc] Cancel", name);
    let popup = Paragraph::new(text).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Red))
            .title(" Confirm Delete "),
    );
    f.render_widget(popup, area);
}

fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}
