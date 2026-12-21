//! Search: songs, albums and artists as you type, asked for once typing
//! pauses. A phrase of three words or more can also be searched by
//! description (smart.rs), but only when the button is pressed; and what the
//! library doesn't have can be looked up and asked for (`ask`).

mod ask;

use std::time::Duration;

use aoide_melete::SearchResults;
use aoide_store::PlaySource;
use iced::widget::{button, column, text, text_input};
use iced::{Element, Task};

use super::{Ctx, Load, PageMsg, Route, View, fetch};
use crate::app::Message as App;
use crate::artwork::ArtKey;
use crate::failure::Failure;
use crate::library::Tile;
use crate::playback::tracks::TrackMeta;
use crate::theme;
use crate::widgets::{self, ListStyle};

/// How long typing must pause before the server is asked.
pub const DEBOUNCE: Duration = Duration::from_millis(300);
/// Results per kind.
const LIMIT: u32 = 24;
pub const FIELD: &str = "search-field";

/// Counts keystrokes so that only the last one's timer searches.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Debouncer {
    generation: u64,
}

impl Debouncer {
    /// Something was typed: the timer to start.
    pub fn typed(&mut self) -> u64 {
        self.generation += 1;
        self.generation
    }

    /// A timer ran out: whether it is still the latest.
    pub fn is_current(&self, generation: u64) -> bool {
        generation == self.generation
    }
}

#[derive(Debug)]
pub struct State {
    term: String,
    debouncer: Debouncer,
    /// The term the results are for.
    searched: String,
    results: Option<Load<Results>>,
    /// The phrase last searched by description, and what it found.
    described: Option<(String, Load<crate::smart::Described>)>,
    /// The words last looked up to ask for, and what they found.
    asking: Option<ask::Asking>,
}

#[derive(Debug, Default)]
struct Results {
    songs: Vec<TrackMeta>,
    albums: Vec<Tile>,
    artists: Vec<Tile>,
}

#[derive(Debug, Clone)]
pub enum Message {
    Typed(String),
    Due(u64),
    Found(String, Result<SearchResults, Failure>),
    /// "Search by description" was pressed.
    Describe,
    Described(String, Result<crate::smart::Described, Failure>),
    /// Run the search that failed again.
    Retry,
    /// Ask again for the description that failed.
    RetryDescribe,
    /// Looking up and asking for what the library doesn't have.
    Ask(ask::Message),
}

pub fn open() -> (State, Task<App>) {
    (
        State {
            term: String::new(),
            debouncer: Debouncer::default(),
            searched: String::new(),
            results: None,
            described: None,
            asking: None,
        },
        iced::widget::operation::focus(FIELD),
    )
}

impl State {
    pub fn update(&mut self, message: Message, ctx: &Ctx<'_>) -> Task<App> {
        match message {
            Message::Typed(term) => {
                self.term = term;
                let generation = self.debouncer.typed();
                let key = ctx.key;
                Task::perform(tokio::time::sleep(DEBOUNCE), move |()| {
                    App::Page(key, PageMsg::Search(Message::Due(generation)))
                })
            }
            Message::Due(generation) => {
                if !self.debouncer.is_current(generation) {
                    return Task::none();
                }
                let term = self.term.trim().to_owned();
                if term.is_empty() {
                    self.results = None;
                    self.searched.clear();
                    return Task::none();
                }
                if term == self.searched {
                    return Task::none();
                }
                self.search(ctx)
            }
            Message::Found(term, result) => {
                // An answer for an older term, overtaken by typing.
                if term != self.searched {
                    return Task::none();
                }
                self.results = Some(Load::from(result.map(|found| {
                    Results {
                        songs: found.songs.iter().map(TrackMeta::from_item).collect(),
                        albums: found
                            .albums
                            .iter()
                            .map(|a| Tile::album(a).with_reading(a))
                            .collect(),
                        artists: found
                            .artists
                            .iter()
                            .map(|a| Tile::artist(a).with_reading(a))
                            .collect(),
                    }
                })));
                Task::none()
            }
            Message::Describe => {
                let phrase = self.term.trim().to_owned();
                if !aoide_integrations::music_ai::phrase::looks_like_a_phrase(&phrase) {
                    return Task::none();
                }
                self.described = Some((phrase.clone(), Load::Loading));
                Task::done(App::Smart(crate::smart::Message::Describe {
                    page: ctx.key,
                    phrase,
                }))
            }
            Message::Retry => {
                self.searched.clear();
                self.search(ctx)
            }
            Message::RetryDescribe => {
                self.described = None;
                self.update(Message::Describe, ctx)
            }
            Message::Ask(ask::Message::LookUp) => {
                let term = self.term.trim().to_owned();
                if term.is_empty() {
                    return Task::none();
                }
                let (asking, task) = ask::look_up(term, ctx);
                self.asking = Some(asking);
                task
            }
            Message::Ask(message) => match &mut self.asking {
                Some(asking) => asking.update(message, ctx),
                None => Task::none(),
            },
            Message::Described(phrase, result) => {
                if self.described.as_ref().is_some_and(|(p, _)| *p == phrase) {
                    self.described = Some((phrase, Load::from(result)));
                }
                Task::none()
            }
        }
    }

    /// Searches for what is typed, now.
    fn search(&mut self, ctx: &Ctx<'_>) -> Task<App> {
        let term = self.term.trim().to_owned();
        if term.is_empty() {
            return Task::none();
        }
        self.searched = term.clone();
        self.results = Some(Load::Loading);
        let client = ctx.client.clone();
        let asked = term.clone();
        fetch(
            ctx.key,
            async move { client.search(&asked, LIMIT).await },
            move |r| PageMsg::Search(Message::Found(term.clone(), r)),
        )
    }

    pub fn artwork(&self) -> Vec<ArtKey> {
        let described = match &self.described {
            Some((_, Load::Ready(found))) => {
                let mut art = super::track_art(&found.songs);
                art.extend(super::track_art(&found.sounds));
                art
            }
            _ => Vec::new(),
        };
        let asked = self.asking.iter().flat_map(ask::Asking::artwork);
        let described = described.into_iter().chain(asked);
        let Some(Load::Ready(results)) = &self.results else {
            return described.collect();
        };
        described
            .chain(super::track_art(&results.songs))
            .chain(results.albums.iter().filter_map(|t| t.art.clone()))
            .chain(results.artists.iter().filter_map(|t| t.art.clone()))
            .collect()
    }

    pub fn view<'a>(&'a self, view: &View<'a>) -> Element<'a, App> {
        let key = view.key;
        let field = text_input("Songs, albums and artists", &self.term)
            .id(FIELD)
            .on_input(move |s| App::Page(key, PageMsg::Search(Message::Typed(s))))
            .padding(10)
            .size(16)
            .style(theme::field);
        let mut body = column![widgets::title_bar("Search", view.can_go_back), field].spacing(20);
        body = body.push(self.describe_view(view));
        match &self.results {
            None => {}
            Some(Load::Loading) => body = body.push(widgets::loading()),
            Some(Load::Failed(error)) => {
                body = body.push(widgets::failure(
                    error,
                    Some(App::Page(view.key, PageMsg::Search(Message::Retry))),
                    view.details,
                ));
            }
            Some(Load::Ready(results)) => {
                // Said only when a search by description found nothing either.
                let described = self.described.as_ref().is_some_and(|(phrase, found)| {
                    phrase == self.term.trim()
                        && found
                            .ready()
                            .is_some_and(|f| !f.songs.is_empty() || !f.sounds.is_empty())
                });
                if results.songs.is_empty()
                    && results.albums.is_empty()
                    && results.artists.is_empty()
                    && !described
                {
                    body = body.push(widgets::empty("Nothing matches that."));
                }
                if !results.songs.is_empty() {
                    body = body.push(text("Songs").size(20).font(widgets::BOLD)).push(
                        widgets::track_list(
                            &results.songs,
                            view,
                            ListStyle {
                                numbered: false,
                                show_album: true,
                            },
                            PlaySource::Search,
                        ),
                    );
                }
                if !results.albums.is_empty() {
                    body = body.push(text("Albums").size(20).font(widgets::BOLD)).push(
                        widgets::tile_grid(&results.albums, view.artwork, super::home::open_album),
                    );
                }
                if !results.artists.is_empty() {
                    body = body
                        .push(text("Artists").size(20).font(widgets::BOLD))
                        .push(widgets::tile_grid(&results.artists, view.artwork, |tile| {
                            Route::Artist {
                                id: tile.id.clone(),
                                name: tile.title.clone(),
                            }
                        }));
                }
                body = body.push(self.ask_view(view));
            }
        }
        widgets::page(body)
    }
}

impl State {
    /// Asking for what the library doesn't have: the button for these words,
    /// or what looking them up found.
    fn ask_view<'a>(&'a self, view: &View<'a>) -> Element<'a, App> {
        let term = self.term.trim();
        match &self.asking {
            Some(asking) if asking.term == term => asking.view(view),
            _ => button(text("Not in your library? Look it up to ask for it").size(13))
                .style(theme::tonal)
                .padding([6, 12])
                .on_press(App::Page(
                    view.key,
                    PageMsg::Search(Message::Ask(ask::Message::LookUp)),
                ))
                .into(),
        }
    }

    /// "Search by description" and what it found: offered for a phrase of
    /// three words or more while the server's AI is, or while it finds songs
    /// by how they sound (shown under "Sounds like"). The phrase stays on
    /// this computer until the button is pressed. A server without either
    /// leaves the plain search alone, saying nothing.
    fn describe_view<'a>(&'a self, view: &View<'a>) -> Element<'a, App> {
        use aoide_integrations::music_ai::phrase::looks_like_a_phrase;
        let key = view.key;
        let term = self.term.trim();
        let mut part = column![].spacing(12);
        if !view.ai.offered() && !view.sound_search {
            return part.into();
        }
        let shown = self.described.as_ref().filter(|(phrase, _)| phrase == term);
        if looks_like_a_phrase(term) && shown.is_none() {
            part = part.push(
                button(text("Search by description").size(13))
                    .style(theme::tonal)
                    .padding([6, 12])
                    .on_press(App::Page(key, PageMsg::Search(Message::Describe))),
            );
        }
        match shown.map(|(_, found)| found) {
            None => {}
            Some(Load::Loading) => part = part.push(widgets::secondary("Asking your server…")),
            Some(Load::Failed(error)) => {
                part = part.push(widgets::failure(
                    error,
                    Some(App::Page(key, PageMsg::Search(Message::RetryDescribe))),
                    view.details,
                ));
            }
            Some(Load::Ready(found)) => {
                if let Some(words) = &found.understood {
                    part = part.push(widgets::secondary(format!("Understood as {words}")).size(13));
                }
                if let Some(note) = &found.note {
                    part = part.push(widgets::secondary(note.as_str()).size(13));
                }
                if found.understood.is_some() && found.note.is_none() && found.songs.is_empty() {
                    part = part.push(widgets::empty("No songs match that description."));
                }
                let list = |songs: &'a [TrackMeta]| {
                    widgets::track_list(
                        songs,
                        view,
                        ListStyle {
                            numbered: false,
                            show_album: true,
                        },
                        PlaySource::Search,
                    )
                };
                if !found.songs.is_empty() {
                    part = part
                        .push(text("Songs by description").size(20).font(widgets::BOLD))
                        .push(list(&found.songs));
                }
                if !found.sounds.is_empty() {
                    part = part
                        .push(text("Sounds like").size(20).font(widgets::BOLD))
                        .push(list(&found.sounds));
                } else if found.understood.is_none() && found.note.is_none() {
                    // Only the search by sound was asked, and it found nothing.
                    part = part.push(widgets::empty("Nothing sounds like that yet."));
                }
            }
        }
        part.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_last_keystrokes_timer_searches() {
        let mut debouncer = Debouncer::default();
        let first = debouncer.typed();
        let second = debouncer.typed();
        assert!(!debouncer.is_current(first));
        assert!(debouncer.is_current(second));
        let third = debouncer.typed();
        assert!(!debouncer.is_current(second));
        assert!(debouncer.is_current(third));
    }
}
