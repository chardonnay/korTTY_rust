use std::collections::BTreeMap;

use jiff::{Span, Timestamp, civil::Date, tz::TimeZone};
use serde::{Deserialize, Serialize};

const RETENTION_DAYS: i64 = 30;
pub(crate) const DISPLAY_DAYS: usize = 14;

/// Local calendar-day totals, oldest to newest, for the most recent 30-day span.
#[derive(Clone, Debug, Default, Eq, PartialEq, Deserialize, Serialize)]
#[serde(transparent)]
pub(crate) struct UsageHistory(BTreeMap<Date, u64>);

impl UsageHistory {
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn is_valid(&self) -> bool {
        self.0.values().all(|count| *count > 0)
            && self.0.last_key_value().is_none_or(|(latest, _)| {
                self.0
                    .first_key_value()
                    .is_some_and(|(first, _)| *first >= cutoff(*latest))
            })
    }

    pub(super) fn from_java(history: &str) -> Self {
        let mut result = Self::default();
        for part in history.split(';') {
            let Some((date, count)) = part.split_once('=') else {
                continue;
            };
            let (Ok(day), Ok(count)) = (date.trim().parse::<Date>(), count.trim().parse::<i32>())
            else {
                continue;
            };
            if count > 0 {
                let daily = result.0.entry(day).or_default();
                *daily = daily.saturating_add(count as u64);
            }
        }
        result.trim();
        result
    }

    pub(super) fn record(&mut self, day: Date) {
        let count = self.0.entry(day).or_default();
        *count = count.saturating_add(1);
        self.trim();
    }

    fn trim(&mut self) {
        if let Some((&latest, _)) = self.0.last_key_value() {
            self.0 = self.0.split_off(&cutoff(latest));
        }
    }

    pub(crate) fn days_ending(&self, today: Date) -> [(Date, u64); DISPLAY_DAYS] {
        std::array::from_fn(|index| {
            let days_ago = (DISPLAY_DAYS - 1 - index) as i64;
            let day = today.saturating_sub(Span::new().days(days_ago));
            (day, self.0.get(&day).copied().unwrap_or_default())
        })
    }
}

fn cutoff(latest: Date) -> Date {
    latest.saturating_sub(Span::new().days(RETENTION_DAYS - 1))
}

pub(super) fn local_date(millis: u64) -> Option<Date> {
    let timestamp = Timestamp::from_millisecond(i64::try_from(millis).ok()?).ok()?;
    Some(timestamp.to_zoned(TimeZone::system()).date())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn java_history_merges_valid_days_and_retains_thirty_calendar_days() {
        let day = |value: &str| value.parse::<Date>().unwrap();
        let mut history = UsageHistory::from_java(
            "2024-01-30=20;2024-01-31=4;2024-02-16=1;2024-02-29=2;\
             2024-02-29=3;2024-02-30=7;2024-02-18=-1;2024-02-20=0;bad=2;2024-02-22=bad",
        );
        assert_eq!(history.0.get(&day("2024-01-30")), None);
        assert_eq!(history.0.get(&day("2024-01-31")), Some(&4));
        assert_eq!(history.0.len(), 3);
        let display = history.days_ending(day("2024-02-29"));
        assert_eq!(display[0], (day("2024-02-16"), 1));
        assert_eq!(display[1], (day("2024-02-17"), 0));
        assert_eq!(display[13], (day("2024-02-29"), 5));

        history.record(day("2024-03-01"));
        history.record(day("2024-02-16"));
        history.record(day("2024-01-31"));
        assert_eq!(history.0.get(&day("2024-01-31")), None);
        assert_eq!(history.0.get(&day("2024-02-16")), Some(&2));
        assert_eq!(history.0.get(&day("2024-03-01")), Some(&1));
        assert!(history.is_valid());
        let encoded = serde_json::to_string(&history).unwrap();
        assert_eq!(
            serde_json::from_str::<UsageHistory>(&encoded).unwrap(),
            history
        );
        assert!(
            history
                .days_ending(day("2024-04-01"))
                .iter()
                .all(|(_, count)| *count == 0)
        );
    }
}
