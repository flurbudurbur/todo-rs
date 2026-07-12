use crate::todo_file::{read_lines, todo_file_path, write_lines};

pub fn cmd_sort() {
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
