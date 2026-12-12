use super::read::read;
use super::recall::recall;
use super::*;

pub(super) fn cloze(
    entry: &Entry,
    date: &str,
    direction: Direction,
    terminal: &mut Terminal,
) -> Result<Option<Outcome>> {
    let Some(featured) = entry
        .vocabulary
        .first()
        .filter(|item| !item.term.trim().is_empty() && !item.meaning.trim().is_empty())
    else {
        terminal.line("This entry has no usable featured vocabulary. Starting a read activity.")?;
        terminal.blank()?;
        return Ok(read(entry, terminal)?.then_some(Outcome::Done));
    };
    let Some(blanked) = blank_term(&entry.es, &featured.term) else {
        terminal
            .line("The featured term does not appear in this entry. Starting a recall activity.")?;
        terminal.blank()?;
        return recall(entry, date, direction, terminal);
    };
    let direction = resolve_direction(direction, date, entry);
    let (prompt, secret) = match direction {
        Direction::EsEn => (
            "What does the missing word mean in English? (q to quit, ? for a hint):",
            featured.meaning.as_str(),
        ),
        Direction::EnEs => (
            "Fill the missing word (q to quit, ? for a hint):",
            featured.term.as_str(),
        ),
        Direction::Mixed => unreachable!("direction is resolved"),
    };

    begin_activity(terminal, "Daily Spanish Completa")?;
    terminal.line(&format!("  {blanked}"))?;
    if direction == Direction::EnEs {
        terminal.line(&format!("  {}", entry.en))?;
    }
    draft_notice(terminal, entry)?;
    terminal.blank()?;

    let mut hints = 0;
    while let Some(answer) = terminal.prompt(prompt)? {
        terminal.blank()?;
        if answer == "?" {
            hints += 1;
            terminal.line(&format!("Hint: {}", hint(secret, hints)))?;
            continue;
        }
        if answer.is_empty() {
            continue;
        }
        let matched = search::same_words(&answer, secret);
        if matched {
            terminal.line("Your answer matches the reference.")?;
        } else {
            terminal.line("Your answer differs from the reference.")?;
        }
        reveal(terminal, secret)?;
        return Ok(Some(if matched {
            Outcome::Correct
        } else {
            Outcome::Incorrect
        }));
    }
    Ok(None)
}

/// Replace the first occurrence of `term` in `text`, ignoring case and accents.
fn blank_term(text: &str, term: &str) -> Option<String> {
    let wanted: Vec<String> = word_spans(term)
        .map(|(_, word)| search::fold(word))
        .collect();
    if wanted.is_empty() {
        return None;
    }
    let spans: Vec<((usize, usize), String)> = word_spans(text)
        .map(|(span, word)| (span, search::fold(word)))
        .collect();
    let start = spans.windows(wanted.len()).position(|window| {
        window
            .iter()
            .map(|(_, word)| word.as_str())
            .eq(wanted.iter().map(String::as_str))
    })?;
    let begin = spans[start].0.0;
    let end = spans[start + wanted.len() - 1].0.1;
    Some(format!("{}____{}", &text[..begin], &text[end..]))
}

/// Word byte spans in order.
pub(super) fn word_spans(text: &str) -> impl Iterator<Item = ((usize, usize), &str)> {
    let mut spans = Vec::new();
    let mut start = None;
    for (index, character) in text.char_indices() {
        if character.is_alphanumeric() {
            start.get_or_insert(index);
        } else if let Some(begin) = start.take() {
            spans.push(((begin, index), &text[begin..index]));
        }
    }
    if let Some(begin) = start {
        spans.push(((begin, text.len()), &text[begin..]));
    }
    spans.into_iter()
}

fn hint(term: &str, level: usize) -> String {
    let characters: Vec<char> = term.chars().collect();
    match level {
        1 => format!(
            "Starts with '{}' and has {} characters.",
            characters[0],
            characters.len()
        ),
        2 => {
            let pattern: String = characters
                .iter()
                .enumerate()
                .map(|(index, character)| {
                    if index == 0 || index + 1 == characters.len() {
                        *character
                    } else if character.is_whitespace() {
                        ' '
                    } else {
                        '_'
                    }
                })
                .collect();
            format!("Pattern: {pattern}")
        }
        _ => {
            let revealed: String = characters
                .iter()
                .take(characters.len().saturating_sub(2).max(1))
                .collect();
            format!("It begins with '{revealed}'.")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cloze_blanks_the_featured_term_and_accepts_folded_answers() {
        let mut entry = content::load().expect("embedded content").remove(0);
        entry.es = "El día es largo.".to_owned();
        entry.en = "The day is long.".to_owned();
        entry.vocabulary = vec![crate::content::Vocabulary {
            term: "día".to_owned(),
            meaning: "day".to_owned(),
        }];
        let (mut terminal, output) = Terminal::scripted(&["?", "dia"]);
        assert_eq!(
            cloze(&entry, "2026-12-11", Direction::EnEs, &mut terminal).expect("cloze lesson"),
            Some(Outcome::Correct)
        );
        let output = output.text();
        assert!(output.contains("El ____ es largo."));
        assert!(output.contains("Hint: Starts with 'd' and has 3 characters."));
        assert!(output.contains("Reference: día"));
        assert!(!output.contains("El día es largo."));
    }

    #[test]
    fn blank_term_matches_whole_words_ignoring_case_and_accents() {
        assert_eq!(
            blank_term("La Casa está aquí.", "casa").as_deref(),
            Some("La ____ está aquí.")
        );
        assert_eq!(
            blank_term("El día es largo.", "DIA").as_deref(),
            Some("El ____ es largo.")
        );
        assert_eq!(blank_term("Nada que ver.", "casa"), None);
    }

    #[test]
    fn hints_reveal_progressively() {
        assert_eq!(hint("casa", 1), "Starts with 'c' and has 4 characters.");
        assert_eq!(hint("casa", 2), "Pattern: c__a");
        assert_eq!(hint("casa", 3), "It begins with 'ca'.");
        assert_eq!(hint("a", 3), "It begins with 'a'.");
        assert_eq!(hint("ab", 3), "It begins with 'a'.");
    }

    #[test]
    fn cloze_in_spanish_to_english_direction_hides_the_translation() {
        let mut entry = content::load().expect("embedded content").remove(0);
        entry.es = "El día es largo.".to_owned();
        entry.en = "The day is long.".to_owned();
        entry.vocabulary = vec![crate::content::Vocabulary {
            term: "día".to_owned(),
            meaning: "day".to_owned(),
        }];
        let (mut terminal, output) = Terminal::scripted(&["DAY"]);
        assert_eq!(
            cloze(&entry, "2026-12-11", Direction::EsEn, &mut terminal).unwrap(),
            Some(Outcome::Correct)
        );
        let output = output.text();
        assert!(output.contains("What does the missing word mean in English?"));
        assert!(output.contains("Reference: day"));
        assert!(!output.contains("The day is long."));
    }
}
