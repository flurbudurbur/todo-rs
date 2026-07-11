use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

const METADATA_KEYS: &[&str] = &["start", "due", "effort", "blocked", "worktree", "id", "pri"];

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();

    if args.is_empty() {
        cmd_list(None);
        return;
    }

    match args[0].as_str() {
        "add" => cmd_add(&args[1..]),
        "done" => cmd_done(&args[1..]),
        "list" => {
            let filter = if args.len() > 1 {
                Some(args[1..].join(" "))
            } else {
                None
            };
            cmd_list(filter.as_deref());
        }
        "sort" => cmd_sort(),
        "help" | "-h" | "--help" => print_help(),
        other => {
            eprintln!("Unknown command: {other}\n");
            print_help();
            std::process::exit(1);
        }
    }
}

fn print_help() {
    println!(
        r#"todo — a todo.txt client

Usage:
  todo                        List incomplete tasks (default)
  todo add <task text>        Add a new task
  todo done <line-number>     Mark a task as completed
  todo list [filter]          List tasks, optionally filtered
  todo sort                   Sort todo.txt into canonical order
  todo help                   Show this help

List filters:
  (empty)      incomplete tasks
  all          all tasks
  done         only completed tasks
  (A)-(Z)      incomplete tasks with that priority
  +Project     tasks matching that project tag
  @context     tasks matching that context tag
  blocked      only blocked tasks
  due          tasks with a due date, sorted by due date
  <keyword>    tasks whose line contains the keyword (case-insensitive)

The file used is ./todo.txt if present, else ~/todo.txt, else a new
./todo.txt is created. Override with the TODO_FILE environment variable."#
    );
}

// ---------- file helpers ----------

fn todo_file_path() -> PathBuf {
    if let Ok(p) = env::var("TODO_FILE") {
        return PathBuf::from(p);
    }
    let cwd_file = PathBuf::from("todo.txt");
    if cwd_file.exists() {
        return cwd_file;
    }
    if let Ok(home) = env::var("HOME") {
        let home_file = PathBuf::from(home).join("todo.txt");
        if home_file.exists() {
            return home_file;
        }
    }
    cwd_file
}

fn read_lines(path: &PathBuf) -> Vec<String> {
    match fs::read_to_string(path) {
        Ok(contents) => contents.lines().map(|l| l.to_string()).collect(),
        Err(_) => Vec::new(),
    }
}

fn write_lines(path: &PathBuf, lines: &[String]) {
    let mut contents = lines.join("\n");
    if !lines.is_empty() {
        contents.push('\n');
    }
    if let Err(e) = fs::write(path, contents) {
        eprintln!("Failed to write {}: {}", path.display(), e);
        std::process::exit(1);
    }
}

fn today() -> String {
    // Override hook so tests (and scripts) can pin the date deterministically.
    if let Ok(d) = env::var("TODO_TODAY")
        && is_date_token(&d)
    {
        return d;
    }
    let output = Command::new("date")
        .arg("+%F")
        .output()
        .expect("failed to run `date`");
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

// ---------- parsing helpers ----------

fn is_date_token(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[0..4].iter().all(u8::is_ascii_digit)
        && b[4] == b'-'
        && b[5..7].iter().all(u8::is_ascii_digit)
        && b[7] == b'-'
        && b[8..10].iter().all(u8::is_ascii_digit)
}

fn extract_priority(line: &str) -> (Option<char>, &str) {
    let b = line.as_bytes();
    if b.len() >= 4 && b[0] == b'(' && b[1].is_ascii_uppercase() && b[2] == b')' && b[3] == b' ' {
        (Some(b[1] as char), &line[4..])
    } else {
        (None, line)
    }
}

/// Find the value of `key:value` metadata in `body`. `ctx` is special-cased
/// since its value is double-quoted and may contain spaces.
fn find_metadata(body: &str, key: &str) -> Option<String> {
    if key == "ctx" {
        let pos = body.find("ctx:\"")?;
        let after = &body[pos + 5..];
        let end = after.find('"')?;
        Some(after[..end].to_string())
    } else {
        let prefix = format!("{key}:");
        body.split_whitespace()
            .find_map(|tok| tok.strip_prefix(prefix.as_str()).map(str::to_string))
    }
}

/// Remove the given metadata keys (and, if requested, the ctx:"..." block)
/// from `body`, returning the remaining text with single spaces.
fn strip_metadata(body: &str, keys: &[&str]) -> String {
    let mut s = body.to_string();
    if keys.contains(&"ctx")
        && let Some(pos) = s.find("ctx:\"")
            && let Some(rel_end) = s[pos + 5..].find('"') {
                let end = pos + 5 + rel_end + 1;
                s.replace_range(pos..end, "");
            }
    s.split_whitespace()
        .filter(|tok| {
            !keys
                .iter()
                .any(|k| *k != "ctx" && tok.starts_with(&format!("{k}:")))
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Insert a new `key:value` token into `body`, placed before any existing
/// metadata token (or before the ctx block, which must stay last).
fn is_metadata_token(tok: &str) -> bool {
    tok.starts_with("ctx:\"")
        || METADATA_KEYS
            .iter()
            .any(|k| tok.strip_prefix(k).is_some_and(|rest| rest.starts_with(':')))
}

fn insert_metadata(body: &str, kv: &str) -> String {
    if let Some(pos) = body.find("ctx:\"") {
        let before = body[..pos].trim_end();
        let ctx_part = &body[pos..];
        if before.is_empty() {
            return format!("{kv} {ctx_part}");
        }
        return format!("{before} {kv} {ctx_part}");
    }
    let tokens: Vec<&str> = body.split_whitespace().collect();
    match tokens.iter().position(|t| is_metadata_token(t)) {
        Some(i) => {
            let mut new_tokens = tokens;
            new_tokens.insert(i, kv);
            new_tokens.join(" ")
        }
        None => format!("{} {kv}", body.trim_end()),
    }
}

// ---------- add ----------

fn cmd_add(args: &[String]) {
    let raw = args.join(" ").trim().to_string();
    if raw.is_empty() {
        eprintln!("Usage: todo add [(A)] <task description> [+Project] [@context] [key:value]");
        std::process::exit(1);
    }

    let (priority, rest) = extract_priority(&raw);
    let today = today();

    let mut desc = rest.trim().to_string();
    if find_metadata(&desc, "start").is_none() {
        desc = insert_metadata(&desc, &format!("start:{today}"));
    }

    let mut line = String::new();
    if let Some(p) = priority {
        line.push_str(&format!("({p}) "));
    }
    line.push_str(&today);
    line.push(' ');
    line.push_str(&desc);

    let path = todo_file_path();
    let mut lines = read_lines(&path);
    lines.push(line.clone());
    write_lines(&path, &lines);

    println!("Added task #{} to {}:", lines.len(), path.display());
    println!("  {line}");
}

// ---------- done ----------

fn cmd_done(args: &[String]) {
    let path = todo_file_path();
    let mut lines = read_lines(&path);

    if lines.is_empty() {
        eprintln!("No todo.txt found (or it's empty) at {}.", path.display());
        std::process::exit(1);
    }

    let n: usize = match args.first().and_then(|s| s.parse::<usize>().ok()) {
        Some(n) if n >= 1 && n <= lines.len() && !lines[n - 1].trim().is_empty() => n,
        _ => {
            eprintln!("Usage: todo done <line-number>\n");
            print_incomplete(&lines);
            std::process::exit(1);
        }
    };

    let line = &lines[n - 1];
    if line.starts_with("x ") {
        println!("Task #{n} is already marked done:");
        println!("  {line}");
        return;
    }

    let today_s = today();
    let (priority, after_priority) = extract_priority(line);

    let trimmed = after_priority.trim_start();
    let (creation_date, mut desc) = {
        let mut it = trimmed.splitn(2, ' ');
        let first = it.next().unwrap_or("");
        if is_date_token(first) {
            (first.to_string(), it.next().unwrap_or("").to_string())
        } else {
            (today_s.clone(), trimmed.to_string())
        }
    };

    if find_metadata(&desc, "start").is_none() {
        desc = insert_metadata(&desc, &format!("start:{today_s}"));
    }
    if let Some(p) = priority {
        desc = insert_metadata(&desc, &format!("pri:{p}"));
    }

    let new_line = format!("x {today_s} {creation_date} {desc}");
    lines[n - 1] = new_line.clone();
    write_lines(&path, &lines);

    println!("Completed task #{n}:");
    println!("  {new_line}");
}

fn print_incomplete(lines: &[String]) {
    println!("Incomplete tasks:");
    for (i, line) in lines.iter().enumerate() {
        if !line.starts_with("x ") && !line.trim().is_empty() {
            println!("{:>3}  {}", i + 1, line);
        }
    }
}

// ---------- list ----------

struct Display {
    completed: bool,
    priority: Option<char>,
    due: Option<String>,
    effort: Option<String>,
    blocked: Option<String>,
    ctx: Option<String>,
    clean_desc: String,
}

fn parse_for_display(line: &str) -> Display {
    let (completed, priority, desc_raw) = if let Some(rest) = line.strip_prefix("x ") {
        // Completion and creation dates are both optional in the format.
        let mut remaining = rest.trim_start();
        for _ in 0..2 {
            let mut it = remaining.splitn(2, ' ');
            if is_date_token(it.next().unwrap_or("")) {
                remaining = it.next().unwrap_or("").trim_start();
            } else {
                break;
            }
        }
        (true, None, remaining.to_string())
    } else {
        let (priority, after_priority) = extract_priority(line);
        let trimmed = after_priority.trim_start();
        let mut it = trimmed.splitn(2, ' ');
        let first = it.next().unwrap_or("");
        let desc = if is_date_token(first) {
            it.next().unwrap_or("").to_string()
        } else {
            trimmed.to_string()
        };
        (false, priority, desc)
    };

    let due = find_metadata(&desc_raw, "due");
    let effort = find_metadata(&desc_raw, "effort");
    let blocked = find_metadata(&desc_raw, "blocked");
    let ctx = find_metadata(&desc_raw, "ctx");
    let mut strip_keys: Vec<&str> = METADATA_KEYS.to_vec();
    strip_keys.push("ctx");
    let clean_desc = strip_metadata(&desc_raw, &strip_keys);

    Display {
        completed,
        priority,
        due,
        effort,
        blocked,
        ctx,
        clean_desc,
    }
}

fn cmd_list(filter: Option<&str>) {
    let path = todo_file_path();
    let lines = read_lines(&path);

    if lines.is_empty() {
        println!("No tasks found in {}.", path.display());
        return;
    }

    // Blank lines are kept in `lines` so numbering matches the file; skip
    // them for display and counting.
    let tasks: Vec<(usize, &String)> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .collect();

    if tasks.is_empty() {
        println!("No tasks found in {}.", path.display());
        return;
    }

    let total = tasks.len();
    let completed_count = tasks.iter().filter(|(_, l)| l.starts_with("x ")).count();
    let incomplete_count = total - completed_count;

    let mut matches: Vec<(usize, &String)> = match filter {
        None => tasks
            .iter()
            .copied()
            .filter(|(_, l)| !l.starts_with("x "))
            .collect(),
        Some("all") => tasks,
        Some("done") => tasks
            .iter()
            .copied()
            .filter(|(_, l)| l.starts_with("x "))
            .collect(),
        Some("blocked") => tasks
            .iter()
            .copied()
            .filter(|(_, l)| !l.starts_with("x ") && find_metadata(l, "blocked").is_some())
            .collect(),
        Some("due") => tasks
            .iter()
            .copied()
            .filter(|(_, l)| !l.starts_with("x ") && find_metadata(l, "due").is_some())
            .collect(),
        Some(f) if is_priority_filter(f) => {
            let p = f.as_bytes()[1] as char;
            tasks
                .iter()
                .copied()
                .filter(|(_, l)| !l.starts_with("x ") && extract_priority(l).0 == Some(p))
                .collect()
        }
        Some(f) if f.starts_with('+') || f.starts_with('@') => tasks
            .iter()
            .copied()
            .filter(|(_, l)| l.split_whitespace().any(|tok| tok == f))
            .collect(),
        Some(f) => {
            let needle = f.to_lowercase();
            tasks
                .iter()
                .copied()
                .filter(|(_, l)| l.to_lowercase().contains(&needle))
                .collect()
        }
    };

    if filter == Some("due") {
        matches.sort_by_key(|(_, l)| find_metadata(l, "due").unwrap_or_default());
    }

    let header = match filter {
        None => format!("Active tasks ({}):", matches.len()),
        Some("all") => format!("All tasks ({}):", matches.len()),
        Some("done") => format!("Completed tasks ({}):", matches.len()),
        Some(f) => format!("Tasks matching '{f}' ({}):", matches.len()),
    };
    println!("{header}\n");

    if matches.is_empty() {
        println!("  (no matching tasks)");
    }

    for (idx, line) in &matches {
        let d = parse_for_display(line);
        let mut badges = String::new();
        if d.completed {
            badges.push_str("[x] ");
        }
        if let Some(p) = d.priority {
            badges.push_str(&format!("[{p}] "));
        }
        if let Some(e) = &d.effort {
            badges.push_str(&format!("[{e}] "));
        }
        print!("{:>3}  {}{}", idx + 1, badges, d.clean_desc);
        if let Some(due) = &d.due {
            print!("  due:{due}");
        }
        if let Some(reason) = &d.blocked {
            print!("  [BLOCKED: {reason}]");
        }
        println!();
        if let Some(ctx) = &d.ctx {
            println!("       > {ctx}");
        }
    }

    println!("\n{incomplete_count} incomplete  |  {completed_count} completed  |  {total} total");
}

fn is_priority_filter(f: &str) -> bool {
    let b = f.as_bytes();
    b.len() == 3 && b[0] == b'(' && b[1].is_ascii_uppercase() && b[2] == b')'
}

// ---------- sort ----------

fn cmd_sort() {
    let path = todo_file_path();
    let mut lines = read_lines(&path);
    lines.retain(|l| !l.trim().is_empty());
    if lines.is_empty() {
        println!("No tasks found in {}.", path.display());
        return;
    }
    lines.sort();
    write_lines(&path, &lines);
    println!("Sorted {} into canonical order.", path.display());
}

// ---------- tests ----------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_token_valid() {
        assert!(is_date_token("2026-07-11"));
        assert!(is_date_token("1999-12-31"));
    }

    #[test]
    fn date_token_invalid() {
        assert!(!is_date_token(""));
        assert!(!is_date_token("2026-7-11"));
        assert!(!is_date_token("2026-07-1"));
        assert!(!is_date_token("2026/07/11"));
        assert!(!is_date_token("abcd-ef-gh"));
        assert!(!is_date_token("2026-07-111"));
    }

    #[test]
    fn priority_extracted() {
        assert_eq!(extract_priority("(A) call Bob"), (Some('A'), "call Bob"));
        assert_eq!(extract_priority("(Z) x"), (Some('Z'), "x"));
    }

    #[test]
    fn priority_absent() {
        assert_eq!(extract_priority("call Bob"), (None, "call Bob"));
        assert_eq!(extract_priority("(a) lower"), (None, "(a) lower"));
        assert_eq!(extract_priority("(A)no-space"), (None, "(A)no-space"));
        assert_eq!(extract_priority(""), (None, ""));
    }

    #[test]
    fn metadata_found() {
        assert_eq!(
            find_metadata("task due:2026-07-15 +Work", "due"),
            Some("2026-07-15".to_string())
        );
    }

    #[test]
    fn metadata_key_must_match_token_start() {
        assert_eq!(find_metadata("task overdue:2026-07-15", "due"), None);
        assert_eq!(find_metadata("fix unblocked:parser", "blocked"), None);
    }

    #[test]
    fn metadata_ctx_value_may_contain_spaces() {
        assert_eq!(
            find_metadata(r#"task ctx:"some longer context""#, "ctx"),
            Some("some longer context".to_string())
        );
    }

    #[test]
    fn metadata_missing() {
        assert_eq!(find_metadata("plain task", "due"), None);
        assert_eq!(find_metadata("plain task", "ctx"), None);
    }

    #[test]
    fn strip_removes_known_keys_and_ctx() {
        let body = r#"fix parser due:2026-07-15 blocked:review ctx:"waiting on Bob""#;
        let mut keys: Vec<&str> = METADATA_KEYS.to_vec();
        keys.push("ctx");
        assert_eq!(strip_metadata(body, &keys), "fix parser");
    }

    #[test]
    fn strip_keeps_urls_and_times() {
        let body = "read https://example.com at 14:00 due:2026-07-15";
        assert_eq!(
            strip_metadata(body, METADATA_KEYS),
            "read https://example.com at 14:00"
        );
    }

    #[test]
    fn metadata_token_detection() {
        assert!(is_metadata_token("due:2026-07-15"));
        assert!(is_metadata_token("start:2026-07-11"));
        assert!(is_metadata_token(r#"ctx:"x""#));
        assert!(!is_metadata_token("https://example.com"));
        assert!(!is_metadata_token("14:00"));
        assert!(!is_metadata_token("overdue:1"));
    }

    #[test]
    fn insert_appends_when_no_metadata() {
        assert_eq!(
            insert_metadata("call Bob", "start:2026-07-11"),
            "call Bob start:2026-07-11"
        );
    }

    #[test]
    fn insert_goes_before_existing_metadata() {
        assert_eq!(
            insert_metadata("call Bob due:2026-07-15", "start:2026-07-11"),
            "call Bob start:2026-07-11 due:2026-07-15"
        );
    }

    #[test]
    fn insert_skips_urls_and_times() {
        assert_eq!(
            insert_metadata("read https://example.com/guide", "start:2026-07-11"),
            "read https://example.com/guide start:2026-07-11"
        );
        assert_eq!(
            insert_metadata("Meet Bob at 14:00", "start:2026-07-11"),
            "Meet Bob at 14:00 start:2026-07-11"
        );
    }

    #[test]
    fn insert_stays_before_ctx() {
        assert_eq!(
            insert_metadata(r#"fix thing ctx:"why""#, "start:2026-07-11"),
            r#"fix thing start:2026-07-11 ctx:"why""#
        );
    }

    #[test]
    fn insert_with_leading_ctx_has_no_leading_space() {
        assert_eq!(
            insert_metadata(r#"ctx:"why" fix thing"#, "start:2026-07-11"),
            r#"start:2026-07-11 ctx:"why" fix thing"#
        );
    }

    #[test]
    fn display_incomplete_with_priority_and_date() {
        let d = parse_for_display("(A) 2026-07-11 write report due:2026-07-15 start:2026-07-11");
        assert!(!d.completed);
        assert_eq!(d.priority, Some('A'));
        assert_eq!(d.due.as_deref(), Some("2026-07-15"));
        assert_eq!(d.clean_desc, "write report");
    }

    #[test]
    fn display_incomplete_without_date() {
        let d = parse_for_display("call Bob @phone");
        assert!(!d.completed);
        assert_eq!(d.priority, None);
        assert_eq!(d.clean_desc, "call Bob @phone");
    }

    #[test]
    fn display_completed_with_both_dates() {
        let d = parse_for_display("x 2026-07-11 2026-07-10 call mom start:2026-07-10");
        assert!(d.completed);
        assert_eq!(d.clean_desc, "call mom");
    }

    #[test]
    fn display_completed_without_creation_date() {
        let d = parse_for_display("x 2026-07-10 call mom about dinner");
        assert!(d.completed);
        assert_eq!(d.clean_desc, "call mom about dinner");
    }

    #[test]
    fn display_completed_without_any_dates() {
        let d = parse_for_display("x call mom");
        assert!(d.completed);
        assert_eq!(d.clean_desc, "call mom");
    }

    #[test]
    fn priority_filter_shape() {
        assert!(is_priority_filter("(A)"));
        assert!(!is_priority_filter("(a)"));
        assert!(!is_priority_filter("(AB)"));
        assert!(!is_priority_filter("A"));
    }
}
