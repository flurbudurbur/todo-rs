use super::print_incomplete;
use crate::parse::{extract_priority, find_metadata, insert_metadata, is_date_token};
use crate::todo_file::{read_lines, today, todo_file_path, write_lines};

pub fn cmd_start(line: Option<String>) {
    let path = todo_file_path();
    let mut lines = read_lines(&path);

    if lines.is_empty() {
        eprintln!("No todo.txt found (or it's empty) at {}.", path.display());
        std::process::exit(1);
    }

    let n: usize = match line.as_deref().and_then(|s| s.parse::<usize>().ok()) {
        Some(n) if n >= 1 && n <= lines.len() && !lines[n - 1].trim().is_empty() => n,
        _ => {
            eprintln!("Usage: todo start <line-number>\n");
            print_incomplete(&lines);
            std::process::exit(1);
        }
    };

    let line = &lines[n - 1];
    if line.starts_with("x ") {
        eprintln!("Task #{n} is already completed:");
        eprintln!("  {line}");
        std::process::exit(1);
    }

    let (priority, after_priority) = extract_priority(line);
    let trimmed = after_priority.trim_start();
    let (creation_date, mut desc) = {
        let mut it = trimmed.splitn(2, ' ');
        let first = it.next().unwrap_or("");
        if is_date_token(first) {
            (Some(first.to_string()), it.next().unwrap_or("").to_string())
        } else {
            (None, trimmed.to_string())
        }
    };

    if find_metadata(&desc, "start").is_some() {
        println!("Task #{n} is already started:");
        println!("  {line}");
        return;
    }

    desc = insert_metadata(&desc, &format!("start:{}", today()));

    let mut new_line = String::new();
    if let Some(p) = priority {
        new_line.push_str(&format!("({p}) "));
    }
    if let Some(cd) = creation_date {
        new_line.push_str(&cd);
        new_line.push(' ');
    }
    new_line.push_str(&desc);

    lines[n - 1] = new_line.clone();
    write_lines(&path, &lines);

    println!("Started task #{n}:");
    println!("  {new_line}");
}
