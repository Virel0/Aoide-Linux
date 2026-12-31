//! The quicker music search (Melete 0.17.0): the best known first, forgiving
//! typos. An artist or album it finds may have to be looked up in the fuller
//! catalogue before it can be asked for; when that's busy the server keeps it
//! and asks again in the background, and lists it here until then.

use reqwest::Method;
use serde::Deserialize;

use crate::client::decode;
use crate::requests::{Candidate, MusicRequest, RequestKind};
use crate::{Error, MeleteClient, Result};

/// What a search for music to ask for found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicSearch {
    /// Best first.
    pub results: Vec<Candidate>,
    /// Whether [`MeleteClient::request_search`] may find what this didn't: these
    /// came from the quicker catalogue, and the server has the fuller one on.
    pub can_look_further: bool,
}

/// Whether something is still being looked up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LookUpState {
    /// Asked for again in the background until it's found.
    LookingUp,
    /// It couldn't be told what was meant, or nothing answered for days.
    GivenUp,
}

/// Music asked for that the server hasn't made a request of yet. Its reason for
/// giving up isn't kept: it can say where the music was looked up.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LookedUp {
    /// Its id in this list, not a request's.
    pub id: i64,
    /// Whether it's still being looked up.
    pub state: LookUpState,
    /// Artist or album.
    pub kind: RequestKind,
    /// The title, or an artist's name.
    pub title: String,
    /// An album's artist.
    pub artist: Option<String>,
}

/// What asking for music came to.
#[derive(Debug, Clone, PartialEq)]
pub enum Asked {
    /// A request was made of it.
    Request(Box<MusicRequest>),
    /// It's kept, and made a request once it's looked up.
    LookingUp(LookedUp),
}

/// A server before 0.17.0 has none of these.
fn is_missing(error: &Error) -> bool {
    matches!(
        error,
        Error::NotFound { .. } | Error::Http { status: 405, .. }
    )
}

impl MeleteClient {
    /// Artists, albums or songs matching `words`, the best known first where the
    /// server has its quicker catalogue on; else as
    /// [`request_search`](Self::request_search), as from servers before 0.17.0.
    ///
    /// # Errors
    ///
    /// HTTP 409 as [`Error::Http`] when the server has neither catalogue on; 502
    /// when neither answered; otherwise the [request errors](MeleteClient#errors).
    pub async fn music_search(&self, kind: RequestKind, words: &str) -> Result<MusicSearch> {
        #[derive(Deserialize)]
        struct Wire {
            source: String,
            musicbrainz: bool,
            results: Vec<Candidate>,
        }
        let query = [
            ("kind", kind.as_str().to_owned()),
            ("q", words.trim().to_owned()),
        ];
        let found: Result<Wire> = self
            .get(&["api", "v1", "requests", "search", "music"], &query)
            .await;
        match found {
            Ok(found) => Ok(MusicSearch {
                can_look_further: found.musicbrainz && found.source != "MusicBrainz",
                results: found.results,
            }),
            Err(error) if is_missing(&error) => Ok(MusicSearch {
                results: self.request_search(kind, words).await?,
                can_look_further: false,
            }),
            Err(error) => Err(error),
        }
    }

    /// Asks for `candidate`, whatever it is and wherever it was found: a request,
    /// or word that it's being looked up first.
    ///
    /// # Errors
    ///
    /// As [`ask_for`](Self::ask_for).
    pub async fn ask(&self, candidate: &Candidate) -> Result<Asked> {
        let segments = ["api", "v1", "requests"];
        let (status, answer) = self
            .send_with_status(Method::POST, &segments, &[], Some(&candidate.asked_by()))
            .await?;
        if status == 202 {
            return decode(&segments, &answer).map(Asked::LookingUp);
        }
        decode(&segments, &answer).map(Asked::Request)
    }

    /// What this user asked for that's still being looked up, or was given up,
    /// newest first. None from servers before 0.17.0.
    ///
    /// # Errors
    ///
    /// The [request errors](MeleteClient#errors).
    pub async fn looked_up(&self) -> Result<Vec<LookedUp>> {
        match self
            .get(&["api", "v1", "requests", "looking-up"], &[])
            .await
        {
            Err(error) if is_missing(&error) => Ok(Vec::new()),
            answer => answer,
        }
    }

    /// Takes something off [`looked_up`](Self::looked_up), so it isn't asked for.
    ///
    /// # Errors
    ///
    /// The [request errors](MeleteClient#errors).
    pub async fn take_back_looked_up(&self, id: i64) -> Result<()> {
        let id = id.to_string();
        let segments = ["api", "v1", "requests", "looking-up", &id];
        self.send_empty(Method::DELETE, &segments, &[]).await
    }
}
