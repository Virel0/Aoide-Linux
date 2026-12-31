//! Listening in figures against a local mock server. Nothing here leaves 127.0.0.1.

use aoide_melete::{Clock, Credentials, Device, Error, MeleteClient, ServerAddress};
use serde_json::json;
use wiremock::matchers::{method, path, query_param};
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

#[tokio::test]
async fn it_asks_by_this_clock_and_adds_the_week_up_by_hour() {
    let server = MockServer::start().await;
    let mut week = vec![vec![0; 24]; 7];
    week[0][8] = 30;
    week[6][8] = 12;
    week[6][23] = 5;
    Mock::given(method("GET"))
        .and(path("/api/v1/me/stats/listening"))
        .and(query_param("from", "1767225600"))
        .and(query_param("offset_minutes", "60"))
        .and(query_param(
            "offset_changes",
            "1774746000:120,1792890000:60",
        ))
        .and(query_param("limit", "5"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "minutes": 47, "plays": 11, "since": "2025-11-02",
            "days": [{"date": "2026-01-05", "minutes": 47}],
            "months": [{"month": "2026-01", "minutes": 47}],
            "week": week, "busiest_day": null, "genres": [{"name": "Folk", "minutes": 40}],
            "new_artists": 3,
            "top_new_artists": [{
                "artist": {"id": 4, "name": "Mira", "albums": 1, "tracks": 9},
                "plays": 6, "first_played": "2026-01-05",
            }],
            "listening_age": {
                "age": 34, "from_year": 2008, "to_year": 2012, "top_songs": [],
            },
        })))
        .mount(&server)
        .await;
    let clock = Clock {
        offset_minutes: 60,
        changes: vec![(1_774_746_000, 120), (1_792_890_000, 60)],
    };
    let stats = signed_in(&server)
        .listening_stats(Some(1_767_225_600), &clock, 5)
        .await
        .unwrap();
    assert_eq!((stats.minutes, stats.new_artists), (47, 3));
    assert_eq!(
        (stats.hours[8], stats.hours[23], stats.hours[0]),
        (42, 5, 0)
    );
    assert_eq!(stats.top_new_artists[0].artist.name, "Mira");
    assert_eq!(stats.age.unwrap().years, 34);
}

#[tokio::test]
async fn an_older_server_has_none() {
    let server = MockServer::start().await;
    let answer = signed_in(&server)
        .listening_stats(None, &Clock::default(), 5)
        .await;
    assert!(matches!(answer, Err(Error::NotFound { .. })), "{answer:?}");
}
