use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use crate::config;
use crate::parse::is_date_token;

pub fn todo_file_path() -> PathBuf {
    if config::use_global_todo() {
        config::data_file_path()
    } else {
        PathBuf::from("todo.txt")
    }
}

pub fn read_lines(path: &PathBuf) -> Vec<String> {
    match fs::read_to_string(path) {
        Ok(contents) => contents.lines().map(|l| l.to_string()).collect(),
        Err(_) => Vec::new(),
    }
}

pub fn write_lines(path: &PathBuf, lines: &[String]) {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        let _ = fs::create_dir_all(parent);
    }
    let mut contents = lines.join("\n");
    if !lines.is_empty() {
        contents.push('\n');
    }
    if let Err(e) = fs::write(path, contents) {
        eprintln!("Failed to write {}: {}", path.display(), e);
        std::process::exit(1);
    }
}

pub fn today() -> String {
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
