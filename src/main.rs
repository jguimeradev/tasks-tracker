mod markdown;
mod model;
mod store;
mod style;

use anyhow::{Context, Result, bail};
use chrono::{Datelike, Local, NaiveDate, Utc};
use clap::{Parser, Subcommand};
use model::{Priority, Status, Task, parse_date};
use std::path::PathBuf;
use store::{Db, NewTask};
use style::{Cell, Panel, paint};

#[derive(Parser)]
#[command(name = "tasks", version, about = "Track projects and their tasks from the terminal")]
struct Cli {
    /// Database file (default: $TASKS_DB or ~/.local/share/tasks-tracker/db.json)
    #[arg(long, global = true)]
    db: Option<PathBuf>,

    /// Colours and grid lines: auto (only on a terminal, respects NO_COLOR), always, never
    #[arg(long, global = true, value_enum, default_value_t = style::ColorChoice::Auto)]
    color: style::ColorChoice,

    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Manage projects
    #[command(subcommand, alias = "p")]
    Project(ProjectCmd),

    /// Add a task (the project is created if it does not exist)
    #[command(alias = "a")]
    Add {
        name: String,
        /// Project name or id
        #[arg(short, long)]
        project: String,
        #[arg(short, long, default_value = "")]
        description: String,
        #[arg(short = 'P', long, value_enum, default_value_t = Priority::Medium)]
        priority: Priority,
        #[arg(short, long, value_enum, default_value_t = Status::Todo)]
        status: Status,
        /// Due date, YYYY-MM-DD
        #[arg(long, value_parser = parse_date)]
        due: Option<NaiveDate>,
    },

    /// List tasks (done/cancelled are hidden unless --all or --status is given)
    #[command(alias = "ls")]
    List {
        #[arg(short, long)]
        project: Option<String>,
        /// Only these statuses (repeatable)
        #[arg(short, long, value_enum)]
        status: Vec<Status>,
        /// Minimum priority
        #[arg(short = 'P', long, value_enum)]
        priority: Option<Priority>,
        /// Include done and cancelled tasks
        #[arg(short, long)]
        all: bool,
        /// Columns to show, in order, comma-separated (e.g. name,due,pri)
        #[arg(short, long, value_enum, value_delimiter = ',', env = "TASKS_COLUMNS",
              default_value = "id,pri,stat,due,proj,name")]
        columns: Vec<Column>,
    },

    /// Show every field of a task
    Show { id: u32 },

    /// Change fields of a task
    Edit {
        id: u32,
        #[arg(long)]
        name: Option<String>,
        #[arg(short, long)]
        description: Option<String>,
        #[arg(short, long, value_enum)]
        status: Option<Status>,
        #[arg(short = 'P', long, value_enum)]
        priority: Option<Priority>,
        #[arg(long, value_parser = parse_date, conflicts_with = "no_due")]
        due: Option<NaiveDate>,
        /// Remove the due date
        #[arg(long)]
        no_due: bool,
        /// Move to another project (name or id)
        #[arg(short, long)]
        project: Option<String>,
    },

    /// Mark tasks as in-progress
    Start { ids: Vec<u32> },
    /// Mark tasks as done
    Done { ids: Vec<u32> },

    /// Delete tasks
    Rm { ids: Vec<u32> },

    /// Import projects and tasks from a Markdown file
    Import {
        file: PathBuf,
        /// Show what would be imported without saving
        #[arg(short = 'n', long)]
        dry_run: bool,
        /// Update tasks that already exist (same project + name) instead of skipping them
        #[arg(short, long)]
        update: bool,
        /// Section mode, for files not in the task format: only list items under
        /// headings with this name become tasks (repeatable)
        #[arg(short, long)]
        section: Vec<String>,
        /// Priority for imported tasks that don't set one
        #[arg(short = 'P', long, value_enum)]
        priority: Option<Priority>,
    },

    /// Export to Markdown (same format as import); prints to stdout without a file
    Export {
        file: Option<PathBuf>,
        #[arg(short, long)]
        project: Option<String>,
    },
}

#[derive(Subcommand)]
enum ProjectCmd {
    /// Create a project
    Add {
        name: String,
        #[arg(short, long, default_value = "")]
        description: String,
    },
    /// List projects with task counts
    #[command(alias = "ls")]
    List,
    /// Show a project's full name and description
    Show { project: String },
    /// Rename a project or change its description
    Edit {
        project: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(short, long)]
        description: Option<String>,
    },
    /// Delete a project and all of its tasks
    Rm {
        project: String,
        /// Required when the project still has tasks
        #[arg(short, long)]
        force: bool,
    },
}

fn main() {
    // Exit quietly when the reader goes away (`tasks ls | head`), like other Unix tools.
    #[cfg(unix)]
    // SAFETY: restoring the default SIGPIPE handler before any other code runs.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
    if let Err(e) = run() {
        eprintln!("{} {e:#}", style::error_prefix());
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    style::init(cli.color);
    let path = cli.db.unwrap_or_else(store::default_path);
    let mut db = Db::load(&path)?;

    let changed = match cli.cmd {
        Cmd::Project(cmd) => project_cmd(&mut db, cmd)?,

        Cmd::Add { name, project, description, priority, status, due } => {
            let (pid, created) = db.ensure_project(&project)?;
            if created {
                println!("Created project {}", paint(style::MAGENTA, project.trim()));
            }
            let id = db.add_task(pid, NewTask { name, description, status, priority, due })?;
            println!("Added task {}", paint(style::GREEN, &format!("#{id}")));
            true
        }

        Cmd::List { project, status, priority, all, columns } => {
            for (i, c) in columns.iter().enumerate() {
                if columns[..i].contains(c) {
                    bail!("column '{}' is listed twice", c.header().to_lowercase());
                }
            }
            let pid = project.as_deref().map(|p| project_id(&db, p)).transpose()?;
            let mut tasks: Vec<&Task> = db
                .tasks
                .iter()
                .filter(|t| pid.is_none_or(|id| t.project_id == id))
                .filter(|t| {
                    if !status.is_empty() {
                        status.contains(&t.status)
                    } else {
                        all || !matches!(t.status, Status::Done | Status::Cancelled)
                    }
                })
                .filter(|t| priority.is_none_or(|p| t.priority >= p))
                .collect();
            // Highest priority first, then soonest due date, then oldest.
            tasks.sort_by(|a, b| {
                b.priority
                    .cmp(&a.priority)
                    .then_with(|| a.due.unwrap_or(NaiveDate::MAX).cmp(&b.due.unwrap_or(NaiveDate::MAX)))
                    .then(a.id.cmp(&b.id))
            });
            print_table(&db, &tasks, &columns);
            false
        }

        Cmd::Show { id } => {
            let t = db.task(id)?;
            let fmt = |d: chrono::DateTime<Utc>| d.with_timezone(&Local).format("%Y-%m-%d %H:%M").to_string();
            let due = t.due.map(|d| d.to_string()).unwrap_or_else(|| "-".into());
            let today = Local::now().date_naive();
            if style::on() {
                let p = Panel::new();
                p.top(&format!("{} {}", paint(style::GRAY, &format!("#{}", t.id)), style::inline_md(&t.name, style::BOLD)));
                let label = |k: &str, v: String| p.row(k, style::GRAY, &v);
                label("project", paint(style::MAGENTA, db.project_name(t.project_id)));
                label("status", paint(style::status_style(t.status), &t.status.to_string()));
                label("priority", paint(style::priority_style(t.priority), &t.priority.to_string()));
                label("due", paint(style::due_style(t.due, t.status, today), &due));
                label("created", paint(style::GRAY, &fmt(t.created_at)));
                label("updated", paint(style::GRAY, &fmt(t.updated_at)));
                if !t.description.is_empty() {
                    p.divider();
                    let mut in_code = false;
                    for (i, line) in t.description.lines().enumerate() {
                        p.row(&(i + 1).to_string(), style::GRAY, &style::md_line(line, &mut in_code));
                    }
                }
                p.bottom();
            } else {
                println!("#{} {}", t.id, t.name);
                println!("  project:   {}", db.project_name(t.project_id));
                println!("  status:    {}", t.status);
                println!("  priority:  {}", t.priority);
                println!("  due:       {due}");
                println!("  createdAt: {}", fmt(t.created_at));
                println!("  updatedAt: {}", fmt(t.updated_at));
                if !t.description.is_empty() {
                    println!();
                    for line in t.description.lines() {
                        println!("  {line}");
                    }
                }
            }
            false
        }

        Cmd::Edit { id, name, description, status, priority, due, no_due, project } => {
            let new_pid = match project {
                Some(p) => Some(db.ensure_project(&p)?.0),
                None => None,
            };
            let t = db.task_mut(id)?;
            if let Some(n) = name {
                if n.trim().is_empty() {
                    bail!("task name cannot be empty");
                }
                t.name = n.trim().to_string();
            }
            if let Some(d) = description {
                t.description = d.trim().to_string();
            }
            if let Some(s) = status {
                t.status = s;
            }
            if let Some(p) = priority {
                t.priority = p;
            }
            if due.is_some() {
                t.due = due;
            }
            if no_due {
                t.due = None;
            }
            if let Some(pid) = new_pid {
                t.project_id = pid;
            }
            t.updated_at = Utc::now();
            println!("Updated task {}", paint(style::GREEN, &format!("#{id}")));
            true
        }

        Cmd::Start { ids } => set_status(&mut db, &ids, Status::InProgress)?,
        Cmd::Done { ids } => set_status(&mut db, &ids, Status::Done)?,

        Cmd::Rm { ids } => {
            require_ids(&ids)?;
            for id in ids {
                let t = db.remove_task(id)?;
                println!("{} {} {}", paint(style::RED, "Removed"), paint(style::GRAY, &format!("#{}", t.id)), t.name);
            }
            true
        }

        Cmd::Import { file, dry_run, update, section, priority } => {
            import(&mut db, &file, dry_run, update, &section, priority)?
        }

        Cmd::Export { file, project } => {
            let pid = project.as_deref().map(|p| project_id(&db, p)).transpose()?;
            let md = markdown::export(&db, pid);
            match file {
                Some(f) => {
                    std::fs::write(&f, md).with_context(|| format!("writing {}", f.display()))?;
                    println!("Exported to {}", f.display());
                }
                None => style::print_markdown("export.md", &md),
            }
            false
        }
    };

    if changed {
        db.save(&path)?;
    }
    Ok(())
}

fn project_cmd(db: &mut Db, cmd: ProjectCmd) -> Result<bool> {
    match cmd {
        ProjectCmd::Add { name, description } => {
            let id = db.add_project(&name, &description)?;
            println!("Created project {} {}", paint(style::GRAY, &format!("#{id}")), paint(style::MAGENTA, name.trim()));
            Ok(true)
        }
        ProjectCmd::List => {
            if db.projects.is_empty() {
                println!("No projects yet. Create one with: tasks project add <name>");
                return Ok(false);
            }
            let rows: Vec<Vec<Cell>> = db
                .projects
                .iter()
                .map(|p| {
                    let (open, done) = db.tasks.iter().filter(|t| t.project_id == p.id).fold((0, 0), |(o, d), t| match t.status {
                        Status::Done => (o, d + 1),
                        Status::Cancelled => (o, d),
                        _ => (o + 1, d),
                    });
                    vec![
                        Cell::new(p.id.to_string(), style::GRAY),
                        Cell::new(p.name.clone(), style::MAGENTA),
                        Cell::new(open.to_string(), if open > 0 { style::YELLOW } else { style::GRAY }),
                        Cell::new(done.to_string(), if done > 0 { style::GREEN } else { style::GRAY }),
                        Cell::md(p.description.lines().next().unwrap_or(""), ""),
                    ]
                })
                .collect();
            style::table(&["ID", "NAME", "OPEN", "DONE", "DESC"], &[true, false, true, true, false], &[4, 16, 4, 4], &rows);
            Ok(false)
        }
        ProjectCmd::Show { project } => {
            let id = project_id(db, &project)?;
            let p = db.project_mut(id).unwrap();
            if style::on() {
                let panel = Panel::new();
                panel.top(&format!("{} {}", paint(style::GRAY, &format!("#{}", p.id)), paint("1;35", &p.name)));
                let mut in_code = false;
                for (i, line) in p.description.lines().enumerate() {
                    panel.row(&(i + 1).to_string(), style::GRAY, &style::md_line(line, &mut in_code));
                }
                panel.bottom();
            } else {
                println!("#{} {}", p.id, p.name);
                for line in p.description.lines() {
                    println!("  {line}");
                }
            }
            Ok(false)
        }
        ProjectCmd::Edit { project, name, description } => {
            let id = project_id(db, &project)?;
            if let Some(n) = &name {
                if db.find_project(n).is_some_and(|p| p.id != id) {
                    bail!("project '{n}' already exists");
                }
            }
            let p = db.project_mut(id).unwrap();
            if let Some(n) = name {
                p.name = n.trim().to_string();
            }
            if let Some(d) = description {
                p.description = d.trim().to_string();
            }
            p.updated_at = Utc::now();
            println!("Updated project {}", paint(style::GREEN, &format!("#{id}")));
            Ok(true)
        }
        ProjectCmd::Rm { project, force } => {
            let id = project_id(db, &project)?;
            let count = db.tasks.iter().filter(|t| t.project_id == id).count();
            if count > 0 && !force {
                bail!("project has {count} task(s); use --force to delete them too");
            }
            let name = db.project_name(id).to_string();
            db.remove_project(id);
            println!("Removed project '{name}' and {count} task(s)");
            Ok(true)
        }
    }
}

fn import(
    db: &mut Db,
    file: &PathBuf,
    dry_run: bool,
    update: bool,
    sections: &[String],
    default_priority: Option<Priority>,
) -> Result<bool> {
    let text = std::fs::read_to_string(file).with_context(|| format!("reading {}", file.display()))?;
    let parsed = if sections.is_empty() {
        markdown::parse(&text)
    } else {
        let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or("Imported");
        markdown::parse_sections(&text, sections, stem)
    };
    let mut projects = parsed.map_err(|errs| {
        let list: Vec<String> = errs.iter().map(|e| format!("  {}: {e}", file.display())).collect();
        anyhow::anyhow!("could not parse markdown:\n{}", list.join("\n"))
    })?;
    if let Some(p) = default_priority {
        for t in projects.iter_mut().flat_map(|p| p.tasks.iter_mut()) {
            t.priority.get_or_insert(p);
        }
    }

    let (mut added, mut updated, mut skipped, mut new_projects) = (0, 0, 0, 0);
    for pp in projects {
        let (pid, created) = db.ensure_project(&pp.name)?;
        if created {
            new_projects += 1;
            println!("{} project {}", paint(style::GREEN, "+"), paint(style::MAGENTA, &pp.name));
        }
        if !pp.description.is_empty() {
            let p = db.project_mut(pid).unwrap();
            if p.description.is_empty() || update {
                p.description = pp.description.clone();
            }
        }
        for pt in pp.tasks {
            match db.find_task_by_name(pid, &pt.name) {
                Some(id) if update => {
                    let t = db.task_mut(id)?;
                    if let Some(s) = pt.status { t.status = s; }
                    if let Some(p) = pt.priority { t.priority = p; }
                    if pt.due.is_some() { t.due = pt.due; }
                    if !pt.description.is_empty() { t.description = pt.description; }
                    t.updated_at = Utc::now();
                    updated += 1;
                    println!("{} {} {}", paint(style::YELLOW, "~"), paint(style::GRAY, &format!("#{id}")), pt.name);
                }
                Some(id) => {
                    skipped += 1;
                    println!("{} {} {} {}", paint(style::GRAY, "="), paint(style::GRAY, &format!("#{id}")), pt.name, paint(style::GRAY, "(exists, skipped)"));
                }
                None => {
                    let name = pt.name.clone();
                    let id = db.add_task(pid, NewTask {
                        name: pt.name,
                        description: pt.description,
                        status: pt.status.unwrap_or_default(),
                        priority: pt.priority.unwrap_or_default(),
                        due: pt.due,
                    })?;
                    added += 1;
                    println!("{} {} {name}", paint(style::GREEN, "+"), paint(style::GRAY, &format!("#{id}")));
                }
            }
        }
    }
    println!(
        "{}{new_projects} new project(s), {added} task(s) added, {updated} updated, {skipped} skipped",
        if dry_run { "[dry run] " } else { "" }
    );
    Ok(!dry_run)
}

fn set_status(db: &mut Db, ids: &[u32], status: Status) -> Result<bool> {
    require_ids(ids)?;
    for &id in ids {
        let t = db.task_mut(id)?;
        t.status = status;
        t.updated_at = Utc::now();
        println!("{} {} {} {}", paint(style::GRAY, &format!("#{id}")), t.name, paint(style::GRAY, "→"), paint(style::status_style(status), &status.to_string()));
    }
    Ok(true)
}

fn require_ids(ids: &[u32]) -> Result<()> {
    if ids.is_empty() {
        bail!("give at least one task id");
    }
    Ok(())
}

fn project_id(db: &Db, key: &str) -> Result<u32> {
    db.find_project(key)
        .map(|p| p.id)
        .with_context(|| format!("no project named '{key}'"))
}

/// A column of `tasks ls`.
#[derive(Clone, Copy, PartialEq, clap::ValueEnum)]
enum Column {
    Id,
    #[value(alias = "priority")]
    Pri,
    #[value(alias = "status")]
    Stat,
    Due,
    #[value(alias = "project")]
    Proj,
    Name,
    /// First line of the task description
    #[value(alias = "description")]
    Desc,
}

impl Column {
    fn header(self) -> &'static str {
        match self {
            Column::Id => "ID",
            Column::Pri => "PRI",
            Column::Stat => "STAT",
            Column::Due => "DUE",
            Column::Proj => "PROJ",
            Column::Name => "NAME",
            Column::Desc => "DESC",
        }
    }

    /// Width cap when the column is not the last one (the last gets the rest of the terminal).
    fn max_width(self) -> usize {
        match self {
            Column::Id => 6,
            Column::Pri => 4,
            Column::Stat => 6,
            Column::Due => 9,
            Column::Proj => 12,
            Column::Name => 40,
            Column::Desc => 40,
        }
    }
}

fn print_table(db: &Db, tasks: &[&Task], columns: &[Column]) {
    if tasks.is_empty() {
        println!("{}", paint(style::GRAY, "No tasks."));
        return;
    }
    let today = Local::now().date_naive();
    let rows: Vec<Vec<Cell>> = tasks
        .iter()
        .map(|t| {
            let closed = matches!(t.status, Status::Done | Status::Cancelled);
            let due = match t.due {
                None => "-".to_string(),
                Some(d) => {
                    let mut s = if d.year() == today.year() { d.format("%m-%d").to_string() } else { d.format("%y-%m-%d").to_string() };
                    if d < today && !closed {
                        s.push('!');
                    }
                    s
                }
            };
            columns
                .iter()
                .map(|c| match c {
                    Column::Id => Cell::new(t.id.to_string(), style::GRAY),
                    Column::Pri => Cell::new(short_priority(t.priority), style::priority_style(t.priority)),
                    Column::Stat => Cell::new(short_status(t.status), style::status_style(t.status)),
                    Column::Due => Cell::new(due.clone(), style::due_style(t.due, t.status, today)),
                    Column::Proj => Cell::new(db.project_name(t.project_id), style::MAGENTA),
                    Column::Name => Cell::md(t.name.clone(), if closed { style::DIM } else { "" }),
                    Column::Desc => Cell::md(t.description.lines().next().unwrap_or(""), style::GRAY),
                })
                .collect()
        })
        .collect();
    let headers: Vec<&str> = columns.iter().map(|c| c.header()).collect();
    let right: Vec<bool> = columns.iter().map(|&c| c == Column::Id).collect();
    let max: Vec<usize> = columns.iter().map(|c| c.max_width()).collect();
    style::table(&headers, &right, &max, &rows);
}

fn short_priority(p: Priority) -> &'static str {
    match p {
        Priority::Low => "low",
        Priority::Medium => "med",
        Priority::High => "high",
        Priority::Urgent => "urg",
    }
}

fn short_status(s: Status) -> &'static str {
    match s {
        Status::Todo => "todo",
        Status::InProgress => "doing",
        Status::Blocked => "block",
        Status::Done => "done",
        Status::Cancelled => "cancel",
    }
}
