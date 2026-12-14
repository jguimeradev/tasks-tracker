# How Tasks Tracker is built

Last updated: 2026-12-14

## Overview and tech stack

Tasks Tracker is a single-binary command-line app, written in Rust, that tracks projects and the tasks inside them. It installs as `tasks`, keeps everything in one local JSON file, and round-trips its data through Markdown for import and export.

The codebase is about 1,900 lines across five source files, with no server, no database engine and no async runtime.

| Crate | Version | Used for |
| --- | --- | --- |
| [`clap`](https://docs.rs/clap/4.6/clap/) (derive, env) | 4.6 | Command-line parsing, subcommands, aliases, `TASKS_COLUMNS` env default |
| [`serde`](https://serde.rs/) + [`serde_json`](https://docs.rs/serde_json/1/serde_json/) | 1.0 | Reading and writing the JSON database |
| [`chrono`](https://docs.rs/chrono/0.4/chrono/) (serde) | 0.4 | Timestamps (`createdAt`, `updatedAt`) and due dates |
| [`anyhow`](https://docs.rs/anyhow/1/anyhow/) | 1.0 | Error handling with context messages |
| [`dirs`](https://docs.rs/dirs/7/dirs/) | 7.0 | Locating the user data directory for the default db path |
| [`libc`](https://docs.rs/libc/0.2/libc/) | 0.2 | Restoring the default `SIGPIPE` handler so `tasks ls \| head` exits quietly |

The package uses Rust edition 2024 and is at version 0.1.0.

Docs: [Rust 2024 edition guide](https://doc.rust-lang.org/edition-guide/rust-2024/index.html) · [Cargo book](https://doc.rust-lang.org/cargo/) · [SIGPIPE in signal(7)](https://man7.org/linux/man-pages/man7/signal.7.html)

## Project structure

The code is split by concern into five modules under `src/`, plus docs and examples at the root.

| File | Lines | Responsibility |
| --- | --- | --- |
| `src/main.rs` | 621 | CLI definition (`clap` derive), command dispatch, `tasks ls` filtering, sorting and column rendering, import orchestration |
| `src/markdown.rs` | 619 | Markdown parser (task format and section mode) and exporter |
| `src/style.rs` | 359 | Terminal output: ANSI colours, `NO_COLOR` and TTY detection, tables, panels, inline Markdown rendering |
| `src/store.rs` | 170 | `Db` struct, JSON load and atomic save, project and task CRUD, default db path |
| `src/model.rs` | 113 | `Project`, `Task`, `Status`, `Priority` types, enum aliases, date parsing |
| `README.md` | - | Install, task fields and command reference |
| `cheatsheet.md` | - | Quick command reference |
| `example.md` | - | Sample Markdown file in the import format |
| `Cargo.toml` | - | Package manifest and dependencies |

Docs: [Rust modules (The Rust Book, ch. 7)](https://doc.rust-lang.org/book/ch07-02-defining-modules-to-control-scope-and-privacy.html)

## Architecture

Each `tasks` run is one short process: parse the arguments, load the whole db, run one command, save if anything changed, and exit.

```mermaid
flowchart TD
    user["You run a tasks command"] --> main
    main["<b>main.rs: CLI and dispatch</b><br/>clap parses arguments into Cmd and ProjectCmd, then a match runs one command<br/>Each command returns a changed flag; the db is saved only when it is true"]
    main --> md["<b>markdown.rs</b><br/>Parses a plan into tasks<br/>Writes the same format back"]
    main --> store["<b>store.rs</b><br/>Db: project and task CRUD<br/>Atomic save: temp + rename"]
    main --> style["<b>style.rs</b><br/>Colours, tables, panels<br/>Plain text when piped"]
    md <-- "import / export" --> plan["Markdown plan file"]
    store <-- "load / save" --> db[("db.json")]
    style -- print --> out["Terminal output"]
    model["<b>model.rs: Project, Task, Status, Priority</b><br/>Shared types, enum aliases and date parsing, used by every module"]
    plan ~~~ model
    db ~~~ model
    out ~~~ model
    classDef accent stroke-width:2px;
    class store accent;
```

`main.rs` is the only module that knows about commands; the other modules are libraries it calls, and all of them share the types in `model.rs`.

1. `Cli::parse()` reads the arguments and `style::init` decides whether output is coloured.
2. `Db::load` reads `db.json`, or starts empty if the file does not exist yet.
3. A `match` on the command mutates the `Db` in memory and prints through `style.rs`.
4. If the command reported a change, `Db::save` writes the file atomically.
5. Any error bubbles up through `anyhow` to `main`, which prints it and exits with status 1.

Docs: [clap derive tutorial](https://docs.rs/clap/4.6/clap/_derive/index.html) · [anyhow](https://docs.rs/anyhow/1/anyhow/)

## Key features and how they work

### Command-line interface

All commands are declared as `clap` derive structs in `src/main.rs` (`Cli`, `Cmd`, `ProjectCmd`). Short aliases (`p`, `a`, `ls`) are `#[command(alias)]` attributes, and status and priority values accept synonyms such as `wip`, `doing` or `critical` through `#[value(alias)]` on the enums. Projects are resolved by numeric id first, then by case-insensitive name; `add` and `edit -p` create a missing project on the fly.

Docs: [clap derive reference](https://docs.rs/clap/4.6/clap/_derive/index.html) · [`ValueEnum`](https://docs.rs/clap/4.6/clap/trait.ValueEnum.html)

### Listing and columns

`tasks ls` filters by project, status and minimum priority, and hides `done` and `cancelled` unless `--all` or `--status` is given. It sorts by priority (highest first), then due date (soonest first, none last), then id.

Columns are a `Column` enum (`id`, `pri`, `stat`, `due`, `proj`, `name`, `desc`) chosen with `-c` or the `TASKS_COLUMNS` env var, default `id,pri,stat,due,proj,name`. Each column has a width cap; the last column takes the rest of the terminal width. Due dates drop the year when it is the current one and get a `!` when overdue.

Docs: [clap derive: `env` and `value_delimiter` arguments](https://docs.rs/clap/4.6/clap/_derive/index.html) · [`NaiveDate`](https://docs.rs/chrono/0.4/chrono/naive/struct.NaiveDate.html)

### Descriptions

Tasks and projects carry multi-line descriptions. `tasks show` and `tasks project show` print them in a `bat`-style panel with a line-number gutter, highlighting inline Markdown (`code` spans, **bold**, fenced blocks). The `desc` column of `tasks ls` shows only the first line.

Docs: [CommonMark spec](https://spec.commonmark.org/)

### Terminal styling

`src/style.rs` decides once, at startup, whether output is styled: `--color auto` turns it on only when stdout is a terminal, `NO_COLOR` is unset and `TERM` is not `dumb`. Styled output uses ANSI colours and grid lines; otherwise every view falls back to plain text, so piping to other tools works.

| Field | Colour rule |
| --- | --- |
| Status | todo blue, in-progress yellow, blocked bold red, done green, cancelled dim strikethrough |
| Priority | urgent bold red, high orange, medium yellow, low dim |
| Due date | overdue bold red, due within 2 days yellow, closed tasks dim |

Docs: [NO_COLOR standard](https://no-color.org/) · [`IsTerminal`](https://doc.rust-lang.org/std/io/trait.IsTerminal.html) · [`OnceLock`](https://doc.rust-lang.org/std/sync/struct.OnceLock.html) · [ANSI escape codes](https://en.wikipedia.org/wiki/ANSI_escape_code) (no single official spec; Wikipedia summarises ECMA-48)

### Markdown import and export

`src/markdown.rs` parses a Markdown plan into projects and tasks and writes the same format back, so data round-trips.

- A level-1 heading is a project; text under it is its description.
- A level-2+ heading is a detailed task, with `- status:`, `- priority:`, `- due:` metadata lines and the rest as its description.
- A checkbox line is a quick task: `[ ]` todo, `[x]` done, `[/]` in progress, `[!]` blocked, `[-]` cancelled.
- Inline tokens in a title set fields: `!high` priority, `@2026-12-24` due date, `#blocked` status.
- `--section <name>` switches to section mode for ordinary documents: only list items under matching headings become tasks.

Import matches existing tasks by project and name; it skips them by default, or updates them with `--update`. `--dry-run` reports what would change without saving. Parse errors are collected with line numbers and reported together.

Docs: [CommonMark spec](https://spec.commonmark.org/) · [GitHub Flavored Markdown spec](https://github.github.com/gfm/) (task-list checkboxes)

## Data model and persistence

All data lives in one pretty-printed JSON file, loaded whole at startup and rewritten whole only when a command changed something.

### Location

The path is chosen in this order: the `--db <file>` flag, then the `TASKS_DB` env var, then `<data dir>/tasks-tracker/db.json` from the `dirs` crate (`~/.local/share/tasks-tracker/db.json` on Linux).

Docs: [`dirs::data_dir`](https://docs.rs/dirs/7/dirs/fn.data_dir.html)

### File layout

The top-level `Db` struct holds two id counters and two flat lists. Tasks point to their project by `projectId`; there is no nesting. Keys are camelCase through `#[serde(rename_all = "camelCase")]`.

| Struct | Fields |
| --- | --- |
| `Db` | `nextProjectId`, `nextTaskId`, `projects[]`, `tasks[]` |
| `Project` | `id`, `name`, `description`, `createdAt`, `updatedAt` |
| `Task` | `id`, `projectId`, `name`, `description`, `status`, `priority`, `due`, `createdAt`, `updatedAt` |

- Ids come from the counters and are never reused, even after a delete.
- `status` and `priority` are kebab-case strings (`in-progress`); missing values default to `todo` and `medium`.
- `due` is an optional `YYYY-MM-DD` date; the timestamps are UTC and shown in local time.
- `Priority` derives `Ord`, so `--priority high` filters and sorts by comparison.

Docs: [serde container attributes (`rename_all`)](https://serde.rs/container-attrs.html) · [`serde_json`](https://docs.rs/serde_json/1/serde_json/) · [chrono](https://docs.rs/chrono/0.4/chrono/) · [JSON](https://www.json.org/)

### Writes

`Db::save` writes to `db.json.tmp` and then renames it over `db.json`, so a crash never leaves a half-written file. Each command returns a `changed` flag; read-only commands (`ls`, `show`, `export`, `import --dry-run`) never touch the file.

The store has no locking, so two `tasks` processes writing at the same moment can lose one change.

Docs: [`std::fs::rename`](https://doc.rust-lang.org/std/fs/fn.rename.html) · [`serde_json::to_string_pretty`](https://docs.rs/serde_json/1/serde_json/fn.to_string_pretty.html)

## Build, run and test

The app builds with stock Cargo and needs no other tooling or services.

| Task | Command |
| --- | --- |
| Build a debug binary | `cargo build` |
| Run without installing | `cargo run -- ls` |
| Install the `tasks` binary | `cargo install --path .` |
| Run the tests | `cargo test` |
| Try against a scratch db | `TASKS_DB=/tmp/test.json tasks import example.md` |

- Tests: 4 unit tests in `src/markdown.rs` cover the parser; `store`, `model`, `style` and the CLI have none yet.
- `Cargo.lock` is committed because this is a binary crate.
- `.gitignore` excludes `target/`, `db.json` and `*.json.tmp`, so personal task data never lands in the repo.
- Errors from any command print as `error: <message with context>` on stderr and exit with status 1.

Docs: [`cargo build`](https://doc.rust-lang.org/cargo/commands/cargo-build.html) · [`cargo run`](https://doc.rust-lang.org/cargo/commands/cargo-run.html) · [`cargo install`](https://doc.rust-lang.org/cargo/commands/cargo-install.html) · [`cargo test`](https://doc.rust-lang.org/cargo/commands/cargo-test.html) · [Writing tests (The Rust Book)](https://doc.rust-lang.org/book/ch11-01-writing-tests.html) · [Why `Cargo.lock` is committed (Cargo FAQ)](https://doc.rust-lang.org/cargo/faq.html)
