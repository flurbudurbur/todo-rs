use std::env;
use std::fs;
use std::path::PathBuf;

/// Resolves an XDG base directory: the env var if set and non-empty,
/// otherwise `$HOME/<default_relative>`.
fn xdg_base_dir(var: &str, default_relative: &str) -> PathBuf {
    match env::var(var) {
        Ok(v) if !v.is_empty() => PathBuf::from(v),
        _ => {
            let home = env::var("HOME").unwrap_or_default();
            PathBuf::from(home).join(default_relative)
        }
    }
}

pub fn config_file_path() -> PathBuf {
    xdg_base_dir("XDG_CONFIG_HOME", ".config")
        .join("todo")
        .join("todo.conf")
}

pub fn data_file_path() -> PathBuf {
    xdg_base_dir("XDG_DATA_HOME", ".local/share")
        .join("todo")
        .join("todo.txt")
}

/// Parses a `use_global_todo: true|false` line out of a todo.conf's
/// contents. Missing or unrecognized values default to `false`.
pub fn parse_use_global_todo(contents: &str) -> bool {
    contents
        .lines()
        .find_map(|line| line.trim().strip_prefix("use_global_todo:"))
        .is_some_and(|v| v.trim() == "true")
}

pub fn use_global_todo() -> bool {
    match fs::read_to_string(config_file_path()) {
        Ok(contents) => parse_use_global_todo(&contents),
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn use_global_todo_true() {
        assert!(parse_use_global_todo("use_global_todo: true\n"));
        assert!(parse_use_global_todo("use_global_todo:true\n"));
    }

    #[test]
    fn use_global_todo_false_or_missing() {
        assert!(!parse_use_global_todo("use_global_todo: false\n"));
        assert!(!parse_use_global_todo(""));
        assert!(!parse_use_global_todo("some_other_key: true\n"));
    }

    #[test]
    fn use_global_todo_ignores_surrounding_lines() {
        let contents = "# comment\nother_key: 1\nuse_global_todo: true\ntrailing: x\n";
        assert!(parse_use_global_todo(contents));
    }
}
