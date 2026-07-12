use crate::parse::{extract_priority, insert_metadata};
use crate::todo_file::{read_lines, today, todo_file_path, write_lines};

pub fn cmd_add(text: &[String], started: bool) {
    let raw = text.join(" ").trim().to_string();
    if raw.is_empty() {
        eprintln!("Usage: todo add [(A)] <task description> [+Project] [@context] [key:value] [-s|--started]");
        std::process::exit(1);
    }

    let (priority, rest) = extract_priority(&raw);
    let today = today();

    let mut desc = rest.trim().to_string();
    if started {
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
