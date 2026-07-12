mod commands;
mod config;
mod parse;
mod todo_file;

use clap::{Parser, Subcommand};
use commands::{cmd_add, cmd_done, cmd_list, cmd_sort, cmd_start};

#[derive(Parser)]
#[command(name = "todo", about = "A todo.txt client", disable_help_subcommand = true)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Add a new task
    Add {
        #[arg(short = 's', long = "started")]
        started: bool,
        text: Vec<String>,
    },
    /// Mark a task as completed
    Done { line: Option<String> },
    /// Set the start date on a task
    Start { line: Option<String> },
    /// List tasks, optionally filtered
    List { filter: Vec<String> },
    /// Sort todo.txt into canonical order
    Sort,
    /// Show help, optionally for a specific command
    Help { command: Option<String> },
}

fn main() {
    let args: Vec<String> = std::env::args().collect();

    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(e) => {
            use clap::error::ErrorKind;
            match e.kind() {
                ErrorKind::DisplayHelp | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand => {
                    print_help();
                    std::process::exit(0);
                }
                ErrorKind::InvalidSubcommand => {
                    let other = args.get(1).cloned().unwrap_or_default();
                    eprintln!("Unknown command: {other}\n");
                    print_help();
                    std::process::exit(1);
                }
                _ => e.exit(),
            }
        }
    };

    match cli.command {
        None => cmd_list(None),
        Some(Commands::Add { started, text }) => cmd_add(&text, started),
        Some(Commands::Done { line }) => cmd_done(line),
        Some(Commands::Start { line }) => cmd_start(line),
        Some(Commands::List { filter }) => {
            let f = if filter.is_empty() {
                None
            } else {
                Some(filter.join(" "))
            };
            cmd_list(f.as_deref());
        }
        Some(Commands::Sort) => cmd_sort(),
        Some(Commands::Help { command }) => match command {
            None => print_help(),
            Some(cmd) => match command_help(&cmd) {
                Some(text) => println!("{text}"),
                None => {
                    eprintln!("Unknown command: {cmd}\n");
                    print_help();
                    std::process::exit(1);
                }
            },
        },
    }
}

fn command_help(command: &str) -> Option<&'static str> {
    let text = match command {
        "add" => {
            r#"todo add — Add a new task

Usage:
  todo add [(A)] <task description> [+Project] [@context] [key:value] [-s|--started]

Description:
  Appends a new task to todo.txt, prepending today's creation date.
  An optional priority in the form (A)-(Z) may lead the task text.

Options:
  -s, --started    Mark the new task as already started (adds start:<today>)

Examples:
  todo add write report
  todo add (A) write report +Work @desk
  todo add -s fix the bug +Project"#
        }
        "done" => {
            r#"todo done — Mark a task as completed

Usage:
  todo done <line-number>

Description:
  Marks the task at the given line number as completed, prepending
  "x <completion-date>" and preserving the original creation date
  and priority (stored as pri:<X>) if present."#
        }
        "start" => {
            r#"todo start — Set the start date on a task

Usage:
  todo start <line-number>

Description:
  Adds start:<today> metadata to the task at the given line number,
  marking it as in progress. Has no effect if the task is already
  started, and fails if the task is already completed."#
        }
        "list" => {
            r#"todo list — List tasks, optionally filtered

Usage:
  todo list [filter]
  todo                 (same as "todo list" with no filter)

Filters:
  (empty)      incomplete tasks
  all          all tasks
  done         only completed tasks
  (A)-(Z)      incomplete tasks with that priority
  +Project     tasks matching that project tag
  @context     tasks matching that context tag
  blocked      only blocked tasks
  due          tasks with a due date, sorted by due date
  <keyword>    tasks whose line contains the keyword (case-insensitive)"#
        }
        "sort" => {
            r#"todo sort — Sort todo.txt into canonical order

Usage:
  todo sort

Description:
  Rewrites todo.txt with blank lines removed and the remaining
  lines sorted lexicographically."#
        }
        "help" => {
            r#"todo help — Show help

Usage:
  todo help [command]

Description:
  With no argument, shows the general help overview. With a command
  name, shows detailed help and a description for that command."#
        }
        _ => return None,
    };
    Some(text)
}

fn print_help() {
    println!(
        r#"todo — a todo.txt client

Usage:
  todo                        List incomplete tasks (default)
  todo add <task text>        Add a new task
    -s, --started              Mark the new task as already started
  todo done <line-number>     Mark a task as completed
  todo start <line-number>    Set the start date on a task
  todo list [filter]          List tasks, optionally filtered
  todo sort                   Sort todo.txt into canonical order
  todo help [command]         Show this help, or detailed help for a command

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

Config:
  File used is ./todo.txt by default. Set use_global_todo: true in the
  config file below to use the XDG data file instead.

  $XDG_CONFIG_HOME/todo/todo.conf   config file (default: ~/.config/todo/todo.conf)
  $XDG_DATA_HOME/todo/todo.txt      global todo file (default: ~/.local/share/todo/todo.txt)"#
    );
}
