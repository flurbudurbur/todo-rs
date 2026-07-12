//! End-to-end tests that run the compiled binary against a scratch todo file.

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// Pinned via the TODO_TODAY override so tests can't flake at midnight.
const TODAY: &str = "2026-07-11";

struct Todo {
    file: PathBuf,
}

impl Todo {
    fn with(contents: &str) -> Self {
        let file = std::env::temp_dir().join(format!(
            "todo-cli-test-{}-{}.txt",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        fs::write(&file, contents).unwrap();
        Todo { file }
    }

    /// Runs the binary with TODO_FILE pointing at the scratch file.
    /// Returns (stdout, stderr, success).
    fn run(&self, args: &[&str]) -> (String, String, bool) {
        let out = Command::new(env!("CARGO_BIN_EXE_todo"))
            .args(args)
            .env("TODO_FILE", &self.file)
            .env("TODO_TODAY", TODAY)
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
        let _ = fs::remove_file(&self.file);
    }
}

// ---------- add ----------

#[test]
fn add_prepends_creation_date_and_start_metadata() {
    let t = Todo::with("");
    let (out, _, ok) = t.run(&["add", "(A)", "write report", "+Work"]);
    assert!(ok);
    assert!(out.contains("Added task #1"));
    assert_eq!(
        t.contents(),
        format!("(A) {TODAY} write report +Work start:{TODAY}\n")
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
            "{TODAY} read https://example.com/guide start:{TODAY}\n\
             {TODAY} Meet Bob at 14:00 start:{TODAY}\n"
        )
    );
}

#[test]
fn add_places_start_before_existing_metadata() {
    let t = Todo::with("");
    t.run(&["add", "pay rent due:2026-07-31"]);
    assert_eq!(
        t.contents(),
        format!("{TODAY} pay rent start:{TODAY} due:2026-07-31\n")
    );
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
