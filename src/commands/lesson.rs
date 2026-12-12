use std::{collections::HashSet, path::Path};

use anyhow::{Result, bail};

use crate::cli::Direction;
use crate::content::{Entry, TranslationStatus};
use crate::io::Terminal;
use crate::lesson_state::{Lesson, LessonMode, LessonStore, LessonTheme, Outcome, session_plan};
use crate::{daily, display, id, search, storage};

use super::entries;

/// How a lesson invocation should behave.
pub(super) struct Options {
    /// Bare `dicho` invocation without an explicit command.
    pub is_bare: bool,
    pub mode: Option<LessonMode>,
    pub restart: bool,
    pub practice: bool,
    /// Mode from configuration for new lessons.
    pub default_mode: Option<LessonMode>,
    /// Prompt language for recall and cloze.
    pub direction: Direction,
    /// Whether an entry or deck was requested explicitly.
    pub explicit_pool: bool,
    /// Activity mix for a mixed session.
    pub theme: Option<LessonTheme>,
}

pub(super) fn run(
    source: Option<&Path>,
    entries: &[Entry],
    pool: &[Entry],
    terminal: &mut Terminal,
    options: Options,
) -> Result<()> {
    let Options {
        is_bare,
        mode: requested_mode,
        restart,
        practice,
        default_mode,
        direction,
        explicit_pool,
        theme,
    } = options;
    let date = daily::today()?;
    if practice {
        let entry = daily::daily(pool, &date);
        let plan = plan_for(
            requested_mode.or(default_mode),
            &date,
            source,
            entry,
            theme.unwrap_or_default(),
        )?;
        if run_practice(&plan, entry, entries, pool, &date, direction, terminal)? == plan.len() {
            terminal.line("Practice complete.")?;
        }
        return Ok(());
    }

    let store = LessonStore::new(&storage::Store::data_dir()?, date.clone(), source)?;
    if explicit_pool
        && !restart
        && let Some(saved) = store.status()?
        && !saved.completed
        && !pool.iter().any(|entry| entry.id == saved.entry_id)
    {
        bail!(
            "Today's lesson is already in progress with entry {}. Run 'dicho lesson --restart' to start over.",
            saved.entry_id
        );
    }
    let (mut lesson, entry) = if restart {
        store.restart(pool, requested_mode, default_mode, theme)?
    } else {
        store.start(entries, pool, requested_mode, default_mode, theme)?
    };
    if lesson.completed {
        return if is_bare {
            entries::encounter(entries, source, terminal, true)
        } else {
            terminal.line(
                "Today's lesson is already complete. Run 'dicho lesson --restart' to start again.",
            )
        };
    }

    let plan = lesson.plan();
    while lesson.position() < plan.len() {
        let index = lesson.position();
        show_activity(index, plan.len(), plan[index], terminal)?;
        match play(
            plan[index],
            entry,
            entries,
            pool,
            &date,
            direction,
            terminal,
        )? {
            Some(outcome) => {
                lesson = store.record(&lesson, outcome)?;
                terminal.blank()?;
            }
            None => return incomplete(&lesson, &plan, terminal),
        }
    }

    let missed = lesson.missed();
    if !lesson.replayed() && !missed.is_empty() {
        terminal.heading("Repaso")?;
        terminal.blank()?;
        for (index, activity) in missed.iter().enumerate() {
            terminal.line(&format!(
                "Review {}/{}: {}",
                index + 1,
                missed.len(),
                activity.name()
            ))?;
            terminal.blank()?;
            if play(*activity, entry, entries, pool, &date, direction, terminal)?.is_none() {
                return incomplete(&lesson, &plan, terminal);
            }
            terminal.blank()?;
        }
        lesson = store.mark_replayed(&lesson)?;
    }

    store.complete(&lesson)?;
    terminal.line(&summary(&lesson, &plan))?;
    Ok(())
}

fn plan_for(
    mode: Option<LessonMode>,
    date: &str,
    source: Option<&Path>,
    entry: &Entry,
    theme: LessonTheme,
) -> Result<Vec<LessonMode>> {
    Ok(match mode {
        Some(LessonMode::Mixed) | None => session_plan(date, source, entry, theme)?,
        Some(mode) => vec![mode],
    })
}

fn run_practice(
    plan: &[LessonMode],
    entry: &Entry,
    entries: &[Entry],
    pool: &[Entry],
    date: &str,
    direction: Direction,
    terminal: &mut Terminal,
) -> Result<usize> {
    for (index, activity) in plan.iter().enumerate() {
        show_activity(index, plan.len(), *activity, terminal)?;
        if play(*activity, entry, entries, pool, date, direction, terminal)?.is_none() {
            return Ok(index);
        }
        terminal.blank()?;
    }
    Ok(plan.len())
}

fn show_activity(
    index: usize,
    total: usize,
    activity: LessonMode,
    terminal: &mut Terminal,
) -> Result<()> {
    terminal.heading(&format!(
        "Activity {}/{}: {}",
        index + 1,
        total,
        activity.name()
    ))?;
    terminal.blank()
}

fn incomplete(lesson: &Lesson, plan: &[LessonMode], terminal: &mut Terminal) -> Result<()> {
    terminal.line(&format!(
        "Lesson left incomplete. {}/{} activities finished. Run 'dicho lesson' to resume.",
        lesson.position(),
        plan.len()
    ))
}

fn summary(lesson: &Lesson, plan: &[LessonMode]) -> String {
    let correct = lesson
        .outcomes()
        .iter()
        .filter(|outcome| **outcome == Outcome::Correct)
        .count();
    let missed = lesson.missed().len();
    let mut text = format!(
        "Lesson complete. {}/{} activities finished.",
        plan.len(),
        plan.len()
    );
    if missed > 0 {
        let noun = if missed == 1 {
            "missed activity was"
        } else {
            "missed activities were"
        };
        text.push_str(&format!(" {missed} {noun} replayed once."));
    } else if correct > 0 {
        text.push_str(&format!(" {correct} answered correctly."));
    }
    text
}

fn play(
    mode: LessonMode,
    entry: &Entry,
    entries: &[Entry],
    pool: &[Entry],
    date: &str,
    direction: Direction,
    terminal: &mut Terminal,
) -> Result<Option<Outcome>> {
    match mode {
        LessonMode::Read => Ok(read(entry, terminal)?.then_some(Outcome::Done)),
        LessonMode::Recall => recall(entry, date, direction, terminal),
        LessonMode::Vocabulary => Ok(vocabulary(entry, terminal)?.then_some(Outcome::Done)),
        LessonMode::Choice => choice(entry, entries, date, terminal),
        LessonMode::Cloze => cloze(entry, date, direction, terminal),
        LessonMode::Matching => matching(entry, pool, date, terminal),
        LessonMode::Order => order(entry, date, terminal),
        LessonMode::Guess => guess(entry, terminal),
        LessonMode::Mixed => unreachable!("mixed lessons run a plan of activities"),
    }
}

pub(super) fn status(source: Option<&Path>, terminal: &mut Terminal) -> Result<()> {
    let store = LessonStore::new(&storage::Store::data_dir()?, daily::today()?, source)?;
    match store.status()? {
        None => terminal.line("Today's lesson: not started."),
        Some(lesson) if lesson.completed => {
            terminal.line(&format!(
                "Today's lesson: complete in {}.",
                lesson_label(&lesson)
            ))?;
            terminal.line(&activity_sequence(&lesson))
        }
        Some(lesson) => {
            terminal.line(&format!(
                "Today's lesson: in progress, {}/{} activities finished ({}). Run 'dicho lesson' to resume or 'dicho lesson --restart' to start over.",
                lesson.position(),
                lesson.plan().len(),
                lesson_label(&lesson)
            ))?;
            terminal.line(&activity_sequence(&lesson))
        }
    }
}

fn lesson_label(lesson: &Lesson) -> String {
    if lesson.mode == LessonMode::Mixed {
        format!("{} theme", lesson.theme().name())
    } else {
        format!("{} mode", lesson.mode.name())
    }
}

fn activity_sequence(lesson: &Lesson) -> String {
    let position = lesson.position();
    let items: Vec<String> = lesson
        .plan()
        .iter()
        .enumerate()
        .map(|(index, activity)| {
            let state = if index < position {
                lesson
                    .outcomes()
                    .get(index)
                    .map(|outcome| outcome.name())
                    .unwrap_or("done")
            } else if index == position {
                "next"
            } else {
                "pending"
            };
            format!("{}: {} ({state})", index + 1, activity.name())
        })
        .collect();
    format!("  {}", items.join(", "))
}

fn choice(
    entry: &Entry,
    entries: &[Entry],
    date: &str,
    terminal: &mut Terminal,
) -> Result<Option<Outcome>> {
    let mut options = choice_options(entry, entries, date);
    if options.len() == 1 {
        terminal.line(
            "No distinct translation choices in this collection. Starting a read activity.",
        )?;
        terminal.blank()?;
        return Ok(read(entry, terminal)?.then_some(Outcome::Done));
    }
    let correct = (id::fnv1a(&format!("{date}:{}", entry.id)) % options.len() as u64) as usize;
    options.swap(0, correct);

    terminal.heading("Daily Spanish choice")?;
    terminal.blank()?;
    terminal.line(&format!("  {}", entry.es))?;
    terminal.blank()?;
    for (index, option) in options.iter().enumerate() {
        terminal.line(&format!("  {}. {}", index + 1, option.en))?;
    }
    if options
        .iter()
        .any(|option| option.translation_status == TranslationStatus::Draft)
    {
        terminal.line("  Options include draft translations awaiting review.")?;
    }
    terminal.blank()?;

    let prompt = format!("Choose 1–{} (q to quit):", options.len());
    while let Some(answer) = terminal.prompt(&prompt)? {
        terminal.blank()?;
        let Ok(number) = answer.parse::<usize>() else {
            terminal.line(&format!("Enter a number from 1 to {}.", options.len()))?;
            continue;
        };
        if !(1..=options.len()).contains(&number) {
            terminal.line(&format!("Enter a number from 1 to {}.", options.len()))?;
            continue;
        }
        let matched = number == correct + 1;
        if matched {
            terminal.line("Your choice matches the reference.")?;
        } else {
            terminal.line("Your choice differs from the reference.")?;
        }
        terminal.line(&format!("Reference: {}", entry.en))?;
        if entry.translation_status == TranslationStatus::Draft {
            terminal.line("Translation status: draft, awaiting review")?;
        }
        return Ok(Some(if matched {
            Outcome::Correct
        } else {
            Outcome::Incorrect
        }));
    }
    Ok(None)
}

/// The reference followed by up to two distinct alternatives.
fn choice_options<'a>(entry: &'a Entry, entries: &'a [Entry], date: &str) -> Vec<&'a Entry> {
    let mut options = vec![entry];
    let mut seen = HashSet::from([translation_key(&entry.en)]);
    let start = id::fnv1a(&format!("{date}:{}:options", entry.id)) as usize % entries.len();
    options.extend(
        (0..entries.len())
            .map(|offset| &entries[(start + offset) % entries.len()])
            .filter(|candidate| {
                candidate.id != entry.id && seen.insert(translation_key(&candidate.en))
            })
            .take(2),
    );
    options
}

fn translation_key(text: &str) -> String {
    text.split_whitespace()
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Resolve a mixed direction deterministically for a date and entry.
fn resolve_direction(direction: Direction, date: &str, entry: &Entry) -> Direction {
    match direction {
        Direction::Mixed => {
            if id::fnv1a(&format!("{date}:{}", entry.id)).is_multiple_of(2) {
                Direction::EnEs
            } else {
                Direction::EsEn
            }
        }
        concrete => concrete,
    }
}

fn cloze(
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

    terminal.heading("Daily Spanish Completa")?;
    terminal.blank()?;
    terminal.line(&format!("  {blanked}"))?;
    if direction == Direction::EnEs {
        terminal.line(&format!("  {}", entry.en))?;
    }
    if entry.translation_status == TranslationStatus::Draft {
        terminal.line("  Translation status: draft, awaiting review")?;
    }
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
        terminal.line(&format!("Reference: {secret}"))?;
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
fn word_spans(text: &str) -> impl Iterator<Item = ((usize, usize), &str)> {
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

fn matching(
    entry: &Entry,
    entries: &[Entry],
    date: &str,
    terminal: &mut Terminal,
) -> Result<Option<Outcome>> {
    let pairs = matching_pairs(entry, entries, date);
    if pairs.len() < 2 {
        terminal
            .line("Not enough distinct entries for a matching game. Starting a read activity.")?;
        terminal.blank()?;
        return Ok(read(entry, terminal)?.then_some(Outcome::Done));
    }

    terminal.heading("Daily Spanish Empareja")?;
    terminal.blank()?;
    for (index, (spanish, _)) in pairs.iter().enumerate() {
        terminal.line(&format!("  {}. {spanish}", index + 1))?;
    }
    terminal.blank()?;
    let order = shuffled_order(pairs.len(), date);
    for (position, pair) in order.iter().enumerate() {
        terminal.line(&format!("  {}. {}", position + 1, pairs[*pair].1))?;
    }
    terminal.blank()?;

    let mut matched = vec![false; pairs.len()];
    let mut mistakes = 0;
    for index in 0..pairs.len() {
        terminal.line(&format!("Spanish {}: {}", index + 1, pairs[index].0))?;
        loop {
            let Some(answer) = terminal.prompt("Match with English number (q to quit):")? else {
                return Ok(None);
            };
            terminal.blank()?;
            let Ok(number) = answer.parse::<usize>() else {
                terminal.line(&format!("Enter a number from 1 to {}.", pairs.len()))?;
                continue;
            };
            if !(1..=pairs.len()).contains(&number) {
                terminal.line(&format!("Enter a number from 1 to {}.", pairs.len()))?;
                continue;
            }
            let chosen = order[number - 1];
            if matched[chosen] {
                terminal.line("That translation is already matched. Choose another.")?;
                continue;
            }
            if chosen == index {
                matched[index] = true;
                terminal.line("Match!")?;
                break;
            }
            mistakes += 1;
            terminal.line("Not a match. Try again.")?;
        }
    }
    let noun = if mistakes == 1 { "mistake" } else { "mistakes" };
    terminal.line(&format!("All pairs matched. {mistakes} {noun}."))?;
    Ok(Some(if mistakes == 0 {
        Outcome::Correct
    } else {
        Outcome::Incorrect
    }))
}

/// Up to four pairs, starting with the daily entry and then distinct entries.
fn matching_pairs(entry: &Entry, entries: &[Entry], date: &str) -> Vec<(String, String)> {
    let start = id::fnv1a(date) as usize % entries.len();
    let ordered = std::iter::once(entry)
        .chain((0..entries.len()).map(|offset| &entries[(start + offset) % entries.len()]));
    let mut seen = HashSet::new();
    let mut pairs = Vec::new();
    for candidate in ordered {
        if seen.insert(translation_key(&candidate.en)) {
            pairs.push((candidate.es.clone(), candidate.en.clone()));
            if pairs.len() == 4 {
                break;
            }
        }
    }
    pairs
}

/// A deterministic permutation of `0..len` for the English column.
fn shuffled_order(len: usize, seed: &str) -> Vec<usize> {
    let mut order: Vec<usize> = (0..len).collect();
    order.sort_by_key(|index| id::fnv1a(&format!("{seed}:{index}")));
    if len > 1
        && order
            .iter()
            .enumerate()
            .all(|(index, value)| index == *value)
    {
        order.rotate_left(1);
    }
    order
}

fn order(entry: &Entry, date: &str, terminal: &mut Terminal) -> Result<Option<Outcome>> {
    let tokens: Vec<&str> = word_spans(&entry.es).map(|(_, word)| word).collect();
    if tokens.len() < 2 {
        terminal.line("This entry is too short to reorder. Starting a read activity.")?;
        terminal.blank()?;
        return Ok(read(entry, terminal)?.then_some(Outcome::Done));
    }
    let shuffled = shuffled_order(tokens.len(), &format!("{date}:{}", entry.id));

    terminal.heading("Daily Spanish Ordena")?;
    terminal.blank()?;
    terminal.line("Put the words back in order.")?;
    terminal.blank()?;
    for (position, index) in shuffled.iter().enumerate() {
        terminal.line(&format!("  {}. {}", position + 1, tokens[*index]))?;
    }
    if entry.translation_status == TranslationStatus::Draft {
        terminal.line("  Translation status: draft, awaiting review")?;
    }
    terminal.blank()?;

    loop {
        let Some(answer) = terminal.prompt("Enter the word numbers in order (q to quit):")? else {
            return Ok(None);
        };
        terminal.blank()?;
        let Some(selection) = parse_order(&answer, tokens.len()) else {
            terminal.line(&format!(
                "Enter each number from 1 to {} exactly once.",
                tokens.len()
            ))?;
            continue;
        };
        let chosen: Vec<String> = selection
            .iter()
            .map(|position| search::fold(tokens[shuffled[*position]]))
            .collect();
        let expected: Vec<String> = tokens.iter().map(|token| search::fold(token)).collect();
        let matched = chosen == expected;
        if matched {
            terminal.line("Your order matches the reference.")?;
        } else {
            terminal.line("Your order differs from the reference.")?;
        }
        terminal.line(&format!("Reference: {}", entry.es))?;
        return Ok(Some(if matched {
            Outcome::Correct
        } else {
            Outcome::Incorrect
        }));
    }
}

/// Parse a complete permutation of 1..=len into zero-based positions.
fn parse_order(answer: &str, len: usize) -> Option<Vec<usize>> {
    let numbers: Vec<usize> = answer
        .split_whitespace()
        .map(|part| {
            part.parse::<usize>()
                .ok()
                .filter(|number| (1..=len).contains(number))
                .map(|number| number - 1)
        })
        .collect::<Option<_>>()?;
    if numbers.len() != len {
        return None;
    }
    let unique: HashSet<&usize> = numbers.iter().collect();
    (unique.len() == len).then_some(numbers)
}

const GUESS_LIMIT: u32 = 6;

fn guess(entry: &Entry, terminal: &mut Terminal) -> Result<Option<Outcome>> {
    let Some(featured) = entry
        .vocabulary
        .first()
        .filter(|item| !item.term.trim().is_empty() && !item.meaning.trim().is_empty())
    else {
        terminal.line("This entry has no usable featured vocabulary. Starting a read activity.")?;
        terminal.blank()?;
        return Ok(read(entry, terminal)?.then_some(Outcome::Done));
    };
    let word = featured.term.as_str();
    let letters: Vec<char> = word.chars().collect();
    if !letters.iter().any(|letter| letter.is_alphabetic()) {
        terminal.line("This term has no letters to guess. Starting a read activity.")?;
        terminal.blank()?;
        return Ok(read(entry, terminal)?.then_some(Outcome::Done));
    }

    let mut revealed = vec![false; letters.len()];
    let mut guessed: HashSet<String> = HashSet::new();
    let mut mistakes = 0;

    terminal.heading("Daily Spanish Adivina")?;
    terminal.blank()?;
    terminal.line(&format!("  Clue: {}", featured.meaning))?;
    terminal.blank()?;

    loop {
        let display: String = letters
            .iter()
            .enumerate()
            .map(|(index, letter)| {
                if !letter.is_alphabetic() || revealed[index] {
                    *letter
                } else {
                    '_'
                }
            })
            .collect();
        terminal.line(&format!("  {display}   mistakes {mistakes}/{GUESS_LIMIT}"))?;

        if complete(&letters, &revealed) {
            terminal.line(&format!("You guessed it: {word}"))?;
            return Ok(Some(if mistakes == 0 {
                Outcome::Correct
            } else {
                Outcome::Incorrect
            }));
        }
        if mistakes >= GUESS_LIMIT {
            terminal.line("Out of attempts.")?;
            terminal.line(&format!("Reference: {word}"))?;
            return Ok(Some(Outcome::Incorrect));
        }

        let Some(answer) = terminal.prompt("Guess a letter or the word (q to quit):")? else {
            return Ok(None);
        };
        terminal.blank()?;
        if answer.is_empty() {
            continue;
        }
        if answer.chars().count() > 1 {
            if search::same_words(&answer, word) {
                revealed.fill(true);
                continue;
            }
            mistakes += 1;
            terminal.line("Not the word.")?;
            continue;
        }

        let character = answer.chars().next().expect("one character");
        if !character.is_alphabetic() {
            terminal.line("Enter a letter.")?;
            continue;
        }
        let key = search::fold(&character.to_string());
        if !guessed.insert(key.clone()) {
            terminal.line("Already guessed.")?;
            continue;
        }
        let mut hit = false;
        for (index, letter) in letters.iter().enumerate() {
            if search::fold(&letter.to_string()) == key {
                revealed[index] = true;
                hit = true;
            }
        }
        if hit {
            terminal.line("Good guess.")?;
        } else {
            mistakes += 1;
            terminal.line("Not in the word.")?;
        }
    }
}

fn complete(letters: &[char], revealed: &[bool]) -> bool {
    letters
        .iter()
        .zip(revealed)
        .all(|(letter, revealed)| !letter.is_alphabetic() || *revealed)
}

fn recall(
    entry: &Entry,
    date: &str,
    direction: Direction,
    terminal: &mut Terminal,
) -> Result<Option<Outcome>> {
    let direction = resolve_direction(direction, date, entry);
    let (shown, prompt, reference) = match direction {
        Direction::EsEn => (
            entry.es.as_str(),
            "Write the English translation (q to quit):",
            entry.en.as_str(),
        ),
        Direction::EnEs => (
            entry.en.as_str(),
            "Write the Spanish entry (q to quit):",
            entry.es.as_str(),
        ),
        Direction::Mixed => unreachable!("direction is resolved"),
    };

    terminal.heading("Daily Spanish recall")?;
    terminal.blank()?;
    terminal.line(&format!("  {shown}"))?;
    if entry.translation_status == TranslationStatus::Draft {
        terminal.line("  Translation status: draft, awaiting review")?;
    }
    terminal.blank()?;

    let Some(answer) = nonblank_answer(terminal, prompt)? else {
        return Ok(None);
    };
    let matches = search::same_words(&answer, reference);
    let feedback = if matches {
        "Your answer matches the reference."
    } else {
        "Your answer differs from the reference. Other wording may also be valid."
    };
    terminal.line(feedback)?;
    terminal.line(&format!("Reference: {reference}"))?;
    Ok(Some(if matches {
        Outcome::Correct
    } else {
        Outcome::Incorrect
    }))
}

fn vocabulary(entry: &Entry, terminal: &mut Terminal) -> Result<bool> {
    let Some(featured) = entry
        .vocabulary
        .first()
        .filter(|item| !item.term.trim().is_empty() && !item.meaning.trim().is_empty())
    else {
        terminal.line("This entry has no usable featured vocabulary. Starting a read activity.")?;
        terminal.blank()?;
        return read(entry, terminal);
    };

    terminal.heading("Daily Spanish vocabulary")?;
    terminal.blank()?;
    terminal.line(&format!("  {}", entry.es))?;
    terminal.line(&format!("  Featured term: {}", featured.term))?;
    if entry.translation_status == TranslationStatus::Draft {
        terminal.line("  Translation status: draft, awaiting review")?;
    }
    terminal.blank()?;

    if nonblank_answer(terminal, "What does the term mean in English? (q to quit):")?.is_none() {
        return Ok(false);
    }
    terminal.line(&format!("Reference meaning: {}", featured.meaning))?;
    Ok(true)
}

fn nonblank_answer(terminal: &mut Terminal, prompt: &str) -> Result<Option<String>> {
    while let Some(answer) = terminal.prompt(prompt)? {
        terminal.blank()?;
        if !answer.is_empty() {
            return Ok(Some(answer));
        }
    }
    Ok(None)
}

fn read(entry: &Entry, terminal: &mut Terminal) -> Result<bool> {
    display::print_entry(terminal, entry, "Daily Spanish lesson")?;
    terminal.blank()?;
    while let Some(answer) = terminal.prompt("Press Enter to finish (q to quit):")? {
        terminal.blank()?;
        if answer.is_empty() {
            return Ok(true);
        }
        terminal.line("Press Enter to finish, or q to quit.")?;
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content;

    #[test]
    fn choice_shows_at_most_three_distinct_translations() {
        let mut entries: Vec<_> = content::load()
            .expect("embedded content")
            .into_iter()
            .take(5)
            .collect();
        for (entry, translation) in entries.iter_mut().zip([
            "The reference.",
            " THE   REFERENCE. ",
            "First alternative.",
            "Second alternative.",
            "Unused alternative.",
        ]) {
            entry.en = translation.to_owned();
        }
        let (mut terminal, output) = Terminal::scripted(&[]);
        assert!(
            choice(&entries[0], &entries, "2026-12-03", &mut terminal)
                .unwrap()
                .is_none()
        );
        let output = output.text();
        assert!(output.contains("The reference."));
        assert!(output.contains("First alternative."));
        assert!(output.contains("Second alternative."));
        assert!(!output.contains("THE   REFERENCE."));
        assert!(!output.contains("Unused alternative."));
        assert!(output.contains("Choose 1–3"));
        assert!(!output.contains("Reference:"));

        let number = output
            .lines()
            .find_map(|line| line.trim().strip_suffix(". The reference."))
            .expect("number of the reference option");
        let (mut terminal, output) = Terminal::scripted(&[number]);
        assert!(
            choice(&entries[0], &entries, "2026-12-03", &mut terminal)
                .unwrap()
                .is_some()
        );
        assert!(output.text().contains("Your choice matches the reference."));
        assert!(output.text().contains("Reference: The reference."));
    }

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
    fn choice_alternatives_vary_with_the_date() {
        let entries: Vec<_> = content::load()
            .expect("embedded content")
            .into_iter()
            .take(10)
            .collect();
        let entry = &entries[0];
        let alternatives: HashSet<String> = (1..=20)
            .flat_map(|day| {
                choice_options(entry, &entries, &format!("2026-12-{day:02}"))
                    .into_iter()
                    .skip(1)
                    .map(|option| option.id.clone())
                    .collect::<Vec<_>>()
            })
            .collect();
        assert!(alternatives.len() > 2, "{alternatives:?}");
        let ids = |date: &str| -> Vec<String> {
            choice_options(entry, &entries, date)
                .into_iter()
                .map(|option| option.id.clone())
                .collect()
        };
        assert_eq!(ids("2026-12-01"), ids("2026-12-01"));
    }

    #[test]
    fn matching_pairs_are_distinct_stable_and_start_with_the_entry() {
        let entries = content::load().expect("embedded content");
        let entry = &entries[5];
        let pairs = matching_pairs(entry, &entries, "2026-12-11");
        assert_eq!(pairs.len(), 4);
        assert_eq!(pairs[0].0, entry.es);
        let unique: HashSet<_> = pairs.iter().map(|(_, en)| translation_key(en)).collect();
        assert_eq!(unique.len(), pairs.len());
        assert_eq!(pairs, matching_pairs(entry, &entries, "2026-12-11"));

        let order = shuffled_order(pairs.len(), "2026-12-11");
        assert_eq!(order, shuffled_order(pairs.len(), "2026-12-11"));
        assert!(
            order
                .iter()
                .enumerate()
                .any(|(index, value)| index != *value)
        );
    }

    #[test]
    fn matching_requires_correct_pairs_and_counts_mistakes() {
        let entries = content::load().expect("embedded content");
        let entry = &entries[5];
        let pairs = matching_pairs(entry, &entries, "2026-12-11");
        let order = shuffled_order(pairs.len(), "2026-12-11");
        let number_of = |index: usize| order.iter().position(|value| *value == index).unwrap() + 1;

        let mut lines = Vec::new();
        let first = number_of(0);
        lines.push(if first == 1 { 2 } else { 1 }.to_string());
        lines.push(first.to_string());
        lines.extend((1..pairs.len()).map(|index| number_of(index).to_string()));
        let scripted: Vec<&str> = lines.iter().map(String::as_str).collect();

        let (mut terminal, output) = Terminal::scripted(&scripted);
        let outcome =
            matching(entry, &entries, "2026-12-11", &mut terminal).expect("matching game");
        assert_eq!(outcome, Some(Outcome::Incorrect));
        let output = output.text();
        assert!(output.contains("Not a match. Try again."));
        assert!(output.contains("All pairs matched. 1 mistake."));
    }

    #[test]
    fn mixed_direction_is_stable_and_concrete_directions_pass_through() {
        let entries = content::load().expect("embedded content");
        let entry = &entries[0];
        assert_eq!(
            resolve_direction(Direction::EsEn, "2026-12-11", entry),
            Direction::EsEn
        );
        assert_eq!(
            resolve_direction(Direction::EnEs, "2026-12-11", entry),
            Direction::EnEs
        );
        let mixed = resolve_direction(Direction::Mixed, "2026-12-11", entry);
        assert_ne!(mixed, Direction::Mixed);
        assert_eq!(
            mixed,
            resolve_direction(Direction::Mixed, "2026-12-11", entry)
        );
    }

    #[test]
    fn recall_in_spanish_to_english_direction_reveals_the_english_reference() {
        let mut entry = content::load().expect("embedded content").remove(0);
        entry.es = "Hola mundo.".to_owned();
        entry.en = "Hello world.".to_owned();
        let (mut terminal, output) = Terminal::scripted(&["hello WORLD"]);
        assert_eq!(
            recall(&entry, "2026-12-11", Direction::EsEn, &mut terminal).unwrap(),
            Some(Outcome::Correct)
        );
        let output = output.text();
        assert!(output.contains("Write the English translation"));
        assert!(output.contains("Reference: Hello world."));
        assert!(!output.contains("Write the Spanish entry"));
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

    #[test]
    fn guess_reveals_letters_and_accepts_accent_free_guesses() {
        let mut entry = content::load().expect("embedded content").remove(0);
        entry.vocabulary = vec![crate::content::Vocabulary {
            term: "día".to_owned(),
            meaning: "day".to_owned(),
        }];
        let (mut terminal, output) = Terminal::scripted(&["d", "i", "a"]);
        assert_eq!(
            guess(&entry, &mut terminal).expect("guess lesson"),
            Some(Outcome::Correct)
        );
        let output = output.text();
        assert!(output.contains("Clue: day"));
        assert!(output.contains("___   mistakes 0/6"));
        assert!(output.contains("You guessed it: día"));
        assert!(!output.contains("Reference:"));
    }

    #[test]
    fn guess_reveals_the_reference_after_too_many_mistakes() {
        let mut entry = content::load().expect("embedded content").remove(0);
        entry.vocabulary = vec![crate::content::Vocabulary {
            term: "casa".to_owned(),
            meaning: "house".to_owned(),
        }];
        let (mut terminal, output) = Terminal::scripted(&["b", "d", "e", "f", "g", "h"]);
        assert_eq!(
            guess(&entry, &mut terminal).expect("guess lesson"),
            Some(Outcome::Incorrect)
        );
        let output = output.text();
        assert!(output.contains("Out of attempts."));
        assert!(output.contains("Reference: casa"));
    }

    #[test]
    fn parse_order_accepts_only_complete_permutations() {
        assert_eq!(parse_order("2 1 3", 3), Some(vec![1, 0, 2]));
        assert_eq!(parse_order("1 1 3", 3), None);
        assert_eq!(parse_order("1 2", 3), None);
        assert_eq!(parse_order("1 2 4", 3), None);
        assert_eq!(parse_order("a 1 2", 3), None);
    }

    #[test]
    fn order_reprompts_on_incomplete_input_and_reveals_the_reference() {
        let mut entry = content::load().expect("embedded content").remove(0);
        entry.es = "Uno dos tres.".to_owned();
        let shuffled = shuffled_order(3, &format!("2026-12-11:{}", entry.id));
        let answer: Vec<String> = (0..3)
            .map(|original| {
                (shuffled
                    .iter()
                    .position(|index| *index == original)
                    .expect("position")
                    + 1)
                .to_string()
            })
            .collect();
        let answer = answer.join(" ");

        let (mut terminal, output) = Terminal::scripted(&["1", &answer]);
        assert_eq!(
            order(&entry, "2026-12-11", &mut terminal).expect("order lesson"),
            Some(Outcome::Correct)
        );
        let output = output.text();
        assert!(output.contains("Enter each number from 1 to 3 exactly once."));
        assert!(output.contains("Your order matches the reference."));
        assert!(output.contains("Reference: Uno dos tres."));

        let (mut terminal, output) = Terminal::scripted(&["1 2 3"]);
        assert_eq!(
            order(&entry, "2026-12-11", &mut terminal).expect("order lesson"),
            Some(Outcome::Incorrect)
        );
        assert!(
            output
                .text()
                .contains("Your order differs from the reference.")
        );
    }

    #[test]
    fn read_requires_enter_to_complete() {
        let entries = content::load().expect("embedded content");
        let (mut terminal, output) = Terminal::scripted(&["later", ""]);
        assert!(read(&entries[0], &mut terminal).expect("read lesson"));
        let output = output.text();
        assert!(output.contains(&entries[0].es));
        assert!(output.contains(&entries[0].en));
        assert!(output.contains("Translation status: draft"));
        assert_eq!(
            output.matches("Press Enter to finish (q to quit)").count(),
            2
        );
    }

    #[test]
    fn recall_reprompts_on_blank_and_matches_case_and_spacing() {
        let mut entry = content::load().expect("embedded content").remove(0);
        entry.es = "¡Buenos días!".to_owned();
        let (mut terminal, output) = Terminal::scripted(&["  ", "buenos DIAS"]);
        assert!(
            recall(&entry, "2026-12-11", Direction::EnEs, &mut terminal)
                .expect("recall lesson")
                .is_some()
        );
        let output = output.text();
        let (prompt, reference) = output.split_once("Reference: ").expect("reference reveal");
        assert_eq!(prompt.matches("Write the Spanish entry").count(), 2);
        assert!(prompt.contains("Your answer matches the reference."));
        assert!(!prompt.contains(&entry.es));
        assert_eq!(reference.trim_end(), entry.es);
    }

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
