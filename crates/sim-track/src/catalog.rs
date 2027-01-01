//! Catalog and separately versioned rules for bundled circuits.

use serde::Deserialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// The catalog ID used by setups that predate circuit selection.
pub const DEFAULT_TRACK_ID: &str = "aoyama_ring";

/// A validated catalog of circuits.
#[derive(Debug)]
pub struct TrackCatalog {
    tracks: Vec<TrackEntry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CatalogWire {
    schema_version: u32,
    tracks: Vec<EntryWire>,
}

/// Display and availability metadata for a single circuit.
#[derive(Debug)]
pub struct TrackEntry {
    id: String,
    name: String,
    kind: TrackKind,
    available: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EntryWire {
    id: String,
    name: String,
    kind: TrackKind,
    available: bool,
}

/// The character of a circuit, used for presentation.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TrackKind {
    /// Legacy road course.
    RoadCourse,
    /// Long straights and fast turns.
    HighSpeed,
    /// Close sequences of turns.
    Technical,
    /// Street course with local walls.
    Street,
    /// Significant elevation changes.
    Elevation,
}

fn valid_id(id: &str) -> bool {
    let Some(first) = id.as_bytes().first() else {
        return false;
    };
    let reserved = matches!(id, "con" | "prn" | "aux" | "nul")
        || (id.len() == 4
            && (id.starts_with("com") || id.starts_with("lpt"))
            && matches!(id.as_bytes()[3], b'0'..=b'9'));
    first.is_ascii_lowercase()
        && !reserved
        && !id.ends_with('_')
        && !id.contains("__")
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

impl TrackCatalog {
    /// Parse the catalog, rejecting ambiguous IDs and a missing legacy default.
    pub fn from_json(json: &str) -> Result<Self, String> {
        let wire: CatalogWire = serde_json::from_str(json).map_err(|error| error.to_string())?;
        if wire.schema_version != 1 {
            return Err(format!(
                "unsupported track catalog version {}",
                wire.schema_version
            ));
        }
        let mut ids = HashSet::new();
        for entry in &wire.tracks {
            if !valid_id(&entry.id) || entry.name.trim().is_empty() || !ids.insert(&entry.id) {
                return Err(format!("invalid or repeated track entry {:?}", entry.id));
            }
        }
        let catalog = Self {
            tracks: wire
                .tracks
                .into_iter()
                .map(|entry| TrackEntry {
                    id: entry.id,
                    name: entry.name,
                    kind: entry.kind,
                    available: entry.available,
                })
                .collect(),
        };
        catalog.select(DEFAULT_TRACK_ID)?;
        Ok(catalog)
    }

    /// Use the same validated catalog for bundled file discovery and tests.
    pub fn bundled() -> Result<Self, String> {
        Self::from_json(include_str!("../../../assets/tracks/tracks.json"))
    }

    /// Find a selected circuit. Unknown and unpublished courses yield an error.
    pub fn select(&self, id: &str) -> Result<&TrackEntry, String> {
        self.tracks
            .iter()
            .find(|entry| entry.id == id && entry.available)
            .ok_or_else(|| format!("track {id:?} is unavailable"))
    }
}

/// The six sidecar files in a selected track bundle.
#[derive(Clone, Copy, Debug)]
pub enum TrackFileKind {
    /// Physics geometry.
    Geometry,
    /// Pit lane geometry.
    Pit,
    /// Venue surfaces and walls.
    Venue,
    /// Precomputed geometry frames.
    Frames,
    /// Trackside camera placements.
    Cameras,
    /// Rules and calibration.
    Rules,
}

impl TrackEntry {
    /// The catalog key.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The user-facing name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The character used in setup and broadcast.
    pub fn kind(&self) -> TrackKind {
        self.kind
    }

    /// Resolve a sidecar beneath the track assets directory from a validated ID.
    pub fn file(&self, track_dir: &Path, kind: TrackFileKind) -> PathBuf {
        let extension = match kind {
            TrackFileKind::Geometry => "track",
            TrackFileKind::Pit => "pit",
            TrackFileKind::Venue => "venue",
            TrackFileKind::Frames => "frames",
            TrackFileKind::Cameras => "cameras",
            TrackFileKind::Rules => "rules",
        };
        track_dir.join(format!("{}.{extension}.json", self.id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_catalog_selects_the_legacy_circuit() {
        let catalog = TrackCatalog::bundled().unwrap();
        let entry = catalog.select(DEFAULT_TRACK_ID).unwrap();
        assert_eq!(entry.name(), "Aoyama Ring");
        assert_eq!(entry.kind(), TrackKind::RoadCourse);
        assert_eq!(
            entry.file(Path::new("tracks"), TrackFileKind::Pit),
            Path::new("tracks").join("aoyama_ring.pit.json")
        );
        // Every listed circuit is published and brings all six files.
        let tracks = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/tracks");
        for entry in &catalog.tracks {
            assert!(catalog.select(entry.id()).is_ok());
            for kind in [
                TrackFileKind::Geometry,
                TrackFileKind::Pit,
                TrackFileKind::Venue,
                TrackFileKind::Frames,
                TrackFileKind::Cameras,
                TrackFileKind::Rules,
            ] {
                assert!(entry.file(&tracks, kind).is_file(), "{}", entry.id());
            }
        }
        // The drawn walls (frames) are the walls the cars hit (venue).
        let read = |entry: &TrackEntry, kind| -> serde_json::Value {
            serde_json::from_str(&std::fs::read_to_string(entry.file(&tracks, kind)).unwrap())
                .unwrap()
        };
        for entry in &catalog.tracks {
            let ids = |value: &serde_json::Value, key: &str| -> Vec<String> {
                let list = value[key].as_array().cloned().unwrap_or_default();
                list.iter().map(|wall| wall["id"].to_string()).collect()
            };
            let venue = ids(&read(entry, TrackFileKind::Venue), "barriers");
            let frames = ids(&read(entry, TrackFileKind::Frames), "venue_barriers");
            assert_eq!(venue, frames, "{}", entry.id());
        }
        assert_eq!(catalog.tracks.len(), 5);
        assert!(catalog.select("no_such_circuit").is_err());
    }

    #[test]
    fn rejects_duplicate_and_path_like_ids() {
        let baseline = include_str!("../../../assets/tracks/tracks.json");
        let entry = r#"{"id":"aoyama_ring","name":"Duplicate","kind":"street","available":true}"#;
        let index = baseline.rfind(']').unwrap();
        for id in ["aoyama_ring", "../outside", "con", "lpt1"] {
            let extra = entry.replace("aoyama_ring", id);
            let catalog = format!("{},{}{}", &baseline[..index], extra, &baseline[index..]);
            assert!(TrackCatalog::from_json(&catalog).is_err());
        }
    }
}
