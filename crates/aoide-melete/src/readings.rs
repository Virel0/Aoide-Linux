//! A name's reading in Latin letters and its English, as Melete gives them
//! for text in another script (its title readings and title translation
//! settings, both off unless its admin turns them on). Every field is null
//! for a name already in Latin letters, and absent from an older server, so
//! an item without any has no readings at all.

use serde::Deserialize;

/// One name in Latin letters and in English.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NameReading {
    /// How it's said, in Latin letters: 青のすみか is "Ao no Sumika".
    pub latin: Option<String>,
    /// What it means, in English.
    pub english: Option<String>,
}

impl NameReading {
    /// A reading from what the server sent; an empty string is none.
    pub fn new(latin: Option<String>, english: Option<String>) -> Self {
        let given = |value: Option<String>| value.filter(|v| !v.trim().is_empty());
        Self {
            latin: given(latin),
            english: given(english),
        }
    }

    /// Both, for one line under the name: "Ao no Sumika · Where Our Blue Is".
    /// Just one when the other is missing or says the same (ignoring case);
    /// `None` when there's neither.
    pub fn line(&self) -> Option<String> {
        match (&self.latin, &self.english) {
            (Some(latin), Some(english)) if latin.to_lowercase() == english.to_lowercase() => {
                Some(latin.clone())
            }
            (Some(latin), Some(english)) => Some(format!("{latin} \u{b7} {english}")),
            (Some(one), None) | (None, Some(one)) => Some(one.clone()),
            (None, None) => None,
        }
    }

    fn is_empty(&self) -> bool {
        self.latin.is_none() && self.english.is_none()
    }
}

/// The readings of an item's names: its own (a track's or album's title, an
/// artist's name), its artist's, and a track's album's.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TitleReadings {
    /// The item's own name: a track's or album's title, an artist's name.
    pub name: NameReading,
    /// A track's or album's artist.
    pub artist: NameReading,
    /// A track's album.
    pub album: NameReading,
}

/// The reading fields of a track (`title_*`, `artist_*`, `album_*`), an
/// album (`title_*`, `artist_*`) or an artist (`name_*`), flattened into
/// each one's wire type.
#[derive(Debug, Clone, Default, Deserialize)]
pub(crate) struct WireReadings {
    #[serde(default)]
    title_reading: Option<String>,
    #[serde(default)]
    title_english: Option<String>,
    #[serde(default)]
    name_reading: Option<String>,
    #[serde(default)]
    name_english: Option<String>,
    #[serde(default)]
    artist_reading: Option<String>,
    #[serde(default)]
    artist_english: Option<String>,
    #[serde(default)]
    album_reading: Option<String>,
    #[serde(default)]
    album_english: Option<String>,
}

impl WireReadings {
    /// The readings; `None` when the server gave none, so an item from an
    /// older server, or one in Latin letters, is as it was.
    pub(crate) fn readings(self) -> Option<TitleReadings> {
        let readings = TitleReadings {
            name: NameReading::new(
                self.title_reading.or(self.name_reading),
                self.title_english.or(self.name_english),
            ),
            artist: NameReading::new(self.artist_reading, self.artist_english),
            album: NameReading::new(self.album_reading, self.album_english),
        };
        let none =
            readings.name.is_empty() && readings.artist.is_empty() && readings.album.is_empty();
        (!none).then_some(readings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(latin: Option<&str>, english: Option<&str>) -> NameReading {
        NameReading::new(latin.map(Into::into), english.map(Into::into))
    }

    #[test]
    fn one_line_says_both_or_one_and_never_repeats_itself() {
        assert_eq!(
            reading(Some("Ao no Sumika"), Some("Where Our Blue Is"))
                .line()
                .as_deref(),
            Some("Ao no Sumika \u{b7} Where Our Blue Is")
        );
        assert_eq!(
            reading(None, Some("Spring Thief")).line().as_deref(),
            Some("Spring Thief")
        );
        assert_eq!(
            reading(Some("Shundei Bou"), None).line().as_deref(),
            Some("Shundei Bou")
        );
        assert_eq!(
            reading(Some("Tokyo"), Some("tokyo")).line().as_deref(),
            Some("Tokyo")
        );
        assert_eq!(reading(None, None).line(), None);
    }

    #[test]
    fn an_empty_string_is_no_reading() {
        assert_eq!(reading(Some(""), Some(" ")), NameReading::default());
        assert_eq!(
            reading(Some(""), Some("Spring Thief")).line().as_deref(),
            Some("Spring Thief")
        );
        let blank = WireReadings {
            title_reading: Some(String::new()),
            artist_english: Some(String::new()),
            ..WireReadings::default()
        };
        assert_eq!(blank.readings(), None);
    }
}
