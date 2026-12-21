//! Music by description, through the server's AI: a phrase as filters for a
//! songs query, and a mood as smart-playlist rules. Melete sends the words and
//! the library's genre names to OpenRouter with its own key; the model only
//! translates, and the app runs what comes back against the library.
//!
//! An administrator turns these on. While they're off, both calls answer
//! HTTP 503; [`MeleteClient::ai_enabled`] says so beforehand.

use reqwest::Method;
use serde::Deserialize;
use serde_json::json;

use crate::client::MeleteClient;
use crate::model::WireTrack;
use crate::{Error, Item, Result};

/// The order a description asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MusicOrdering {
    /// The most played first.
    MostPlayed,
    /// The newest release first.
    NewestFirst,
    /// Shuffled.
    Random,
    /// The most recently played first.
    RecentlyPlayed,
    /// A to Z by name: the default, and any order this client doesn't know.
    #[default]
    #[serde(other)]
    ByName,
}

/// What a description became: filters over the library. Every genre is one
/// the library has, in its spelling; a reversed year range comes back put
/// right.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
pub struct MusicFilters {
    /// A song, album or artist name the description named.
    pub search_term: Option<String>,
    /// The library's own genres.
    #[serde(default)]
    pub genres: Vec<String>,
    /// Released in or after.
    pub from_year: Option<i32>,
    /// Released in or before.
    pub to_year: Option<i32>,
    /// Only what the user likes.
    #[serde(default)]
    pub liked_only: bool,
    /// The order to list the songs in.
    #[serde(default)]
    pub ordering: MusicOrdering,
}

impl MusicFilters {
    /// True when the filters would narrow nothing, and a plain search is the
    /// better answer: running them would list the library by name.
    pub fn is_empty(&self) -> bool {
        self.genres.is_empty()
            && self.from_year.is_none()
            && self.to_year.is_none()
            && self.search_term.is_none()
            && !self.liked_only
    }
}

/// What a mood became.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct MusicMix {
    /// Artists, albums, bands, games, films or shows the description named,
    /// as the model spelled them, to search the library for.
    #[serde(default)]
    pub names: Vec<String>,
    /// The rule set in Aoide's smart-playlist format, `{match, limit, rules}`
    /// with `limit` null for no cap; `None` when no rule was usable. Left as
    /// JSON for the app to check rule by rule. Genre values are as the model
    /// wrote them.
    pub rules: Option<serde_json::Value>,
    /// Each rule the server left out, and why.
    #[serde(default)]
    pub rejected: Vec<String>,
}

/// What `/api/v1/ai` says the server's AI offers.
///
/// From Melete 0.16, `features` says for each feature whether it answers now;
/// an older Melete says only `enabled` (any of search by description, music by
/// a sentence or mixes) and `sound_search`, which then stand for the music ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(from = "AiAnswer")]
pub struct AiAbout {
    /// Any of search by description, music by a sentence or mixes from a mood.
    pub enabled: bool,
    /// Finding songs by how they sound: Melete's own AI, from 0.15.0. False
    /// from an older Melete, which doesn't say.
    pub sound_search: bool,
    /// Music by a sentence (`/api/v1/ai/music/search`): Search by description.
    pub music_search: bool,
    /// Mixes from a mood (`/api/v1/ai/music/mix`).
    pub mixes: bool,
}

/// `/api/v1/ai` as Melete sends it.
#[derive(Deserialize)]
struct AiAnswer {
    enabled: bool,
    #[serde(default)]
    sound_search: bool,
    #[serde(default)]
    features: Option<std::collections::HashMap<String, AiFeature>>,
}

/// One of `features`, the part read.
#[derive(Deserialize)]
struct AiFeature {
    available: bool,
}

impl From<AiAnswer> for AiAbout {
    fn from(answer: AiAnswer) -> Self {
        let said = |key: &str| {
            answer
                .features
                .as_ref()
                .and_then(|f| f.get(key))
                .map(|f| f.available)
        };
        Self {
            enabled: answer.enabled,
            sound_search: said("sound_search").unwrap_or(answer.sound_search),
            music_search: said("music_search").unwrap_or(answer.enabled),
            mixes: said("mixes").unwrap_or(answer.enabled),
        }
    }
}

#[derive(Deserialize)]
struct Sounding {
    results: Vec<WireTrack>,
}

impl MeleteClient {
    /// Which of the server's AI features are on. A way in that doesn't reach
    /// `/api/v1/ai` (HTTP 403 or 404, as on a music-only one) reads as none.
    ///
    /// # Errors
    ///
    /// The [request errors](MeleteClient#errors), but for a 403 or a 404,
    /// which are none on.
    pub async fn ai_about(&self) -> Result<AiAbout> {
        match self.get::<AiAbout>(&["api", "v1", "ai"], &[]).await {
            Ok(about) => Ok(about),
            Err(Error::NotFound { .. } | Error::Http { status: 403, .. }) => Ok(AiAbout::default()),
            Err(error) => Err(error),
        }
    }

    /// Whether the server's AI features are on: [`ai_about`](Self::ai_about)'s
    /// `enabled`.
    ///
    /// # Errors
    ///
    /// As [`ai_about`](Self::ai_about).
    pub async fn ai_enabled(&self) -> Result<bool> {
        Ok(self.ai_about().await?.enabled)
    }

    /// Up to 20 songs whose sound lies nearest `description` ("slow, sad
    /// piano"), nearest first. Melete's own AI reads how each song sounds;
    /// nothing leaves the server, and it isn't counted with the AI searches.
    ///
    /// # Errors
    ///
    /// [`Error::Http`] with status 503 while search by sound is off, 400 for
    /// a description that's empty or over 300 characters; otherwise the
    /// [request errors](MeleteClient#errors).
    pub async fn songs_sounding_like(&self, description: &str) -> Result<Vec<Item>> {
        let body = json!({ "query": description });
        let found: Sounding = self
            .send_decoded(
                Method::POST,
                &["api", "v1", "ai", "music", "sound-search"],
                &[],
                Some(&body),
            )
            .await?;
        Ok(found.results.into_iter().map(Item::from).collect())
    }

    /// `description` as filters over the library. Counts as one of the
    /// user's 30 AI searches an hour.
    ///
    /// # Errors
    ///
    /// [`Error::Http`] with status 503 while the server's AI is off, 400 for
    /// a description that's empty or over 300 characters, 429 past the hour's
    /// searches or while OpenRouter is busy, and 502 when OpenRouter failed,
    /// each with the server's words in `detail`; otherwise the
    /// [request errors](MeleteClient#errors).
    pub async fn music_filters(&self, description: &str) -> Result<MusicFilters> {
        let body = json!({ "query": description });
        self.send_decoded(
            Method::POST,
            &["api", "v1", "ai", "music", "search"],
            &[],
            Some(&body),
        )
        .await
    }

    /// A mood as smart-playlist rules, with the names it mentioned. Counts as
    /// one of the user's 30 AI searches an hour.
    ///
    /// # Errors
    ///
    /// As [`music_filters`](Self::music_filters).
    pub async fn music_mix(&self, description: &str) -> Result<MusicMix> {
        let body = json!({ "description": description });
        self.send_decoded(
            Method::POST,
            &["api", "v1", "ai", "music", "mix"],
            &[],
            Some(&body),
        )
        .await
    }
}
