mod commands;
mod parse;
mod todo_file;

use commands::{cmd_add, cmd_done, cmd_list, cmd_sort, cmd_start};
use std::env;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();

    if args.is_empty() {
        cmd_list(None);
        return;
    }

    match args[0].as_str() {
        "add" => cmd_add(&args[1..]),
        "done" => cmd_done(&args[1..]),
        "start" => cmd_start(&args[1..]),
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
  todo start <line-number>    Set the start date on a task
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
