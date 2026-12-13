# tasks — cheatsheet

Projects can be named by **name** (case-insensitive) or **id**. Run `tasks <command> --help` for every option.

## Projects

| Command | What it does |
|---|---|
| `tasks project add "Web" -d "Marketing site"` | Create a project |
| `tasks project ls` | List projects with open/done counts and first description line |
| `tasks project show Web` | Full name and description |
| `tasks project edit Web --name "Web v2"` | Rename a project |
| `tasks project edit Web -d "New description"` | Change its description |
| `tasks project rm Web` | Delete an empty project |
| `tasks project rm Web --force` | Delete a project **and all its tasks** |

`tasks p …` is a short form of `tasks project …`.

## Tasks

| Command | What it does |
|---|---|
| `tasks add "Fix login" -p Web` | Add a task (creates the project if needed) |
| `tasks add "Fix login" -p Web -P high -s blocked --due 2026-12-20 -d "Details"` | Add with every field |
| `tasks ls` | Open tasks (hides done/cancelled), by priority then due date |
| `tasks ls -a` | Include done and cancelled |
| `tasks ls -s done` | Only done tasks (`-s` overrides the done/cancelled hiding) |
| `tasks ls -p Web` | Only one project |
| `tasks ls -s todo -s blocked` | Only these statuses |
| `tasks ls -P high` | Priority high or above |
| `tasks ls -c name,due,pri` | Only these columns, in this order |
| `tasks ls -c id,name,desc` | Show the first line of each description |
| `export TASKS_COLUMNS=proj,name,due` | Default columns for every `ls` (`-c` overrides) |
| `tasks show 3` | All fields of task 3, including createdAt/updatedAt |
| `tasks start 3 4` | Set to in-progress |
| `tasks done 3 4` | Set to done |
| `tasks edit 3 -s blocked -P urgent` | Change status / priority |
| `tasks edit 3 --name "New name" -d "New description"` | Change name / description |
| `tasks edit 3 --due 2026-12-31` / `--no-due` | Set / remove the due date |
| `tasks edit 3 -p Other` | Move to another project |
| `tasks rm 3 4` | Delete tasks |

`tasks a` = `add`, `tasks ls` = `list`.

### Reading `ls`

```
ID PRI  STAT  DUE   PROJ         NAME
 3 urg  todo  12-14 Groceries    Milk
 1 high doing 12-20 Website Red… Design landing page
```

| Column | Shown as |
|---|---|
| PRI | `urg` · `high` · `med` · `low` |
| STAT | `todo` · `doing` · `block` · `done` · `cancel` |
| DUE | `MM-DD` this year, `YY-MM-DD` other years, `!` = overdue, `-` = none |
| PROJ / NAME | Cut with `…` (project at 12 chars, name to fit `$COLUMNS`, default 80) |

Use `tasks show <id>` / `tasks project show <name>` to see full names.

## Values

| Field | Values |
|---|---|
| status `-s` | `todo` · `in-progress` · `blocked` · `done` · `cancelled` |
| priority `-P` | `low` · `medium` · `high` · `urgent` |
| due `--due` | `YYYY-MM-DD` |

Aliases also work: `pending`/`open` (todo), `doing`/`wip`/`started` (in-progress), `waiting` (blocked),
`completed`/`closed`/`finished` (done), `canceled`/`dropped` (cancelled), `med`/`normal` (medium), `critical` (urgent).

## Import / export Markdown

| Command | What it does |
|---|---|
| `tasks import plan.md` | Import a file in the tasks format |
| `tasks import plan.md -n` | Dry run: show what would happen, save nothing |
| `tasks import plan.md -u` | Update tasks that already exist instead of skipping them |
| `tasks import README.md --section "To-do"` | Any Markdown: only list items under that heading |
| `tasks import README.md --section "To fix" --section "Minor" -P high` | Several sections, with a default priority |
| `tasks export` | Print everything as Markdown |
| `tasks export out.md -p Web` | Write one project to a file |

Note: in `import`, `-s` is `--section`. In `ls`/`add`/`edit`, `-s` is `--status`.

### Tasks format

```markdown
# Project: Web
Project description.

## Task: Fix login
- status: in-progress
- priority: high
- due: 2026-12-20
Description until the next heading.

- [ ] Quick task !urgent @2026-12-14 #blocked
  Indented lines = description.
- [x] Done   - [/] in-progress   - [!] blocked   - [-] cancelled
```

## Colours

On a terminal, output is styled like `bat`: grid lines, colours, and a numbered gutter in `show` and `export`.
Piped or redirected output stays plain, so `tasks ls | grep …` and `tasks export > out.md` are clean.

| Command | What it does |
|---|---|
| `tasks --color always ls \| less -R` | Keep colours through a pager |
| `tasks --color never ls` | Plain output on a terminal |
| `NO_COLOR=1 tasks ls` | Same, via the standard env variable |

| Colour | Meaning |
|---|---|
| Red bold | `urg` priority, `block` status, overdue date |
| Orange / yellow / dim | `high` / `med` / `low` priority |
| Blue / yellow / green / dim struck | `todo` / `doing` / `done` / `cancel` |
| Yellow date | Due within 2 days |
| Magenta | Project name |
| Green `` `code` `` | Code spans in names and descriptions |

## Database

| | |
|---|---|
| Default file | `~/.local/share/tasks-tracker/db.json` |
| Another file, one command | `tasks --db ./other.json ls` |
| Another file, whole shell | `export TASKS_DB=./other.json` |
