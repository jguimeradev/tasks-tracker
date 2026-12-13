//! Terminal colours and bat-style layout (grid lines, gutters, Markdown highlighting).
//! Everything degrades to plain text when colour is off (piped output, NO_COLOR, --color never).

use crate::model::{Priority, Status, parse_enum};
use chrono::NaiveDate;
use clap::ValueEnum;
use std::io::IsTerminal;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum ColorChoice {
    Auto,
    Always,
    Never,
}

static ON: OnceLock<bool> = OnceLock::new();

fn env_allows_color() -> bool {
    std::env::var_os("NO_COLOR").is_none_or(|v| v.is_empty())
        && std::env::var("TERM").map_or(true, |t| t != "dumb")
}

pub fn init(choice: ColorChoice) {
    let on = match choice {
        ColorChoice::Always => true,
        ColorChoice::Never => false,
        ColorChoice::Auto => std::io::stdout().is_terminal() && env_allows_color(),
    };
    let _ = ON.set(on);
}

/// True when output is styled (colours + grid lines).
pub fn on() -> bool {
    *ON.get().unwrap_or(&false)
}

// ANSI SGR codes
pub const BOLD: &str = "1";
pub const DIM: &str = "2";
pub const RED: &str = "31";
pub const GREEN: &str = "32";
pub const YELLOW: &str = "33";
pub const BLUE: &str = "34";
pub const MAGENTA: &str = "35";
pub const CYAN: &str = "36";
pub const GRAY: &str = "90";
const GRID: &str = "38;5;240";
const ORANGE: &str = "38;5;208";

pub fn paint(code: &str, s: &str) -> String {
    if on() && !code.is_empty() && !s.is_empty() {
        format!("\x1b[{code}m{s}\x1b[0m")
    } else {
        s.to_string()
    }
}

/// "error:" prefix, coloured when stderr is a terminal.
pub fn error_prefix() -> String {
    if std::io::stderr().is_terminal() && env_allows_color() {
        "\x1b[1;31merror:\x1b[0m".into()
    } else {
        "error:".into()
    }
}

pub fn status_style(s: Status) -> &'static str {
    match s {
        Status::Todo => BLUE,
        Status::InProgress => YELLOW,
        Status::Blocked => "1;31",
        Status::Done => GREEN,
        Status::Cancelled => "2;9",
    }
}

pub fn priority_style(p: Priority) -> &'static str {
    match p {
        Priority::Urgent => "1;31",
        Priority::High => ORANGE,
        Priority::Medium => YELLOW,
        Priority::Low => DIM,
    }
}

pub fn due_style(due: Option<NaiveDate>, status: Status, today: NaiveDate) -> &'static str {
    match due {
        _ if matches!(status, Status::Done | Status::Cancelled) => DIM,
        Some(d) if d < today => "1;31",
        Some(d) if (d - today).num_days() <= 2 => YELLOW,
        Some(_) => "",
        None => GRAY,
    }
}

/// $COLUMNS if set, else the real terminal width (stdout, then stderr), else 80.
pub fn term_width() -> usize {
    if let Some(c) = std::env::var("COLUMNS").ok().and_then(|c| c.parse().ok()) {
        return c;
    }
    #[cfg(unix)]
    for fd in [libc::STDOUT_FILENO, libc::STDERR_FILENO] {
        let mut ws: libc::winsize = unsafe { std::mem::zeroed() };
        // SAFETY: TIOCGWINSZ only writes into the winsize struct we pass.
        if unsafe { libc::ioctl(fd, libc::TIOCGWINSZ, &mut ws) } == 0 && ws.ws_col > 0 {
            return ws.ws_col as usize;
        }
    }
    80
}

pub fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

fn pad(s: &str, w: usize, right: bool) -> String {
    let n = s.chars().count();
    let fill = " ".repeat(w.saturating_sub(n));
    if right { format!("{fill}{s}") } else { format!("{s}{fill}") }
}

// ---- tables ----------------------------------------------------------------

pub struct Cell {
    pub text: String,
    pub style: &'static str,
    /// Highlight `code` and **bold** spans inside the text.
    pub markdown: bool,
}

impl Cell {
    pub fn new(text: impl Into<String>, style: &'static str) -> Cell {
        Cell { text: text.into(), style, markdown: false }
    }
    pub fn md(text: impl Into<String>, style: &'static str) -> Cell {
        Cell { text: text.into(), style, markdown: true }
    }
}

/// Prints a table. Every column but the last is capped at `max[i]`; the last column
/// gets the rest of the terminal width. Styled mode draws bat-like grid lines.
pub fn table(headers: &[&str], right: &[bool], max: &[usize], rows: &[Vec<Cell>]) {
    let n = headers.len();
    let sep_w = if on() { 3 } else { 1 };
    let mut w: Vec<usize> = (0..n)
        .map(|i| {
            rows.iter()
                .map(|r| r[i].text.chars().count())
                .chain([headers[i].chars().count()])
                .max()
                .unwrap()
        })
        .collect();
    for i in 0..n - 1 {
        w[i] = w[i].min(max[i]);
    }
    let used: usize = w[..n - 1].iter().sum::<usize>() + sep_w * (n - 1);
    w[n - 1] = w[n - 1].min(term_width().saturating_sub(used).max(10));

    let sep = if on() { paint(GRID, " │ ") } else { " ".into() };
    let rule = |joint: &str| {
        let parts: Vec<String> = w.iter().map(|&x| "─".repeat(x)).collect();
        println!("{}", paint(GRID, &parts.join(&format!("─{joint}─"))));
    };

    if on() {
        rule("┬");
    }
    let head: Vec<String> = (0..n)
        .map(|i| {
            let text = if i == n - 1 { headers[i].to_string() } else { pad(headers[i], w[i], right[i]) };
            paint(BOLD, &text)
        })
        .collect();
    println!("{}", head.join(&sep));
    if on() {
        rule("┼");
    }
    for r in rows {
        let cells: Vec<String> = (0..n)
            .map(|i| {
                let c = &r[i];
                let mut text = truncate(&c.text, w[i]);
                if i < n - 1 {
                    text = pad(&text, w[i], right[i]);
                }
                if c.markdown { inline_md(&text, c.style) } else { paint(c.style, &text) }
            })
            .collect();
        println!("{}", cells.join(&sep));
    }
    if on() {
        rule("┴");
    }
}

// ---- bat-style panel with a gutter -----------------------------------------

const GUTTER: usize = 9;

/// A panel like `bat` draws around a file: a title row, then rows with a gutter
/// (line numbers or labels) on the left.
pub struct Panel {
    width: usize,
}

impl Panel {
    pub fn new() -> Panel {
        Panel { width: term_width().max(GUTTER + 10) }
    }

    fn rule(&self, joint: &str) {
        let right = "─".repeat(self.width - GUTTER - 1);
        println!("{}", paint(GRID, &format!("{}{joint}{right}", "─".repeat(GUTTER))));
    }

    pub fn top(&self, title: &str) {
        self.rule("┬");
        println!("{}{} {}", " ".repeat(GUTTER), paint(GRID, "│"), title);
        self.rule("┼");
    }

    pub fn row(&self, gutter: &str, gutter_style: &str, body: &str) {
        let g = pad(&truncate(gutter, GUTTER - 1), GUTTER - 1, true);
        println!("{} {} {}", paint(gutter_style, &g), paint(GRID, "│"), body);
    }

    pub fn divider(&self) {
        self.rule("┼");
    }

    pub fn bottom(&self) {
        self.rule("┴");
    }
}

// ---- Markdown highlighting -------------------------------------------------

/// Colours `code` spans and **bold** spans; the rest gets `base`. Markers stay visible
/// so the width is unchanged.
pub fn inline_md(s: &str, base: &str) -> String {
    if !on() {
        return s.to_string();
    }
    let mut out = String::new();
    let mut buf = String::new();
    let flush = |out: &mut String, buf: &mut String, style: &str| {
        out.push_str(&paint(style, buf));
        buf.clear();
    };
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '`' {
            flush(&mut out, &mut buf, base);
            let mut code = String::from('`');
            for d in chars.by_ref() {
                code.push(d);
                if d == '`' {
                    break;
                }
            }
            out.push_str(&paint(GREEN, &code));
        } else if c == '*' && chars.peek() == Some(&'*') {
            chars.next();
            flush(&mut out, &mut buf, base);
            let mut bold = String::from("**");
            while let Some(d) = chars.next() {
                bold.push(d);
                if d == '*' && chars.peek() == Some(&'*') {
                    chars.next();
                    bold.push('*');
                    break;
                }
            }
            let style = if base.is_empty() { BOLD.to_string() } else { format!("{base};1") };
            out.push_str(&format!("\x1b[{style}m{bold}\x1b[0m"));
        } else {
            buf.push(c);
        }
    }
    flush(&mut out, &mut buf, base);
    out
}

/// Highlights one line of Markdown in the tasks format. `in_code` tracks fenced blocks.
pub fn md_line(line: &str, in_code: &mut bool) -> String {
    if !on() {
        return line.to_string();
    }
    let t = line.trim_start();
    let indent = &line[..line.len() - t.len()];
    if t.starts_with("```") {
        *in_code = !*in_code;
        return paint(GRAY, line);
    }
    if *in_code {
        return paint(GREEN, line);
    }
    let level = t.chars().take_while(|&c| c == '#').count();
    if level > 0 && t[level..].starts_with(' ') {
        let style = if level == 1 { "1;35" } else { "1;34" };
        return paint(style, line);
    }
    if let Some(rest) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
        let bullet = paint(GRAY, &t[..2]);
        // checkbox
        let b = rest.as_bytes();
        if b.len() >= 3 && b[0] == b'[' && b[2] == b']' {
            let style = match b[1] {
                b'x' | b'X' => GREEN,
                b'/' => YELLOW,
                b'!' => RED,
                b'-' | b'~' => DIM,
                _ => BLUE,
            };
            return format!("{indent}{bullet}{}{}", paint(style, &rest[..3]), inline_md(&rest[3..], ""));
        }
        // metadata line
        if let Some((key, value)) = rest.split_once(':') {
            let k = key.trim().to_lowercase();
            let vstyle = match k.as_str() {
                "status" | "state" => parse_enum::<Status>(value).map(status_style),
                "priority" | "prio" => parse_enum::<Priority>(value).map(priority_style),
                "due" | "deadline" | "date" => Some(""),
                _ => None,
            };
            if let Some(vs) = vstyle {
                return format!("{indent}{bullet}{}{}{}", paint(CYAN, key), paint(GRAY, ":"), paint(vs, value));
            }
        }
        return format!("{indent}{bullet}{}", inline_md(rest, ""));
    }
    if t.starts_with('>') {
        return paint(GRAY, line);
    }
    inline_md(line, "")
}

/// Prints Markdown like `bat file.md`: header, line-number gutter, highlighting.
pub fn print_markdown(title: &str, text: &str) {
    if !on() {
        print!("{text}");
        return;
    }
    let panel = Panel::new();
    panel.top(&format!("File: {}", paint(BOLD, title)));
    let mut in_code = false;
    for (i, line) in text.lines().enumerate() {
        panel.row(&(i + 1).to_string(), GRAY, &md_line(line, &mut in_code));
    }
    panel.bottom();
}
