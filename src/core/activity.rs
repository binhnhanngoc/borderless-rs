//! Thread-safe activity log ring buffer and transient toast notification queue.

use chrono::{DateTime, Local};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const MAX_ACTIVITY_ENTRIES: usize = 250;
const MAX_ACTIVE_TOASTS: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityLevel {
    Info,
    Success,
    Warning,
    Error,
}

impl ActivityLevel {
    pub fn label(self) -> &'static str {
        match self {
            Self::Info => "Info",
            Self::Success => "Success",
            Self::Warning => "Warning",
            Self::Error => "Error",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityCategory {
    Borderless,
    Restore,
    Favorite,
    Hotkey,
    System,
}

impl ActivityCategory {
    pub fn label(self) -> &'static str {
        match self {
            Self::Borderless => "Borderless",
            Self::Restore => "Restore",
            Self::Favorite => "Favorite",
            Self::Hotkey => "Hotkey",
            Self::System => "System",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ActivityEntry {
    pub id: u64,
    pub timestamp: DateTime<Local>,
    pub level: ActivityLevel,
    pub category: ActivityCategory,
    pub title: String,
    pub detail: String,
}

#[derive(Debug, Clone)]
pub struct ToastItem {
    pub id: u64,
    pub level: ActivityLevel,
    pub title: String,
    pub detail: String,
    pub created_at: Instant,
    pub duration: Duration,
}

#[derive(Default)]
struct ActivityState {
    entries: VecDeque<ActivityEntry>,
    toasts: Vec<ToastItem>,
}

pub struct ActivityLog {
    next_id: AtomicU64,
    state: Mutex<ActivityState>,
}

impl ActivityLog {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            next_id: AtomicU64::new(1),
            state: Mutex::new(ActivityState::default()),
        })
    }

    pub fn push(
        &self,
        level: ActivityLevel,
        category: ActivityCategory,
        title: impl Into<String>,
        detail: impl Into<String>,
    ) {
        self.push_inner(level, category, title.into(), detail.into(), true);
    }

    pub fn push_log_only(
        &self,
        level: ActivityLevel,
        category: ActivityCategory,
        title: impl Into<String>,
        detail: impl Into<String>,
    ) {
        self.push_inner(level, category, title.into(), detail.into(), false);
    }

    fn push_inner(
        &self,
        level: ActivityLevel,
        category: ActivityCategory,
        title: String,
        detail: String,
        with_toast: bool,
    ) {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let entry = ActivityEntry {
            id,
            timestamp: Local::now(),
            level,
            category,
            title: title.clone(),
            detail: detail.clone(),
        };

        if let Ok(mut state) = self.state.lock() {
            state.entries.push_front(entry);
            while state.entries.len() > MAX_ACTIVITY_ENTRIES {
                state.entries.pop_back();
            }

            if with_toast {
                let duration = match level {
                    ActivityLevel::Info | ActivityLevel::Success => Duration::from_millis(3500),
                    ActivityLevel::Warning | ActivityLevel::Error => Duration::from_millis(5000),
                };
                state.toasts.push(ToastItem {
                    id,
                    level,
                    title,
                    detail,
                    created_at: Instant::now(),
                    duration,
                });
                if state.toasts.len() > MAX_ACTIVE_TOASTS {
                    let excess = state.toasts.len() - MAX_ACTIVE_TOASTS;
                    state.toasts.drain(0..excess);
                }
            }
        }
    }

    /// Returns entries ordered newest-first.
    pub fn snapshot_entries(&self) -> Vec<ActivityEntry> {
        self.state
            .lock()
            .map(|s| s.entries.iter().cloned().collect())
            .unwrap_or_default()
    }

    /// Prunes expired toasts and returns active ones.
    pub fn active_toasts(&self) -> Vec<ToastItem> {
        let Ok(mut state) = self.state.lock() else {
            return Vec::new();
        };
        state
            .toasts
            .retain(|t| t.created_at.elapsed() < t.duration);
        state.toasts.clone()
    }

    pub fn dismiss_toast(&self, id: u64) {
        if let Ok(mut state) = self.state.lock() {
            state.toasts.retain(|t| t.id != id);
        }
    }

    pub fn clear_entries(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.entries.clear();
        }
    }

    pub fn unread_error_count(&self) -> usize {
        self.state
            .lock()
            .map(|s| {
                s.entries
                    .iter()
                    .filter(|e| matches!(e.level, ActivityLevel::Error | ActivityLevel::Warning))
                    .count()
            })
            .unwrap_or(0)
    }

    pub fn entry_count(&self) -> usize {
        self.state.lock().map(|s| s.entries.len()).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_buffer_caps_at_250_and_orders_newest_first() {
        let log = ActivityLog::new();
        for i in 0..275 {
            log.push_log_only(
                ActivityLevel::Info,
                ActivityCategory::System,
                format!("Event {i}"),
                "",
            );
        }
        let entries = log.snapshot_entries();
        assert_eq!(entries.len(), 250);
        assert_eq!(entries[0].title, "Event 274");
        assert_eq!(entries[249].title, "Event 25");
    }

    #[test]
    fn toast_push_cap_and_dismissal_work() {
        let log = ActivityLog::new();
        for i in 0..7 {
            log.push(
                ActivityLevel::Success,
                ActivityCategory::Borderless,
                format!("Toast {i}"),
                "detail",
            );
        }
        let toasts = log.active_toasts();
        assert_eq!(toasts.len(), 5);
        assert_eq!(toasts[0].title, "Toast 2");
        assert_eq!(toasts[4].title, "Toast 6");

        let dismiss_id = toasts[2].id;
        log.dismiss_toast(dismiss_id);
        let after = log.active_toasts();
        assert_eq!(after.len(), 4);
        assert!(after.iter().all(|t| t.id != dismiss_id));
    }
}
