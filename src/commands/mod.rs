mod entries;
mod lesson;
mod vocabulary;

use std::path::Path;

use anyhow::{Result, anyhow};

use crate::cli::{Command, VocabCommand};
use crate::content::{self, Entry};
use crate::io::Terminal;

pub fn run(command: Option<Command>, source: Option<&Path>, terminal: &mut Terminal) -> Result<()> {
    let load = || match source {
        Some(path) => content::load_from(path),
        None => content::load(),
    };

    match command {
        None if Terminal::is_interactive() => {
            lesson::run(source, &load()?, terminal, true, None, false)
        }
        None => entries::encounter(&load()?, terminal, false),
        Some(Command::Lesson { status: true, .. }) => lesson::status(source, terminal),
        Some(Command::Lesson { mode, restart, .. }) => {
            lesson::run(source, &load()?, terminal, false, mode, restart)
        }
        Some(Command::Vocab { command }) => {
            let needs_collection = match &command {
                VocabCommand::Add { entry_ids, .. } => !entry_ids.is_empty(),
                VocabCommand::Edit { add_entries, .. } => !add_entries.is_empty(),
                VocabCommand::Clean => true,
                VocabCommand::List { .. }
                | VocabCommand::Search { .. }
                | VocabCommand::Show { .. }
                | VocabCommand::Remove { .. }
                | VocabCommand::Save { .. }
                | VocabCommand::Unsave { .. } => false,
            };
            let entries = if needs_collection {
                load()?
            } else {
                Vec::new()
            };
            vocabulary::run(command, &entries, terminal)
        }
        Some(Command::History { limit }) => entries::show_history(limit, terminal),
        Some(Command::Unsave { id }) => entries::unsave(&id, terminal),
        Some(command) => entries::run(command, &load()?, terminal),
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
