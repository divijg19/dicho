//! Injectable terminal input and output for interactive commands.
//!
//! Production uses stdin and stdout. Tests use scripted lines and a shared
//! buffer so prompts and rendering can be verified without a terminal.
//!
//! Prompt and scripted helpers are prepared here for the interactive modes
//! planned in v0.5, so they are intentionally unused by current commands.
#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::VecDeque;
use std::io::{self, IsTerminal, Write};
use std::rc::Rc;

use anyhow::Result;

const BOLD: &str = "\x1b[1m";
const BOLD_CYAN: &str = "\x1b[1;36m";
const RESET: &str = "\x1b[0m";

/// A source of input lines. End of input is represented by `None`.
pub trait Input {
    fn read_line(&mut self) -> Result<Option<String>>;
}

struct StdinInput;

impl Input for StdinInput {
    fn read_line(&mut self) -> Result<Option<String>> {
        let mut line = String::new();
        let count = io::stdin().read_line(&mut line)?;
        if count == 0 {
            Ok(None)
        } else {
            Ok(Some(line.trim_end_matches(['\r', '\n']).to_owned()))
        }
    }
}

struct ScriptedInput {
    lines: VecDeque<String>,
}

impl Input for ScriptedInput {
    fn read_line(&mut self) -> Result<Option<String>> {
        Ok(self.lines.pop_front())
    }
}

/// A byte buffer that can be inspected after rendering.
#[derive(Clone)]
pub struct SharedBuffer(Rc<RefCell<Vec<u8>>>);

impl SharedBuffer {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.borrow()).into_owned()
    }
}

impl Write for SharedBuffer {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Terminal IO with optional ANSI styling.
pub struct Terminal {
    input: Box<dyn Input>,
    output: Box<dyn Write>,
    styled: bool,
}

impl Terminal {
    pub fn system() -> Self {
        Self {
            input: Box::new(StdinInput),
            output: Box::new(io::stdout()),
            styled: Self::auto_style(),
        }
    }

    /// Build a terminal from scripted lines and capture its output.
    pub fn scripted(lines: &[&str]) -> (Self, SharedBuffer) {
        let buffer = SharedBuffer(Rc::new(RefCell::new(Vec::new())));
        let terminal = Self {
            input: Box::new(ScriptedInput {
                lines: lines.iter().map(|line| (*line).to_owned()).collect(),
            }),
            output: Box::new(buffer.clone()),
            styled: false,
        };
        (terminal, buffer)
    }

    fn auto_style() -> bool {
        if std::env::var_os("NO_COLOR").is_some() {
            return false;
        }
        if std::env::var("TERM")
            .map(|term| term == "dumb")
            .unwrap_or(false)
        {
            return false;
        }
        io::stdout().is_terminal()
    }

    fn raw(&mut self, text: &str) -> Result<()> {
        if let Err(error) = self.output.write_all(text.as_bytes())
            && error.kind() != io::ErrorKind::BrokenPipe
        {
            return Err(error.into());
        }
        Ok(())
    }

    fn write_line(&mut self, text: &str) -> Result<()> {
        self.raw(&format!("{text}\n"))
    }

    pub fn line(&mut self, text: &str) -> Result<()> {
        self.write_line(text)
    }

    pub fn blank(&mut self) -> Result<()> {
        self.write_line("")
    }

    pub fn heading(&mut self, text: &str) -> Result<()> {
        if self.styled {
            self.write_line(&format!("{BOLD_CYAN}{text}{RESET}"))
        } else {
            self.write_line(text)
        }
    }

    pub fn emphasis(&mut self, text: &str) -> Result<()> {
        if self.styled {
            self.write_line(&format!("{BOLD}{text}{RESET}"))
        } else {
            self.write_line(text)
        }
    }

    /// Write a prompt and read one line. Quit words and end of input cancel.
    pub fn prompt(&mut self, label: &str) -> Result<Option<String>> {
        if self.styled {
            self.raw(&format!("{BOLD}{label}{RESET} "))?;
        } else {
            self.raw(&format!("{label} "))?;
        }
        if let Err(error) = self.output.flush()
            && error.kind() != io::ErrorKind::BrokenPipe
        {
            return Err(error.into());
        }

        let Some(line) = self.input.read_line()? else {
            self.blank()?;
            return Ok(None);
        };
        let answer = line.trim();
        if answer.eq_ignore_ascii_case("q") || answer.eq_ignore_ascii_case("quit") || answer == ":q"
        {
            return Ok(None);
        }
        Ok(Some(answer.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn styled_terminal(lines: &[&str]) -> (Terminal, SharedBuffer) {
        let buffer = SharedBuffer(Rc::new(RefCell::new(Vec::new())));
        let terminal = Terminal {
            input: Box::new(ScriptedInput {
                lines: lines.iter().map(|line| (*line).to_owned()).collect(),
            }),
            output: Box::new(buffer.clone()),
            styled: true,
        };
        (terminal, buffer)
    }

    #[test]
    fn prompt_returns_a_trimmed_answer() {
        let (mut terminal, _) = Terminal::scripted(&["  hola  "]);
        assert_eq!(
            terminal.prompt("Term:").expect("prompt"),
            Some("hola".to_owned())
        );
    }

    #[test]
    fn prompt_ends_on_end_of_input() {
        let (mut terminal, buffer) = Terminal::scripted(&[]);
        assert_eq!(terminal.prompt("Term:").expect("prompt"), None);
        assert!(buffer.text().contains("Term:"));
    }

    #[test]
    fn prompt_ends_on_quit_words() {
        for word in ["q", "QUIT", ":q"] {
            let (mut terminal, _) = Terminal::scripted(&[word]);
            assert_eq!(terminal.prompt("Term:").expect("prompt"), None);
        }
    }

    #[test]
    fn scripted_output_is_plain() {
        let (mut terminal, buffer) = Terminal::scripted(&[]);
        terminal.heading("Daily Spanish").expect("heading");
        assert_eq!(buffer.text(), "Daily Spanish\n");
    }

    #[test]
    fn styled_heading_uses_ansi() {
        let (mut terminal, buffer) = styled_terminal(&[]);
        terminal.heading("Daily Spanish").expect("heading");
        assert!(buffer.text().contains(BOLD_CYAN));
        assert!(buffer.text().contains(RESET));
    }

    #[test]
    fn styled_prompt_uses_bold() {
        let (mut terminal, buffer) = styled_terminal(&["hola"]);
        assert_eq!(
            terminal.prompt("Term:").expect("prompt"),
            Some("hola".to_owned())
        );
        assert!(buffer.text().contains(BOLD));
    }
}
