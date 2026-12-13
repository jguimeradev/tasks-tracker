//! Markdown import/export.
//!
//! Format (see README.md for the full description):
//!
//! ```markdown
//! # Project: Website            <- level-1 heading = project ("Project:" prefix optional)
//! Free text here is the project description.
//!
//! ## Task: Build landing page   <- level-2+ heading = detailed task ("Task:" prefix optional)
//! - status: in-progress         <- metadata lines: status, priority, due
//! - priority: high
//! - due: 2026-12-20
//! Everything else up to the next heading is the task description.
//!
//! - [ ] Quick task !high @2026-12-24     <- checkbox = quick task
//!   Indented lines below a checkbox are its description.
//! - [x] Something already done
//! ```

use crate::model::{Priority, Status, Task, parse_date, parse_enum};
use crate::store::Db;
use chrono::NaiveDate;
use std::fmt;

#[derive(Debug, Default, PartialEq)]
pub struct ParsedTask {
    pub line: usize,
    pub name: String,
    pub description: String,
    pub status: Option<Status>,
    pub priority: Option<Priority>,
    pub due: Option<NaiveDate>,
}

#[derive(Debug, Default, PartialEq)]
pub struct ParsedProject {
    pub line: usize,
    pub name: String,
    pub description: String,
    pub tasks: Vec<ParsedTask>,
}

#[derive(Debug, PartialEq)]
pub struct ParseError {
    pub line: usize,
    pub msg: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.msg)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum TaskKind {
    Heading,
    Checkbox,
}

struct Parser {
    projects: Vec<ParsedProject>,
    errors: Vec<ParseError>,
    /// Kind of the task currently receiving lines (always the last task of the last project).
    open_task: Option<TaskKind>,
    project_desc: Vec<String>,
    task_desc: Vec<String>,
    in_code: bool,
}

pub fn parse(input: &str) -> Result<Vec<ParsedProject>, Vec<ParseError>> {
    let mut p = Parser {
        projects: Vec::new(),
        errors: Vec::new(),
        open_task: None,
        project_desc: Vec::new(),
        task_desc: Vec::new(),
        in_code: false,
    };
    for (i, raw) in input.lines().enumerate() {
        p.line(i + 1, raw.trim_end());
    }
    p.close_task();
    p.close_project();
    if p.errors.is_empty() {
        Ok(p.projects)
    } else {
        Err(p.errors)
    }
}

impl Parser {
    fn line(&mut self, n: usize, line: &str) {
        let t = line.trim_start();
        let indented = line.len() != t.len();

        // Fenced code blocks are copied verbatim into whatever description is open.
        if t.starts_with("```") {
            self.in_code = !self.in_code;
            self.push_text(line);
            return;
        }
        if self.in_code {
            self.push_text(line);
            return;
        }

        if let Some((level, text)) = heading(t) {
            if level == 1 {
                self.close_task();
                self.close_project();
                let name = strip_prefix_ci(text, "project:").trim().to_string();
                if name.is_empty() {
                    self.err(n, "project heading has no name");
                }
                self.projects.push(ParsedProject {
                    line: n,
                    name,
                    ..Default::default()
                });
            } else {
                let name = strip_prefix_ci(text, "task:");
                self.start_task(n, name, None, TaskKind::Heading);
            }
            return;
        }

        // Inside a `##` task everything up to the next heading belongs to it,
        // so checkbox lists there are part of the description.
        let in_heading_task = self.open_task == Some(TaskKind::Heading);

        if !indented && !in_heading_task {
            if let Some((status, text)) = checkbox(t) {
                self.start_task(n, text, Some(status), TaskKind::Checkbox);
                return;
            }
        }

        // Metadata applies to heading tasks anywhere, and to checkbox tasks when indented.
        let meta_allowed = in_heading_task || (self.open_task == Some(TaskKind::Checkbox) && indented);
        if meta_allowed {
            if let Some((key, value)) = metadata(t) {
                self.apply_meta(n, &key, value);
                return;
            }
        }

        if self.open_task == Some(TaskKind::Checkbox) && !indented && !t.is_empty() {
            // Unindented text ends a checkbox task; it belongs to the project again.
            self.close_task();
        }
        self.push_text(line);
    }

    fn start_task(&mut self, n: usize, text: &str, status: Option<Status>, kind: TaskKind) {
        self.close_task();
        if self.projects.is_empty() {
            self.err(n, "task found before any '# Project' heading");
            return;
        }
        let mut task = ParsedTask {
            line: n,
            status,
            ..Default::default()
        };
        task.name = self.extract_inline(n, text, &mut task);
        if task.name.is_empty() {
            self.err(n, "task has no name");
        }
        self.projects.last_mut().unwrap().tasks.push(task);
        self.open_task = Some(kind);
    }

    fn extract_inline(&mut self, n: usize, text: &str, task: &mut ParsedTask) -> String {
        let (name, errs) = extract_inline(text, task);
        for e in errs {
            self.err(n, &e);
        }
        name
    }

    fn apply_meta(&mut self, n: usize, key: &str, value: &str) {
        let Some(task) = self.projects.last_mut().and_then(|p| p.tasks.last_mut()) else {
            return;
        };
        match key {
            "status" | "state" => match parse_enum::<Status>(value) {
                Some(s) => task.status = Some(s),
                None => self.err(n, &format!("unknown status '{value}'")),
            },
            "priority" | "prio" => match parse_enum::<Priority>(value) {
                Some(p) => task.priority = Some(p),
                None => self.err(n, &format!("unknown priority '{value}'")),
            },
            "due" | "deadline" | "date" => match parse_date(value) {
                Ok(d) => task.due = Some(d),
                Err(e) => self.err(n, &e),
            },
            _ => unreachable!("metadata() only returns known keys"),
        }
    }

    fn push_text(&mut self, line: &str) {
        if self.open_task.is_some() {
            self.task_desc.push(line.to_string());
        } else if !self.projects.is_empty() {
            self.project_desc.push(line.to_string());
        }
        // Text before the first project heading is ignored.
    }

    fn close_task(&mut self) {
        if self.open_task.take().is_some() {
            let desc = finish_text(std::mem::take(&mut self.task_desc));
            if let Some(task) = self.projects.last_mut().and_then(|p| p.tasks.last_mut()) {
                task.description = desc;
            }
        }
        self.task_desc.clear();
    }

    fn close_project(&mut self) {
        let desc = finish_text(std::mem::take(&mut self.project_desc));
        if let Some(p) = self.projects.last_mut() {
            if p.description.is_empty() {
                p.description = desc;
            }
        }
    }

    fn err(&mut self, line: usize, msg: &str) {
        self.errors.push(ParseError {
            line,
            msg: msg.to_string(),
        });
    }
}

/// Pulls `!priority`, `@due-date` and `#status` tokens out of a task title.
fn extract_inline(text: &str, task: &mut ParsedTask) -> (String, Vec<String>) {
    let mut words = Vec::new();
    let mut errs = Vec::new();
    for w in text.split_whitespace() {
        if let Some(v) = w.strip_prefix('!').filter(|v| !v.is_empty()) {
            if let Some(p) = parse_enum::<Priority>(v) {
                task.priority = Some(p);
                continue;
            }
        } else if let Some(v) = w.strip_prefix('@').filter(|v| v.starts_with(|c: char| c.is_ascii_digit())) {
            match parse_date(v) {
                Ok(d) => task.due = Some(d),
                Err(e) => errs.push(e),
            }
            continue;
        } else if let Some(v) = w.strip_prefix('#').filter(|v| !v.is_empty()) {
            if let Some(s) = parse_enum::<Status>(v) {
                task.status = Some(s);
                continue;
            }
        }
        words.push(w);
    }
    (words.join(" "), errs)
}

/// Section mode: for documents not written in the task format (READMEs, notes...).
/// Only top-level list items (`-`, `*`, `+`, `1.`, `1)`) under the headings named in
/// `sections` become tasks; nested/indented lines become their description.
/// A section runs until the next heading of the same or a higher level.
/// Level-1 headings are projects; without one, `default_project` is used.
pub fn parse_sections(
    input: &str,
    sections: &[String],
    default_project: &str,
) -> Result<Vec<ParsedProject>, Vec<ParseError>> {
    let wanted: Vec<String> = sections.iter().map(|s| s.trim().to_lowercase()).collect();
    let mut found = vec![false; wanted.len()];
    let mut projects: Vec<ParsedProject> = Vec::new();
    let mut errors = Vec::new();
    let mut active: Option<usize> = None; // level of the matched section heading
    let mut in_code = false;
    let mut item_open = false;
    let mut desc: Vec<String> = Vec::new();

    fn close(projects: &mut [ParsedProject], desc: &mut Vec<String>, open: &mut bool) {
        if std::mem::take(open) {
            if let Some(t) = projects.last_mut().and_then(|p| p.tasks.last_mut()) {
                let extra = finish_text(std::mem::take(desc));
                t.description = match (t.description.is_empty(), extra.is_empty()) {
                    (_, true) => std::mem::take(&mut t.description),
                    (true, false) => extra,
                    (false, false) => format!("{}\n{extra}", t.description),
                };
            }
        }
        desc.clear();
    }

    for (i, raw) in input.lines().enumerate() {
        let n = i + 1;
        let line = raw.trim_end();
        let t = line.trim_start();
        let indented = line.len() != t.len();

        if t.starts_with("```") {
            in_code = !in_code;
        }
        if in_code || t.starts_with("```") {
            if item_open {
                desc.push(line.to_string());
            }
            continue;
        }

        if let Some((level, text)) = heading(t) {
            close(&mut projects, &mut desc, &mut item_open);
            if level == 1 {
                projects.push(ParsedProject {
                    line: n,
                    name: strip_prefix_ci(text, "project:").trim().to_string(),
                    ..Default::default()
                });
                active = None;
                continue;
            }
            if active.is_some_and(|l| level <= l) {
                active = None;
            }
            if active.is_none() {
                if let Some(idx) = wanted.iter().position(|w| *w == text.to_lowercase()) {
                    found[idx] = true;
                    active = Some(level);
                }
            }
            continue;
        }
        if active.is_none() {
            continue;
        }

        if !indented {
            if let Some(item) = list_item(t) {
                close(&mut projects, &mut desc, &mut item_open);
                if projects.is_empty() {
                    projects.push(ParsedProject {
                        line: n,
                        name: default_project.to_string(),
                        ..Default::default()
                    });
                }
                let mut task = ParsedTask { line: n, ..Default::default() };
                let boxed = format!("- {item}");
                let text = match checkbox(&boxed) {
                    Some((status, rest)) => {
                        task.status = Some(status);
                        rest
                    }
                    None => item,
                };
                let (name, errs) = extract_inline(text, &mut task);
                errors.extend(errs.into_iter().map(|msg| ParseError { line: n, msg }));
                split_title(&name, &mut task);
                projects.last_mut().unwrap().tasks.push(task);
                item_open = true;
                continue;
            }
            if !t.is_empty() {
                close(&mut projects, &mut desc, &mut item_open);
            }
        }
        if item_open {
            desc.push(line.to_string());
        }
    }
    close(&mut projects, &mut desc, &mut item_open);

    for (w, f) in sections.iter().zip(&found) {
        if !f {
            errors.push(ParseError { line: 0, msg: format!("section '{}' not found", w.trim()) });
        }
    }
    if errors.is_empty() { Ok(projects) } else { Err(errors) }
}

/// `- text`, `* text`, `+ text`, `1. text`, `1) text` -> "text"
fn list_item(t: &str) -> Option<&str> {
    for p in ["- ", "* ", "+ "] {
        if let Some(r) = t.strip_prefix(p) {
            return Some(r.trim());
        }
    }
    let digits = t.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits > 0 {
        let r = &t[digits..];
        if let Some(r) = r.strip_prefix(". ").or_else(|| r.strip_prefix(") ")) {
            return Some(r.trim());
        }
    }
    None
}

/// "**Bug: x.** More text" -> name "Bug: x", description "More text".
/// Otherwise the whole line is the name, with `**` emphasis removed.
fn split_title(text: &str, task: &mut ParsedTask) {
    if let Some(rest) = text.strip_prefix("**") {
        if let Some((bold, after)) = rest.split_once("**") {
            task.name = bold.trim().trim_end_matches(['.', ':']).trim().to_string();
            task.description = after.trim().to_string();
            return;
        }
    }
    task.name = text.replace("**", "").trim().to_string();
}

/// `## Title` -> (2, "Title")
fn heading(t: &str) -> Option<(usize, &str)> {
    let level = t.chars().take_while(|&c| c == '#').count();
    if level == 0 || level > 6 {
        return None;
    }
    let rest = &t[level..];
    if !rest.starts_with(' ') && !rest.is_empty() {
        return None; // "#tag" is not a heading
    }
    Some((level, rest.trim().trim_end_matches('#').trim()))
}

/// `- [x] Title` -> (Done, "Title")
fn checkbox(t: &str) -> Option<(Status, &str)> {
    let rest = t
        .strip_prefix("- ")
        .or_else(|| t.strip_prefix("* "))
        .or_else(|| t.strip_prefix("+ "))?
        .trim_start();
    let b = rest.as_bytes();
    if b.len() < 3 || b[0] != b'[' || b[2] != b']' {
        return None;
    }
    let status = match b[1] {
        b' ' => Status::Todo,
        b'x' | b'X' => Status::Done,
        b'/' => Status::InProgress,
        b'!' => Status::Blocked,
        b'-' | b'~' => Status::Cancelled,
        _ => return None,
    };
    Some((status, rest[3..].trim()))
}

/// `- **Priority**: high` -> ("priority", "high"), only for known keys.
fn metadata(t: &str) -> Option<(String, &str)> {
    let rest = t
        .strip_prefix("- ")
        .or_else(|| t.strip_prefix("* "))
        .unwrap_or(t);
    let (key, value) = rest.split_once(':')?;
    let key = key.trim().trim_matches('*').trim_matches('_').trim().to_lowercase();
    let value = value.trim().trim_start_matches('*').trim();
    const KEYS: [&str; 7] = ["status", "state", "priority", "prio", "due", "deadline", "date"];
    if KEYS.contains(&key.as_str()) && !value.is_empty() {
        Some((key, value))
    } else {
        None
    }
}

fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> &'a str {
    if s.len() >= prefix.len() && s[..prefix.len()].eq_ignore_ascii_case(prefix) {
        &s[prefix.len()..]
    } else {
        s
    }
}

/// Trims blank edges and removes the common indentation.
fn finish_text(lines: Vec<String>) -> String {
    let indent = lines
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.len() - l.trim_start().len())
        .min()
        .unwrap_or(0);
    let body: Vec<&str> = lines
        .iter()
        .map(|l| if l.len() >= indent { &l[indent..] } else { "" })
        .collect();
    body.join("\n").trim_matches('\n').trim_end().to_string()
}

/// Renders the database (optionally one project) in the import format, so it round-trips.
pub fn export(db: &Db, only_project: Option<u32>) -> String {
    let mut out = String::new();
    for p in db.projects.iter().filter(|p| only_project.is_none_or(|id| id == p.id)) {
        out.push_str(&format!("# Project: {}\n\n", p.name));
        if !p.description.is_empty() {
            out.push_str(&p.description);
            out.push_str("\n\n");
        }
        let mut tasks: Vec<&Task> = db.tasks.iter().filter(|t| t.project_id == p.id).collect();
        tasks.sort_by_key(|t| t.id);
        for t in tasks {
            out.push_str(&format!("## Task: {}\n", t.name));
            out.push_str(&format!("- status: {}\n", t.status));
            out.push_str(&format!("- priority: {}\n", t.priority));
            if let Some(d) = t.due {
                out.push_str(&format!("- due: {d}\n"));
            }
            if !t.description.is_empty() {
                out.push('\n');
                out.push_str(&t.description);
                out.push('\n');
            }
            out.push('\n');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
Notes before any project are ignored.

# Project: Website
The company site.

## Task: Landing page
- status: in progress
- **Priority**: high
- due: 2026-12-20

Hero section and signup form.

- [ ] acceptance item stays in the description

## Fix footer #blocked !low

- [ ] ignored? no: still inside the footer task

# Groceries

- [ ] Milk !urgent @2026-12-14
  Oat milk if possible.
  - priority: low
- [x] Bread
- [/] Coffee
Back to project description.
";

    #[test]
    fn parses_sample() {
        let projects = parse(SAMPLE).unwrap();
        assert_eq!(projects.len(), 2);

        let web = &projects[0];
        assert_eq!(web.name, "Website");
        assert_eq!(web.description, "The company site.");
        assert_eq!(web.tasks.len(), 2);

        let landing = &web.tasks[0];
        assert_eq!(landing.name, "Landing page");
        assert_eq!(landing.status, Some(Status::InProgress));
        assert_eq!(landing.priority, Some(Priority::High));
        assert_eq!(landing.due, NaiveDate::from_ymd_opt(2026, 12, 20));
        assert_eq!(
            landing.description,
            "Hero section and signup form.\n\n- [ ] acceptance item stays in the description"
        );

        let footer = &web.tasks[1];
        assert_eq!(footer.name, "Fix footer");
        assert_eq!(footer.status, Some(Status::Blocked));
        assert_eq!(footer.priority, Some(Priority::Low));

        let groc = &projects[1];
        assert_eq!(groc.tasks.len(), 3);
        let milk = &groc.tasks[0];
        assert_eq!(milk.name, "Milk");
        assert_eq!(milk.priority, Some(Priority::Low)); // metadata line overrides inline token
        assert_eq!(milk.due, NaiveDate::from_ymd_opt(2026, 12, 14));
        assert_eq!(milk.description, "Oat milk if possible.");
        assert_eq!(groc.tasks[1].status, Some(Status::Done));
        assert_eq!(groc.tasks[2].status, Some(Status::InProgress));
        assert_eq!(groc.description, "Back to project description.");
    }

    #[test]
    fn reports_errors_with_lines() {
        let errs = parse("- [ ] orphan\n# P\n## T\n- status: nope\n- due: 31/12\n").unwrap_err();
        let lines: Vec<usize> = errs.iter().map(|e| e.line).collect();
        assert_eq!(lines, vec![1, 4, 5]);
    }

    #[test]
    fn section_mode() {
        let md = "# App\n## Notes\n- not a task\n## Review\n### To fix\n\
                  1. **Bug: total.** Leaves out the tip.\n   - hint line\n\
                  2. Plain item !high\n**Group**\n- [x] Done item\n## Solution\n- nope\n";
        let p = parse_sections(md, &["to fix".into()], "x").unwrap();
        let t = &p[0].tasks;
        assert_eq!(t.len(), 3);
        assert_eq!(t[0].name, "Bug: total");
        assert_eq!(t[0].description, "Leaves out the tip.\n- hint line");
        assert_eq!(t[1].priority, Some(Priority::High));
        assert_eq!(t[2].status, Some(Status::Done));
        assert!(parse_sections(md, &["missing".into()], "x").is_err());
    }

    #[test]
    fn code_blocks_are_verbatim() {
        let md = "# P\n## T\n```\n# not a project\n- status: done\n```\n";
        let p = parse(md).unwrap();
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].tasks[0].status, None);
        assert!(p[0].tasks[0].description.contains("# not a project"));
    }
}
