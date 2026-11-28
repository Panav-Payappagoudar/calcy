use std::collections::VecDeque;
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::Path;

/// A single evaluated entry recorded during a session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEntry {
    pub expression: String,
    pub output: String,
    pub is_error: bool,
}

/// Bounded in-memory calculation tape shared across CLI, Desktop, and Android.
#[derive(Debug, Clone)]
pub struct HistoryLog {
    entries: VecDeque<HistoryEntry>,
    max_entries: usize,
}

impl HistoryLog {
    /// Creates a bounded history log retaining up to `max_entries` items.
    #[must_use]
    pub fn new(max_entries: usize) -> Self {
        Self {
            entries: VecDeque::with_capacity(max_entries.min(256)),
            max_entries,
        }
    }

    /// Records a calculation or diagnostic entry, evicting oldest entries if full.
    pub fn push(
        &mut self,
        expression: impl Into<String>,
        output: impl Into<String>,
        is_error: bool,
    ) {
        if self.max_entries == 0 {
            return;
        }
        while self.entries.len() >= self.max_entries {
            self.entries.pop_front();
        }
        self.entries.push_back(HistoryEntry {
            expression: expression.into(),
            output: output.into(),
            is_error,
        });
    }

    /// Returns all retained entries from oldest to newest.
    #[must_use]
    pub fn entries(&self) -> &VecDeque<HistoryEntry> {
        &self.entries
    }

    /// Clears all in-memory entries.
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Updates the maximum capacity and evicts excess older entries.
    pub fn set_max_entries(&mut self, max_entries: usize) {
        self.max_entries = max_entries;
        while self.entries.len() > self.max_entries {
            self.entries.pop_front();
        }
    }

    /// Formats the recorded session history for terminal output.
    #[must_use]
    pub fn format_report(&self) -> String {
        if self.entries.is_empty() {
            return "History is empty.".to_string();
        }

        let mut out = String::new();
        for (idx, entry) in self.entries.iter().enumerate() {
            let prefix = if entry.is_error { "!" } else { "=" };
            let _ = writeln!(
                out,
                "{:>4}: {}  {} {}",
                idx + 1,
                entry.expression,
                prefix,
                entry.output
            );
        }
        out.trim_end().to_string()
    }
}

/// Removes the persistent history file on disk if it exists.
pub fn clear_persistent_history(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err),
    }
}
