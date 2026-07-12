use super::print_incomplete;
use crate::parse::{extract_priority, find_metadata, insert_metadata, is_date_token};
use crate::todo_file::{read_lines, today, todo_file_path, write_lines};

pub fn cmd_done(line: Option<String>) {
    let path = todo_file_path();
    let mut lines = read_lines(&path);

    if lines.is_empty() {
        eprintln!("No todo.txt found (or it's empty) at {}.", path.display());
        std::process::exit(1);
    }

    let n: usize = match line.as_deref().and_then(|s| s.parse::<usize>().ok()) {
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
