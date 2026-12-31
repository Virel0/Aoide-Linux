//! This listener's listening in figures (Melete 0.17.0): when they play music,
//! its genres, the artists they found, and a listening age, over a period and
//! from every device's listens.

use serde::Deserialize;

use crate::artist::WireArtist;
use crate::model::WireTrack;
use crate::{Item, MeleteClient, Result};

/// The listener's clock, for the server to tell their days and hours by.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Clock {
    /// Its offset from UTC in minutes, until the first change.
    pub offset_minutes: i32,
    /// Where the offset changes, as clocks do in spring and autumn: Unix seconds
    /// and the offset from then, in order.
    pub changes: Vec<(i64, i32)>,
}

/// Minutes of listening on a day.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DayMinutes {
    /// `YYYY-MM-DD`.
    pub date: String,
    /// Minutes of listening.
    pub minutes: i64,
}

/// Minutes of listening in a month.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct MonthMinutes {
    /// `YYYY-MM`.
    pub month: String,
    /// Minutes of listening.
    pub minutes: i64,
}

/// Minutes of listening to a genre.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct GenreMinutes {
    /// The genre.
    pub name: String,
    /// Minutes of listening.
    pub minutes: i64,
}

/// An artist first played in the period.
#[derive(Debug, Clone, PartialEq)]
pub struct NewArtist {
    /// The artist.
    pub artist: Item,
    /// Plays of theirs in the period.
    pub plays: i64,
}

/// How old someone would be who was 18 when the music played most came out.
#[derive(Debug, Clone, PartialEq)]
pub struct ListeningAge {
    /// That age.
    pub years: i32,
    /// The first of the five years that music is from.
    pub from_year: i32,
    /// The last of them.
    pub to_year: i32,
    /// The songs of those years played most, three at most.
    pub top_songs: Vec<Item>,
}

/// Listening over a period. Days and months without any aren't listed.
#[derive(Debug, Clone, PartialEq)]
pub struct ListeningStats {
    /// Minutes of listening in all.
    pub minutes: i64,
    /// The day of the first listen there is, `YYYY-MM-DD`, in the period or before.
    pub since: Option<String>,
    /// Oldest first.
    pub days: Vec<DayMinutes>,
    /// Oldest first.
    pub months: Vec<MonthMinutes>,
    /// Minutes in each hour of the day, midnight first.
    pub hours: [i64; 24],
    /// Most time first.
    pub genres: Vec<GenreMinutes>,
    /// How many artists were first played in the period.
    pub new_artists: i64,
    /// Those played most since.
    pub top_new_artists: Vec<NewArtist>,
    /// `None` with too little to go by.
    pub age: Option<ListeningAge>,
}

#[derive(Deserialize)]
struct WireStats {
    minutes: i64,
    since: Option<String>,
    days: Vec<DayMinutes>,
    months: Vec<MonthMinutes>,
    week: Vec<Vec<i64>>,
    genres: Vec<GenreMinutes>,
    new_artists: i64,
    top_new_artists: Vec<WireNewArtist>,
    listening_age: Option<WireAge>,
}

#[derive(Deserialize)]
struct WireNewArtist {
    artist: WireArtist,
    plays: i64,
}

#[derive(Deserialize)]
struct WireAge {
    age: i32,
    from_year: i32,
    to_year: i32,
    top_songs: Vec<WireSong>,
}

#[derive(Deserialize)]
struct WireSong {
    track: WireTrack,
}

impl From<WireStats> for ListeningStats {
    fn from(wire: WireStats) -> Self {
        let mut hours = [0; 24];
        for day in &wire.week {
            for (hour, minutes) in hours.iter_mut().zip(day) {
                *hour += minutes;
            }
        }
        Self {
            minutes: wire.minutes,
            since: wire.since,
            days: wire.days,
            months: wire.months,
            hours,
            genres: wire.genres,
            new_artists: wire.new_artists,
            top_new_artists: wire
                .top_new_artists
                .into_iter()
                .map(|new| NewArtist {
                    artist: new.artist.into(),
                    plays: new.plays,
                })
                .collect(),
            age: wire.listening_age.map(|age| ListeningAge {
                years: age.age,
                from_year: age.from_year,
                to_year: age.to_year,
                top_songs: age.top_songs.into_iter().map(|s| s.track.into()).collect(),
            }),
        }
    }
}

impl MeleteClient {
    /// This listener's own listening since `from` (Unix seconds; `None` for all of
    /// it), its days and hours by `clock`, with at most `limit` in each top list.
    ///
    /// # Errors
    ///
    /// [`Error::NotFound`](crate::Error::NotFound) from a server before 0.17.0;
    /// otherwise the [request errors](MeleteClient#errors).
    pub async fn listening_stats(
        &self,
        from: Option<i64>,
        clock: &Clock,
        limit: usize,
    ) -> Result<ListeningStats> {
        let mut query = vec![
            ("offset_minutes", clock.offset_minutes.to_string()),
            ("limit", limit.to_string()),
        ];
        query.extend(from.map(|from| ("from", from.to_string())));
        if !clock.changes.is_empty() {
            let changes: Vec<_> = clock
                .changes
                .iter()
                .map(|(at, offset)| format!("{at}:{offset}"))
                .collect();
            query.push(("offset_changes", changes.join(",")));
        }
        let wire: WireStats = self
            .get(&["api", "v1", "me", "stats", "listening"], &query)
            .await?;
        Ok(wire.into())
    }
}
