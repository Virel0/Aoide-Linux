//! The two payload keys the server still spells with the previous server's name.
//!
//! The rows call them `trackId` and `sourcePlaylistId`. Melete stores and serves the
//! old spellings, [`TRACK_ID`] and [`SOURCE_PLAYLIST_ID`], until a release of it
//! rewrites them. Until then a pulled payload is read under either spelling, and a
//! pushed one is written under the old one, byte for byte as before, so merges and the
//! server's checks see no change. The keys of `fieldUpdatedAt` are field names and
//! travel the same way.
//!
//! This is the only place the old spellings live. Once Melete serves the new names,
//! the next step drops [`to_wire`] from [`crate::json`] and deletes this module.

use serde_json::{Map, Value};

/// The track id's key in a payload as Melete stores it today.
pub const TRACK_ID: &str = "jellyfinId";
/// An imported playlist's source key in a payload as Melete stores it today.
pub const SOURCE_PLAYLIST_ID: &str = "sourceJellyfinId";

/// Each key as the rows spell it, then as the wire spells it today.
const RENAMED: [(&str, &str); 2] = [
    ("trackId", TRACK_ID),
    ("sourcePlaylistId", SOURCE_PLAYLIST_ID),
];

/// The object of per-field change times, keyed by field name.
const FIELD_STAMPS: &str = "fieldUpdatedAt";

/// A payload as this build pushes it: the new keys back under their old spellings.
pub(crate) fn to_wire(payload: &mut Value) {
    rename(payload, RENAMED);
}

/// A pulled payload under the rows' names, whichever spelling it came in. When a
/// payload carries both, the new one is kept.
pub(crate) fn from_wire(payload: &mut Value) {
    rename(payload, RENAMED.map(|(new, old)| (old, new)));
}

/// Moves each `(from, to)` key, at the top level and among the field stamps.
fn rename(payload: &mut Value, pairs: [(&str, &str); 2]) {
    let Value::Object(fields) = payload else {
        return;
    };
    rename_keys(fields, pairs);
    if let Some(Value::Object(stamps)) = fields.get_mut(FIELD_STAMPS) {
        rename_keys(stamps, pairs);
    }
}

fn rename_keys(map: &mut Map<String, Value>, pairs: [(&str, &str); 2]) {
    for (from, to) in pairs {
        if let Some(value) = map.remove(from) {
            map.entry(to).or_insert(value);
        }
    }
}

#[cfg(test)]
mod tests;
