use super::*;

pub(super) fn vocabulary(entry: &Entry, terminal: &mut Terminal) -> Result<bool> {
    let Some(featured) = entry
        .vocabulary
        .first()
        .filter(|item| !item.term.trim().is_empty() && !item.meaning.trim().is_empty())
    else {
        return read_fallback(
            entry,
            terminal,
            "This entry has no usable featured vocabulary. Starting a read activity.",
        );
    };

    begin_activity(terminal, "Daily Spanish vocabulary")?;
    terminal.line(&format!("  {}", entry.es))?;
    terminal.line(&format!("  Featured term: {}", featured.term))?;
    draft_notice(terminal, entry)?;
    terminal.blank()?;

    if nonblank_answer(terminal, "What does the term mean in English? (q to quit):")?.is_none() {
        return Ok(false);
    }
    reveal(terminal, &featured.meaning)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vocabulary_without_a_featured_term_falls_back_to_read() {
        let mut entry = content::load().expect("embedded content").remove(0);
        entry.vocabulary.clear();
        let (mut terminal, output) = Terminal::scripted(&[""]);
        assert!(vocabulary(&entry, &mut terminal).expect("read fallback"));
        let output = output.text();
        assert!(output.contains("no usable featured vocabulary"));
        assert!(output.contains("Press Enter to finish"));
        assert!(output.contains(&entry.en));
    }
}
