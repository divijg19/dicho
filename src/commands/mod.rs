mod entries;
mod vocabulary;

use anyhow::{Result, anyhow};

use crate::cli::Command;
use crate::content::Entry;
use crate::io::Terminal;

pub fn run(
    command: Command,
    is_root: bool,
    entries: &[Entry],
    terminal: &mut Terminal,
) -> Result<()> {
    match command {
        Command::Vocab { command } => vocabulary::run(command, entries, terminal),
        command => entries::run(command, is_root, entries, terminal),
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
