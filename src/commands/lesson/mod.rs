use std::{collections::HashSet, path::Path};

use anyhow::{Result, bail};

use crate::cli::Direction;
#[cfg(test)]
use crate::content;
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

mod choice;
mod cloze;
mod guess;
mod matching;
mod order;
mod read;
mod recall;
mod vocabulary;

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
        show_activity(index, plan.len(), terminal)?;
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
        show_activity(index, plan.len(), terminal)?;
        if play(*activity, entry, entries, pool, date, direction, terminal)?.is_none() {
            return Ok(index);
        }
        terminal.blank()?;
    }
    Ok(plan.len())
}

fn begin_activity(terminal: &mut Terminal, heading: &str) -> Result<()> {
    terminal.heading(heading)?;
    terminal.blank()
}

fn draft_notice(terminal: &mut Terminal, entry: &Entry) -> Result<()> {
    if entry.translation_status == TranslationStatus::Draft {
        terminal.line("  Translation status: draft, awaiting review")?;
    }
    Ok(())
}

fn reveal(terminal: &mut Terminal, reference: &str) -> Result<()> {
    terminal.line(&format!("Reference: {reference}"))
}

/// Explain why an activity cannot run, then fall back to reading the entry.
fn read_fallback(entry: &Entry, terminal: &mut Terminal, reason: &str) -> Result<bool> {
    terminal.line(reason)?;
    terminal.blank()?;
    read::read(entry, terminal)
}

fn show_activity(index: usize, total: usize, terminal: &mut Terminal) -> Result<()> {
    if total > 1 {
        terminal.line(&format!("Activity {}/{}", index + 1, total))?;
        terminal.blank()?;
    }
    Ok(())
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
        LessonMode::Read => Ok(read::read(entry, terminal)?.then_some(Outcome::Done)),
        LessonMode::Recall => recall::recall(entry, date, direction, terminal),
        LessonMode::Vocabulary => {
            Ok(vocabulary::vocabulary(entry, terminal)?.then_some(Outcome::Done))
        }
        LessonMode::Choice => choice::choice(entry, entries, date, terminal),
        LessonMode::Cloze => cloze::cloze(entry, date, direction, terminal),
        LessonMode::Matching => matching::matching(entry, pool, date, terminal),
        LessonMode::Order => order::order(entry, date, terminal),
        LessonMode::Guess => guess::guess(entry, terminal),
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

fn nonblank_answer(terminal: &mut Terminal, prompt: &str) -> Result<Option<String>> {
    while let Some(answer) = terminal.prompt(prompt)? {
        terminal.blank()?;
        if !answer.is_empty() {
            return Ok(Some(answer));
        }
    }
    Ok(None)
}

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
