#![cfg(feature = "snapshot-file-tools")]
// One actual G5C seed 42 baseline. Select observed events, not fabricated ticks.
use sim_session::snapshot_file::{load_snapshot_file, save_snapshot_file, SnapshotIdentity};
use sim_session::{IncidentKind, Pb2Config, RaceSession, StrategyArm, ViewPhase};
use std::path::PathBuf;

fn build() -> RaceSession {
    let mut c = Pb2Config::app_gt3(true, 5).with_desktop_pits();
    c.racecraft_v2 = true;
    c.incident_log = true;
    c.stewards = true;
    let mut race = RaceSession::new_with_config(
        include_str!("../../../assets/tracks/aoyama_ring.track.json"),
        include_str!("../../../assets/vehicles/gt_proto_a.spec.json"),
        include_str!("../../../assets/tracks/aoyama_ring.pit.json"),
        42,
        StrategyArm::All,
        &c,
    )
    .unwrap();
    race.configure_venue_walls(include_str!(
        "../../../assets/tracks/aoyama_ring.venue.json"
    ))
    .unwrap();
    assert!(race.configure_contact_consequence(true));
    race.set_racecraft_parts(u32::MAX);
    race
}
fn exact(a: &RaceSession, b: &RaceSession) {
    let (mut x, mut y) = (Vec::new(), Vec::new());
    a.write_continuation(&mut x).unwrap();
    b.write_continuation(&mut y).unwrap();
    assert!(x == y, "full bytes differ at tick {}", a.sim_tick());
    assert_eq!(
        a.snapshot_observation_digest(),
        b.snapshot_observation_digest()
    );
    assert_eq!(a.incident_views(), b.incident_views());
    assert_eq!(a.incidents(), b.incidents());
    assert_eq!(a.rulings(), b.rulings());
    assert_eq!(a.penalties(), b.penalties());
    assert_eq!(
        a.pending_investigation_count(),
        b.pending_investigation_count()
    );
    assert_eq!(a.official_classification(), b.official_classification());
    assert!(b
        .incident_views()
        .iter()
        .all(|v| v.observed_tick < b.sim_tick()));
}
fn witness(a: &mut RaceSession, expected: &RaceSession, label: &str, id: u64) {
    let dir =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/incident-snapshot-20261228");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{label}.racesnap"));
    let identity = SnapshotIdentity::from_race("G5C-stewards", expected).unwrap();
    let state = a.save_state().unwrap();
    save_snapshot_file(&path, &state, identity.clone()).unwrap();
    let (restored, info, diff) = load_snapshot_file(&path, &identity, false).unwrap();
    assert!(diff.is_empty() && !info.carry_over);
    let mut b = RaceSession::resume(&expected.resume_inputs().unwrap(), &restored).unwrap();
    println!("scene={label} contact_id={id} tick={} bytes={} pending={} rulings={} penalties={} official={:?}",
        a.sim_tick(),std::fs::metadata(&path).unwrap().len(),a.pending_investigation_count(),
        a.rulings().len(),a.penalties().len(),a.official_status());
    for offset in 0..=4 {
        exact(a, &b);
        if offset < 4 {
            a.try_step_with_contact_observation(1).unwrap();
            b.try_step_with_contact_observation(1).unwrap();
        }
    }
}
#[test]
fn incident_snapshot_actual_contact_phases() {
    let mut race = build();
    let expected = build();
    let mut phase = 0;
    let mut id = 0;
    while race.sim_tick() < 6500 && phase < 3 {
        race.try_step_with_contact_observation(1).unwrap();
        match phase {
            0 => {
                if let Some(v) = race.incident_views().iter().find(|v| {
                    v.event.kind == IncidentKind::Contact && v.phase == ViewPhase::Threshold
                }) {
                    id = v.event.id;
                    assert!(race.pending_investigation_count() > 0);
                    assert!(!race.rulings().iter().any(|r| r.incident_id == id));
                    witness(&mut race, &expected, "threshold_pending", id);
                    phase = 1;
                }
            }
            1 => {
                let closed = race
                    .incident_views()
                    .iter()
                    .any(|v| v.event.id == id && v.phase == ViewPhase::Closed);
                let complete = race
                    .incident_views()
                    .iter()
                    .any(|v| v.event.id == id && v.phase == ViewPhase::Complete);
                if closed && !complete {
                    assert!(!race.rulings().iter().any(|r| r.incident_id == id));
                    witness(&mut race, &expected, "closed_pending", id);
                    phase = 2;
                }
            }
            2 => {
                if race.rulings().iter().any(|r| r.incident_id == id) {
                    witness(&mut race, &expected, "ruling_observed", id);
                    phase = 3;
                }
            }
            _ => unreachable!(),
        }
    }
    assert_eq!(
        phase,
        3,
        "actual scene not observed in bounded baseline, id={id}, tick={}",
        race.sim_tick()
    );
}
