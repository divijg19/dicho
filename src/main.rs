mod browse;
mod cli;
mod config;
mod content;
mod daily;
mod daily_state;
mod display;
mod filter;
mod history;
mod id;
mod io;
mod search;
mod storage;
mod vocab;

use anyhow::{Result, anyhow};
use clap::Parser;
use cli::{Cli, Command, VocabCommand};

use crate::content::Entry;

fn main() -> Result<()> {
    let cli = Cli::parse();
    let is_root = cli.command.is_none();
    let config = config::Config::load()?;
    let color = config.color;
    let source = cli.source.or(config.source);
    let entries = match &source {
        Some(path) => content::load_from(path)?,
        None => content::load()?,
    };
    let command = cli.command.unwrap_or(Command::Daily);
    let mut terminal = io::Terminal::system(color);

    match command {
        Command::Daily => {
            let date = daily::today()?;
            let daily_entry = daily::daily(&entries, &date);

            if is_root {
                let mut rotation = daily_state::Rotation::load()?;
                let count = rotation.advance(&date)?;
                if count == 1 {
                    display::print_entry(&mut terminal, daily_entry, "Daily Spanish")?;
                    history::record_daily_if_new(&date, &daily_entry.id)?;
                    rotation.remember(&daily_entry.id)?;
                } else {
                    let chosen = daily::rotating_excluding(
                        &entries,
                        &date,
                        count,
                        rotation.recent(),
                        &daily_entry.id,
                    );
                    display::print_entry(&mut terminal, chosen, "Spanish encounter")?;
                    rotation.remember(&chosen.id)?;
                }
            } else {
                display::print_entry(&mut terminal, daily_entry, "Daily Spanish")?;
                history::record_daily_if_new(&date, &daily_entry.id)?;
            }
        }
        Command::Repeat => {
            let date = daily::today()?;
            let entry = daily::daily(&entries, &date);
            display::print_entry(&mut terminal, entry, "Daily Spanish")?;
            history::record_daily_if_new(&date, &entry.id)?;
        }
        Command::Random => {
            let entry = daily::random(&entries, &daily::today()?);
            display::print_entry(&mut terminal, entry, "Random Spanish")?;
        }
        Command::Browse { filters } => {
            let found = filter::apply(&entries, &filters)?;
            print_lines(&mut terminal, browse::browse_lines(&found))?;
        }
        Command::Show { id } => {
            let entry = find_entry(&entries, &id)?;
            display::print_detail(&mut terminal, entry)?;

            let store = vocab::VocabStore::new(vocab::VocabStore::default_path()?);
            let linked: Vec<vocab::VocabItem> = store
                .load()?
                .into_iter()
                .filter(|item| item.entry_ids.contains(&entry.id))
                .collect();
            if !linked.is_empty() {
                terminal.blank()?;
                terminal.line("Personal vocabulary:")?;
                let mut sorted: Vec<&vocab::VocabItem> = linked.iter().collect();
                sorted.sort_by_key(|item| vocab::sort_key(item));
                print_lines(&mut terminal, sorted.into_iter().map(vocab::line))?;
            }
        }
        Command::Categories => {
            print_lines(&mut terminal, browse::category_lines(&entries))?;
        }
        Command::Tags => {
            print_lines(&mut terminal, browse::tag_lines(&entries))?;
        }
        Command::Search {
            query,
            substring,
            filters,
        } => {
            let query = search::Query::parse(&query.join(" "), substring);
            if query.is_empty() {
                return Err(anyhow!("search query must not be empty"));
            }
            let index = search::SearchIndex::new(&entries);
            let found: Vec<Entry> = entries
                .iter()
                .enumerate()
                .filter(|(position, _)| index.matches(*position, &query))
                .map(|(_, entry)| entry.clone())
                .collect();
            let found = filter::apply(&found, &filters)?;
            print_lines(&mut terminal, browse::browse_lines(&found))?;
        }
        Command::Save { id } => {
            find_entry(&entries, &id)?;
            let store = storage::Store::new(storage::Store::default_path()?);
            let mut ids = store.load()?;
            if !ids.contains(&id) {
                ids.push(id.clone());
                store.save(&ids)?;
                history::append(history::EventKind::Save, &id)?;
            }
            terminal.line(&format!("Saved {id}"))?;
        }
        Command::Unsave { id } => {
            let store = storage::Store::new(storage::Store::default_path()?);
            let mut ids = store.load()?;
            if let Some(position) = ids.iter().position(|saved| saved == &id) {
                ids.remove(position);
                store.save(&ids)?;
                history::append(history::EventKind::Unsave, &id)?;
                terminal.line(&format!("Removed {id}"))?;
            }
        }
        Command::Saved => {
            let store = storage::Store::new(storage::Store::default_path()?);
            let ids = store.load()?;
            if ids.is_empty() {
                terminal.line("No saved entries.")?;
            } else {
                let found: Vec<Entry> = ids
                    .iter()
                    .filter_map(|id| entries.iter().find(|entry| entry.id == *id))
                    .cloned()
                    .collect();
                print_lines(&mut terminal, browse::browse_lines(&found))?;
            }
        }
        Command::History { limit } => {
            let events = history::recent(limit)?;
            if events.is_empty() {
                terminal.line("No history yet.")?;
            } else {
                print_lines(&mut terminal, history::lines(&events))?;
            }
        }
        Command::Vocab { command } => {
            let store = vocab::VocabStore::new(vocab::VocabStore::default_path()?);
            let mut items = store.load()?;

            match command {
                VocabCommand::Add {
                    term,
                    meaning,
                    example,
                    notes,
                    entry_ids,
                } => {
                    for id in &entry_ids {
                        find_entry(&entries, id)?;
                    }
                    let item = vocab::VocabItem::new(
                        term,
                        meaning,
                        example,
                        notes,
                        entry_ids,
                        daily::timestamp()?,
                    );
                    if let Some(position) = items.iter().position(|existing| existing.id == item.id)
                    {
                        let mut changed = false;
                        for id in &item.entry_ids {
                            if !items[position].entry_ids.contains(id) {
                                items[position].entry_ids.push(id.clone());
                                changed = true;
                            }
                        }
                        if items[position].example.is_none() && item.example.is_some() {
                            items[position].example = item.example.clone();
                            changed = true;
                        }
                        if items[position].notes.is_none() && item.notes.is_some() {
                            items[position].notes = item.notes.clone();
                            changed = true;
                        }
                        if changed {
                            let id = item.id.clone();
                            store.save(&items)?;
                            terminal.line(&format!("Updated {id}"))?;
                        } else {
                            terminal.line(&format!("Already have {}", item.id))?;
                        }
                    } else {
                        let id = item.id.clone();
                        items.push(item);
                        store.save(&items)?;
                        terminal.line(&format!("Added {id}"))?;
                    }
                }
                VocabCommand::List {
                    search,
                    saved,
                    entry,
                } => {
                    let mut shown: Vec<&vocab::VocabItem> = items.iter().collect();
                    if let Some(query) = search {
                        shown.retain(|item| vocab::matches(item, &query));
                    }
                    if saved {
                        shown.retain(|item| item.saved);
                    }
                    if let Some(entry) = entry {
                        shown.retain(|item| item.entry_ids.iter().any(|id| id == &entry));
                    }
                    shown.sort_by_key(|item| vocab::sort_key(item));
                    if shown.is_empty() {
                        terminal.line("No vocabulary items.")?;
                    } else {
                        print_lines(&mut terminal, shown.into_iter().map(vocab::line))?;
                    }
                }
                VocabCommand::Search { query } => {
                    let mut found: Vec<&vocab::VocabItem> = items
                        .iter()
                        .filter(|item| vocab::matches(item, &query))
                        .collect();
                    found.sort_by_key(|item| vocab::sort_key(item));
                    if found.is_empty() {
                        terminal.line("No vocabulary items.")?;
                    } else {
                        print_lines(&mut terminal, found.into_iter().map(vocab::line))?;
                    }
                }
                VocabCommand::Show { id } => {
                    let item = items
                        .iter()
                        .find(|item| item.id == id)
                        .ok_or_else(|| anyhow!("no vocabulary item with id '{id}'"))?;
                    print_lines(&mut terminal, vocab::detail_lines(item))?;
                }
                VocabCommand::Edit {
                    id,
                    meaning,
                    example,
                    notes,
                    clear_example,
                    clear_notes,
                    add_entries,
                    remove_entries,
                } => {
                    for entry_id in &add_entries {
                        find_entry(&entries, entry_id)?;
                    }
                    let position = items
                        .iter()
                        .position(|item| item.id == id)
                        .ok_or_else(|| anyhow!("no vocabulary item with id '{id}'"))?;
                    if let Some(value) = meaning {
                        items[position].meaning = value;
                    }
                    if let Some(value) = example {
                        items[position].example = Some(value);
                    }
                    if let Some(value) = notes {
                        items[position].notes = Some(value);
                    }
                    if clear_example {
                        items[position].example = None;
                    }
                    if clear_notes {
                        items[position].notes = None;
                    }
                    for entry_id in add_entries {
                        if !items[position].entry_ids.contains(&entry_id) {
                            items[position].entry_ids.push(entry_id);
                        }
                    }
                    items[position]
                        .entry_ids
                        .retain(|entry_id| !remove_entries.contains(entry_id));
                    store.save(&items)?;
                    terminal.line(&format!("Updated {id}"))?;
                }
                VocabCommand::Clean => {
                    let before: usize = items.iter().map(|item| item.entry_ids.len()).sum();
                    for item in &mut items {
                        item.entry_ids
                            .retain(|entry_id| entries.iter().any(|entry| entry.id == *entry_id));
                    }
                    let after: usize = items.iter().map(|item| item.entry_ids.len()).sum();
                    let removed = before - after;
                    if removed == 0 {
                        terminal.line("No stale references.")?;
                    } else {
                        store.save(&items)?;
                        terminal.line(&format!("Cleaned {removed} stale references."))?;
                    }
                }
                VocabCommand::Remove { id } => {
                    if let Some(position) = items.iter().position(|item| item.id == id) {
                        items.remove(position);
                        store.save(&items)?;
                        terminal.line(&format!("Removed {id}"))?;
                    }
                }
                VocabCommand::Save { id } => {
                    if let Some(position) = items.iter().position(|item| item.id == id)
                        && !items[position].saved
                    {
                        items[position].saved = true;
                        store.save(&items)?;
                        terminal.line(&format!("Saved {id}"))?;
                    }
                }
                VocabCommand::Unsave { id } => {
                    if let Some(position) = items.iter().position(|item| item.id == id)
                        && items[position].saved
                    {
                        items[position].saved = false;
                        store.save(&items)?;
                        terminal.line(&format!("Unsaved {id}"))?;
                    }
                }
            }
        }
    }

    Ok(())
}

fn find_entry<'a>(entries: &'a [Entry], id: &str) -> Result<&'a Entry> {
    entries
        .iter()
        .find(|entry| entry.id == id)
        .ok_or_else(|| anyhow!("no entry with id '{id}'"))
}

fn print_lines(terminal: &mut io::Terminal, lines: impl IntoIterator<Item = String>) -> Result<()> {
    for line in lines {
        terminal.line(&line)?;
    }
    Ok(())
}
