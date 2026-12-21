//! Track lists and their rows, and the Play and Shuffle buttons above them.

use aoide_store::PlaySource;
use iced::widget::{Column, button, column, container, row, text};
use iced::{Center, Element, Fill, Length};

use super::art::art;
use super::menu_strip::menu_strip;
use super::reading::{reading_line, with_reading};
use super::{SEMIBOLD, duration, secondary};
use crate::actions::{PlayRequest, RowAction};
use crate::app::Message;
use crate::artwork::ArtKey;
use crate::ellipsis::ellipsis;
use crate::icons::{Icon, Tone, icon};
use crate::playback::tracks::TrackMeta;
use crate::screens::View;
use crate::theme;

/// How a track list looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListStyle {
    /// Track numbers instead of covers: an album's own list.
    pub numbered: bool,
    pub show_album: bool,
}

/// A list of tracks. A click plays the list from that track; the `…` opens
/// the action strip under the row.
pub fn track_list<'a>(
    tracks: &'a [TrackMeta],
    view: &View<'a>,
    style: ListStyle,
    source: PlaySource,
) -> Element<'a, Message> {
    track_list_with_headings(tracks, view, style, source, &[])
}

/// A track list with a heading before some rows: `(index, heading)`, in
/// order, such as "Disc 2" before the first track of the second disc.
pub fn track_list_with_headings<'a>(
    tracks: &'a [TrackMeta],
    view: &View<'a>,
    style: ListStyle,
    source: PlaySource,
    headings: &[(usize, String)],
) -> Element<'a, Message> {
    let mut list = Column::with_capacity(tracks.len()).spacing(2);
    let mut headings = headings.iter().peekable();
    for (index, track) in tracks.iter().enumerate() {
        while let Some((_, heading)) = headings.next_if(|(at, _)| *at <= index) {
            list = list.push(
                container(text(heading.clone()).size(15).font(SEMIBOLD)).padding(
                    iced::Padding::new(0.0)
                        .top(if index == 0 { 0.0 } else { 14.0 })
                        .bottom(4.0)
                        .left(8.0),
                ),
            );
        }
        let anchor = format!("{}:{index}", view.key);
        list = list.push(track_row(track, None, &anchor, view, style, move || {
            Message::Play(PlayRequest::from(tracks, index, source))
        }));
        if let Some(menu) = view.menu.filter(|m| m.anchor == anchor) {
            list = list.push(menu_strip(menu, view));
        }
    }
    list.into()
}

/// A row's second line. An album's own list names the artist only where it
/// is not the album's artist, as Apple Music does; other lists always name
/// it, and the album too when they say so. The artist's reading goes beside
/// the artist.
fn subtitle(track: &TrackMeta, style: ListStyle) -> Option<String> {
    let artist = || with_reading(&track.artist, track.artist_reading.as_deref());
    if style.numbered && !style.show_album {
        let same = track
            .album_artist
            .as_deref()
            .is_some_and(|a| a.trim().eq_ignore_ascii_case(track.artist.trim()));
        return (!same && !track.artist.is_empty()).then(artist);
    }
    Some(if style.show_album && !track.album.is_empty() {
        format!("{} · {}", artist(), track.album)
    } else {
        artist()
    })
}

/// A title and a line under it, at the sizes a track row uses.
const TWO_LINES: f32 = 34.0;
/// The same with the title's reading between them.
const THREE_LINES: f32 = 50.0;

/// One track row. `position`, when given, is the row's place in its list,
/// counted from 1 and written before the cover, as a playlist numbers its
/// songs.
pub fn track_row<'a>(
    track: &'a TrackMeta,
    position: Option<usize>,
    anchor: &str,
    view: &View<'a>,
    style: ListStyle,
    play: impl Fn() -> Message + 'a,
) -> Element<'a, Message> {
    let playing = view.playing == Some(track.id.as_str());
    let favourite = view
        .favourites
        .get(&track.id)
        .copied()
        .unwrap_or(track.favourite);
    let anchor = anchor.to_owned();
    let more = button(icon(Icon::More, 18.0, Tone::Secondary))
        .style(theme::row)
        .padding(6)
        .on_press_with(move || {
            Message::Row(RowAction::Open {
                anchor: anchor.clone(),
                tracks: vec![track.clone()],
            })
        });
    let body = row![]
        .push(position.map(position_label))
        .push(track_lead(track, view, style, playing))
        .push(track_lines(track, style, playing))
        .spacing(12)
        .align_y(Center);
    let body = if favourite {
        body.push(icon(Icon::HeartFilled, 14.0, Tone::Accent))
    } else {
        body
    };
    let body = body
        .push(
            secondary(
                track
                    .duration_ms
                    .map(|ms| duration(ms.max(0) as u64))
                    .unwrap_or_default(),
            )
            .size(13),
        )
        .push(more);
    button(body)
        .padding([4, 8])
        .width(Fill)
        .style(if playing {
            theme::row_selected
        } else {
            theme::row
        })
        .on_press_with(play)
        .into()
}

/// A row's place in its list, in the column a numbered list's numbers take.
pub fn position_label<'a, M: 'a>(position: usize) -> Element<'a, M> {
    container(secondary(position.to_string()).size(13))
        .width(POSITION_WIDTH)
        .align_x(Center)
        .into()
}

/// Wide enough for four digits at the size positions are written.
const POSITION_WIDTH: f32 = 32.0;

/// What starts a row: the track number (a glyph while it plays) in an
/// album's own list, the cover anywhere else.
fn track_lead<'a>(
    track: &'a TrackMeta,
    view: &View<'a>,
    style: ListStyle,
    playing: bool,
) -> Element<'a, Message> {
    if style.numbered {
        let label: Element<'a, Message> = if playing {
            icon(Icon::Song, 14.0, Tone::Accent)
        } else {
            secondary(
                track
                    .track_number
                    .map(|n| n.to_string())
                    .unwrap_or_default(),
            )
            .size(13)
            .into()
        };
        container(label).width(28).align_x(Center).into()
    } else {
        art(
            track
                .artwork
                .as_ref()
                .map(|(i, t)| ArtKey::sized(i, t, crate::artwork::ROW))
                .as_ref(),
            view.artwork,
            Length::Fixed(40.0),
            4.0,
        )
    }
}

/// A row's title and the line under it.
fn track_lines<'a>(track: &'a TrackMeta, style: ListStyle, playing: bool) -> Element<'a, Message> {
    let mut lines = column![
        ellipsis(track.title.as_str())
            .size(14)
            .color(move |t| playing.then(|| theme::accent(t))),
    ]
    .push(reading_line(track.title_reading.as_deref(), 11.0));
    if let Some(subtitle) = subtitle(track, style) {
        lines = lines.push(
            ellipsis(subtitle)
                .size(12)
                .color(|t| Some(theme::secondary(t))),
        );
    }
    // Every row as tall as one with two lines, the title centred when it is
    // alone: an album's rows stay even where only some name an artist. A
    // title with a reading takes a third.
    let height = if track.title_reading.is_some() {
        THREE_LINES
    } else {
        TWO_LINES
    };
    container(lines.spacing(2).clip(true))
        .width(Fill)
        .height(Length::Fixed(height))
        .align_y(Center)
        .clip(true)
        .into()
}

/// Play and Shuffle, and the action strip for the whole set.
pub fn play_buttons<'a>(
    tracks: &'a [TrackMeta],
    anchor: String,
    source: PlaySource,
) -> Element<'a, Message> {
    play_buttons_with(tracks, anchor, source, Vec::new())
}

/// Play and Shuffle, then `extras` (Start radio), then the "…" menu last,
/// as Apple Music orders an album's actions. The row wraps when narrow.
pub fn play_buttons_with<'a>(
    tracks: &'a [TrackMeta],
    anchor: String,
    source: PlaySource,
    extras: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let shuffle = Message::Play(PlayRequest::shuffled(tracks, PlaySource::Shuffle));
    buttons(tracks, anchor, source, extras, shuffle)
}

/// Play and Shuffle with Shuffle sending `shuffle`, for a list whose shuffle
/// is asked of the server rather than made from the songs shown.
pub fn play_buttons_shuffling<'a>(
    tracks: &'a [TrackMeta],
    anchor: String,
    source: PlaySource,
    shuffle: Message,
) -> Element<'a, Message> {
    buttons(tracks, anchor, source, Vec::new(), shuffle)
}

fn buttons<'a>(
    tracks: &'a [TrackMeta],
    anchor: String,
    source: PlaySource,
    extras: Vec<Element<'a, Message>>,
    shuffle: Message,
) -> Element<'a, Message> {
    let enabled = !tracks.is_empty();
    // Icons don't fade with a disabled button's label: quiet them here.
    let tone = |on: Tone| if enabled { on } else { Tone::Secondary };
    row![
        button(
            row![icon(Icon::Play, 14.0, tone(Tone::OnAccent)), text("Play")]
                .spacing(6)
                .align_y(Center)
        )
        .style(theme::filled)
        .padding([8, 18])
        .on_press_maybe(enabled.then(|| Message::Play(PlayRequest::from(tracks, 0, source)))),
        button(
            row![
                icon(Icon::Shuffle, 14.0, tone(Tone::Accent)),
                text("Shuffle")
            ]
            .spacing(6)
            .align_y(Center)
        )
        .style(theme::tonal)
        .padding([8, 18])
        .on_press_maybe(enabled.then_some(shuffle)),
    ]
    .extend(extras)
    .push(
        button(icon(Icon::More, 18.0, tone(Tone::Accent)))
            .style(theme::tonal)
            .padding([8, 10])
            .on_press_maybe(enabled.then(|| {
                Message::Row(RowAction::Open {
                    anchor,
                    tracks: tracks.to_vec(),
                })
            })),
    )
    .spacing(10)
    .align_y(Center)
    .wrap()
    .vertical_spacing(10)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_album_list_names_the_artist_only_where_it_differs() {
        let track = |artist: &str| {
            let mut meta = TrackMeta::from_item(&aoide_melete::Item {
                id: "t1".into(),
                name: "Harbour Lights".into(),
                album: Some("Low Tide Radio".into()),
                album_artist: Some("The Quiet Engines".into()),
                ..aoide_melete::Item::default()
            });
            meta.artist = artist.into();
            meta
        };
        let album = ListStyle {
            numbered: true,
            show_album: false,
        };
        assert_eq!(subtitle(&track("The Quiet Engines"), album), None);
        assert_eq!(subtitle(&track("the quiet engines "), album), None);
        assert_eq!(
            subtitle(&track("The Quiet Engines, Mara Vey"), album).as_deref(),
            Some("The Quiet Engines, Mara Vey")
        );
        let unknown = TrackMeta {
            album_artist: None,
            ..track("Mara Vey")
        };
        assert_eq!(subtitle(&unknown, album).as_deref(), Some("Mara Vey"));
        // Anywhere else, the artist is always there.
        let songs = ListStyle {
            numbered: false,
            show_album: true,
        };
        assert_eq!(
            subtitle(&track("The Quiet Engines"), songs).as_deref(),
            Some("The Quiet Engines · Low Tide Radio")
        );
    }

    #[test]
    fn the_artists_reading_goes_beside_the_artist() {
        let mut track = TrackMeta::from_item(&aoide_melete::Item {
            id: "t1".into(),
            name: "青い夜".into(),
            album: Some("Low Tide Radio".into()),
            album_artist: Some("空の音".into()),
            artists: vec!["空の音".into()],
            ..aoide_melete::Item::default()
        });
        track.artist_reading = Some("Sora no Oto".into());
        let songs = ListStyle {
            numbered: false,
            show_album: true,
        };
        assert_eq!(
            subtitle(&track, songs).as_deref(),
            Some("空の音 · Sora no Oto · Low Tide Radio")
        );
        let album = ListStyle {
            numbered: true,
            show_album: false,
        };
        assert_eq!(subtitle(&track, album), None, "the album's own artist");
    }
}
