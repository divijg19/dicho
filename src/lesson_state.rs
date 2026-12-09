use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};

use crate::content::Entry;
use crate::storage::{load_versioned, save_versioned};

const STATE_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum LessonMode {
    #[default]
    Read,
    Recall,
    Vocabulary,
    Choice,
}

impl LessonMode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Recall => "recall",
            Self::Vocabulary => "vocabulary",
            Self::Choice => "choice",
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Lesson {
    pub entry_id: String,
    pub mode: LessonMode,
    pub completed: bool,
}

#[derive(Default, Serialize, Deserialize)]
struct LessonState {
    // Date, then source. A lesson finishing after midnight updates its start date.
    days: BTreeMap<String, BTreeMap<String, Lesson>>,
}

pub struct LessonStore {
    path: PathBuf,
    date: String,
    source: String,
}

impl LessonStore {
    pub fn new(data_dir: &Path, date: String, source: Option<&Path>) -> Result<Self> {
        let source = match source {
            None => "embedded".to_owned(),
            Some(path) => {
                let canonical = path
                    .canonicalize()
                    .with_context(|| format!("cannot resolve content source {}", path.display()))?;
                // Encode the full path so non-UTF-8 paths also have distinct keys.
                canonical
                    .as_os_str()
                    .as_encoded_bytes()
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect()
            }
        };
        Ok(Self {
            path: data_dir.join("lessons.json"),
            date,
            source,
        })
    }

    pub fn start<'a>(
        &self,
        entries: &'a [Entry],
        requested_mode: Option<LessonMode>,
        default_mode: LessonMode,
    ) -> Result<(Lesson, &'a Entry)> {
        let _lock = self.lock()?;
        let mut state: LessonState = load_versioned(&self.path, STATE_VERSION)?;
        let saved = state
            .days
            .get(&self.date)
            .and_then(|lessons| lessons.get(&self.source))
            .cloned();
        if let Some(lesson) = &saved {
            if !lesson.completed
                && let Some(requested) = requested_mode
                && requested != lesson.mode
            {
                bail!(
                    "Today's lesson is already in {} mode. Run 'dicho lesson --restart --mode {}' to change it.",
                    lesson.mode.name(),
                    requested.name()
                );
            }
            if let Some(entry) = entries.iter().find(|entry| entry.id == lesson.entry_id) {
                return Ok((lesson.clone(), entry));
            }
        }

        let mode = requested_mode
            .or(saved.map(|lesson| lesson.mode))
            .unwrap_or(default_mode);
        self.begin(&mut state, entries, mode)
    }

    /// Report today's lesson without creating or changing it.
    pub fn status(&self) -> Result<Option<Lesson>> {
        let state: LessonState = load_versioned(&self.path, STATE_VERSION)?;
        Ok(state
            .days
            .get(&self.date)
            .and_then(|lessons| lessons.get(&self.source))
            .cloned())
    }

    /// Discard today's lesson and start a new one.
    pub fn restart<'a>(
        &self,
        entries: &'a [Entry],
        requested_mode: Option<LessonMode>,
        default_mode: LessonMode,
    ) -> Result<(Lesson, &'a Entry)> {
        let _lock = self.lock()?;
        let mut state: LessonState = load_versioned(&self.path, STATE_VERSION)?;
        if let Some(lessons) = state.days.get_mut(&self.date) {
            lessons.remove(&self.source);
        }
        self.begin(&mut state, entries, requested_mode.unwrap_or(default_mode))
    }

    fn begin<'a>(
        &self,
        state: &mut LessonState,
        entries: &'a [Entry],
        mode: LessonMode,
    ) -> Result<(Lesson, &'a Entry)> {
        let entry = crate::daily::daily(entries, &self.date);
        let lesson = Lesson {
            entry_id: entry.id.clone(),
            mode,
            completed: false,
        };
        state
            .days
            .entry(self.date.clone())
            .or_default()
            .insert(self.source.clone(), lesson.clone());
        save_versioned(&self.path, STATE_VERSION, state)?;
        Ok((lesson, entry))
    }

    pub fn complete(&self, started: &Lesson) -> Result<()> {
        let _lock = self.lock()?;
        let mut state: LessonState = load_versioned(&self.path, STATE_VERSION)?;
        let lesson = state
            .days
            .get_mut(&self.date)
            .and_then(|lessons| lessons.get_mut(&self.source))
            .context("the daily lesson no longer exists")?;
        if lesson.entry_id != started.entry_id || lesson.mode != started.mode {
            bail!("the daily lesson changed; start it again");
        }
        if !lesson.completed {
            lesson.completed = true;
            save_versioned(&self.path, STATE_VERSION, &state)?;
        }
        Ok(())
    }

    fn lock(&self) -> Result<File> {
        let path = self.path.with_extension("lock");
        fs::create_dir_all(path.parent().context("lesson state path has no parent")?)?;
        let file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .with_context(|| format!("cannot open {}", path.display()))?;
        // Lock a separate file so atomic replacement of the state keeps the lock valid.
        file.lock()
            .with_context(|| format!("cannot lock {}", path.display()))?;
        Ok(file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content;

    #[test]
    fn status_reports_without_writing_and_restart_replaces_the_lesson() {
        let dir = std::env::temp_dir().join(format!("dicho-lesson-restart-{}", std::process::id()));
        let entries = content::load().expect("embedded content");
        let store = LessonStore::new(&dir, "2026-12-01".to_owned(), None).unwrap();

        assert!(store.status().unwrap().is_none());
        assert!(!dir.join("lessons.json").exists());

        let (first, _) = store
            .start(&entries, Some(LessonMode::Recall), LessonMode::Read)
            .unwrap();
        assert!(!store.status().unwrap().unwrap().completed);
        store.complete(&first).unwrap();
        assert!(store.status().unwrap().unwrap().completed);

        let (second, _) = store
            .restart(&entries, Some(LessonMode::Choice), LessonMode::Read)
            .unwrap();
        assert_eq!(second.mode, LessonMode::Choice);
        assert!(!second.completed);
        assert_eq!(store.status().unwrap().unwrap().mode, LessonMode::Choice);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn version_one_read_lesson_preserves_mode_and_completion() {
        let dir = std::env::temp_dir().join(format!("dicho-lesson-legacy-{}", std::process::id()));
        let entries = content::load().expect("embedded content");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("lessons.json"),
            serde_json::json!({
                "version": 1,
                "days": {"2026-12-01": {"embedded": {
                    "entry_id": entries[0].id, "mode": "read", "completed": true
                }}}
            })
            .to_string(),
        )
        .unwrap();
        let store = LessonStore::new(&dir, "2026-12-01".to_owned(), None).unwrap();
        let (lesson, entry) = store
            .start(&entries, Some(LessonMode::Recall), LessonMode::Read)
            .unwrap();
        assert_eq!(entry.id, entries[0].id);
        assert_eq!(lesson.mode, LessonMode::Read);
        assert!(lesson.completed);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn default_mode_applies_only_to_new_lessons() {
        let dir = std::env::temp_dir().join(format!("dicho-lesson-default-{}", std::process::id()));
        let entries = content::load().expect("embedded content");
        let store = LessonStore::new(&dir, "2026-12-01".to_owned(), None).unwrap();

        let (lesson, _) = store.start(&entries, None, LessonMode::Choice).unwrap();
        assert_eq!(lesson.mode, LessonMode::Choice);
        let (saved, _) = store.start(&entries, None, LessonMode::Recall).unwrap();
        assert_eq!(saved.mode, LessonMode::Choice);
        let (explicit, _) = store
            .restart(&entries, Some(LessonMode::Vocabulary), LessonMode::Read)
            .unwrap();
        assert_eq!(explicit.mode, LessonMode::Vocabulary);
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn completion_after_midnight_applies_only_to_the_start_date() {
        let dir =
            std::env::temp_dir().join(format!("dicho-lesson-rollover-{}", std::process::id()));
        let entries = content::load().expect("embedded content");
        let first = LessonStore::new(&dir, "2026-12-01".to_owned(), None).unwrap();
        let next = LessonStore::new(&dir, "2026-12-02".to_owned(), None).unwrap();

        let (started, _) = first.start(&entries, None, LessonMode::Read).unwrap();
        next.start(&entries, None, LessonMode::Read).unwrap();
        first.complete(&started).unwrap();
        first.complete(&started).unwrap();

        assert!(
            first
                .start(&entries, None, LessonMode::Read)
                .unwrap()
                .0
                .completed
        );
        assert!(
            !next
                .start(&entries, None, LessonMode::Read)
                .unwrap()
                .0
                .completed
        );
        fs::remove_dir_all(dir).ok();
    }
}
