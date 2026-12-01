# dicho

A Spanish language companion for your terminal.

`dicho` is a local-first, offline-capable command-line tool whose purpose is to make Spanish a recurring part of everyday computing. It combines curated expressions and literature, a personal vocabulary collection, learning history, linguistic analysis, and personalised content discovery.

> Status: v0.4.6. Command handlers and CLI integration tests are split into focused modules ahead of interactive lessons. Translations are drafts awaiting review.

## Principles

- The daily Spanish experience comes first. It is the reason the project exists.
- Core functionality is local and offline, with no network and no account required.
- Rust is the application language. The CLI must work with Python and Mojo absent.
- Python prepares data and analysis offline, never as a runtime dependency.
- Mojo work stays isolated from the core application.
- The project remains small enough to maintain as a personal learning tool.

## Quick start

```sh
cargo run                                                            # today's entry
cargo run -- random                                                  # a random entry
cargo run -- repeat                                                  # today's entry again
cargo test                                                           # Rust tests
uv run --project python python -m unittest discover -s python/tests  # Python tests
uv run --project python python -m dicho_data validate                 # corpus validation
uv run --project python python -m dicho_data regenerate               # regenerate derived data
uv run --project python python -m dicho_data stats                    # corpus statistics
```

The default command shows one Spanish entry, its English translation, its category, and a featured vocabulary item. The first call on a UTC date shows the deterministic daily entry. Later calls show a rotating entry that avoids the last ten seen items. The date is UTC, so the daily entry changes at 00:00 UTC rather than local midnight. Provenance such as source, licence, and tags appears in `show` and structured views, not in the default encounter. Headings are styled only on a real terminal. Output is plain when redirected, when `TERM` is `dumb`, or when `NO_COLOR` is set. A minimal config file at `~/.config/dicho/config.json` can set `color` to `auto`, `always`, or `never`, and can set a default `source` path. `DICHO_CONFIG_DIR` and `XDG_CONFIG_HOME` override the config location. `NO_COLOR` and dumb terminals still force plain output.

## Commands

| Command | Description |
| --- | --- |
| `dicho --source <path>` | Use a curated JSONL file instead of the embedded collection |
| `dicho` | Show today's entry, then rotating entries on later calls |
| `dicho daily` | Show today's entry |
| `dicho random` | Show a random entry, never today's entry |
| `dicho repeat` | Show today's entry again |
| `dicho browse` | List all entries in compact form |
| `dicho show <id>` | Show one entry in full |
| `dicho categories` | List categories with counts |
| `dicho tags` | List tags with counts |
| `dicho search <terms>` | Search text, translation, tags, source, and vocabulary |
| `dicho save <id>` | Save an entry for later |
| `dicho unsave <id>` | Remove an entry from saved items |
| `dicho saved` | List saved entries |
| `dicho history` | Show recent learning events |
| `dicho vocab add <term> --meaning <text>` | Add a personal vocabulary item |
| `dicho vocab list` | List personal vocabulary |
| `dicho vocab search <query>` | Search personal vocabulary |
| `dicho vocab show <id>` | Show one vocabulary item |
| `dicho vocab edit <id>` | Edit a vocabulary item |
| `dicho vocab clean` | Remove stale curated entry references |
| `dicho vocab remove <id>` | Remove a vocabulary item |
| `dicho vocab save <id>` | Mark a vocabulary item as saved |
| `dicho vocab unsave <id>` | Remove the saved flag |

The `--source` flag is global and can be used with any content command. It expects a JSONL file following the curated schema. `browse` and `search` accept `--category`, `--tag`, `--min-difficulty`, and `--max-difficulty`. `history` accepts `--limit`. `vocab add` accepts `--example`, `--notes`, and repeated `--entry` flags to associate an item with curated entries. `vocab edit` accepts `--meaning`, `--example`, `--notes`, `--clear-example`, `--clear-notes`, `--add-entry`, and `--remove-entry`. `vocab list` accepts `--search`, `--saved`, and `--entry`, and prints items in term order. Saved entries, personal vocabulary, and daily rotation live in versioned local files under the XDG data directory; history is append-only. Set `DICHO_DATA_DIR` to choose a different data location. Daily encounters are recorded once per UTC date.

Search is case insensitive and ignores Spanish accents, so `abarca` finds `abarca` in either form. Punctuation is ignored too. Matching is by whole word by default. Add `--substring` to match inside words. Vocabulary search matches inside words instead.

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
