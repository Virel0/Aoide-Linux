//! The parts of Replay that Melete works out: a listening age, when music was
//! played, its genres, and the artists heard for the first time. Each is left
//! out when there's nothing to say. The iOS `ListeningStatsSections`.

use aoide_melete::{ListeningAge, ListeningStats, NewArtist};
use aoide_store::{Calendar, ReplayPeriod};
use iced::widget::{Column, button, column, container, row, space, text, tooltip};
use iced::{Bottom, Center, Element, Fill};

use super::plays;
use crate::app::Message as App;
use crate::screens::Route;
use crate::{theme, widgets};

/// How tall the tallest bar is.
const TALLEST: f32 = 110.0;
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// One bar: what it stands for, its minutes, and what's under it, if anything.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Bar {
    name: String,
    minutes: i64,
    label: String,
}

/// "45 min", "3 hr 20 min".
fn time(minutes: i64) -> String {
    match (minutes / 60, minutes % 60) {
        (0, minutes) => format!("{minutes} min"),
        (hours, 0) => format!("{hours} hr"),
        (hours, minutes) => format!("{hours} hr {minutes} min"),
    }
}

fn hour_bars(hours: &[i64; 24]) -> Vec<Bar> {
    (0_usize..)
        .zip(hours)
        .map(|(hour, minutes)| Bar {
            name: format!("{hour:02}:00"),
            minutes: *minutes,
            label: if hour % 6 == 0 {
                format!("{hour:02}:00")
            } else {
                String::new()
            },
        })
        .collect()
}

/// A month's days up to the last with any listening; those without are empty.
fn day_bars(stats: &ListeningStats) -> Vec<Bar> {
    let days: Vec<(usize, i64)> = stats
        .days
        .iter()
        .filter_map(|day| Some((day.date.get(8..10)?.parse().ok()?, day.minutes)))
        .collect();
    let last = days.iter().map(|(day, _)| *day).max().unwrap_or(0);
    (1..=last)
        .map(|day| Bar {
            name: day.to_string(),
            minutes: days.iter().find(|(d, _)| *d == day).map_or(0, |(_, m)| *m),
            label: if day % 7 == 1 {
                day.to_string()
            } else {
                String::new()
            },
        })
        .collect()
}

/// Every month from the first with any listening to the last, a dozen labels at
/// most.
fn month_bars(stats: &ListeningStats) -> Vec<Bar> {
    let months: Vec<(usize, i64)> = stats
        .months
        .iter()
        .filter_map(|month| {
            let (year, number) = month.month.split_once('-')?;
            let number: usize = number.parse().ok()?;
            Some((
                year.parse::<usize>().ok()? * 12 + number.checked_sub(1)?,
                month.minutes,
            ))
        })
        .collect();
    let Some(first) = months.iter().map(|(month, _)| *month).min() else {
        return Vec::new();
    };
    let last = months
        .iter()
        .map(|(month, _)| *month)
        .max()
        .unwrap_or(first);
    let step = (last - first) / 12 + 1;
    (first..=last)
        .map(|month| {
            let name = format!("{} {}", MONTHS[month % 12], month / 12);
            let label = match (month - first) % step {
                0 if step == 1 => MONTHS[month % 12].to_owned(),
                0 => name.clone(),
                _ => String::new(),
            };
            Bar {
                name,
                minutes: months
                    .iter()
                    .find(|(m, _)| *m == month)
                    .map_or(0, |(_, minutes)| *minutes),
                label,
            }
        })
        .collect()
}

/// Whether the artists new in the period are worth showing: only when there was
/// listening before it, or every artist would be new.
fn knows_who_is_new(stats: &ListeningStats, first_day: Option<&str>) -> bool {
    match (&stats.since, first_day) {
        (Some(since), Some(first_day)) => {
            !stats.top_new_artists.is_empty() && since.as_str() < first_day
        }
        _ => false,
    }
}

/// `body` with what `stats` has to say under it.
pub fn sections<'a>(
    mut body: Column<'a, App>,
    stats: &'a ListeningStats,
    period: ReplayPeriod,
) -> Column<'a, App> {
    if let Some(age) = &stats.age {
        body = body.push(listening_age(age));
    }
    if stats.minutes > 0 {
        body = body.push(chart("Time of day", hour_bars(&stats.hours)));
        let (title, bars) = if period == ReplayPeriod::Month {
            ("Day by day", day_bars(stats))
        } else {
            ("Month by month", month_bars(stats))
        };
        if bars.len() > 1 {
            body = body.push(chart(title, bars));
        }
    }
    if stats.genres.iter().any(|genre| genre.minutes > 0) {
        body = body.push(genres(stats));
    }
    let first_day = period
        .first_day(aoide_store::now_millis(), Calendar::Local)
        .map(|day| day.format("%Y-%m-%d").to_string());
    if knows_who_is_new(stats, first_day.as_deref()) {
        body = body.push(new_artists(stats));
    }
    body
}

fn listening_age(age: &ListeningAge) -> Element<'_, App> {
    let mut words = column![
        widgets::secondary("Listening age").size(13),
        text(age.years.to_string()).size(44).font(widgets::BOLD),
        text(format!(
            "The music you play most came out from {} to {}. Someone who was 18 then would be {} now.",
            age.from_year, age.to_year, age.years
        ))
        .size(14),
    ]
    .spacing(4);
    if !age.top_songs.is_empty() {
        let songs: Vec<_> = age.top_songs.iter().map(|s| s.name.as_str()).collect();
        words = words.push(widgets::secondary(songs.join(" \u{b7} ")).size(13));
    }
    container(words)
        .padding(16)
        .width(Fill)
        .style(theme::menu)
        .into()
}

/// Bars side by side, each saying what it is when pointed at.
fn chart(title: &str, bars: Vec<Bar>) -> Element<'_, App> {
    let most = bars.iter().map(|bar| bar.minutes).max().unwrap_or(0).max(1);
    let gap = if bars.len() > 40 { 1 } else { 4 };
    let (mut line, mut labels) = (row![].spacing(gap), row![].spacing(gap));
    for bar in bars {
        #[allow(clippy::cast_precision_loss, reason = "a height on screen")]
        let height = (bar.minutes as f32 / most as f32 * TALLEST).max(2.0);
        let says = format!("{}: {}", bar.name, time(bar.minutes));
        let column =
            container(
                container(space().width(Fill).height(height)).style(|t| container::Style {
                    background: Some(theme::accent(t).into()),
                    border: iced::border::rounded(2),
                    ..container::Style::default()
                }),
            )
            .height(TALLEST)
            .width(Fill)
            .align_y(Bottom);
        line = line.push(tooltip(
            column,
            container(text(says).size(12)).padding(6).style(theme::menu),
            tooltip::Position::Top,
        ));
        labels = labels.push(
            widgets::secondary(bar.label)
                .size(11)
                .width(Fill)
                .align_x(Center)
                .wrapping(text::Wrapping::None),
        );
    }
    column![
        text(title).size(20).font(widgets::BOLD),
        column![line, labels].spacing(4),
    ]
    .spacing(10)
    .into()
}

fn genres(stats: &ListeningStats) -> Element<'_, App> {
    let mut list = Column::new().spacing(2);
    for genre in stats.genres.iter().filter(|genre| genre.minutes > 0) {
        list = list.push(
            row![
                text(genre.name.as_str()).size(14).width(Fill),
                widgets::secondary(time(genre.minutes)).size(12),
            ]
            .spacing(10)
            .padding([7, 8]),
        );
    }
    column![text("Top genres").size(20).font(widgets::BOLD), list]
        .spacing(8)
        .into()
}

fn new_artists(stats: &ListeningStats) -> Element<'_, App> {
    let count = match stats.new_artists {
        1 => "1 artist you hadn't played before.".to_owned(),
        n => format!("{} artists you hadn't played before.", super::thousands(n)),
    };
    let list = column(stats.top_new_artists.iter().map(new_artist)).spacing(2);
    column![
        text("New to you").size(20).font(widgets::BOLD),
        widgets::secondary(count).size(13),
        list
    ]
    .spacing(8)
    .into()
}

fn new_artist(new: &NewArtist) -> Element<'_, App> {
    button(
        row![
            text(new.artist.name.as_str()).size(14).width(Fill),
            widgets::secondary(plays(new.plays)).size(12),
        ]
        .spacing(10),
    )
    .style(theme::row)
    .padding([7, 8])
    .on_press(App::Open(Route::Artist {
        id: new.artist.id.clone(),
        name: new.artist.name.clone(),
    }))
    .into()
}

#[cfg(test)]
mod tests;
