use std::path::Path;

use anyhow::Result;

use crate::content::Entry;
use crate::io::Terminal;
use crate::lesson_state::LessonStore;
use crate::{daily, display, storage};

use super::entries;

pub(super) fn run(
    source: Option<&Path>,
    entries: &[Entry],
    terminal: &mut Terminal,
    is_bare: bool,
) -> Result<()> {
    let store = LessonStore::new(&storage::Store::data_dir()?, daily::today()?, source)?;
    let (lesson, entry) = store.start(entries)?;
    if lesson.completed {
        return if is_bare {
            entries::encounter(entries, terminal, true)
        } else {
            terminal.line("Today's lesson is already complete.")
        };
    }

    if read(entry, terminal)? {
        store.complete(&lesson)?;
        terminal.line("Lesson complete.")?;
    }
    Ok(())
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
}
