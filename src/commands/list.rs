use crate::parse::{extract_priority, find_metadata, is_date_token, strip_metadata, METADATA_KEYS};
use crate::todo_file::{read_lines, todo_file_path};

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

pub fn cmd_list(filter: Option<&str>) {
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

#[cfg(test)]
mod tests {
    use super::*;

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
