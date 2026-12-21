//! Names' readings in Latin letters and in English (Melete's title readings
//! and title translation), against a local mock server. Nothing here leaves
//! 127.0.0.1.

use aoide_melete::{
    Credentials, Device, ListQuery, MeleteClient, NameReading, ServerAddress, TitleReadings,
};
use serde_json::{Value, json};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn signed_in(server: &MockServer) -> MeleteClient {
    MeleteClient::new(
        ServerAddress::parse(&server.uri()).unwrap(),
        Device::new("Test", "test-device"),
    )
    .unwrap()
    .with_credentials(Credentials {
        user_id: "1".into(),
        access_token: "mlt_fixture-token-not-a-secret".into(),
        username: "alice".into(),
    })
}

fn reading(latin: Option<&str>, english: Option<&str>) -> NameReading {
    NameReading::new(latin.map(Into::into), english.map(Into::into))
}

/// A `MusicTrack` as a server before readings sends it.
fn track(id: i64, title: &str) -> Value {
    json!({
        "id": id, "title": title, "album_id": 4, "album": "青い夜", "album_artist": "空の音",
        "artist": "空の音", "artists": [{"id": 9, "name": "空の音"}],
        "track_number": id, "disc_number": 1, "year": 2024, "duration_seconds": 200.0,
        "genres": [], "codec": "flac", "bitrate_kbps": 900, "sample_rate": 44100,
        "bit_depth": 16, "channels": 2, "isrc": null, "liked": false,
    })
}

#[tokio::test]
async fn an_albums_page_carries_its_readings_and_its_tracks() {
    let server = MockServer::start().await;
    let mut read = track(1, "青い夜");
    for (key, value) in [
        ("title_reading", json!("Aoi Yoru")),
        ("title_english", json!("Blue Night")),
        ("artist_reading", json!("Sora no Oto")),
        ("artist_english", Value::Null),
        ("album_reading", json!("Aoi Yoru")),
        ("album_english", json!("Blue Night")),
    ] {
        read[key] = value;
    }
    let mut latin = track(2, "Blue Hour");
    for key in ["title_reading", "title_english", "album_reading"] {
        latin[key] = Value::Null;
    }
    latin["artist_reading"] = json!("");
    let album = json!({
        "id": 4, "title": "青い夜", "artist_id": 9, "artist": "空の音", "year": 2024,
        "tracks": 3, "duration_seconds": 600.0, "cover": null, "compilation": false,
        "title_reading": "Aoi Yoru", "title_english": "Blue Night",
        "artist_reading": "Sora no Oto", "artist_english": null,
        "track_list": [read, latin, track(3, "Hoshi")],
    });
    Mock::given(method("GET"))
        .and(path("/api/v1/music/albums/4"))
        .respond_with(ResponseTemplate::new(200).set_body_json(album))
        .mount(&server)
        .await;
    let (album, tracks) = signed_in(&server).album("4").await.unwrap();
    let readings = album.readings.expect("the album's readings");
    assert_eq!(
        readings.name.line().as_deref(),
        Some("Aoi Yoru \u{b7} Blue Night")
    );
    assert_eq!(readings.artist.line().as_deref(), Some("Sora no Oto"));
    assert_eq!(readings.album, NameReading::default());
    let first = tracks.iter().find(|t| t.id == "1").unwrap();
    assert_eq!(
        first.readings,
        Some(TitleReadings {
            name: reading(Some("Aoi Yoru"), Some("Blue Night")),
            artist: reading(Some("Sora no Oto"), None),
            album: reading(Some("Aoi Yoru"), Some("Blue Night")),
        })
    );
    for id in ["2", "3"] {
        let other = tracks.iter().find(|t| t.id == id).unwrap();
        assert_eq!(other.readings, None, "nulls, an empty string, or none sent");
    }
}

#[tokio::test]
async fn an_artist_carries_their_names_reading_and_an_older_server_none() {
    let server = MockServer::start().await;
    let artist =
        |id: i64, name: &str| json!({ "id": id, "name": name, "albums": 2, "appears_on": 0 });
    let mut read = artist(9, "空の音");
    read["name_reading"] = json!("Sora no Oto");
    read["name_english"] = json!("Sound of the Sky");
    Mock::given(method("GET"))
        .and(path("/api/v1/music/artists"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "total": 2, "items": [read, artist(10, "Paper Boats")],
        })))
        .mount(&server)
        .await;
    let page = signed_in(&server)
        .artists(&ListQuery::default())
        .await
        .unwrap();
    let readings = page.items[0].readings.as_ref().expect("their reading");
    assert_eq!(
        readings.name.line().as_deref(),
        Some("Sora no Oto \u{b7} Sound of the Sky")
    );
    assert_eq!(page.items[0].child_count, Some(2));
    assert_eq!(page.items[1].readings, None);
}
