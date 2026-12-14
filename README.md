# tasks

A terminal task tracker in Rust: projects contain tasks. Data is stored as JSON in
`~/.local/share/tasks-tracker/db.json` (override with `--db <file>` or `TASKS_DB`).

## Build

```sh
cargo install --path .     # installs the `tasks` binary
```

## Task fields

| field         | values                                                        |
|---------------|---------------------------------------------------------------|
| `id`          | auto-increment number                                         |
| `name`        | text                                                          |
| `description` | text, multi-line                                              |
| `project`     | the project it belongs to                                     |
| `status`      | `todo`, `in-progress`, `blocked`, `done`, `cancelled`         |
| `priority`    | `low`, `medium`, `high`, `urgent`                             |
| `due`         | optional date, `YYYY-MM-DD`                                   |
| `createdAt`   | set on creation                                               |
| `updatedAt`   | set on every change                                           |

## Commands

```sh
tasks project add "Website" -d "Marketing site"
tasks project ls
tasks project show Website               # full name and description
tasks project edit Website --name "Website v2"
tasks project rm Website --force          # also deletes its tasks

tasks add "Design landing page" -p Website -P high --due 2026-12-20 -d "Hero + signup"
tasks ls                                  # open tasks, by priority then due date
tasks ls --all -p Website -s blocked -P high
tasks ls -c name,due,pri                  # choose columns and their order
tasks show 1
tasks edit 1 --status blocked --no-due
tasks start 1 2                           # -> in-progress
tasks done 1                              # -> done
tasks rm 3

tasks import plan.md [--dry-run] [--update]
tasks export [out.md] [-p Website]
```

Projects can be referred to by name (case-insensitive) or id. `add` and `edit -p`
create the project if it doesn't exist. `tasks p` is short for `tasks project`, `tasks a` for `add`.

`ls` columns are `id`, `pri`, `stat`, `due`, `proj`, `name`, `desc` (also `priority`, `status`,
`project`, `description`). `desc` shows the first line of the description and is off by default.
Leave a column out to hide it. Set `TASKS_COLUMNS` (e.g. in your shell profile) to
change the default order; `-c` overrides it.

### Compact `ls` output

```
ID PRI  STAT  DUE   PROJ         NAME
 3 urg  todo  12-14 Groceries    Milk
 1 high doing 12-20 Website Red… Design landing page
 2 low  block -     Website Red… Fix broken footer links
```

- Priorities: `urg`, `high`, `med`, `low`. Statuses: `todo`, `doing`, `block`, `done`, `cancel`.
- Due dates are `MM-DD` in the current year and `YY-MM-DD` otherwise; a trailing `!` means overdue.
- Project names are cut at 12 characters and task names to fit `$COLUMNS` (default 80); long
  text ends in `…`. Use `tasks show <id>` or `tasks project show <name>` for the full text.
- `tasks project ls` shows open/done counts and the first line of each description, also cut to fit.

Status and priority values accept aliases: `pending`/`open` (todo), `doing`/`wip`/`started`
(in-progress), `waiting` (blocked), `completed`/`closed`/`finished` (done), `canceled`/`dropped`
(cancelled), `med`/`normal` (medium), `critical` (urgent).

## Markdown format

See [`example.md`](example.md).

```markdown
# Project: Website Redesign        <- level-1 heading starts a project ("Project:" is optional)
Text under it is the project description.

## Task: Design landing page       <- level-2+ heading = detailed task ("Task:" is optional)
- status: in progress              <- metadata lines (status, priority, due)
- priority: high
- due: 2026-12-20

Everything else until the next heading is the description,
including checklists like this one:
- [ ] Mobile layout

## Fix footer !low #blocked        <- inline tokens work in any task title

# Groceries

- [ ] Milk !urgent @2026-12-14     <- checkbox = quick task
  Indented lines are its description.
  - priority: high                 <- indented metadata also works
- [x] Bread                        <- [x] done, [/] in-progress, [!] blocked, [-] cancelled
```

Rules:

- Inline tokens: `!<priority>`, `@<YYYY-MM-DD>`, `#<status>`. Metadata lines override them.
- Metadata keys are case-insensitive and may be bold (`- **Priority**: High`). Aliases:
  `state`, `prio`, `deadline`/`date`. Values like `In Progress`, `doing`, `wip`, `critical` are accepted.
- Text before the first `#` heading is ignored; fenced code blocks are copied verbatim.
- Any error (task before a project, unknown status, bad date…) is reported with its line
  number and nothing is imported.
- On import, a task whose project + name already exists is skipped; `--update` overwrites
  the fields the file sets instead.
- `export` writes this same format, so files round-trip.

## Section mode (any Markdown file)

For READMEs and notes that aren't written in the format above:

```sh
tasks import README.md --section "To-do" --section "Challenges" -P high
```

- Only top-level list items (`-`, `*`, `1.`, `- [ ]`) under the named headings become tasks.
  A section runs until the next heading of the same or higher level.
- `**Bold lead.** rest` → name `Bold lead`, description `rest`. Indented lines join the description.
- `# Heading` is the project; without one, the file name is used.
- `-P` sets the priority for tasks that don't set one. A section name that isn't found is an error.

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for how the app is built.
