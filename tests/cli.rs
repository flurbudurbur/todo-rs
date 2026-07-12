//! End-to-end tests that run the compiled binary against a scratch todo file.

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// Pinned via the TODO_TODAY override so tests can't flake at midnight.
const TODAY: &str = "2026-07-11";

fn scratch_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "todo-cli-test-{label}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// Local-mode harness: runs the binary in a scratch cwd with its own
/// (empty, config-less) XDG dirs, so it always resolves ./todo.txt.
struct Todo {
    dir: PathBuf,
    file: PathBuf,
}

impl Todo {
    fn with(contents: &str) -> Self {
        let dir = scratch_dir("local");
        let file = dir.join("todo.txt");
        fs::write(&file, contents).unwrap();
        Todo { dir, file }
    }

    /// Returns (stdout, stderr, success).
    fn run(&self, args: &[&str]) -> (String, String, bool) {
        let out = Command::new(env!("CARGO_BIN_EXE_todo"))
            .args(args)
            .current_dir(&self.dir)
            .env("TODO_TODAY", TODAY)
            .env("XDG_CONFIG_HOME", self.dir.join("xdg-config"))
            .env("XDG_DATA_HOME", self.dir.join("xdg-data"))
            .output()
            .expect("failed to run todo binary");
        (
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
            out.status.success(),
        )
    }

    fn contents(&self) -> String {
        fs::read_to_string(&self.file).unwrap_or_default()
    }
}

impl Drop for Todo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

// ---------- add ----------

#[test]
fn add_prepends_creation_date() {
    let t = Todo::with("");
    let (out, _, ok) = t.run(&["add", "(A)", "write report", "+Work"]);
    assert!(ok);
    assert!(out.contains("Added task #1"));
    assert_eq!(
        t.contents(),
        format!("(A) {TODAY} write report +Work\n")
    );
}

#[test]
fn add_leaves_urls_and_times_intact() {
    let t = Todo::with("");
    t.run(&["add", "read https://example.com/guide"]);
    t.run(&["add", "Meet Bob at 14:00"]);
    assert_eq!(
        t.contents(),
        format!(
            "{TODAY} read https://example.com/guide\n\
             {TODAY} Meet Bob at 14:00\n"
        )
    );
}

#[test]
fn add_preserves_explicit_metadata() {
    let t = Todo::with("");
    t.run(&["add", "pay rent due:2026-07-31"]);
    assert_eq!(
        t.contents(),
        format!("{TODAY} pay rent due:2026-07-31\n")
    );
}

#[test]
fn add_started_flag_sets_start_metadata() {
    let t = Todo::with("");
    t.run(&["add", "--started", "call bob"]);
    assert_eq!(t.contents(), format!("{TODAY} call bob start:{TODAY}\n"));
}

#[test]
fn add_started_short_flag_sets_start_metadata() {
    let t = Todo::with("");
    t.run(&["add", "-s", "(A)", "call bob"]);
    assert_eq!(
        t.contents(),
        format!("(A) {TODAY} call bob start:{TODAY}\n")
    );
}

#[test]
fn add_started_flag_can_appear_after_description() {
    let t = Todo::with("");
    t.run(&["add", "call bob", "-s"]);
    assert_eq!(t.contents(), format!("{TODAY} call bob start:{TODAY}\n"));
}

#[test]
fn add_without_text_fails() {
    let t = Todo::with("");
    let (_, err, ok) = t.run(&["add"]);
    assert!(!ok);
    assert!(err.contains("Usage: todo add"));
}

// ---------- done ----------

#[test]
fn done_marks_task_and_captures_priority() {
    let t = Todo::with("(B) 2026-07-01 pay rent due:2026-07-31\n");
    let (out, _, ok) = t.run(&["done", "1"]);
    assert!(ok);
    assert!(out.contains("Completed task #1"));
    assert_eq!(
        t.contents(),
        format!("x {TODAY} 2026-07-01 pay rent pri:B start:{TODAY} due:2026-07-31\n")
    );
}

#[test]
fn done_on_completed_task_is_a_noop() {
    let before = "x 2026-07-01 2026-06-01 old task\n";
    let t = Todo::with(before);
    let (out, _, ok) = t.run(&["done", "1"]);
    assert!(ok);
    assert!(out.contains("already marked done"));
    assert_eq!(t.contents(), before);
}

#[test]
fn done_rejects_bad_line_numbers() {
    let before = "task one\n\ntask two\n";
    let t = Todo::with(before);

    for bad in ["0", "2", "99", "abc"] {
        let (_, err, ok) = t.run(&["done", bad]);
        assert!(!ok, "done {bad} should fail");
        assert!(err.contains("Usage: todo done"));
    }
    assert_eq!(t.contents(), before);
}

// ---------- start ----------

#[test]
fn start_sets_start_metadata_preserving_priority_and_date() {
    let t = Todo::with("(B) 2026-07-01 write report due:2026-07-20\n");
    let (out, _, ok) = t.run(&["start", "1"]);
    assert!(ok);
    assert!(out.contains("Started task #1"));
    assert_eq!(
        t.contents(),
        format!("(B) 2026-07-01 write report start:{TODAY} due:2026-07-20\n")
    );
}

#[test]
fn start_on_task_without_priority_or_date() {
    let t = Todo::with("plain task no date\n");
    let (_, _, ok) = t.run(&["start", "1"]);
    assert!(ok);
    assert_eq!(
        t.contents(),
        format!("plain task no date start:{TODAY}\n")
    );
}

#[test]
fn start_on_already_started_task_is_a_noop() {
    let before = "2026-07-01 pay rent start:2026-07-05\n";
    let t = Todo::with(before);
    let (out, _, ok) = t.run(&["start", "1"]);
    assert!(ok);
    assert!(out.contains("already started"));
    assert_eq!(t.contents(), before);
}

#[test]
fn start_on_completed_task_fails() {
    let before = "x 2026-07-05 2026-07-01 pay rent\n";
    let t = Todo::with(before);
    let (_, err, ok) = t.run(&["start", "1"]);
    assert!(!ok);
    assert!(err.contains("already completed"));
    assert_eq!(t.contents(), before);
}

#[test]
fn start_rejects_bad_line_numbers() {
    let before = "task one\n\ntask two\n";
    let t = Todo::with(before);

    for bad in ["0", "2", "99", "abc"] {
        let (_, err, ok) = t.run(&["start", bad]);
        assert!(!ok, "start {bad} should fail");
        assert!(err.contains("Usage: todo start"));
    }
    assert_eq!(t.contents(), before);
}

// ---------- list ----------

#[test]
fn list_numbers_match_file_lines_with_blanks() {
    let t = Todo::with("task one\n\ntask two\n");
    let (out, _, _) = t.run(&["list"]);
    assert!(out.contains("  1  task one"));
    assert!(out.contains("  3  task two"));
    assert!(out.contains("2 incomplete"));

    let (_, _, ok) = t.run(&["done", "3"]);
    assert!(ok);
    assert!(t.contents().starts_with("task one\n\nx "));
}

#[test]
fn list_blocked_matches_exact_metadata_only() {
    let t = Todo::with(
        "fix unblocked:parser issue\n\
         fix parser blocked:review\n\
         x 2026-07-01 2026-06-01 done task blocked:old\n",
    );
    let (out, _, _) = t.run(&["list", "blocked"]);
    assert!(out.contains("'blocked' (1)"));
    assert!(out.contains("fix parser"));
    assert!(!out.contains("unblocked"));
    assert!(!out.contains("done task"));
}

#[test]
fn list_priority_filter_matches_only_real_priority() {
    let t = Todo::with("(B) call (A)dam\n(A) real task\n");
    let (out, _, _) = t.run(&["list", "(A)"]);
    assert!(out.contains("'(A)' (1)"));
    assert!(out.contains("real task"));
    assert!(!out.contains("dam"));
}

#[test]
fn list_project_filter_matches_whole_token() {
    let t = Todo::with("prune +Apple tree\nplan +App launch\n");
    let (out, _, _) = t.run(&["list", "+App"]);
    assert!(out.contains("'+App' (1)"));
    assert!(out.contains("plan"));
    assert!(!out.contains("prune"));
}

#[test]
fn list_due_sorts_by_date_and_skips_done() {
    let t = Todo::with(
        "later thing due:2026-08-01\n\
         x 2026-07-01 2026-06-01 finished due:2026-06-05\n\
         earlier thing due:2026-07-01\n",
    );
    let (out, _, _) = t.run(&["list", "due"]);
    let earlier = out.find("earlier thing").unwrap();
    let later = out.find("later thing").unwrap();
    assert!(earlier < later);
    assert!(!out.contains("finished"));
}

#[test]
fn list_shows_completed_task_without_creation_date_fully() {
    let t = Todo::with("x 2026-07-10 call mom about dinner\n");
    let (out, _, _) = t.run(&["list", "all"]);
    assert!(out.contains("[x] call mom about dinner"));
}

#[test]
fn list_shows_ctx_as_context_line() {
    let line = r#"2026-07-01 write report ctx:"quarterly numbers" due:2026-07-15"#;
    let t = Todo::with(&format!("{line}\n"));
    let (out, _, _) = t.run(&["list"]);
    assert!(out.contains("write report"));
    assert!(out.contains("> quarterly numbers"));
    assert!(!out.contains("ctx:"));
}

#[test]
fn list_keyword_filter_is_case_insensitive() {
    let t = Todo::with("Call the BANK\nwater plants\n");
    let (out, _, _) = t.run(&["list", "bank"]);
    assert!(out.contains("'bank' (1)"));
    assert!(out.contains("Call the BANK"));
}

// ---------- sort ----------

#[test]
fn sort_orders_lines_and_drops_blanks() {
    let t = Todo::with("b task\n\na task\n");
    let (_, _, ok) = t.run(&["sort"]);
    assert!(ok);
    assert_eq!(t.contents(), "a task\nb task\n");
}

// ---------- misc ----------

#[test]
fn unknown_command_fails() {
    let t = Todo::with("");
    let (_, err, ok) = t.run(&["bogus"]);
    assert!(!ok);
    assert!(err.contains("Unknown command"));
}

// ---------- help ----------

#[test]
fn help_with_no_argument_shows_general_help() {
    let t = Todo::with("");
    let (out, _, ok) = t.run(&["help"]);
    assert!(ok);
    assert!(out.contains("todo — a todo.txt client"));
    assert!(out.contains("todo add"));
    assert!(out.contains("todo done"));
}

#[test]
fn help_add_shows_detailed_help() {
    let t = Todo::with("");
    let (out, _, ok) = t.run(&["help", "add"]);
    assert!(ok);
    assert!(out.contains("todo add"));
    assert!(out.contains("Add a new task"));
    assert!(out.contains("-s, --started"));
    assert!(!out.contains("todo done <line-number>     Mark a task as completed"));
}

#[test]
fn help_done_shows_detailed_help() {
    let t = Todo::with("");
    let (out, _, ok) = t.run(&["help", "done"]);
    assert!(ok);
    assert!(out.contains("todo done"));
    assert!(out.contains("Mark a task as completed"));
}

#[test]
fn help_start_shows_detailed_help() {
    let t = Todo::with("");
    let (out, _, ok) = t.run(&["help", "start"]);
    assert!(ok);
    assert!(out.contains("todo start"));
    assert!(out.contains("Set the start date"));
}

#[test]
fn help_list_shows_detailed_help_with_filters() {
    let t = Todo::with("");
    let (out, _, ok) = t.run(&["help", "list"]);
    assert!(ok);
    assert!(out.contains("todo list"));
    assert!(out.contains("+Project"));
    assert!(out.contains("@context"));
}

#[test]
fn help_sort_shows_detailed_help() {
    let t = Todo::with("");
    let (out, _, ok) = t.run(&["help", "sort"]);
    assert!(ok);
    assert!(out.contains("todo sort"));
    assert!(out.contains("canonical order"));
}

#[test]
fn help_unknown_command_fails_with_hint() {
    let t = Todo::with("");
    let (_, err, ok) = t.run(&["help", "bogus"]);
    assert!(!ok);
    assert!(err.contains("Unknown command: bogus"));
}

// ---------- xdg config ----------

#[test]
fn no_config_file_defaults_to_local_todo_txt() {
    let dir = scratch_dir("xdg-nolocal");
    let cwd = dir.join("cwd");
    fs::create_dir_all(&cwd).unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_todo"))
        .args(["add", "buy milk"])
        .current_dir(&cwd)
        .env("TODO_TODAY", TODAY)
        .env("XDG_CONFIG_HOME", dir.join("xdg-config"))
        .env("XDG_DATA_HOME", dir.join("xdg-data"))
        .output()
        .expect("failed to run todo binary");
    assert!(out.status.success());
    assert_eq!(
        fs::read_to_string(cwd.join("todo.txt")).unwrap(),
        format!("{TODAY} buy milk\n")
    );
    assert!(!dir.join("xdg-data").join("todo").join("todo.txt").exists());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn use_global_todo_false_keeps_local_todo_txt() {
    let dir = scratch_dir("xdg-false");
    let cwd = dir.join("cwd");
    let config_home = dir.join("xdg-config");
    fs::create_dir_all(&cwd).unwrap();
    fs::create_dir_all(config_home.join("todo")).unwrap();
    fs::write(
        config_home.join("todo").join("todo.conf"),
        "use_global_todo: false\n",
    )
    .unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_todo"))
        .args(["add", "buy milk"])
        .current_dir(&cwd)
        .env("TODO_TODAY", TODAY)
        .env("XDG_CONFIG_HOME", &config_home)
        .env("XDG_DATA_HOME", dir.join("xdg-data"))
        .output()
        .expect("failed to run todo binary");
    assert!(out.status.success());
    assert_eq!(
        fs::read_to_string(cwd.join("todo.txt")).unwrap(),
        format!("{TODAY} buy milk\n")
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn use_global_todo_true_writes_to_xdg_data_home() {
    let dir = scratch_dir("xdg-true");
    let cwd = dir.join("cwd");
    let config_home = dir.join("xdg-config");
    let data_home = dir.join("xdg-data");
    fs::create_dir_all(&cwd).unwrap();
    fs::create_dir_all(config_home.join("todo")).unwrap();
    fs::write(
        config_home.join("todo").join("todo.conf"),
        "use_global_todo: true\n",
    )
    .unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_todo"))
        .args(["add", "buy milk"])
        .current_dir(&cwd)
        .env("TODO_TODAY", TODAY)
        .env("XDG_CONFIG_HOME", &config_home)
        .env("XDG_DATA_HOME", &data_home)
        .output()
        .expect("failed to run todo binary");
    assert!(out.status.success());
    assert_eq!(
        fs::read_to_string(data_home.join("todo").join("todo.txt")).unwrap(),
        format!("{TODAY} buy milk\n")
    );
    assert!(!cwd.join("todo.txt").exists());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn unset_xdg_vars_default_to_home_dot_config_and_dot_local_share() {
    let dir = scratch_dir("xdg-unset");
    let home = dir.join("home");
    let cwd = dir.join("cwd");
    fs::create_dir_all(home.join(".config").join("todo")).unwrap();
    fs::create_dir_all(&cwd).unwrap();
    fs::write(
        home.join(".config").join("todo").join("todo.conf"),
        "use_global_todo: true\n",
    )
    .unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_todo"))
        .args(["add", "buy milk"])
        .current_dir(&cwd)
        .env("TODO_TODAY", TODAY)
        .env("HOME", &home)
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("XDG_DATA_HOME")
        .output()
        .expect("failed to run todo binary");
    assert!(out.status.success());
    assert_eq!(
        fs::read_to_string(
            home.join(".local")
                .join("share")
                .join("todo")
                .join("todo.txt")
        )
        .unwrap(),
        format!("{TODAY} buy milk\n")
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn empty_xdg_vars_default_to_home_dot_config_and_dot_local_share() {
    let dir = scratch_dir("xdg-empty");
    let home = dir.join("home");
    let cwd = dir.join("cwd");
    fs::create_dir_all(home.join(".config").join("todo")).unwrap();
    fs::create_dir_all(&cwd).unwrap();
    fs::write(
        home.join(".config").join("todo").join("todo.conf"),
        "use_global_todo: true\n",
    )
    .unwrap();

    let out = Command::new(env!("CARGO_BIN_EXE_todo"))
        .args(["add", "buy milk"])
        .current_dir(&cwd)
        .env("TODO_TODAY", TODAY)
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", "")
        .env("XDG_DATA_HOME", "")
        .output()
        .expect("failed to run todo binary");
    assert!(out.status.success());
    assert_eq!(
        fs::read_to_string(
            home.join(".local")
                .join("share")
                .join("todo")
                .join("todo.txt")
        )
        .unwrap(),
        format!("{TODAY} buy milk\n")
    );

    let _ = fs::remove_dir_all(&dir);
}
