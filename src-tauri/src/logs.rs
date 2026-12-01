use serde::Serialize;
use std::collections::VecDeque;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct LogLine {
    pub id: u64,
    pub text: String,
    /// "error", "warn" or "info", guessed from the text.
    pub level: &'static str,
}

fn classify(text: &str) -> &'static str {
    let lower = text.to_lowercase();
    if lower.contains("error") || lower.contains("fatal") || lower.contains("exception") {
        "error"
    } else if lower.contains("warn") {
        "warn"
    } else {
        "info"
    }
}

/// Ring buffer so a chatty server cannot grow memory without bound.
pub struct LogBuffer {
    cap: usize,
    next_id: u64,
    lines: VecDeque<LogLine>,
}

impl LogBuffer {
    pub fn new(cap: usize) -> Self {
        Self { cap, next_id: 1, lines: VecDeque::with_capacity(cap.min(1024)) }
    }

    pub fn push(&mut self, text: String) {
        if self.lines.len() == self.cap {
            self.lines.pop_front();
        }
        let level = classify(&text);
        self.lines.push_back(LogLine { id: self.next_id, text, level });
        self.next_id += 1;
    }

    pub fn clear(&mut self) {
        self.lines.clear();
    }

    /// Lines matching `filter` (case-insensitive substring; empty matches all),
    /// newer than `since_id`, at most `limit` of the most recent ones.
    pub fn query(&self, filter: &str, since_id: u64, limit: usize) -> Vec<LogLine> {
        let needle = filter.to_lowercase();
        let matched: Vec<&LogLine> = self
            .lines
            .iter()
            .filter(|l| {
                l.id > since_id && (needle.is_empty() || l.text.to_lowercase().contains(&needle))
            })
            .collect();
        let skip = matched.len().saturating_sub(limit);
        matched.into_iter().skip(skip).cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filled() -> LogBuffer {
        let mut b = LogBuffer::new(100);
        for t in ["server started", "Warning: slow tick", "ERROR in resource chat", "player joined"] {
            b.push(t.to_string());
        }
        b
    }

    #[test]
    fn ring_buffer_drops_oldest() {
        let mut b = LogBuffer::new(2);
        for i in 0..5 {
            b.push(format!("line {i}"));
        }
        let all = b.query("", 0, 10);
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].text, "line 3");
        assert_eq!(all[1].id, 5);
    }

    #[test]
    fn filter_is_case_insensitive() {
        assert_eq!(filled().query("chat", 0, 10).len(), 1);
        assert_eq!(filled().query("PLAYER", 0, 10).len(), 1);
    }

    #[test]
    fn since_id_returns_only_new_lines() {
        let b = filled();
        let ids: Vec<u64> = b.query("", 2, 10).iter().map(|l| l.id).collect();
        assert_eq!(ids, vec![3, 4]);
    }

    #[test]
    fn limit_keeps_most_recent() {
        let b = filled();
        assert_eq!(b.query("", 0, 1)[0].text, "player joined");
    }

    #[test]
    fn levels_are_classified() {
        let b = filled();
        let levels: Vec<&str> = b.query("", 0, 10).iter().map(|l| l.level).collect();
        assert_eq!(levels, vec!["info", "warn", "error", "info"]);
    }

    #[test]
    fn clear_empties_but_keeps_ids_monotonic() {
        let mut b = filled();
        b.clear();
        b.push("after".into());
        assert_eq!(b.query("", 0, 10)[0].id, 5);
    }
}
