use sim_track::{load_track, Track};
use sim_vehicle::VehicleParams;
use std::path::{Path, PathBuf};

pub struct BakeInput {
    pub id: String,
    pub track_path: PathBuf,
    pub specs: Vec<VehicleParams>,
}

impl BakeInput {
    pub fn from_env() -> Self {
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let id = std::env::var("BAKE_TRACK_ID").unwrap_or_else(|_| "aoyama_ring".into());
        assert!(
            id.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
                && id
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'),
            "BAKE_TRACK_ID must be a lowercase circuit ID"
        );
        let track_path = assets.join("tracks").join(format!("{id}.track.json"));
        let files = std::env::var("BAKE_SPEC_FILES").ok();
        let all: Vec<_> = match files {
            None => (0..sim_core::variants::VARIANT_COUNT)
                .map(sim_core::variants::variant_params)
                .collect(),
            Some(files) => files
                .split(',')
                .map(|name| {
                    assert!(
                        name.ends_with(".spec.json")
                            && name.bytes().all(|b| b.is_ascii_lowercase()
                                || b.is_ascii_digit()
                                || b"_.-".contains(&b))
                            && !name.contains(".."),
                        "expected a filename in assets/vehicles, got {name:?}"
                    );
                    let source = std::fs::read_to_string(assets.join("vehicles").join(name))
                        .unwrap_or_else(|error| panic!("read {name}: {error}"));
                    VehicleParams::from_json_str(&source)
                        .unwrap_or_else(|error| panic!("load {name}: {error}"))
                })
                .collect(),
        };
        let indices = std::env::var("BAKE_SPECS").ok().map_or_else(
            || (0..all.len()).collect::<Vec<_>>(),
            |list| {
                list.split(',')
                    .map(|index| index.parse::<usize>().expect("spec index"))
                    .collect()
            },
        );
        let specs = indices
            .into_iter()
            .map(|index| all[index].clone())
            .collect();
        Self {
            id,
            track_path,
            specs,
        }
    }

    pub fn track(&self) -> Track {
        load_track(&self.track_path)
            .unwrap_or_else(|error| panic!("load {}: {error}", self.track_path.display()))
    }

    pub fn export(&self, name: &str, value: &str) {
        println!("{value}");
        if std::env::var("BAKE_WRITE").as_deref() != Ok("1") {
            return;
        }
        use std::io::Write;
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dir = root
            .canonicalize()
            .expect("workspace root")
            .join("target")
            .join("circuit-bakes");
        std::fs::create_dir_all(&dir).expect("create bake output directory");
        let source = dir.join(format!("{name}_{}.rs", self.id));
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&source)
            .unwrap_or_else(|error| panic!("{}: {error}", source.display()));
        file.write_all(value.as_bytes()).expect("write bake output");
        println!("wrote {}", source.display());
    }
}
