//! This computer's clock over a stretch of time, for a server that has to tell
//! the listener's days and hours: its offset from UTC, and where that changes.

use chrono::{DateTime, Local, Offset, Utc};

const DAY: i64 = 86_400;

/// The offset from UTC in minutes at `from` (Unix seconds), and every change of it
/// until `to`: when, and the offset from then.
pub fn clock_changes(from: i64, to: i64) -> (i32, Vec<(i64, i32)>) {
    changes(from, to, |at| {
        DateTime::<Utc>::from_timestamp(at, 0).map_or(0, |at| {
            at.with_timezone(&Local).offset().fix().local_minus_utc() / 60
        })
    })
}

/// A day at a time, then to the second within the day it changed.
fn changes(from: i64, to: i64, offset: impl Fn(i64) -> i32) -> (i32, Vec<(i64, i32)>) {
    let first = offset(from);
    let (mut found, mut at, mut current) = (Vec::new(), from, first);
    while at < to {
        let next = (at + DAY).min(to);
        let then = offset(next);
        if then != current {
            let (mut before, mut after) = (at, next);
            while after - before > 1 {
                let middle = before + (after - before) / 2;
                if offset(middle) == current {
                    before = middle;
                } else {
                    after = middle;
                }
            }
            found.push((after, then));
            current = then;
        }
        at = next;
    }
    (first, found)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Paris in 2026: summer time from 29 March, 01:00 UTC, to 25 October, 01:00 UTC.
    fn paris(at: i64) -> i32 {
        if (1_774_746_000..1_792_890_000).contains(&at) {
            120
        } else {
            60
        }
    }

    #[test]
    fn each_change_is_found_to_the_second() {
        assert_eq!(
            changes(1_767_225_600, 1_798_700_000, paris),
            (60, vec![(1_774_746_000, 120), (1_792_890_000, 60)])
        );
    }

    #[test]
    fn a_clock_that_never_changes_has_none() {
        assert_eq!(changes(0, 1_000_000_000, |_| 540), (540, Vec::new()));
        assert_eq!(changes(5, 5, paris), (60, Vec::new()));
    }
}
