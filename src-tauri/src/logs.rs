//! Per-process ring buffer of log lines, ANSI codes kept.
//!
//! Owner: T4.

use apron_shared::LogLine;
use std::collections::VecDeque;

pub struct LogBuffer {
    lines: VecDeque<LogLine>,
    cap: usize,
}

impl LogBuffer {
    /// A buffer that keeps the newest `cap` lines (use `apron_shared::MAX_LOG_LINES`).
    pub fn new(cap: usize) -> Self {
        Self {
            lines: VecDeque::new(),
            cap,
        }
    }

    /// Appends a line, dropping the oldest when full.
    pub fn push(&mut self, line: LogLine) {
        if self.cap == 0 {
            return;
        }
        while self.lines.len() >= self.cap {
            self.lines.pop_front();
        }
        self.lines.push_back(line);
    }

    /// All kept lines, oldest first.
    pub fn lines(&self) -> Vec<LogLine> {
        self.lines.iter().cloned().collect()
    }

    pub fn clear(&mut self) {
        self.lines.clear();
    }

    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apron_shared::{MAX_LOG_LINES, Stream};

    fn make_line(n: usize, text: &str) -> LogLine {
        LogLine {
            project_id: "p1".to_string(),
            process_id: "proc1".to_string(),
            ts: n as u64,
            stream: Stream::Stdout,
            text: text.to_string(),
        }
    }

    #[test]
    fn ring_buffer_caps_at_max_keeps_order_and_clears() {
        let mut buf = LogBuffer::new(MAX_LOG_LINES);
        assert!(buf.is_empty());

        let extra = 42;
        let total = MAX_LOG_LINES + extra;
        for i in 0..total {
            let ansi_text = format!("\x1b[32mline-{i}\x1b[0m");
            buf.push(make_line(i, &ansi_text));
        }

        assert_eq!(buf.len(), MAX_LOG_LINES);
        assert!(!buf.is_empty());

        let kept = buf.lines();
        assert_eq!(kept.len(), MAX_LOG_LINES);
        assert_eq!(kept[0].text, format!("\x1b[32mline-{extra}\x1b[0m"));
        assert_eq!(
            kept[MAX_LOG_LINES - 1].text,
            format!("\x1b[32mline-{}\x1b[0m", total - 1)
        );

        buf.clear();
        assert_eq!(buf.len(), 0);
        assert!(buf.is_empty());
        assert!(buf.lines().is_empty());
    }

    #[test]
    fn zero_cap_drops_all_lines() {
        let mut buf = LogBuffer::new(0);
        buf.push(make_line(1, "ignored"));
        assert_eq!(buf.len(), 0);
        assert!(buf.is_empty());
    }
}
