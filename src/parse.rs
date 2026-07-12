pub const METADATA_KEYS: &[&str] = &["start", "due", "effort", "blocked", "worktree", "id", "pri"];

pub fn is_date_token(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[0..4].iter().all(u8::is_ascii_digit)
        && b[4] == b'-'
        && b[5..7].iter().all(u8::is_ascii_digit)
        && b[7] == b'-'
        && b[8..10].iter().all(u8::is_ascii_digit)
}

pub fn extract_priority(line: &str) -> (Option<char>, &str) {
    let b = line.as_bytes();
    if b.len() >= 4 && b[0] == b'(' && b[1].is_ascii_uppercase() && b[2] == b')' && b[3] == b' ' {
        (Some(b[1] as char), &line[4..])
    } else {
        (None, line)
    }
}

/// Find the value of `key:value` metadata in `body`. `ctx` is special-cased
/// since its value is double-quoted and may contain spaces.
pub fn find_metadata(body: &str, key: &str) -> Option<String> {
    if key == "ctx" {
        let pos = body.find("ctx:\"")?;
        let after = &body[pos + 5..];
        let end = after.find('"')?;
        Some(after[..end].to_string())
    } else {
        let prefix = format!("{key}:");
        body.split_whitespace()
            .find_map(|tok| tok.strip_prefix(prefix.as_str()).map(str::to_string))
    }
}

/// Remove the given metadata keys (and, if requested, the ctx:"..." block)
/// from `body`, returning the remaining text with single spaces.
pub fn strip_metadata(body: &str, keys: &[&str]) -> String {
    let mut s = body.to_string();
    if keys.contains(&"ctx")
        && let Some(pos) = s.find("ctx:\"")
            && let Some(rel_end) = s[pos + 5..].find('"') {
                let end = pos + 5 + rel_end + 1;
                s.replace_range(pos..end, "");
            }
    s.split_whitespace()
        .filter(|tok| {
            !keys
                .iter()
                .any(|k| *k != "ctx" && tok.starts_with(&format!("{k}:")))
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Insert a new `key:value` token into `body`, placed before any existing
/// metadata token (or before the ctx block, which must stay last).
pub fn is_metadata_token(tok: &str) -> bool {
    tok.starts_with("ctx:\"")
        || METADATA_KEYS
            .iter()
            .any(|k| tok.strip_prefix(k).is_some_and(|rest| rest.starts_with(':')))
}

pub fn insert_metadata(body: &str, kv: &str) -> String {
    if let Some(pos) = body.find("ctx:\"") {
        let before = body[..pos].trim_end();
        let ctx_part = &body[pos..];
        if before.is_empty() {
            return format!("{kv} {ctx_part}");
        }
        return format!("{before} {kv} {ctx_part}");
    }
    let tokens: Vec<&str> = body.split_whitespace().collect();
    match tokens.iter().position(|t| is_metadata_token(t)) {
        Some(i) => {
            let mut new_tokens = tokens;
            new_tokens.insert(i, kv);
            new_tokens.join(" ")
        }
        None => format!("{} {kv}", body.trim_end()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_token_valid() {
        assert!(is_date_token("2026-07-11"));
        assert!(is_date_token("1999-12-31"));
    }

    #[test]
    fn date_token_invalid() {
        assert!(!is_date_token(""));
        assert!(!is_date_token("2026-7-11"));
        assert!(!is_date_token("2026-07-1"));
        assert!(!is_date_token("2026/07/11"));
        assert!(!is_date_token("abcd-ef-gh"));
        assert!(!is_date_token("2026-07-111"));
    }

    #[test]
    fn priority_extracted() {
        assert_eq!(extract_priority("(A) call Bob"), (Some('A'), "call Bob"));
        assert_eq!(extract_priority("(Z) x"), (Some('Z'), "x"));
    }

    #[test]
    fn priority_absent() {
        assert_eq!(extract_priority("call Bob"), (None, "call Bob"));
        assert_eq!(extract_priority("(a) lower"), (None, "(a) lower"));
        assert_eq!(extract_priority("(A)no-space"), (None, "(A)no-space"));
        assert_eq!(extract_priority(""), (None, ""));
    }

    #[test]
    fn metadata_found() {
        assert_eq!(
            find_metadata("task due:2026-07-15 +Work", "due"),
            Some("2026-07-15".to_string())
        );
    }

    #[test]
    fn metadata_key_must_match_token_start() {
        assert_eq!(find_metadata("task overdue:2026-07-15", "due"), None);
        assert_eq!(find_metadata("fix unblocked:parser", "blocked"), None);
    }

    #[test]
    fn metadata_ctx_value_may_contain_spaces() {
        assert_eq!(
            find_metadata(r#"task ctx:"some longer context""#, "ctx"),
            Some("some longer context".to_string())
        );
    }

    #[test]
    fn metadata_missing() {
        assert_eq!(find_metadata("plain task", "due"), None);
        assert_eq!(find_metadata("plain task", "ctx"), None);
    }

    #[test]
    fn strip_removes_known_keys_and_ctx() {
        let body = r#"fix parser due:2026-07-15 blocked:review ctx:"waiting on Bob""#;
        let mut keys: Vec<&str> = METADATA_KEYS.to_vec();
        keys.push("ctx");
        assert_eq!(strip_metadata(body, &keys), "fix parser");
    }

    #[test]
    fn strip_keeps_urls_and_times() {
        let body = "read https://example.com at 14:00 due:2026-07-15";
        assert_eq!(
            strip_metadata(body, METADATA_KEYS),
            "read https://example.com at 14:00"
        );
    }

    #[test]
    fn metadata_token_detection() {
        assert!(is_metadata_token("due:2026-07-15"));
        assert!(is_metadata_token("start:2026-07-11"));
        assert!(is_metadata_token(r#"ctx:"x""#));
        assert!(!is_metadata_token("https://example.com"));
        assert!(!is_metadata_token("14:00"));
        assert!(!is_metadata_token("overdue:1"));
    }

    #[test]
    fn insert_appends_when_no_metadata() {
        assert_eq!(
            insert_metadata("call Bob", "start:2026-07-11"),
            "call Bob start:2026-07-11"
        );
    }

    #[test]
    fn insert_goes_before_existing_metadata() {
        assert_eq!(
            insert_metadata("call Bob due:2026-07-15", "start:2026-07-11"),
            "call Bob start:2026-07-11 due:2026-07-15"
        );
    }

    #[test]
    fn insert_skips_urls_and_times() {
        assert_eq!(
            insert_metadata("read https://example.com/guide", "start:2026-07-11"),
            "read https://example.com/guide start:2026-07-11"
        );
        assert_eq!(
            insert_metadata("Meet Bob at 14:00", "start:2026-07-11"),
            "Meet Bob at 14:00 start:2026-07-11"
        );
    }

    #[test]
    fn insert_stays_before_ctx() {
        assert_eq!(
            insert_metadata(r#"fix thing ctx:"why""#, "start:2026-07-11"),
            r#"fix thing start:2026-07-11 ctx:"why""#
        );
    }

    #[test]
    fn insert_with_leading_ctx_has_no_leading_space() {
        assert_eq!(
            insert_metadata(r#"ctx:"why" fix thing"#, "start:2026-07-11"),
            r#"start:2026-07-11 ctx:"why" fix thing"#
        );
    }
}
