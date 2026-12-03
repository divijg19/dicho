mod entries;
mod lesson;
mod vocabulary;

use std::path::Path;

use anyhow::{Result, anyhow};

use crate::cli::Command;
use crate::content::Entry;
use crate::io::Terminal;

pub fn run(
    command: Option<Command>,
    source: Option<&Path>,
    entries: &[Entry],
    terminal: &mut Terminal,
) -> Result<()> {
    match command {
        None if Terminal::is_interactive() => lesson::run(source, entries, terminal, true, None),
        None => entries::encounter(entries, terminal, false),
        Some(Command::Lesson { mode }) => lesson::run(source, entries, terminal, false, mode),
        Some(Command::Vocab { command }) => vocabulary::run(command, entries, terminal),
        Some(command) => entries::run(command, entries, terminal),
    }
}

fn find_entry<'a>(entries: &'a [Entry], id: &str) -> Result<&'a Entry> {
    entries
        .iter()
        .find(|entry| entry.id == id)
        .ok_or_else(|| anyhow!("no entry with id '{id}'"))
}

fn print_lines(terminal: &mut Terminal, lines: impl IntoIterator<Item = String>) -> Result<()> {
    for line in lines {
        terminal.line(&line)?;
    }
    Ok(())
}
