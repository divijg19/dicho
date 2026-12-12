# dicho

A Spanish language companion for your terminal.

`dicho` is a local-first, offline-capable command-line tool whose purpose is to make Spanish a recurring part of everyday computing. It combines curated expressions and literature, a personal vocabulary collection, learning history, linguistic analysis, and personalised content discovery.

> Status: v0.5.21. Daily lessons support eight modes, a configurable direction, and personal decks, and `dicho --help` shows how to get started. Translations are drafts awaiting review.

## Principles

- The daily Spanish experience comes first. It is the reason the project exists.
- Core functionality is local and offline, with no network and no account required.
- Rust is the application language. The CLI must work with Python and Mojo absent.
- Python prepares data and analysis offline, never as a runtime dependency.
- Mojo work stays isolated from the core application.
- The project remains small enough to maintain as a personal learning tool.

## Quick start

```sh
cargo run                                                            # today's lesson, then rotating encounters
cargo run -- daily                                                   # today's entry without a prompt
cargo run -- random                                                  # a random entry
cargo test                                                           # Rust tests
uv run --project python python -m unittest discover -s python/tests  # Python tests
uv run --project python python -m dicho_data validate                 # corpus validation
uv run --project python python -m dicho_data regenerate               # regenerate derived data
uv run --project python python -m dicho_data stats                    # corpus statistics
```

When stdin and stdout are terminals, `dicho` opens today's lesson. A new lesson mixes a read activity, a recognition game (choice or vocabulary), and a recall activity, showing progress such as `Activity 2/3`. Use `--mode` for one focused activity instead. In read mode it shows one Spanish entry, its English translation, and featured vocabulary. Press Enter to finish an activity or type `q` to leave the lesson. An interrupted lesson resumes at the next activity, and activities missed in the main pass are replayed once under `Repaso`, using a different game where one fits. `dicho lesson --status` also shows the consecutive-day streak. After completion, bare `dicho` shows rotating encounters that avoid the last ten seen items. Progress is tracked locally in `lessons.json` under the data directory, per UTC date and content source. `dicho lesson` runs the lesson explicitly and accepts piped input.

Start in recall mode with `dicho lesson --mode recall`. Read the English prompt, write the Spanish entry, and compare your answer with the reference. The comparison ignores case, accents, punctuation, and spacing; different wording can still be valid. Read is the default for a new lesson. Bare `dicho` in a terminal and `dicho lesson` both restart unfinished lessons in their saved mode. Choose a mode before starting; it cannot be changed while that lesson is in progress.

Start with `dicho lesson --mode vocabulary` to see the featured term in its Spanish entry and try its English meaning. The curated gloss is revealed after your answer. The lesson leaves your personal vocabulary unchanged.

Start with `dicho lesson --mode choice` to choose the English translation of the Spanish entry. Pick a number to see the reference and finish the lesson. Option order stays the same when restarting with unchanged content. If the collection has no distinct alternative, the lesson falls back to read mode.

In recall and cloze, type `?` for a hint. Accent-only differences are pointed out, near misses get a spelling note, and hinted answers are counted in the closing summary.

Start with `dicho lesson --mode guess` to reveal a hidden featured word letter by letter, with its English meaning as the clue. Enter a letter or the whole word; six wrong guesses end the round.

Start with `dicho lesson --mode order` to rebuild a Spanish sentence from its shuffled words. Enter the displayed word numbers in the order you choose; incomplete sequences reprompt, and the reference is revealed at the end.

Start with `dicho lesson --mode matching` to match Spanish entries with shuffled English translations. Each round uses up to four distinct pairs, starting with today's entry, and tracks mistakes.

Start with `dicho lesson --mode cloze` to see a Spanish sentence with the featured word hidden and its English translation as context. Type the missing word; answers ignore case, accents, and spacing. Use `?` for progressive hints.

Check today's state with `dicho lesson --status`; it reports not started, in progress with the saved mode, or complete without changing anything, including which activities are done, next, or pending. To abandon an unfinished lesson and choose a different mode, run `dicho lesson --restart --mode <mode>`.

Try a lesson without affecting today's progress with `dicho lesson --practice [--mode <mode>]`. Practice never completes, rotates, or records the daily lesson. Set `lesson_mode` in the config file to choose the default mode for new lessons; an explicit `--mode` wins, and an unfinished lesson keeps its saved mode.

Choose where a new lesson draws from with `--entry <id>` or `--from saved|vocab`. An unfinished lesson takes precedence; combine the deck with `--restart` to start over. Empty decks explain how to fill them. `--direction es-en|en-es|mixed` changes the prompt language for recall and cloze: `es-en` shows Spanish and asks for English, `en-es` shows English and asks for Spanish, and `mixed` alternates by UTC date and entry. `--theme daily|words|writing|reading` chooses the activity mix for a new session; `--mode` focuses a single activity instead.

With redirected input or output, bare `dicho` runs without a prompt: the first encounter on a UTC date shows the deterministic daily entry, and later encounters rotate. The daily entry changes at 00:00 UTC. Provenance such as source, licence, and tags appears in `show` and structured views. The config file at `~/.config/dicho/config.json` can set `color` to `auto`, `always`, or `never`, and can set a default `source` path. `DICHO_CONFIG_DIR` and `XDG_CONFIG_HOME` override the config location. In `auto`, redirected output is plain. `NO_COLOR` and `TERM=dumb` always disable styling.

## Commands

Use `dicho --help` for examples and `dicho <command> --help` for command options.

### Daily use

| Command | Description |
| --- | --- |
| `dicho` | Start today's lesson in a terminal, then show rotating encounters after completion |
| `dicho lesson [--mode read\|recall\|vocabulary\|choice\|cloze\|matching\|order\|guess]` | Start a lesson in the chosen mode or restart it in the saved mode |
| `dicho lesson --status` | Show today's lesson state without changing it |
| `dicho lesson --restart [--mode <mode>]` | Discard today's lesson and start again |
| `dicho lesson --practice [--mode <mode>]` | Try a lesson without affecting today's progress |
| `dicho daily` | Show today's entry without a prompt |
| `dicho random` | Show a random entry other than today's when another is available |

`dicho repeat` is an alias for `dicho daily`.

### Discovery

| Command | Description |
| --- | --- |
| `dicho browse` | List all entries in compact form |
| `dicho show <id>` | Show one entry in full |
| `dicho categories` | List categories with counts |
| `dicho tags` | List tags with counts |
| `dicho search <terms>` | Search text, translation, tags, source, and vocabulary |

### Saved entries and history

| Command | Description |
| --- | --- |
| `dicho save <id>` | Save an entry for later |
| `dicho unsave <id>` | Remove an entry from saved items |
| `dicho saved` | List saved entries |
| `dicho history` | Show recent learning events |
| `dicho config` | Show resolved config and data paths and current settings |

### Personal vocabulary

| Command | Description |
| --- | --- |
| `dicho vocab add <term> --meaning <text>` | Add a personal vocabulary item |
| `dicho vocab list` | List personal vocabulary |
| `dicho vocab search <query>` | Search personal vocabulary |
| `dicho vocab show <id>` | Show one vocabulary item |
| `dicho vocab edit <id>` | Edit a vocabulary item |
| `dicho vocab clean` | Remove stale curated entry references |
| `dicho vocab remove <id>` | Remove a vocabulary item |
| `dicho vocab save <id>` | Mark a vocabulary item as saved |
| `dicho vocab unsave <id>` | Remove the saved flag |

The `--source` flag is global and can be used with any content command. It expects a JSONL file following the curated schema. `browse` and `search` accept `--category`, `--tag`, `--min-difficulty`, and `--max-difficulty`. `history` accepts `--limit`. `vocab add` accepts `--example`, `--notes`, and repeated `--entry` flags to associate an item with curated entries. `vocab edit` accepts `--meaning`, `--example`, `--notes`, `--clear-example`, `--clear-notes`, `--add-entry`, and `--remove-entry`. `vocab list` accepts `--search`, `--saved`, and `--entry`, and prints items in term order. Saved entries, personal vocabulary, and daily rotation live in versioned local files under the XDG data directory; history is append-only. Daily rotation is tracked separately for each content source. Set `DICHO_DATA_DIR` to choose a different data location. Daily encounters are recorded once per UTC date.

Search is case insensitive and ignores Spanish accents, so `abarca` finds `abarca` in either form. Punctuation is ignored too. Matching is by whole word by default. Add `--substring` to match inside words. Vocabulary search matches inside words instead.

If a configured collection is unavailable, `history`, `unsave`, and personal vocabulary commands that don't need to look up curated entries still work. `vocab clean` and adding entry links still require the collection.

## Repository layout

| Path | Purpose |
| --- | --- |
| `src/` | Rust CLI and application logic |
| `data/raw/` | Immutable source material with provenance and licence records |
| `data/imported/` | Normalised material derived from `raw/` |
| `data/curated/` | Canonical entries, currently draft pending review |
| `data/processed/` | Derived linguistic features |
| `data/artifacts/` | Generated files consumed by the Rust application |
| `python/` | Standalone data-preparation package (`dicho-data`) |
| `experiments/mojo/` | Optional numerical experiments |
| `docs/` | Provenance policy and roadmap |
| `tests/` | Rust integration tests |

## Documentation

- [Content provenance policy](docs/CONTENT_PROVENANCE.md)
- [Roadmap](docs/ROADMAP.md)
- [Development workflow](CONTRIBUTING.md)
- [Changelog](CHANGELOG.md)

## Licence

Code is licensed under the [MIT licence](LICENSE). Content licensing and attribution are governed separately by the [content provenance policy](docs/CONTENT_PROVENANCE.md).
