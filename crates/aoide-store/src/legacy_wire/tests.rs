//! The renamed keys: pushed exactly as before, pulled under either spelling.

use serde_json::{Value, json};

use super::{SOURCE_PLAYLIST_ID, TRACK_ID};
use crate::tests::{all, apply_one, fetch, pending, pulled_raw, store};
use crate::{FieldStamps, Like, PendingSong, PlayEvent, Playlist, PlaylistItem, Store, TrackFlags};

/// What this scenario pushed before the rename, captured from the build before it:
/// one payload per line, in push order.
const PUSHED_BEFORE: &str = include_str!("pushed-before-rename.jsonl");

/// The wire entity of each line of [`PUSHED_BEFORE`].
const ENTITIES: [&str; 7] = [
    "playlists",
    "playlist_items",
    "playlist_items",
    "likes",
    "track_flags",
    "track_flags",
    "play_events",
];

const KEY: &str = "artist|album|title|200";

/// The rows the capture was taken from, recorded the way the app records them.
fn record_the_scenario(store: &Store) {
    let mut playlist = Playlist::new("Imported", "a0", 10, "x");
    playlist.id = "P1".into();
    playlist.source_playlist_id = Some("src-9".into());
    store.record(playlist, false, 100).unwrap();
    let mut item = PlaylistItem::new("P1", "41", KEY, "a0", 10, "x");
    item.id = "I1".into();
    store.record(item, false, 101).unwrap();
    let mut waiting = PlaylistItem::new("P1", "", "", "a1", 10, "x");
    waiting.id = "I2".into();
    waiting.pending = Some(PendingSong::requested(7, "Song", Some("Band".into())));
    store.record(waiting, false, 102).unwrap();
    let mut like = Like::new("41", KEY, true, 10, "x");
    like.id = "L1".into();
    store.record(like, false, 103).unwrap();
    let mut flags = TrackFlags::new("41", KEY, 10, "x");
    flags.id = "F1".into();
    flags.not_interested = true;
    store.record(flags.clone(), false, 104).unwrap();
    flags.dont_count = true;
    store.record(flags, false, 105).unwrap();
    store
        .append(PlayEvent::new("41", KEY, 106, "phone").with_id("E1"))
        .unwrap();
}

#[test]
fn what_is_pushed_is_byte_for_byte_what_was_pushed_before() {
    let store = store();
    record_the_scenario(&store);
    let pushed: Vec<String> = pending(&store).into_iter().map(|op| op.payload).collect();
    let before: Vec<&str> = PUSHED_BEFORE.lines().collect();
    assert_eq!(pushed, before);
}

/// The same payloads with the new spellings, as Melete will serve them.
fn renamed(line: &str) -> Value {
    let text = line
        .replace(TRACK_ID, "trackId")
        .replace(SOURCE_PLAYLIST_ID, "sourcePlaylistId");
    serde_json::from_str(&text).unwrap()
}

fn pulled_into(payloads: impl Iterator<Item = Value>) -> Store {
    let desk = Store::in_memory("desk").unwrap();
    for (seq, (entity, payload)) in ENTITIES.iter().zip(payloads).enumerate() {
        let id = payload["id"].as_str().unwrap().to_owned();
        let report = apply_one(
            &desk,
            pulled_raw(
                entity,
                &id,
                payload,
                "upsert",
                i64::try_from(seq).unwrap() + 1,
            ),
        );
        assert_eq!(report.quarantined_inbound, 0, "{entity} {id}");
    }
    desk
}

#[test]
fn old_and_new_spellings_decode_to_the_same_rows() {
    let old = pulled_into(
        PUSHED_BEFORE
            .lines()
            .map(|l| serde_json::from_str(l).unwrap()),
    );
    let new = pulled_into(PUSHED_BEFORE.lines().map(renamed));

    assert_eq!(all::<Playlist>(&old), all::<Playlist>(&new));
    assert_eq!(all::<PlaylistItem>(&old), all::<PlaylistItem>(&new));
    assert_eq!(all::<Like>(&old), all::<Like>(&new));
    assert_eq!(all::<TrackFlags>(&old), all::<TrackFlags>(&new));
    assert_eq!(all::<PlayEvent>(&old), all::<PlayEvent>(&new));

    let playlist: Playlist = fetch(&old, "P1").unwrap();
    assert_eq!(playlist.source_playlist_id.as_deref(), Some("src-9"));
    let stamps = playlist.field_updated_at.unwrap();
    assert_eq!(stamps.get("sourcePlaylistId"), Some(100));
    assert_eq!(fetch::<PlaylistItem>(&old, "I1").unwrap().track_id, "41");
    assert_eq!(fetch::<Like>(&old, "L1").unwrap().track_id, "41");
    assert_eq!(fetch::<PlayEvent>(&old, "E1").unwrap().track_id, "41");
    let flags: TrackFlags = fetch(&old, "F1").unwrap();
    assert_eq!(flags.track_id, "41");
    assert_eq!(flags.field_updated_at.unwrap().get("trackId"), Some(104));
}

/// An older row whose source change is stamped later than the local one: the stamp
/// decides the field, so it has to be read under either spelling.
fn pulled_source_with_stamp_under(stamp_key: &str, source_key: &str) -> Option<String> {
    let desk = store();
    let mut local = Playlist::new("Mine", "a0", 10, "desk");
    local.id = "P1".into();
    local.source_playlist_id = Some("local".into());
    desk.record(local, false, 300).unwrap();

    let mut payload = json!({"id": "P1", "name": "Mine", "isSmart": false,
        "sortIndex": "a0", "updatedAt": 200, "deleted": false, "originDevice": "mac",
        "fieldUpdatedAt": {stamp_key: 400}});
    payload[source_key] = json!("pulled");
    apply_one(&desk, pulled_raw("playlists", "P1", payload, "upsert", 1));
    fetch::<Playlist>(&desk, "P1").unwrap().source_playlist_id
}

#[test]
fn a_field_stamp_counts_under_either_spelling() {
    for (stamp, field) in [
        (SOURCE_PLAYLIST_ID, SOURCE_PLAYLIST_ID),
        ("sourcePlaylistId", "sourcePlaylistId"),
        (SOURCE_PLAYLIST_ID, "sourcePlaylistId"),
    ] {
        assert_eq!(
            pulled_source_with_stamp_under(stamp, field).as_deref(),
            Some("pulled"),
            "stamp {stamp}, field {field}"
        );
    }
}

#[test]
fn a_payload_with_both_spellings_keeps_the_new_one() {
    let mut payload = json!({TRACK_ID: "old", "trackId": "new",
        "fieldUpdatedAt": {TRACK_ID: 1, "trackId": 2}});
    super::from_wire(&mut payload);
    assert_eq!(
        payload,
        json!({"trackId": "new", "fieldUpdatedAt": {"trackId": 2}})
    );
}

#[test]
fn stamps_written_here_go_out_under_the_old_spelling() {
    let mut payload = json!({"trackId": "41",
        "fieldUpdatedAt": FieldStamps::from_pairs([("trackId", 5), ("name", 5)])});
    super::to_wire(&mut payload);
    assert_eq!(
        payload,
        json!({TRACK_ID: "41", "fieldUpdatedAt": {TRACK_ID: 5, "name": 5}})
    );
}
