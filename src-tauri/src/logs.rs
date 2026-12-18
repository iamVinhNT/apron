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
        let _ = (line, self.cap, &self.lines);
    }

    /// All kept lines, oldest first.
    pub fn lines(&self) -> Vec<LogLine> {
        Vec::new()
    }

    pub fn clear(&mut self) {}

    pub fn len(&self) -> usize {
        0
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
