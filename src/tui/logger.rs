use std::collections::VecDeque;

pub struct UiLogs {
    lines: VecDeque<String>,
    capacity: usize,
}

impl UiLogs {
    pub fn new(capacity: usize) -> Self {
        Self {
            lines: VecDeque::with_capacity(capacity),
            capacity,
        }
    }

    /// Push a new log line, dropping the oldest if we're at capacity
    pub fn push(&mut self, line: impl Into<String>) {
        if self.lines.len() == self.capacity {
            self.lines.pop_front();
        }
        self.lines.push_back(line.into());
    }

    /// Get all logs as a slice for rendering
    pub fn as_slice(&self) -> &[String] {
        self.lines.as_slices().0
    }
}