use aoide_melete::{DayMinutes, Item, MonthMinutes};

use super::*;

fn stats() -> ListeningStats {
    ListeningStats {
        minutes: 90,
        since: Some("2025-11-02".into()),
        days: Vec::new(),
        months: Vec::new(),
        hours: [0; 24],
        genres: Vec::new(),
        new_artists: 1,
        top_new_artists: vec![NewArtist {
            artist: Item::default(),
            plays: 3,
        }],
        age: None,
    }
}

fn months(named: &[&str]) -> ListeningStats {
    ListeningStats {
        months: named
            .iter()
            .map(|month| MonthMinutes {
                month: (*month).to_owned(),
                minutes: 30,
            })
            .collect(),
        ..stats()
    }
}

#[test]
fn time_reads_as_people_say_it() {
    assert_eq!(time(45), "45 min");
    assert_eq!(time(60), "1 hr");
    assert_eq!(time(200), "3 hr 20 min");
}

#[test]
fn days_without_listening_keep_their_place() {
    let day = |date: &str, minutes| DayMinutes {
        date: date.to_owned(),
        minutes,
    };
    let bars = day_bars(&ListeningStats {
        days: vec![day("2026-12-02", 10), day("2026-12-04", 5)],
        ..stats()
    });
    let minutes: Vec<_> = bars.iter().map(|bar| bar.minutes).collect();
    assert_eq!(minutes, [0, 10, 0, 5]);
    assert_eq!((bars[0].label.as_str(), bars[1].label.as_str()), ("1", ""));
}

#[test]
fn months_run_over_the_new_year_with_the_empty_ones_between() {
    let bars = month_bars(&months(&["2025-11", "2026-02"]));
    let named: Vec<_> = bars.iter().map(|b| (b.name.as_str(), b.minutes)).collect();
    assert_eq!(
        named,
        [
            ("Nov 2025", 30),
            ("Dec 2025", 0),
            ("Jan 2026", 0),
            ("Feb 2026", 30)
        ]
    );
    let long = month_bars(&months(&["2020-01", "2026-12"]));
    assert!(long.iter().filter(|bar| !bar.label.is_empty()).count() <= 12);
    assert!(month_bars(&months(&[])).is_empty());
}

#[test]
fn new_artists_show_only_when_there_was_listening_before() {
    assert!(knows_who_is_new(&stats(), Some("2026-01-01")));
    assert!(!knows_who_is_new(&stats(), Some("2025-11-01")));
    assert!(!knows_who_is_new(&stats(), None), "all time");
}
