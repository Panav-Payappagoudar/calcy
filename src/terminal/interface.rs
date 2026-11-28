use crate::engine::value::AngleMode;
use crate::repl::commands::render_help;
use crate::repl::session::{ExecutionOutcome, Session};
use crate::terminal::formatting::{
    FormatOptions, MAX_PRECISION, MIN_PRECISION, NumberFormat, format_number,
};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Position, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, Paragraph, Wrap};
use std::io;

struct Overlay {
    title: String,
    lines: Vec<String>,
    scroll: usize,
}

struct TuiState {
    input: String,
    /// Cursor position measured in Unicode scalar values (chars).
    cursor_chars: usize,
    /// Optional index into command history while navigating with Up/Down.
    history_cursor: Option<usize>,
    /// Scroll offset from the bottom of the calculation tape (0 = pinned to bottom).
    scroll_from_bottom: usize,
    /// Transient status or command output banner shown above input.
    status_line: Option<(String, bool)>,
    /// Optional scrollable modal for multi-line command output and F1 help.
    overlay: Option<Overlay>,
}

impl TuiState {
    fn new() -> Self {
        Self {
            input: String::new(),
            cursor_chars: 0,
            history_cursor: None,
            scroll_from_bottom: 0,
            status_line: None,
            overlay: None,
        }
    }

    fn byte_index(&self) -> usize {
        self.input
            .char_indices()
            .nth(self.cursor_chars)
            .map_or(self.input.len(), |(idx, _)| idx)
    }

    fn insert_char(&mut self, ch: char) {
        let idx = self.byte_index();
        self.input.insert(idx, ch);
        self.cursor_chars += 1;
        self.history_cursor = None;
    }

    fn backspace(&mut self) {
        if self.cursor_chars == 0 {
            return;
        }
        self.cursor_chars -= 1;
        let idx = self.byte_index();
        self.input.remove(idx);
        self.history_cursor = None;
    }

    fn delete(&mut self) {
        let len = self.input.chars().count();
        if self.cursor_chars >= len {
            return;
        }
        let idx = self.byte_index();
        self.input.remove(idx);
        self.history_cursor = None;
    }

    fn set_input(&mut self, text: String) {
        self.cursor_chars = text.chars().count();
        self.input = text;
    }

    fn open_overlay(&mut self, title: impl Into<String>, content: &str) {
        self.overlay = Some(Overlay {
            title: title.into(),
            lines: content.lines().map(str::to_string).collect(),
            scroll: 0,
        });
    }
}

/// Launches the optional full-screen Ratatui calculator dashboard.
pub fn run_tui(session: &mut Session) -> io::Result<()> {
    let mut state = TuiState::new();

    ratatui::run(|terminal| {
        loop {
            terminal.draw(|frame| draw_ui(frame, session, &state))?;

            if let Event::Key(key) = event::read()? {
                // On Windows, crossterm emits both Press and Release events.
                if key.kind != KeyEventKind::Press {
                    continue;
                }
                if handle_key(key, session, &mut state) {
                    break Ok(());
                }
            }
        }
    })
}

fn handle_key(key: KeyEvent, session: &mut Session, state: &mut TuiState) -> bool {
    if let Some(ref mut overlay) = state.overlay {
        match key.code {
            KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q') | KeyCode::F(1) => {
                state.overlay = None;
            }
            KeyCode::Char('c' | 'd') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                state.overlay = None;
            }
            KeyCode::Up | KeyCode::Char('k') => {
                overlay.scroll = overlay.scroll.saturating_sub(1);
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if overlay.scroll + 1 < overlay.lines.len() {
                    overlay.scroll += 1;
                }
            }
            KeyCode::PageUp => {
                overlay.scroll = overlay.scroll.saturating_sub(8);
            }
            KeyCode::PageDown => {
                overlay.scroll = (overlay.scroll + 8).min(overlay.lines.len().saturating_sub(1));
            }
            KeyCode::Home => overlay.scroll = 0,
            KeyCode::End => overlay.scroll = overlay.lines.len().saturating_sub(1),
            _ => {}
        }
        return false;
    }

    match key.code {
        KeyCode::Esc => return true,
        KeyCode::Char('q' | 'd') if key.modifiers.contains(KeyModifiers::CONTROL) => return true,
        KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            if state.input.is_empty() {
                return true;
            }
            state.set_input(String::new());
            state.history_cursor = None;
        }
        KeyCode::Char('l') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            session.history.clear();
            state.scroll_from_bottom = 0;
            state.status_line = Some(("Tape cleared".to_string(), false));
        }
        KeyCode::F(1) => {
            let help_text = render_help(None);
            state.open_overlay("Help (Esc/Enter to close)", &help_text);
        }
        KeyCode::F(2) => {
            let next = match session.env.angle_mode {
                AngleMode::Rad => AngleMode::Deg,
                AngleMode::Deg => AngleMode::Rad,
            };
            session.set_angle_mode(next);
            state.status_line = Some((format!("Angle mode changed to {next}"), false));
        }
        KeyCode::F(3) => {
            let next = match session.settings.number_format {
                NumberFormat::Auto => NumberFormat::Fixed,
                NumberFormat::Fixed => NumberFormat::Scientific,
                NumberFormat::Scientific => NumberFormat::Auto,
            };
            session.set_number_format(next);
            state.status_line = Some((format!("Format set to {next}"), false));
        }
        KeyCode::F(4) => {
            let next = if session.settings.precision >= MAX_PRECISION {
                MIN_PRECISION
            } else {
                session.settings.precision + 1
            };
            session.set_precision(next);
            state.status_line = Some((format!("Precision set to {next}"), false));
        }
        KeyCode::F(5) => {
            let next = session.settings.theme.next();
            session.settings.theme = next;
            state.status_line = Some((format!("Theme set to {next}"), false));
        }
        KeyCode::Char('+') | KeyCode::Char('=') if key.modifiers.contains(KeyModifiers::ALT) => {
            let next = (session.settings.precision + 1).min(MAX_PRECISION);
            session.set_precision(next);
            state.status_line = Some((format!("Precision set to {next}"), false));
        }
        KeyCode::Char('-') if key.modifiers.contains(KeyModifiers::ALT) => {
            let next = session
                .settings
                .precision
                .saturating_sub(1)
                .max(MIN_PRECISION);
            session.set_precision(next);
            state.status_line = Some((format!("Precision set to {next}"), false));
        }
        KeyCode::PageUp => {
            let len = session.history.entries().len();
            state.scroll_from_bottom = (state.scroll_from_bottom + 5).min(len);
        }
        KeyCode::PageDown => {
            state.scroll_from_bottom = state.scroll_from_bottom.saturating_sub(5);
        }
        KeyCode::Up => {
            let entries = session.history.entries();
            if !entries.is_empty() {
                let next_idx = match state.history_cursor {
                    None => entries.len() - 1,
                    Some(0) => 0,
                    Some(i) => i - 1,
                };
                state.history_cursor = Some(next_idx);
                if let Some(entry) = entries.get(next_idx) {
                    state.set_input(entry.expression.clone());
                }
            }
        }
        KeyCode::Down => {
            let entries = session.history.entries();
            if let Some(idx) = state.history_cursor {
                if idx + 1 < entries.len() {
                    let next_idx = idx + 1;
                    state.history_cursor = Some(next_idx);
                    if let Some(entry) = entries.get(next_idx) {
                        state.set_input(entry.expression.clone());
                    }
                } else {
                    state.history_cursor = None;
                    state.set_input(String::new());
                }
            }
        }
        KeyCode::Left => {
            state.cursor_chars = state.cursor_chars.saturating_sub(1);
        }
        KeyCode::Right => {
            let len = state.input.chars().count();
            if state.cursor_chars < len {
                state.cursor_chars += 1;
            }
        }
        KeyCode::Home => {
            state.cursor_chars = 0;
        }
        KeyCode::End => {
            state.cursor_chars = state.input.chars().count();
        }
        KeyCode::Backspace => state.backspace(),
        KeyCode::Delete => state.delete(),
        KeyCode::Enter => {
            let line = state.input.clone();
            state.set_input(String::new());
            state.history_cursor = None;
            state.scroll_from_bottom = 0;

            if !line.trim().is_empty() {
                match session.execute_line(&line) {
                    Ok(ExecutionOutcome::Exit) => return true,
                    Ok(ExecutionOutcome::ClearScreen) => {
                        session.history.clear();
                        state.status_line = Some(("Tape cleared".to_string(), false));
                    }
                    Ok(ExecutionOutcome::Message(msg)) => {
                        if msg.contains('\n') {
                            state.open_overlay("Output (Up/Down scroll, Esc close)", &msg);
                            state.status_line = None;
                        } else {
                            state.status_line = Some((msg, false));
                        }
                    }
                    Ok(ExecutionOutcome::Value {
                        formatted,
                        unit: Some(u),
                        ..
                    }) => {
                        state.status_line = Some((format!("= {formatted} {u}"), false));
                    }
                    Ok(ExecutionOutcome::Value { formatted, .. }) => {
                        state.status_line = Some((format!("= {formatted}"), false));
                    }
                    Ok(ExecutionOutcome::LaunchTui | ExecutionOutcome::Silent) => {
                        state.status_line = None;
                    }
                    Err(err) => {
                        let first_line = err.lines().next().unwrap_or(&err).to_string();
                        state.status_line = Some((first_line, true));
                    }
                }
            }
        }
        KeyCode::Char(ch)
            if !key.modifiers.contains(KeyModifiers::CONTROL)
                && !key.modifiers.contains(KeyModifiers::ALT) =>
        {
            state.insert_char(ch);
        }
        _ => {}
    }
    false
}

fn draw_ui(frame: &mut Frame<'_>, session: &Session, state: &TuiState) {
    let palette = session.settings.theme.palette();
    let area = frame.area();

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(6),
            Constraint::Length(1),
            Constraint::Length(3),
        ])
        .split(area);

    // Top status bar
    let header_line = Line::from(vec![
        Span::styled(
            format!(" calcy v{} ", env!("CARGO_PKG_VERSION")),
            Style::default()
                .fg(palette.accent)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("│ ", Style::default().fg(palette.muted)),
        Span::styled(
            format!("mode: {} [F2]", session.env.angle_mode),
            Style::default().fg(palette.fg),
        ),
        Span::styled(" │ ", Style::default().fg(palette.muted)),
        Span::styled(
            format!("fmt: {} [F3]", session.settings.number_format),
            Style::default().fg(palette.fg),
        ),
        Span::styled(" │ ", Style::default().fg(palette.muted)),
        Span::styled(
            format!("prec: {} [F4]", session.settings.precision),
            Style::default().fg(palette.fg),
        ),
        Span::styled(" │ ", Style::default().fg(palette.muted)),
        Span::styled(
            format!("theme: {} [F5]", session.settings.theme),
            Style::default().fg(palette.fg),
        ),
        Span::styled(" │ ", Style::default().fg(palette.muted)),
        Span::styled("F1: help  Esc: exit", Style::default().fg(palette.muted)),
    ]);
    frame.render_widget(Paragraph::new(header_line), rows[0]);

    // Main content split (hide sidebar on narrow terminals)
    if area.width >= 76 {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(68), Constraint::Percentage(32)])
            .split(rows[1]);
        draw_tape(frame, cols[0], session, state, palette);
        draw_sidebar(frame, cols[1], session, palette);
    } else {
        draw_tape(frame, rows[1], session, state, palette);
    }

    // Transient status / latest result line
    let status_widget = match &state.status_line {
        Some((msg, true)) => Paragraph::new(Line::styled(
            format!(" {msg}"),
            Style::default().fg(palette.error),
        )),
        Some((msg, false)) => Paragraph::new(Line::styled(
            format!(" {msg}"),
            Style::default().fg(palette.result),
        )),
        None => Paragraph::new(Line::styled(
            " Type an expression, unit conversion (10 km to miles), or command (help, mode deg, base 255)",
            Style::default().fg(palette.muted),
        )),
    };
    frame.render_widget(status_widget, rows[2]);

    // Expression input box with horizontal scrolling for long expressions
    let input_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(palette.border))
        .title(" Expression ");
    let prompt_prefix = "calcy> ";
    let prefix_len = prompt_prefix.chars().count();
    let inner_width = usize::from(rows[3].width.saturating_sub(2));
    let avail_chars = inner_width.saturating_sub(prefix_len).max(1);
    let view_start = if state.cursor_chars >= avail_chars {
        state.cursor_chars - avail_chars + 1
    } else {
        0
    };
    let visible_input: String = state
        .input
        .chars()
        .skip(view_start)
        .take(avail_chars)
        .collect();

    let input_line = Line::from(vec![
        Span::styled(
            prompt_prefix,
            Style::default()
                .fg(palette.accent)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(visible_input, Style::default().fg(palette.fg)),
    ]);
    frame.render_widget(Paragraph::new(input_line).block(input_block), rows[3]);

    if let Some(ref overlay) = state.overlay {
        draw_overlay(frame, area, overlay, palette);
    } else {
        let prefix_u16 = u16::try_from(prefix_len).unwrap_or(7);
        let cursor_offset =
            u16::try_from(state.cursor_chars.saturating_sub(view_start)).unwrap_or(0);
        let max_x = rows[3].x + rows[3].width.saturating_sub(2);
        let cursor_x = (rows[3].x + 1 + prefix_u16 + cursor_offset).min(max_x);
        let cursor_y = rows[3].y + 1;
        frame.set_cursor_position(Position::new(cursor_x, cursor_y));
    }
}

fn draw_overlay(
    frame: &mut Frame<'_>,
    area: Rect,
    overlay: &Overlay,
    palette: crate::terminal::theme::ThemePalette,
) {
    let popup_area = centered_rect(86, 80, area);
    frame.render_widget(Clear, popup_area);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(palette.accent))
        .title(format!(" {} ", overlay.title));

    let inner_height = usize::from(popup_area.height.saturating_sub(2)).max(1);
    let visible_lines: Vec<Line<'_>> = overlay
        .lines
        .iter()
        .skip(overlay.scroll)
        .take(inner_height)
        .map(|l| Line::styled(l.as_str(), Style::default().fg(palette.fg)))
        .collect();

    frame.render_widget(
        Paragraph::new(visible_lines)
            .block(block)
            .wrap(Wrap { trim: false }),
        popup_area,
    );
}

fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let vert = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(area);
    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(vert[1])[1]
}

fn draw_tape(
    frame: &mut Frame<'_>,
    area: Rect,
    session: &Session,
    state: &TuiState,
    palette: crate::terminal::theme::ThemePalette,
) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(palette.border))
        .title(" History ");

    let inner_height = area.height.saturating_sub(2) as usize;
    let entries = session.history.entries();

    let items: Vec<ListItem<'_>> = if entries.is_empty() {
        vec![ListItem::new(Line::styled(
            "  No calculations yet.",
            Style::default().fg(palette.muted),
        ))]
    } else {
        let total = entries.len();
        let end = total.saturating_sub(state.scroll_from_bottom);
        let start = end.saturating_sub(inner_height.max(1));
        entries
            .iter()
            .skip(start)
            .take(end.saturating_sub(start))
            .map(|entry| {
                let (sep, val_style) = if entry.is_error {
                    (" ! ", Style::default().fg(palette.error))
                } else {
                    (" = ", Style::default().fg(palette.result))
                };
                ListItem::new(Line::from(vec![
                    Span::styled(&entry.expression, Style::default().fg(palette.fg)),
                    Span::styled(sep, Style::default().fg(palette.muted)),
                    Span::styled(&entry.output, val_style),
                ]))
            })
            .collect()
    };

    frame.render_widget(List::new(items).block(block), area);
}

fn draw_sidebar(
    frame: &mut Frame<'_>,
    area: Rect,
    session: &Session,
    palette: crate::terminal::theme::ThemePalette,
) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(55), Constraint::Percentage(45)])
        .split(area);

    let opts: FormatOptions = session.settings.format_options();
    let mut var_lines = Vec::new();
    if let Some(&ans) = session.env.ans() {
        var_lines.push(Line::from(vec![
            Span::styled("ans ", Style::default().fg(palette.accent)),
            Span::styled("= ", Style::default().fg(palette.muted)),
            Span::styled(
                format_number(ans, opts),
                Style::default().fg(palette.result),
            ),
        ]));
    }
    for (name, &val) in session.env.variables() {
        var_lines.push(Line::from(vec![
            Span::styled(format!("{name} "), Style::default().fg(palette.fg)),
            Span::styled("= ", Style::default().fg(palette.muted)),
            Span::styled(
                format_number(val, opts),
                Style::default().fg(palette.result),
            ),
        ]));
    }
    if var_lines.is_empty() {
        var_lines.push(Line::styled(
            "No variables set.",
            Style::default().fg(palette.muted),
        ));
    }

    let vars_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(palette.border))
        .title(" Variables ");
    frame.render_widget(
        Paragraph::new(var_lines)
            .block(vars_block)
            .wrap(Wrap { trim: true }),
        chunks[0],
    );

    let help_lines = vec![
        Line::styled("F1        Help overlay", Style::default().fg(palette.muted)),
        Line::styled(
            "F2        Toggle RAD/DEG",
            Style::default().fg(palette.muted),
        ),
        Line::styled("F3        Cycle format", Style::default().fg(palette.muted)),
        Line::styled(
            "F4        Cycle precision",
            Style::default().fg(palette.muted),
        ),
        Line::styled("F5        Cycle theme", Style::default().fg(palette.muted)),
        Line::styled("Up/Down   Recall input", Style::default().fg(palette.muted)),
        Line::styled("PgUp/PgDn Scroll tape", Style::default().fg(palette.muted)),
        Line::styled("Ctrl+L    Clear tape", Style::default().fg(palette.muted)),
        Line::styled("Esc       Exit TUI", Style::default().fg(palette.muted)),
    ];
    let help_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(palette.border))
        .title(" Shortcuts ");
    frame.render_widget(Paragraph::new(help_lines).block(help_block), chunks[1]);
}
