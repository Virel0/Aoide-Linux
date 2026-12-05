//! v12: a database built by the migrations before it keeps every row, under the new
//! column names, with the field stamps renamed alongside.

use std::path::Path;

use rusqlite::Connection;

use super::{all, fetch, pending};
use crate::{FieldStamps, Like, PlayEvent, Playlist, PlaylistItem, Store, TrackFlags, TrackRef};

/// The two keys as the field stamps stored them before v12, which renames them.
const TRACK_ID: &str = "jellyfinId";
const SOURCE_PLAYLIST_ID: &str = "sourceJellyfinId";

/// Every migration before v12, then one row in each renamed table, inserted by
/// position as the columns stood then.
fn build_before_v12(path: &Path) {
    let conn = Connection::open(path).unwrap();
    conn.execute_batch(
        r#"CREATE TABLE "schemaMigration" ("identifier" TEXT PRIMARY KEY NOT NULL)"#,
    )
    .unwrap();
    for (identifier, sql) in crate::schema::MIGRATIONS.iter().take(11) {
        conn.execute_batch(sql).unwrap();
        conn.execute(
            r#"INSERT INTO "schemaMigration" ("identifier") VALUES (?)"#,
            [identifier],
        )
        .unwrap();
    }
    let playlist_stamps = format!(r#"{{"name":5,"{SOURCE_PLAYLIST_ID}":6}}"#);
    let flag_stamps = format!(r#"{{"notInterested":7,"{TRACK_ID}":7}}"#);
    conn.execute_batch(
        r#"
        INSERT INTO "track" VALUES ('t1', 'k1', NULL, 'Opening', 'Band', 'First', NULL,
            200000, 2001, '["Rock"]', 9, 'al1');
        INSERT INTO "playlistItem" VALUES ('i1', 'p1', 't1', 'k1', 'V', 2, 0, 'mac', NULL);
        INSERT INTO "like" VALUES ('l1', 't1', 'k1', 1, 3, 0, 'mac');
        INSERT INTO "playEvent" VALUES ('e1', 't1', 'k1', 4, 5, 200000, 1, 0, 'album',
            'mac', NULL);
        "#,
    )
    .unwrap();
    conn.execute(
        r#"INSERT INTO "playlist" VALUES ('p1', 'Imported', NULL, NULL, 0, NULL, 'a0', 6, 0,
            'mac', ?, 'src-9', NULL, NULL, NULL)"#,
        [&playlist_stamps],
    )
    .unwrap();
    conn.execute(
        r#"INSERT INTO "trackFlags" VALUES ('f1', 't1', 'k1', 1, 0, 7, 0, 'mac', ?)"#,
        [&flag_stamps],
    )
    .unwrap();
}

fn index_names(store: &Store, table: &str) -> Vec<String> {
    store
        .read(|conn| {
            let mut statement = conn.prepare(
                "SELECT name FROM sqlite_master WHERE type = 'index' AND tbl_name = ? \
                 AND name NOT LIKE 'sqlite_%' ORDER BY name",
            )?;
            statement
                .query_map([table], |row| row.get(0))?
                .collect::<rusqlite::Result<Vec<String>>>()
        })
        .unwrap()
}

fn assert_rows_kept(store: &Store) {
    let track: TrackRef = fetch(store, "t1").unwrap();
    assert_eq!(
        (track.track_id.as_str(), track.album_id.as_deref()),
        ("t1", Some("al1"))
    );
    let item: PlaylistItem = fetch(store, "i1").unwrap();
    assert_eq!(
        (item.track_id.as_str(), item.position.as_str()),
        ("t1", "V")
    );
    let like: Like = fetch(store, "l1").unwrap();
    assert_eq!((like.track_id.as_str(), like.liked), ("t1", true));
    let event: PlayEvent = fetch(store, "e1").unwrap();
    assert_eq!((event.track_id.as_str(), event.ms_played), ("t1", 200_000));
    assert_eq!(store.play_count("t1").unwrap(), 1);

    let playlist: Playlist = fetch(store, "p1").unwrap();
    assert_eq!(playlist.source_playlist_id.as_deref(), Some("src-9"));
    assert_eq!(
        playlist.field_updated_at,
        Some(FieldStamps::from_pairs([
            ("name", 5),
            ("sourcePlaylistId", 6)
        ]))
    );
    let flags: TrackFlags = fetch(store, "f1").unwrap();
    assert_eq!(
        (flags.track_id.as_str(), flags.not_interested),
        ("t1", true)
    );
    assert_eq!(
        flags.field_updated_at,
        Some(FieldStamps::from_pairs([
            ("notInterested", 7),
            ("trackId", 7)
        ]))
    );
    assert_eq!(all::<TrackFlags>(store).len(), 1);
}

#[test]
fn a_database_from_before_the_rename_keeps_its_rows_under_the_new_names() {
    let path = std::env::temp_dir().join(format!("aoide-v11-{}.sqlite", crate::new_id()));
    build_before_v12(&path);
    let store = Store::open(&path, "desk").unwrap();

    assert_rows_kept(&store);
    assert_eq!(
        index_names(&store, "playEvent"),
        ["playEvent_on_startedAt", "playEvent_on_trackId"]
    );
    assert_eq!(index_names(&store, "playlist").len(), 2);

    // What a migrated row pushes uses the new name, among its field stamps too.
    let mut flags: TrackFlags = fetch(&store, "f1").unwrap();
    flags.dont_count = true;
    store.record(flags, false, 8).unwrap();
    let pushed = pending(&store).pop().unwrap().payload;
    assert!(pushed.contains(r#""trackId":"t1""#), "{pushed}");
    assert!(pushed.contains(r#""trackId":7"#), "{pushed}");
    assert!(!pushed.contains(TRACK_ID), "{pushed}");

    drop(store);
    let reopened = Store::open(&path, "desk").unwrap();
    assert_eq!(fetch::<Like>(&reopened, "l1").unwrap().track_id, "t1");
    drop(reopened);
    for suffix in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
    }
}
