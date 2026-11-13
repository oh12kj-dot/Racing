//! Confirmed-lap provenance through the ordinary RaceTiming update path.
use sim_math::DetMath;
use sim_math::Vec3;
use sim_race::{BlueFlagAuthority, BlueFlagCar, BlueFlagConfig, RaceTiming};
use sim_track::{CrossSection, Track, TrackDefinition};

fn track(sf: f64) -> Track {
    let n = 24;
    Track::build(&TrackDefinition {
        name: "blue flag provenance circle".into(),
        centerline: (0..n)
            .map(|i| {
                let a = std::f64::consts::TAU * i as f64 / n as f64;
                Vec3::new(160.0 * a.dcos(), 0.0, 160.0 * a.dsin())
            })
            .collect(),
        sections: vec![CrossSection::default(); n],
        closed: true,
        sector_splits: vec![1.0 / 3.0, 2.0 / 3.0],
        start_finish: sf,
    })
    .unwrap()
}

#[test]
fn race_timing_outlap_lapping_reverse_and_replay() {
    for sf in [0.0, 0.3] {
        let track = track(sf);
        let length = track.length();
        let config = BlueFlagConfig {
            approach_m: 30.0,
            retention_m: 50.0,
            release_clearance_m: 10.0,
            max_progress_m: 5.0,
        };
        let mut timing = RaceTiming::new(&track, 2);
        let mut a = BlueFlagAuthority::new(&track, 2, config).unwrap();
        let mut replay = BlueFlagAuthority::new(&track, 2, config).unwrap();
        let start = track.start_finish_s();
        // Initializing exactly on S/F starts this timer even at zero laps.
        let stationary = start;
        let mut tick = 0;
        let mut completed = false;
        let mut issued = false;
        let mut max_laps = 0;
        let steps = ((2.0 * length + 12.0) / 2.0).ceil() as usize;
        let mut last_s = 0.0;
        let mut feed = |tick, s, eligible: bool| {
            let positions = [s, stationary];
            for (i, &s) in positions.iter().enumerate() {
                timing.update(i, &track, s, tick, 5.0);
            }
            let cars: Vec<_> = positions
                .iter()
                .enumerate()
                .map(|(i, &s)| BlueFlagCar {
                    confirmed_laps: timing.timer(i).laps_completed(),
                    timing_started: timing.timer(i).has_started(),
                    s,
                    eligible,
                })
                .collect();
            let flags = a.update(tick, &cars).unwrap().to_vec();
            assert_eq!(replay.update(tick, &cars).unwrap(), flags);
            (timing.timer(0).laps_completed(), flags[1])
        };
        let mut prior = None;
        for step in 0..=steps {
            let s = track.wrap_s(start - 2.0 + step as f64 * 2.0);
            last_s = s;
            let (laps, flag) = feed(tick, s, true);
            if step == 1 {
                assert_eq!(laps, 0, "initial outlap crossing is not a confirmed lap");
            }
            max_laps = max_laps.max(laps);
            issued |= flag.is_some();
            if prior.is_some() && flag.is_none() {
                completed = true;
            }
            prior = flag;
            tick += 1;
        }
        assert!(max_laps >= 2 && issued && completed);
        for offset in [
            -2.0, -4.0, -6.0, -8.0, -10.0, -12.0, -14.0, -16.0, -14.0, -12.0, -10.0, -8.0, -6.0,
            -4.0, -2.0, 0.0,
        ] {
            let (laps, flag) = feed(tick, track.wrap_s(last_s + offset), true);
            assert_eq!(laps, max_laps);
            assert_eq!(flag, None, "completed encounter must not be reissued");
            tick += 1;
        }
    }
}

#[test]
fn ordinary_initial_outlap_across_sf_is_not_lapping() {
    let track = track(0.3);
    let sf = track.start_finish_s();
    let mut timing = RaceTiming::new(&track, 2);
    let mut a = BlueFlagAuthority::new(
        &track,
        2,
        BlueFlagConfig {
            approach_m: 30.0,
            retention_m: 50.0,
            release_clearance_m: 10.0,
            max_progress_m: 5.0,
        },
    )
    .unwrap();
    for tick in 0..=10 {
        let positions = [
            track.wrap_s(sf - 20.0 + tick as f64 * 2.0),
            track.wrap_s(sf - 10.0 + tick as f64 * 2.0),
        ];
        for (i, &s) in positions.iter().enumerate() {
            timing.update(i, &track, s, tick, 5.0);
        }
        let cars: Vec<_> = positions
            .iter()
            .enumerate()
            .map(|(i, &s)| BlueFlagCar {
                confirmed_laps: timing.timer(i).laps_completed(),
                timing_started: timing.timer(i).has_started(),
                s,
                eligible: true,
            })
            .collect();
        assert_eq!(cars[0].confirmed_laps, 0);
        assert_eq!(cars[1].confirmed_laps, 0);
        assert!(
            a.update(tick, &cars).unwrap().iter().all(Option::is_none),
            "ordinary same-lap outlap at tick {tick}"
        );
    }
}
