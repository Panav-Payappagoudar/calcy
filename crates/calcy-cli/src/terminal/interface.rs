use crate::repl::session::{ExecutionOutcome, Session};
use calcy_core::{NumericMode, format_value};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyModifiers};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, Paragraph, Wrap};
use std::io::{self, Stdout};
use std::time::Duration;

struct TerminalGuard;

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen);
    }
}

struct TuiState {
    input: String,
    cursor: usize,
    last_output: String,
    last_is_error: bool,
    history_cursor: Option<usize>,
}

/// Runs the interactive full-screen Ratatui dashboard attached to `session`.
pub fn run_tui(session: &mut Session) -> io::Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let _guard = TerminalGuard;

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut state = TuiState {
        input: String::new(),
        cursor: 0,
        last_output: "Enter an expression or 'help' below. Press Esc or Ctrl+C to exit."
            .to_string(),
        last_is_error: false,
        history_cursor: None,
    };

    loop {
        terminal.draw(|f| draw_dashboard(f, session, &state))?;

        if event::poll(Duration::from_millis(120))?
            && let Event::Key(key) = event::read()?
            && handle_key(key, session, &mut state)
        {
            break;
        }
    }

    Ok(())
}

fn handle_key(key: KeyEvent, session: &mut Session, state: &mut TuiState) -> bool {
    if key.modifiers.contains(KeyModifiers::CONTROL)
        && matches!(key.code, KeyCode::Char('c') | KeyCode::Char('d'))
    {
        return true;
    }

    match key.code {
        KeyCode::Esc => return true,
        KeyCode::F(2) => {
            let next = match session.settings.angle_mode {
                calcy_core::AngleMode::Rad => calcy_core::AngleMode::Deg,
                calcy_core::AngleMode::Deg => calcy_core::AngleMode::Rad,
            };
            session.settings.angle_mode = next;
            state.last_output = format!("Angle mode: {next}");
            state.last_is_error = false;
        }
        KeyCode::F(3) => {
            let next = match session.settings.numeric_mode {
                NumericMode::Standard => NumericMode::BigFloat,
                NumericMode::BigFloat => NumericMode::Rational,
                NumericMode::Rational => NumericMode::Complex,
                NumericMode::Complex => NumericMode::Standard,
            };
            session.settings.numeric_mode = next;
            state.last_output = format!("Numeric mode: {next}");
            state.last_is_error = false;
        }
        KeyCode::F(4) => {
            let next = match session.settings.number_format {
                calcy_core::NumberFormat::Auto => calcy_core::NumberFormat::Fixed,
                calcy_core::NumberFormat::Fixed => calcy_core::NumberFormat::Scientific,
                calcy_core::NumberFormat::Scientific => calcy_core::NumberFormat::Auto,
            };
            session.settings.number_format = next;
            state.last_output = format!("Number format: {next}");
            state.last_is_error = false;
        }
        KeyCode::F(5) => {
            session.terminal_theme = session.terminal_theme.next();
            state.last_output = format!("Theme: {}", session.terminal_theme);
            state.last_is_error = false;
        }
        KeyCode::Enter => {
            let line = std::mem::take(&mut state.input);
            state.cursor = 0;
            state.history_cursor = None;
            if line.trim().is_empty() {
                return false;
            }
            match session.execute_line(&line) {
                Ok(ExecutionOutcome::Exit) => return true,
                Ok(ExecutionOutcome::Clear) => {
                    session.history.clear();
                    state.last_output = "Cleared.".to_string();
                    state.last_is_error = false;
                }
                Ok(ExecutionOutcome::Message(msg)) => {
                    state.last_output = msg;
                    state.last_is_error = false;
                }
                Ok(ExecutionOutcome::Value {
                    formatted,
                    result,
                    unit,
                    approx_hint,
                }) => {
                    let mut out = if let Some(u) = unit {
                        format!("{formatted} {}", u.to_unit)
                    } else if let Some(hint) = approx_hint {
                        format!("{formatted}  (~ {hint})")
                    } else {
                        formatted
                    };
                    if result.is_exact {
                        out.push_str("  [exact]");
                    }
                    state.last_output = out;
                    state.last_is_error = false;
                }
                Err(err) => {
                    state.last_output = err.to_string();
                    state.last_is_error = true;
                }
            }
        }
        KeyCode::Backspace => {
            if state.cursor > 0 {
                let prev = prev_char_boundary(&state.input, state.cursor);
                state.input.replace_range(prev..state.cursor, "");
                state.cursor = prev;
            }
        }
        KeyCode::Delete => {
            if state.cursor < state.input.len() {
                let next = next_char_boundary(&state.input, state.cursor);
                state.input.replace_range(state.cursor..next, "");
            }
        }
        KeyCode::Left => {
            state.cursor = prev_char_boundary(&state.input, state.cursor);
        }
        KeyCode::Right => {
            state.cursor = next_char_boundary(&state.input, state.cursor);
        }
        KeyCode::Home => state.cursor = 0,
        KeyCode::End => state.cursor = state.input.len(),
        KeyCode::Up => {
            let len = session.history.entries().len();
            if len > 0 {
                let next_idx = match state.history_cursor {
                    None => len - 1,
                    Some(0) => 0,
                    Some(i) => i - 1,
                };
                state.history_cursor = Some(next_idx);
                if let Some(entry) = session.history.entries().get(next_idx) {
                    state.input = entry.expression.clone();
                    state.cursor = state.input.len();
                }
            }
        }
        KeyCode::Down => {
            if let Some(idx) = state.history_cursor {
                let len = session.history.entries().len();
                if idx + 1 < len {
                    let next_idx = idx + 1;
                    state.history_cursor = Some(next_idx);
                    if let Some(entry) = session.history.entries().get(next_idx) {
                        state.input = entry.expression.clone();
                        state.cursor = state.input.len();
                    }
                } else {
                    state.history_cursor = None;
                    state.input.clear();
                    state.cursor = 0;
                }
            }
        }
        KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
            state.input.insert(state.cursor, c);
            state.cursor += c.len_utf8();
        }
        _ => {}
    }
    false
}

fn draw_dashboard(f: &mut ratatui::Frame<'_>, session: &Session, state: &TuiState) {
    let palette = session.terminal_theme.palette();
    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(10),
            Constraint::Length(3),
            Constraint::Length(4),
            Constraint::Length(2),
        ])
        .split(f.area());

    let header = Paragraph::new(Line::from(vec![
        Span::styled(
            " Calcy 2.0 ",
            Style::default()
                .fg(palette.accent)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(format!(
            " | Angle: {} (F2) | Numeric: {} (F3) | Format: {} (F4) | Prec: {} | Theme: {} (F5)",
            session.format_angle_status(),
            session.settings.numeric_mode,
            session.format_number_status(),
            session.settings.precision,
            session.terminal_theme,
        )),
    ]))
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(palette.border)),
    );
    f.render_widget(header, root[0]);

    let main_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(65), Constraint::Percentage(35)])
        .split(root[1]);

    let history_items: Vec<ListItem<'_>> = session
        .history
        .entries()
        .iter()
        .rev()
        .take(50)
        .map(|entry| {
            let sym = if entry.is_error { "!" } else { "=" };
            let val_style = if entry.is_error {
                Style::default().fg(palette.error)
            } else {
                Style::default().fg(palette.result)
            };
            ListItem::new(Line::from(vec![
                Span::raw(&entry.expression),
                Span::styled(format!("  {sym} "), Style::default().fg(palette.muted)),
                Span::styled(&entry.output, val_style),
            ]))
        })
        .collect();

    let history_list = List::new(history_items).block(
        Block::default()
            .title(" History Tape (newest first) ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(palette.border)),
    );
    f.render_widget(history_list, main_cols[0]);

    let opts = session.format_options();
    let mut var_lines: Vec<Line<'_>> = Vec::new();
    if let Some(ans) = session.env.ans() {
        var_lines.push(Line::from(vec![
            Span::styled("ans = ", Style::default().fg(palette.accent)),
            Span::styled(format_value(ans, opts), Style::default().fg(palette.result)),
        ]));
    }
    for (k, v) in session.env.variables() {
        var_lines.push(Line::from(vec![
            Span::styled(format!("{k} = "), Style::default().fg(palette.fg)),
            Span::styled(format_value(v, opts), Style::default().fg(palette.result)),
        ]));
    }
    if var_lines.is_empty() {
        var_lines.push(Line::from(Span::styled(
            "No variables yet (e.g. x = 42)",
            Style::default().fg(palette.muted),
        )));
    }
    let vars_panel = Paragraph::new(var_lines).wrap(Wrap { trim: true }).block(
        Block::default()
            .title(" Variables ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(palette.border)),
    );
    f.render_widget(vars_panel, main_cols[1]);

    let result_style = if state.last_is_error {
        Style::default().fg(palette.error)
    } else {
        Style::default()
            .fg(palette.result)
            .add_modifier(Modifier::BOLD)
    };
    let result_box = Paragraph::new(Span::styled(&state.last_output, result_style))
        .wrap(Wrap { trim: true })
        .block(
            Block::default()
                .title(" Result ")
                .borders(Borders::ALL)
                .border_style(Style::default().fg(palette.border)),
        );
    f.render_widget(result_box, root[2]);

    let input_box = Paragraph::new(state.input.as_str()).block(
        Block::default()
            .title(" Expression ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(palette.accent)),
    );
    f.render_widget(input_box, root[3]);

    let cursor_offset = state.input[..state.cursor].chars().count() as u16;
    f.set_cursor_position((root[3].x + 1 + cursor_offset, root[3].y + 1));

    let footer = Paragraph::new(Span::styled(
        " Enter: Evaluate | Up/Down: History | F2: Angle | F3: Numeric | F4: Format | F5: Theme | Esc/Ctrl+C: Exit ",
        Style::default().fg(palette.muted),
    ));
    f.render_widget(footer, root[4]);
}

fn prev_char_boundary(s: &str, idx: usize) -> usize {
    let mut i = idx.min(s.len());
    if i == 0 {
        return 0;
    }
    i -= 1;
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

fn next_char_boundary(s: &str, idx: usize) -> usize {
    let mut i = idx.min(s.len());
    if i >= s.len() {
        return s.len();
    }
    i += 1;
    while i < s.len() && !s.is_char_boundary(i) {
        i += 1;
    }
    i
}

// Keep Stdout import unused warning suppressed cleanly without changing backend type signature
type _KeepStdout = Stdout;
