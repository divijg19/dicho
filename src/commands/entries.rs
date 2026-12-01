use anyhow::{Result, anyhow};

use crate::cli::Command;
use crate::content::Entry;
use crate::{browse, daily, daily_state, display, filter, history, io, search, storage, vocab};

use super::{find_entry, print_lines};

pub fn run(
    command: Command,
    is_root: bool,
    entries: &[Entry],
    terminal: &mut io::Terminal,
) -> Result<()> {
    match command {
        Command::Daily => {
            let date = daily::today()?;
            let daily_entry = daily::daily(entries, &date);

            if is_root {
                let mut rotation = daily_state::Rotation::load()?;
                let count = rotation.advance(&date)?;
                if count == 1 {
                    display::print_entry(terminal, daily_entry, "Daily Spanish")?;
                    history::record_daily_if_new(&date, &daily_entry.id)?;
                    rotation.remember(&daily_entry.id)?;
                } else {
                    let chosen = daily::rotating_excluding(
                        entries,
                        &date,
                        count,
                        rotation.recent(),
                        &daily_entry.id,
                    );
                    display::print_entry(terminal, chosen, "Spanish encounter")?;
                    rotation.remember(&chosen.id)?;
                }
            } else {
                display::print_entry(terminal, daily_entry, "Daily Spanish")?;
                history::record_daily_if_new(&date, &daily_entry.id)?;
            }
        }
        Command::Repeat => {
            let date = daily::today()?;
            let entry = daily::daily(entries, &date);
            display::print_entry(terminal, entry, "Daily Spanish")?;
            history::record_daily_if_new(&date, &entry.id)?;
        }
        Command::Random => {
            let entry = daily::random(entries, &daily::today()?);
            display::print_entry(terminal, entry, "Random Spanish")?;
        }
        Command::Browse { filters } => {
            let found = filter::apply(entries, &filters)?;
            print_lines(terminal, browse::browse_lines(&found))?;
        }
        Command::Show { id } => {
            let entry = find_entry(entries, &id)?;
            display::print_detail(terminal, entry)?;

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
                print_lines(terminal, sorted.into_iter().map(vocab::line))?;
            }
        }
        Command::Categories => {
            print_lines(terminal, browse::category_lines(entries))?;
        }
        Command::Tags => {
            print_lines(terminal, browse::tag_lines(entries))?;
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
            let index = search::SearchIndex::new(entries);
            let found: Vec<Entry> = entries
                .iter()
                .enumerate()
                .filter(|(position, _)| index.matches(*position, &query))
                .map(|(_, entry)| entry.clone())
                .collect();
            let found = filter::apply(&found, &filters)?;
            print_lines(terminal, browse::browse_lines(&found))?;
        }
        Command::Save { id } => {
            find_entry(entries, &id)?;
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
                print_lines(terminal, browse::browse_lines(&found))?;
            }
        }
        Command::History { limit } => {
            let events = history::recent(limit)?;
            if events.is_empty() {
                terminal.line("No history yet.")?;
            } else {
                print_lines(terminal, history::lines(&events))?;
            }
        }
        Command::Vocab { .. } => unreachable!("vocabulary commands have their own handler"),
    }
    Ok(())
}
