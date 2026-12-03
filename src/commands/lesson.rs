use std::path::Path;

use anyhow::Result;

use crate::content::{Entry, TranslationStatus};
use crate::io::Terminal;
use crate::lesson_state::{LessonMode, LessonStore};
use crate::{daily, display, storage};

use super::entries;

pub(super) fn run(
    source: Option<&Path>,
    entries: &[Entry],
    terminal: &mut Terminal,
    is_bare: bool,
    requested_mode: Option<LessonMode>,
) -> Result<()> {
    let store = LessonStore::new(&storage::Store::data_dir()?, daily::today()?, source)?;
    let (lesson, entry) = store.start(entries, requested_mode)?;
    if lesson.completed {
        return if is_bare {
            entries::encounter(entries, terminal, true)
        } else {
            terminal.line("Today's lesson is already complete.")
        };
    }

    let finished = match lesson.mode {
        LessonMode::Read => read(entry, terminal)?,
        LessonMode::Recall => recall(entry, terminal)?,
    };
    if finished {
        store.complete(&lesson)?;
        terminal.line("Lesson complete.")?;
    }
    Ok(())
}

fn recall(entry: &Entry, terminal: &mut Terminal) -> Result<bool> {
    terminal.heading("Daily Spanish recall")?;
    terminal.blank()?;
    terminal.line(&format!("  {}", entry.en))?;
    if entry.translation_status == TranslationStatus::Draft {
        terminal.line("  Translation status: draft, awaiting review")?;
    }
    terminal.blank()?;

    while let Some(answer) = terminal.prompt("Write the Spanish entry (q to quit):")? {
        terminal.blank()?;
        if answer.is_empty() {
            continue;
        }
        let matches = answer
            .split_whitespace()
            .map(str::to_lowercase)
            .eq(entry.es.split_whitespace().map(str::to_lowercase));
        let feedback = if matches {
            "Your answer matches the reference."
        } else {
            "Your answer differs from the reference. Other wording may also be valid."
        };
        terminal.line(feedback)?;
        terminal.line(&format!("Reference: {}", entry.es))?;
        return Ok(true);
    }
    Ok(false)
}

fn read(entry: &Entry, terminal: &mut Terminal) -> Result<bool> {
    display::print_entry(terminal, entry, "Daily Spanish lesson")?;
    terminal.blank()?;
    while let Some(answer) = terminal.prompt("Press Enter to finish (q to quit):")? {
        terminal.blank()?;
        if answer.is_empty() {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content;

    #[test]
    fn read_requires_enter_to_complete() {
        let entries = content::load().expect("embedded content");
        let (mut terminal, output) = Terminal::scripted(&["later", ""]);
        assert!(read(&entries[0], &mut terminal).expect("read lesson"));
        let output = output.text();
        assert!(output.contains(&entries[0].es));
        assert!(output.contains(&entries[0].en));
        assert!(output.contains("Translation status: draft"));
        assert_eq!(output.matches("Press Enter to finish").count(), 2);
    }

    #[test]
    fn recall_reprompts_on_blank_and_matches_case_and_spacing() {
        let mut entry = content::load().expect("embedded content").remove(0);
        entry.es = "¡Buenos días!".to_owned();
        let (mut terminal, output) = Terminal::scripted(&["  ", "¡BUENOS   DÍAS!"]);
        assert!(recall(&entry, &mut terminal).expect("recall lesson"));
        let output = output.text();
        let (prompt, reference) = output.split_once("Reference: ").expect("reference reveal");
        assert_eq!(prompt.matches("Write the Spanish entry").count(), 2);
        assert!(prompt.contains("Your answer matches the reference."));
        assert!(!prompt.contains(&entry.es));
        assert_eq!(reference.trim_end(), entry.es);
    }
}
