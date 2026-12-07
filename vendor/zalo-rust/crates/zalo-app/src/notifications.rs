//! Bounded notification batching owned by a login session, never shared across accounts.
use crate::state::ThreadKey;
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub(crate) struct MessageNotice {
    pub thread: ThreadKey,
    pub title: String,
    pub body: String,
    pub avatar: Option<PathBuf>,
    pub image: Option<PathBuf>,
    pub mentioned: bool,
    pub count: usize,
    pub due_ms: i64,
}
#[derive(Default)]
pub(crate) struct NotificationQueue {
    pending: HashMap<ThreadKey, MessageNotice>,
    last_sound_ms: Option<i64>,
    last_emitted: HashMap<ThreadKey, i64>,
}
impl NotificationQueue {
    pub fn push(&mut self, mut notice: MessageNotice, now_ms: i64) {
        if let Some(previous) = self.pending.get(&notice.thread) {
            notice.count = previous.count.saturating_add(1);
            notice.mentioned |= previous.mentioned;
            notice.due_ms = previous.due_ms;
        } else {
            notice.due_ms = (now_ms + 600).max(
                self.last_emitted
                    .get(&notice.thread)
                    .copied()
                    .unwrap_or(i64::MIN / 2)
                    + 3000,
            );
            if self.pending.len() >= 128
                && let Some(oldest) = self
                    .pending
                    .values()
                    .min_by_key(|n| n.due_ms)
                    .map(|n| n.thread.clone())
            {
                self.pending.remove(&oldest);
            }
        }
        self.pending.insert(notice.thread.clone(), notice);
    }
    pub fn drain_due(&mut self, now_ms: i64) -> Vec<MessageNotice> {
        let mut due = Vec::new();
        self.pending.retain(|_, notice| {
            if notice.due_ms <= now_ms {
                due.push(notice.clone());
                false
            } else {
                true
            }
        });
        due.sort_by_key(|notice| notice.due_ms);
        self.last_emitted
            .retain(|_, last| now_ms.saturating_sub(*last) < 60_000);
        for notice in &due {
            self.last_emitted.insert(notice.thread.clone(), now_ms);
        }
        due
    }
    pub fn allow_sound(&mut self, now_ms: i64) -> bool {
        if self
            .last_sound_ms
            .is_some_and(|last| now_ms.saturating_sub(last) < 3000)
        {
            return false;
        }
        self.last_sound_ms = Some(now_ms);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn notice(body: &str) -> MessageNotice {
        MessageNotice {
            thread: ThreadKey::user("test"),
            title: "Test".into(),
            body: body.into(),
            avatar: None,
            image: None,
            mentioned: false,
            count: 1,
            due_ms: 0,
        }
    }
    #[test]
    fn burst_is_delayed_and_coalesced_without_starvation() {
        let mut q = NotificationQueue::default();
        q.push(notice("first"), 1000);
        assert!(q.drain_due(1100).is_empty());
        q.push(notice("last"), 1500);
        let batch = q.drain_due(1600);
        assert_eq!(batch.len(), 1);
        assert_eq!(batch[0].count, 2);
        assert_eq!(batch[0].body, "last");
        assert!(q.drain_due(1700).is_empty());
    }
    #[test]
    fn sound_rate_is_limited_across_threads() {
        let mut q = NotificationQueue::default();
        assert!(q.allow_sound(1000));
        assert!(!q.allow_sound(1100));
        assert!(q.allow_sound(4000));
    }
}

/// Most recent due occurrence, with a 24-hour catch-up window after sleep/restart.
/// Calendar arithmetic keeps local wall time and handles month-end dates.
pub(crate) fn reminder_occurrence(start_ms: i64, repeat: i32, now_ms: i64) -> Option<i64> {
    reminder_occurrence_in(start_ms, repeat, now_ms, &chrono::Local)
}
fn reminder_occurrence_in<Tz: chrono::TimeZone>(
    start_ms: i64,
    repeat: i32,
    now_ms: i64,
    zone: &Tz,
) -> Option<i64> {
    use chrono::Datelike;
    if start_ms <= 0 || start_ms > now_ms {
        return None;
    }
    let start = zone.timestamp_millis_opt(start_ms).single()?;
    let now = zone.timestamp_millis_opt(now_ms).single()?;
    let periods = match repeat {
        0 => 0,
        1 => (now.date_naive() - start.date_naive()).num_days().max(0) as u32,
        2 => ((now.date_naive() - start.date_naive()).num_days().max(0) / 7) as u32,
        3 => ((now.year() - start.year()) * 12 + now.month() as i32 - start.month() as i32).max(0)
            as u32,
        _ => return None,
    };
    [periods, periods.saturating_sub(1)]
        .into_iter()
        .filter_map(|n| {
            let candidate = match repeat {
                0 => Some(start.clone()),
                1 => start
                    .clone()
                    .checked_add_days(chrono::Days::new(u64::from(n))),
                2 => start
                    .clone()
                    .checked_add_days(chrono::Days::new(u64::from(n) * 7)),
                3 => start.clone().checked_add_months(chrono::Months::new(n)),
                _ => None,
            }?
            .timestamp_millis();
            (candidate <= now_ms && now_ms.saturating_sub(candidate) < 86_400_000)
                .then_some(candidate)
        })
        .max()
}

#[cfg(test)]
mod recurrence_tests {
    use super::*;
    use chrono::TimeZone;
    fn ts(y: i32, m: u32, d: u32, hour: u32) -> i64 {
        chrono::Utc
            .with_ymd_and_hms(y, m, d, hour, 0, 0)
            .unwrap()
            .timestamp_millis()
    }
    #[test]
    fn never_fires_early_or_replays_expired_one_offs() {
        let at = ts(2026, 12, 7, 10);
        assert_eq!(reminder_occurrence_in(at, 0, at - 1, &chrono::Utc), None);
        assert_eq!(
            reminder_occurrence_in(at, 0, at + 3_600_000, &chrono::Utc),
            Some(at)
        );
        assert_eq!(
            reminder_occurrence_in(at, 0, at + 86_400_000, &chrono::Utc),
            None
        );
    }
    #[test]
    fn daily_weekly_and_month_end_keep_each_occurrence_distinct() {
        assert_eq!(
            reminder_occurrence_in(ts(2026, 1, 1, 10), 1, ts(2026, 12, 7, 11), &chrono::Utc),
            Some(ts(2026, 12, 7, 10))
        );
        assert_eq!(
            reminder_occurrence_in(ts(2026, 12, 1, 10), 2, ts(2026, 12, 8, 11), &chrono::Utc),
            Some(ts(2026, 12, 8, 10))
        );
        assert_eq!(
            reminder_occurrence_in(ts(2026, 1, 31, 10), 3, ts(2026, 2, 28, 11), &chrono::Utc),
            Some(ts(2026, 2, 28, 10))
        );
        assert_eq!(
            reminder_occurrence_in(ts(2026, 1, 31, 10), 3, ts(2026, 3, 31, 11), &chrono::Utc),
            Some(ts(2026, 3, 31, 10))
        );
    }
}
