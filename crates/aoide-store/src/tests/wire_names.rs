//! The track id and an imported playlist's source travel as `trackId` and
//! `sourcePlaylistId`, among a row's field stamps too, both ways.

use serde_json::{Value, json};

use super::{apply_one, fetch, pending, pulled_raw, store};
use crate::{Like, PendingSong, PlayEvent, Playlist, PlaylistItem, Store, TrackFlags};

/// What this scenario pushes: one payload per line, in push order. The capture taken
/// before the rename, with only those two keys renamed.
const PUSHED: &str = include_str!("pushed_wire.jsonl");

/// The wire entity of each line of [`PUSHED`].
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
fn what_is_pushed_is_byte_for_byte_the_capture_under_the_new_names() {
    let store = store();
    record_the_scenario(&store);
    let pushed: Vec<String> = pending(&store).into_iter().map(|op| op.payload).collect();
    let expected: Vec<&str> = PUSHED.lines().collect();
    assert_eq!(pushed, expected);
}

#[test]
fn pulled_payloads_under_the_new_names_decode_to_the_rows() {
    let desk = Store::in_memory("desk").unwrap();
    for (seq, (entity, line)) in ENTITIES.iter().zip(PUSHED.lines()).enumerate() {
        let payload: Value = serde_json::from_str(line).unwrap();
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

    let playlist: Playlist = fetch(&desk, "P1").unwrap();
    assert_eq!(playlist.source_playlist_id.as_deref(), Some("src-9"));
    let stamps = playlist.field_updated_at.unwrap();
    assert_eq!(stamps.get("sourcePlaylistId"), Some(100));
    assert_eq!(fetch::<PlaylistItem>(&desk, "I1").unwrap().track_id, "41");
    assert_eq!(fetch::<Like>(&desk, "L1").unwrap().track_id, "41");
    assert_eq!(fetch::<PlayEvent>(&desk, "E1").unwrap().track_id, "41");
    let flags: TrackFlags = fetch(&desk, "F1").unwrap();
    assert_eq!(flags.track_id, "41");
    assert_eq!(flags.field_updated_at.unwrap().get("trackId"), Some(104));
}

/// An older row whose source change is stamped later than the local one: the stamp,
/// read under the new name, decides the field.
#[test]
fn a_field_stamp_under_the_new_name_decides_the_field() {
    let desk = store();
    let mut local = Playlist::new("Mine", "a0", 10, "desk");
    local.id = "P1".into();
    local.source_playlist_id = Some("local".into());
    desk.record(local, false, 300).unwrap();

    let payload = json!({"id": "P1", "name": "Mine", "isSmart": false,
        "sortIndex": "a0", "updatedAt": 200, "deleted": false, "originDevice": "mac",
        "sourcePlaylistId": "pulled", "fieldUpdatedAt": {"sourcePlaylistId": 400}});
    apply_one(&desk, pulled_raw("playlists", "P1", payload, "upsert", 1));
    let pulled: Playlist = fetch(&desk, "P1").unwrap();
    assert_eq!(pulled.source_playlist_id.as_deref(), Some("pulled"));
}
