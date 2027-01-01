use sim_core::{spec_hash, track_hash, LocalOffsets, RacingLine};
use sim_track::{course_rules::geometry_fingerprint, io::track_from_json_str};
use sim_track::{load_track, Track};
use sim_vehicle::VehicleParams;
use std::path::{Path, PathBuf};

pub struct BakeInput {
    pub id: String,
    pub track_path: PathBuf,
    pub specs: Vec<VehicleParams>,
    run_id: Option<String>,
    geometry_header: Option<String>,
}

pub struct LineCandidate {
    pub offsets: Vec<f64>,
    pub local: Vec<(f64, f64, Vec<f64>)>,
}

impl LineCandidate {
    pub fn line(&self, track: &Track, spec: &VehicleParams) -> RacingLine {
        let locals: Vec<_> = self
            .local
            .iter()
            .map(|(start, step, knots)| LocalOffsets {
                start: *start,
                step: *step,
                knots,
            })
            .collect();
        RacingLine::with_offsets(
            track,
            spec,
            RacingLine::DEFAULT_STEP_M,
            &self.offsets,
            &locals,
        )
    }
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
        let run_id = std::env::var("BAKE_RUN_ID").ok();
        let geometry_header = run_id.as_ref().map(|run_id| {
            assert!(
                run_id
                    .as_bytes()
                    .first()
                    .is_some_and(u8::is_ascii_lowercase)
                    && run_id.bytes().all(|b| {
                        b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-".contains(&b)
                    }),
                "BAKE_RUN_ID must be a lowercase directory name"
            );
            let geometry = std::fs::read_to_string(&track_path).expect("read circuit geometry");
            format!("// Circuit geometry: {}", geometry_fingerprint(&geometry))
        });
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
            run_id,
            geometry_header,
        }
    }

    pub fn track(&self) -> Track {
        let mut track = self.plain_track();
        sim_core::attach_course_values(&mut track);
        track
    }

    fn plain_track(&self) -> Track {
        if let Some(header) = &self.geometry_header {
            let geometry =
                std::fs::read_to_string(&self.track_path).expect("read circuit geometry");
            assert_eq!(
                *header,
                format!("// Circuit geometry: {}", geometry_fingerprint(&geometry)),
                "circuit geometry changed during the bake"
            );
            let definition = track_from_json_str(&geometry).expect("load circuit geometry");
            return Track::build(&definition).expect("build circuit geometry");
        }
        load_track(&self.track_path)
            .unwrap_or_else(|error| panic!("load {}: {error}", self.track_path.display()))
    }

    fn output_path(&self, name: &str) -> PathBuf {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/circuit-bakes");
        let dir = match &self.run_id {
            Some(id) => dir.join(id),
            None => dir,
        };
        dir.join(format!("{name}_{}.rs", self.id))
    }

    pub fn candidate(&self, name: &str, track: &Track, spec: &VehicleParams) -> LineCandidate {
        let path = self.output_path(name);
        let source = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        if let Some(header) = &self.geometry_header {
            assert_eq!(
                source.lines().next(),
                Some(header.as_str()),
                "{} was not generated with the current circuit geometry",
                path.display()
            );
        }
        let want_track = format!("track: {:#018x},", track_hash(track));
        let want_spec = format!("spec: {:#018x},", spec_hash(spec));
        let mut rows = source.split("    BakedLine {").skip(1).filter(|row| {
            row.lines().any(|line| line.trim() == want_track)
                && row.lines().any(|line| line.trim() == want_spec)
        });
        let row = rows
            .next()
            .unwrap_or_else(|| panic!("{} has no candidate for {}", path.display(), spec.name));
        assert!(
            rows.next().is_none(),
            "duplicate candidate in {}",
            path.display()
        );
        let field = |name: &str| {
            row.lines()
                .find_map(|line| line.trim().strip_prefix(name))
                .expect("generated candidate field")
                .strip_suffix(',')
                .expect("generated candidate field terminator")
        };
        let knots = |value: &str| {
            value
                .strip_prefix('[')
                .and_then(|value| value.strip_suffix(']'))
                .expect("generated offsets array")
                .split(',')
                .map(|value| value.trim().parse::<f64>().expect("generated offset"))
                .collect::<Vec<_>>()
        };
        let offsets = knots(field("offsets: &"));
        let local = field("local: &");
        let local = if local == "[]" {
            Vec::new()
        } else {
            local
                .strip_prefix("[(")
                .and_then(|value| value.strip_suffix(")]"))
                .expect("generated local offsets array")
                .split("), (")
                .map(|zone| {
                    let (position, values) = zone.split_once(", &").expect("generated local knots");
                    let (start, step) = position.split_once(", ").expect("generated local range");
                    (
                        start.parse::<f64>().expect("generated local start"),
                        step.parse::<f64>().expect("generated local step"),
                        knots(values),
                    )
                })
                .collect()
        };
        LineCandidate { offsets, local }
    }

    pub fn export(&self, name: &str, value: &str) {
        println!("{value}");
        if std::env::var("BAKE_WRITE").as_deref() != Ok("1") {
            return;
        }
        use std::io::Write;
        let source = self.output_path(name);
        std::fs::create_dir_all(source.parent().unwrap()).expect("create bake output directory");
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&source)
            .unwrap_or_else(|error| panic!("{}: {error}", source.display()));
        if let Some(header) = &self.geometry_header {
            writeln!(file, "{header}").expect("write circuit geometry fingerprint");
        }
        file.write_all(value.as_bytes()).expect("write bake output");
        println!("wrote {}", source.display());
    }
}
