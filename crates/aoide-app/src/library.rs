//! Library views' shared pieces: tiles.

use aoide_melete::{Item, ItemKind};

use crate::artwork::ArtKey;

/// An album (or artist) as a tile in a grid or a shelf.
#[derive(Debug, Clone, PartialEq)]
pub struct Tile {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub art: Option<ArtKey>,
    /// Drawn round, as Apple Music shows artists.
    pub round: bool,
    /// The title in Latin letters and in English, under it: only where
    /// [`Tile::with_reading`] asks for it.
    pub reading: Option<String>,
}

impl Tile {
    pub fn album(item: &Item) -> Self {
        let subtitle = item
            .album_artist
            .clone()
            .or_else(|| item.artists.first().cloned())
            .unwrap_or_default();
        Self {
            id: item.id.clone(),
            title: item.name.clone(),
            subtitle,
            art: item
                .artwork_source()
                .map(|(id, tag)| ArtKey::sized(id, tag, crate::artwork::TILE)),
            round: false,
            reading: None,
        }
    }

    /// An artist, with their portrait where the server gives one (Melete
    /// 0.9.0); a round placeholder stands in where it doesn't.
    pub fn artist(item: &Item) -> Self {
        let subtitle = match item.child_count {
            Some(1) => "1 album".to_owned(),
            Some(n) if n > 1 => format!("{n} albums"),
            _ => String::new(),
        };
        Self {
            id: item.id.clone(),
            title: item.name.clone(),
            subtitle,
            art: item
                .portrait
                .as_deref()
                .map(|path| crate::posters::key_at(path, crate::artwork::TILE)),
            round: true,
            reading: None,
        }
    }

    /// The album a track belongs to, as a tile: what Home's most played shelf
    /// shows, since plays are counted on tracks.
    pub fn album_of_track(item: &Item) -> Option<Self> {
        let album_id = item.album_id.clone()?;
        Some(Self {
            id: album_id.clone(),
            title: item.album.clone().unwrap_or_else(|| item.name.clone()),
            subtitle: item
                .album_artist
                .clone()
                .or_else(|| item.artists.first().cloned())
                .unwrap_or_default(),
            art: item
                .has_cover
                .then(|| ArtKey::sized(album_id, aoide_melete::COVER_TAG, crate::artwork::TILE)),
            round: false,
            reading: None,
        })
    }

    /// The tile with the item's reading under its title, and an album's
    /// artist's beside the artist, as search shows them.
    pub fn with_reading(mut self, item: &Item) -> Self {
        let readings = item.readings.as_ref();
        self.reading = readings.and_then(|r| r.name.line());
        if item.kind == ItemKind::Album {
            let artist = readings.and_then(|r| r.artist.line());
            self.subtitle = crate::widgets::with_reading(&self.subtitle, artist.as_deref());
        }
        self
    }
}

/// The albums of the tracks, each once, in the order first met.
pub fn albums_of_tracks(tracks: &[Item], limit: usize) -> Vec<Tile> {
    let mut seen = std::collections::HashSet::new();
    tracks
        .iter()
        .filter_map(Tile::album_of_track)
        .filter(|tile| seen.insert(tile.id.clone()))
        .take(limit)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use aoide_melete::{COVER_TAG, NameReading, TitleReadings};

    fn track(id: &str, album: Option<(&str, &str)>) -> Item {
        Item {
            id: id.into(),
            name: id.into(),
            album_id: album.map(|(id, _)| id.into()),
            album: album.map(|(_, name)| name.into()),
            has_cover: true,
            ..Item::default()
        }
    }

    #[test]
    fn played_tracks_become_their_albums_once_each() {
        let tracks = [
            track("t1", Some(("A", "Alpha"))),
            track("t2", Some(("B", "Beta"))),
            track("t3", Some(("A", "Alpha"))),
            track("t4", None),
        ];
        let tiles = albums_of_tracks(&tracks, 10);
        let ids: Vec<&str> = tiles.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, ["A", "B"]);
        assert_eq!(
            tiles[0].art,
            Some(ArtKey::sized("A", COVER_TAG, crate::artwork::TILE))
        );
        assert!(!tiles[0].round);
    }

    #[test]
    fn an_artist_tile_is_round_with_a_placeholder() {
        let artist = Tile::artist(&Item {
            id: "1".into(),
            name: "Mara Vey".into(),
            kind: ItemKind::Artist,
            child_count: Some(2),
            ..Item::default()
        });
        assert!(artist.round);
        assert_eq!(artist.art, None);
        assert_eq!(artist.subtitle, "2 albums");
        let album = Tile::album(&Item {
            id: "2".into(),
            name: "Low Tide Radio".into(),
            kind: ItemKind::Album,
            album_id: Some("2".into()),
            has_cover: true,
            ..Item::default()
        });
        assert!(!album.round);
        assert_eq!(
            album.art,
            Some(ArtKey::sized("2", COVER_TAG, crate::artwork::TILE))
        );
    }

    #[test]
    fn a_tile_shows_readings_only_when_asked() {
        let reading = |latin: &str| NameReading::new(Some(latin.into()), None);
        let album = Item {
            id: "2".into(),
            name: "青い夜".into(),
            kind: ItemKind::Album,
            album_artist: Some("空の音".into()),
            readings: Some(TitleReadings {
                name: reading("Aoi Yoru"),
                artist: reading("Sora no Oto"),
                ..TitleReadings::default()
            }),
            ..Item::default()
        };
        assert_eq!(Tile::album(&album).reading, None);
        let found = Tile::album(&album).with_reading(&album);
        assert_eq!(found.reading.as_deref(), Some("Aoi Yoru"));
        assert_eq!(found.subtitle, "空の音 · Sora no Oto");
        let plain = Item {
            readings: None,
            ..album
        };
        assert_eq!(Tile::album(&plain).with_reading(&plain).subtitle, "空の音");
    }

    #[test]
    fn an_artist_tile_shows_their_portrait_where_there_is_one() {
        let path = "/api/v1/music/artists/1/portrait";
        let artist = Tile::artist(&Item {
            id: "1".into(),
            name: "Mara Vey".into(),
            kind: ItemKind::Artist,
            portrait: Some(path.into()),
            ..Item::default()
        });
        assert!(artist.round);
        assert_eq!(
            artist.art,
            Some(crate::posters::key_at(path, crate::artwork::TILE))
        );
    }
}
