use std::collections::VecDeque;

pub mod command;
pub mod text_input;
pub mod completion;
pub mod bindings;

use glam::{IVec2, USizeVec2};
use minifb::{Key, KeyRepeat, Window};

use crate::console::command::{Command, ParseError};
use crate::overlay::{Anchor, Overlay, TextStyle, GLYPH_SIZE, LINE_HEIGHT};
use crate::console::text_input::TextInput;
use crate::console::completion::complete;

const MAX_OUTPUT_LINES: usize = 500;
const PADDING: usize = 4;
const PROMPT: &str = "> ";
const CONSOLE_KEY: Key = Key::F3;

const SCALE: usize = 2;
const CHAR_WIDTH: usize = GLYPH_SIZE * SCALE;
const LINE_STEP: usize = LINE_HEIGHT * SCALE;

#[derive(Default)]
pub struct Console {
    open: bool,
    input: TextInput,
    output: VecDeque<String>,
    command_history: Vec<String>,
    history_cursor: Option<usize>,
    suggestion: Vec<String>,
    hint: Option<&'static str>,
}

impl Console {
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn print(&mut self, text: &str) {
        for line in text.lines() {
            self.push_line(line);
        }
    }

    fn push_line(&mut self, line: &str) {
        self.output.push_back(line.to_string());
        if self.output.len() > MAX_OUTPUT_LINES {
            self.output.pop_front();
        }
    }

    pub fn clear(&mut self) {
        self.output.clear();
    }

    pub fn handle_input(&mut self, window: &Window, typed: &str) -> Vec<Command> {
        if window.is_key_pressed(CONSOLE_KEY, KeyRepeat::No) {
            self.open = !self.open;
            return Vec::new();
        }
        if !self.open {
            return Vec::new();
        }

        for c in typed.chars() {
            self.input.insert(c);
        }

        let mut commands = Vec::new();
        for key in window.get_keys_pressed(KeyRepeat::Yes) {
            self.suggestion.clear();
            self.hint = None;

            match key {
                Key::Left => self.input.left(),
                Key::Right => self.input.right(),
                Key::Home => self.input.home(),
                Key::End => self.input.end(),
                Key::Backspace => self.input.backspace(),
                Key::Delete => self.input.delete(),
                Key::Up => self.history_up(),
                Key::Down => self.history_down(),
                Key::Tab => self.autocomplete(),
                Key::Enter | Key::NumPadEnter => commands.extend(self.submit()),
                _ => {}
            }
        }
        commands
    }

    /// Echoes the input line, saves it in history and returns its parsed commands
    fn submit(&mut self) -> Vec<Command> {
        self.history_cursor = None;

        let line = self.input.take();
        let line = line.trim();
        if line.is_empty() {
            return Vec::new();
        }
        self.echo(line);

        // Don't store the same command twice in a row
        if self.command_history.last().map(String::as_str) != Some(line) {
            self.command_history.push(line.to_string());
        }
        self.parse(line)
    }

    fn echo(&mut self, line: &str) {
        if !self.output.is_empty() {
            self.push_line("");
        }
        self.push_line(&format!("{PROMPT}{line}"));
    }

    /// Parses a line into commands, and prints any errors
    pub fn parse(&mut self, line: &str) -> Vec<Command> {
        let mut commands = Vec::new();
        for part in split_commands(line) {
            match part.parse::<Command>() {
                Ok(command) => commands.push(command),
                Err(ParseError::Usage(message)) => self.print(message),
                Err(ParseError::Invalid(message)) => self.print(&message),
            }
        }
        commands
    }

    pub fn parse_bindings(&mut self, name: &str, text: &str) -> Vec<Command> {
        let mut commands = Vec::new();
        let mut errors = Vec::new();

        for (index, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with("//") {
                continue;
            }
            for part in split_commands(line) {
                let message = match part.parse::<Command>() {
                    Ok(command @ (Command::Bind { .. } | Command::Unbind { .. })) => {
                        commands.push(command);
                        continue;
                    }
                    Ok(_) => format!("only bind and unbind work here: {part}"),
                    Err(ParseError::Usage(_)) => format!("wrong arguments: {part}"),
                    Err(ParseError::Invalid(message)) => message,
                };
                errors.push(format!("  line {}: {message}", index + 1));
            }
        }

        if !errors.is_empty() {
            self.print(&format!("errors in {name}:\n{}", errors.join("\n")));
        }
        commands
    }

    fn history_up(&mut self) {
        if self.command_history.is_empty() {
            return;
        }
        let index = match self.history_cursor {
            Some(i) => i.saturating_sub(1),
            None => self.command_history.len() - 1,
        };
        self.history_cursor = Some(index);
        self.input.set(self.command_history[index].clone());
    }

    fn history_down(&mut self) {
        let Some(index) = self.history_cursor else {
            return;
        };
        if let Some(line) = self.command_history.get(index + 1) {
            self.history_cursor = Some(index + 1);
            self.input.set(line.clone());
        } else {
            self.history_cursor = None;
            self.input.take();
        }
    }

    fn autocomplete(&mut self) {
        let typed = last_command(self.input.before_cursor());
        let completion = complete(typed);
        let rest = completion.line.strip_prefix(typed).unwrap_or("");

        for c in rest.chars() {
            self.input.insert(c);
        }

        self.suggestion = completion.options;
        self.hint = completion.hint;
    }

    pub fn draw(&self, overlay: &mut Overlay) {
        let style = TextStyle { colour: 0xFFFFFF, scale: SCALE };
        let at = |x: usize, y: usize| IVec2::new(x as i32, y as i32);

        let panel = USizeVec2::new(overlay.size.x, overlay.size.y / 2);
        overlay.rect(Anchor::TopLeft, IVec2::ZERO, panel, 0x000000, 180);

        let input_y = panel.y.saturating_sub(PADDING + LINE_STEP);
        let rows = input_y.saturating_sub(PADDING) / LINE_STEP;
        let columns = panel.x.saturating_sub(PADDING * 2) / CHAR_WIDTH;

        let mut lines: Vec<&str> = Vec::new();
        for line in self.output.iter().rev() {
            if lines.len() >= rows {
                break;
            }
            lines.extend(wrap(line, columns).into_iter().rev());
        }
        lines.truncate(rows);

        for (row, line) in lines.iter().rev().enumerate() {
            let offset = at(PADDING, PADDING + row * LINE_STEP);
            overlay.text(Anchor::TopLeft, offset, *line, style);
        }

        // Input field
        let (text, caret) = self.input.visible(columns.saturating_sub(PROMPT.len()));
        overlay.text(Anchor::TopLeft, at(PADDING, input_y), format!("{PROMPT}{text}"), style);

        // Caret
        let caret_x = PADDING + (PROMPT.len() + caret) * CHAR_WIDTH;
        let caret_size = USizeVec2::new(SCALE, GLYPH_SIZE * SCALE);
        overlay.rect(Anchor::TopLeft, at(caret_x, input_y), caret_size, 0xFFFFFF, 255);

        // Suggestion menu
        if !self.suggestion.is_empty() {
            let options = self.suggestion.join("  ");
            let text = match self.hint {
                Some(hint) => format!("{hint}  {options}"),
                None => options,
            };
            let lines = wrap(&text, columns);

            let menu_size = USizeVec2::new(panel.x, PADDING * 2 + lines.len() * LINE_STEP);
            overlay.rect(Anchor::TopLeft, at(0, panel.y), menu_size, 0x000000, 180);

            for (row, line) in lines.iter().enumerate() {
                let offset = at(PADDING, panel.y + PADDING + row * LINE_STEP);
                overlay.text(Anchor::TopLeft, offset, *line, style);
            }
        }
    }
}

fn wrap(text: &str, columns: usize) -> Vec<&str> {
    let columns = columns.max(1);
    let mut lines = Vec::new();
    let mut rest = text;

    while let Some((limit, next)) = rest.char_indices().nth(columns) {
        let end = if next == ' ' {
            limit
        } else {
            rest[..limit].rfind(' ').filter(|&i| i > 0).unwrap_or(limit)
        };
        lines.push(&rest[..end]);
        rest = rest[end..].trim_start_matches(' ');
    }
    lines.push(rest);
    lines
}

fn split_raw(line: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut start, mut in_quotes, mut escaped) = (0, false, false);
    for (i, c) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match c {
            '\\' if in_quotes => escaped = true,
            '"' => in_quotes = !in_quotes,
            ';' if !in_quotes => {
                parts.push(&line[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&line[start..]);
    parts
}

fn split_commands(line: &str) -> Vec<&str> {
    split_raw(line)
        .into_iter()
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect()
}

fn last_command(text: &str) -> &str {
    split_raw(text).last().copied().unwrap_or("").trim_start()
}