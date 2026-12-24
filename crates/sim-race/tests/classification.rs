//! TASK-3-6 受け入れテスト（T-RACE-02・T-RACE-03・T-RACE-05・同着の安定ソート）。
//!
//! トラックは `lap_timer.rs` と同じ合成円周トラックを使う（アセット非依存）。

use sim_math::DetMath;
use sim_math::Vec3;
use sim_race::{CarInput, Classification, GapTime, RaceTiming};
use sim_track::{detect_lap_crossing, CrossSection, LapCrossing, Track, TrackDefinition};

const MAX_DS: f64 = 5.0;

/// 半径 `radius` の平坦な閉円周トラック。セクターは弧長で 3 等分。
fn circle_track(radius: f64) -> Track {
    const N: usize = 24;
    let centerline: Vec<Vec3> = (0..N)
        .map(|i| {
            let a = std::f64::consts::TAU * i as f64 / N as f64;
            Vec3::new(radius * a.dcos(), 0.0, radius * a.dsin())
        })
        .collect();
    let sections = vec![CrossSection::default(); N];
    let def = TrackDefinition {
        name: "synthetic classification circle".to_string(),
        centerline,
        sections,
        closed: true,
        sector_splits: vec![1.0 / 3.0, 2.0 / 3.0],
        start_finish: 0.0,
    };
    Track::build(&def).expect("synthetic circle builds")
}

/// `(laps, s)` の辞書順（降順）で直接計算した期待順位（スポーン順で安定）。
fn expected_order(cars: &[CarInput]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..cars.len()).filter(|&i| !cars[i].retired).collect();
    order.sort_by(|&a, &b| {
        cars[b]
            .laps
            .cmp(&cars[a].laps)
            .then_with(|| cars[b].s.partial_cmp(&cars[a].s).unwrap())
    });
    order
}

/// T-RACE-02: 順位が常に `(laps, s)` の辞書順と一致する（全 tick でアサート）。
/// ランダムでない決定的な位置列で、周回もラップも入り乱れさせる。
#[test]
fn t_race_02_standings_match_dictionary_order_every_tick() {
    let track = circle_track(50.0);
    let length = track.length();
    let car_count = 5;
    let sim_dt = 0.1;
    let mut timing = RaceTiming::new(&track, car_count);
    let mut classification =
        Classification::new(length, track.start_finish_s(), car_count, 1_000_000);

    // 車ごとに異なる速度・初期位置（周回・順位が tick ごとに入れ替わるように）。
    let speeds = [12.0, 15.0, 9.0, 15.0, 11.0];
    let mut s = [0.0_f64; 5];
    let mut laps = [0u32; 5];

    for tick in 0..3000u64 {
        for i in 0..car_count {
            s[i] = track.wrap_s(s[i] + speeds[i] * sim_dt);
            if let Some(lap) = timing.update(i, &track, s[i], tick, MAX_DS) {
                laps[i] = lap.lap;
            }
        }
        let cars: Vec<CarInput> = (0..car_count)
            .map(|i| CarInput {
                laps: laps[i],
                s: s[i],
                retired: false,
            })
            .collect();
        let entries = classification.update(tick, sim_dt, &cars, &timing);

        let expected = expected_order(&cars);
        let actual: Vec<usize> = entries.iter().map(|e| e.car).collect();
        assert_eq!(
            actual, expected,
            "tick {tick}: standings must match (laps, s) dictionary order"
        );
        // 順位は 1 始まりの連番。
        for (pos, e) in entries.iter().enumerate() {
            assert_eq!(e.position, pos + 1);
        }
    }
}

/// 同着（同一 `laps`・同一 `s`）はスポーン順（添字順）を保つ（安定ソート）。
#[test]
fn t_race_02_ties_keep_spawn_order() {
    let track = circle_track(50.0);
    let length = track.length();
    let car_count = 3;
    let timing = RaceTiming::new(&track, car_count);
    let mut classification = Classification::new(length, track.start_finish_s(), car_count, 1000);

    let cars = vec![
        CarInput {
            laps: 2,
            s: 10.0,
            retired: false,
        },
        CarInput {
            laps: 2,
            s: 10.0,
            retired: false,
        },
        CarInput {
            laps: 2,
            s: 10.0,
            retired: false,
        },
    ];
    let entries = classification.update(0, 0.1, &cars, &timing);
    let order: Vec<usize> = entries.iter().map(|e| e.car).collect();
    assert_eq!(order, vec![0, 1, 2], "exact ties must preserve spawn order");
}

/// リタイア車は順位・Gap から除外される（順位は詰めて振り直す）。
#[test]
fn t_race_09_retired_car_excluded_from_classification() {
    let track = circle_track(50.0);
    let length = track.length();
    let car_count = 3;
    let timing = RaceTiming::new(&track, car_count);
    let mut classification = Classification::new(length, track.start_finish_s(), car_count, 1000);

    let cars = vec![
        CarInput {
            laps: 1,
            s: 30.0,
            retired: false,
        },
        CarInput {
            laps: 1,
            s: 50.0,
            retired: true,
        },
        CarInput {
            laps: 1,
            s: 10.0,
            retired: false,
        },
    ];
    let entries = classification.update(0, 0.1, &cars, &timing);
    assert_eq!(entries.len(), 2, "retired car must be excluded entirely");
    let order: Vec<usize> = entries.iter().map(|e| e.car).collect();
    assert_eq!(order, vec![0, 2]);
    assert_eq!(entries[0].position, 1);
    assert_eq!(entries[1].position, 2);
}

/// T-RACE-03: 単調に離れる車列で Gap が単調非減少・負値ゼロ。
#[test]
fn t_race_03_gap_monotonic_and_never_negative() {
    let track = circle_track(2000.0); // 十分大きく、テスト中は誰も 1 周しない
    let length = track.length();
    let car_count = 2;
    let sim_dt = 0.1;
    let mut timing = RaceTiming::new(&track, car_count);
    let mut classification =
        Classification::new(length, track.start_finish_s(), car_count, 1_000_000);

    let v_leader = 40.0_f64;
    let v_follower = 35.0_f64;
    let mut s = [0.0_f64; 2];

    // 発進直後は follower の現在位置が leader の記録済み履歴より手前
    // （leader がまだそこまで来ていた記録がない）ため `gap == None` になり得る
    // （Architect 監査 B2: これを `Seconds(0.0)` にすり替えない）。以降は
    // 解決できたサンプル同士でのみ非負・単調性を確認する。
    let mut prev_gap: Option<f64> = None;
    let mut saw_positive_gap = false;
    let mut saw_none_at_start = false;
    for tick in 0..2000u64 {
        s[0] = track.wrap_s(s[0] + v_leader * sim_dt);
        s[1] = track.wrap_s(s[1] + v_follower * sim_dt);
        for (i, &s_i) in s.iter().enumerate() {
            timing.update(i, &track, s_i, tick, MAX_DS);
        }
        let cars = vec![
            CarInput {
                laps: 0,
                s: s[0],
                retired: false,
            },
            CarInput {
                laps: 0,
                s: s[1],
                retired: false,
            },
        ];
        let entries = classification.update(tick, sim_dt, &cars, &timing);
        assert_eq!(entries[0].car, 0, "faster car must lead");
        assert_eq!(entries[1].car, 1);

        let gap = match entries[1].gap {
            Some(GapTime::Seconds(g)) => Some(g),
            None => {
                saw_none_at_start = true;
                None
            }
            other => panic!("expected Seconds or None gap on same lap, got {other:?}"),
        };
        if let Some(g) = gap {
            assert!(g >= 0.0, "tick {tick}: gap must never be negative, got {g}");
            if let Some(prev) = prev_gap {
                assert!(
                    g >= prev - 1e-9,
                    "tick {tick}: gap must be monotonic non-decreasing ({prev} -> {g})"
                );
            }
            if g > 0.0 {
                saw_positive_gap = true;
            }
        }
        prev_gap = gap.or(prev_gap);
    }
    assert!(
        saw_none_at_start,
        "test must exercise the startup window where gap is not yet resolvable"
    );
    assert!(
        saw_positive_gap,
        "gap must eventually become positive as the train separates"
    );

    // 解析解と突き合わせる: 等速なら gap(t) = t * (1 - v_follower/v_leader)。
    let t_final = 2000.0 * sim_dt;
    let expected_final = t_final * (1.0 - v_follower / v_leader);
    let final_gap = prev_gap.expect("gap must be resolvable well before the test ends");
    assert!(
        (final_gap - expected_final).abs() < 0.05,
        "final gap {final_gap} should match analytic {expected_final}"
    );
}

/// 周回差がある場合は秒に混ぜず `LapsDown` を返す。
#[test]
fn t_race_gap_laps_down_when_lap_count_differs() {
    let track = circle_track(50.0);
    let length = track.length();
    let car_count = 2;
    let timing = RaceTiming::new(&track, car_count);
    let mut classification = Classification::new(length, track.start_finish_s(), car_count, 1000);

    let cars = vec![
        CarInput {
            laps: 3,
            s: 5.0,
            retired: false,
        },
        CarInput {
            laps: 1,
            s: 5.0,
            retired: false,
        },
    ];
    let entries = classification.update(0, 0.1, &cars, &timing);
    assert_eq!(entries[1].car, 1);
    assert_eq!(entries[1].gap, Some(GapTime::LapsDown(2)));
    assert_eq!(entries[1].interval, Some(GapTime::LapsDown(2)));
}

/// 回帰テスト（Architect 監査 B1）: 小周長トラックで 2 台が僅差で何周も走ると、
/// 先行車が S/F を跨いでから後続車が跨ぐまでの間、周回カウンタが 1 だけ
/// 食い違う窓が毎周発生する。この窓でも積算距離の差は 1 周長よりずっと小さい
/// ので、`gap`/`interval` は `LapsDown` に化けず常に `Seconds` であり続けねば
/// ならない（周回カウンタの差だけで `LapsDown` を判定していた旧実装はここで壊れる）。
#[test]
fn t_race_gap_stays_seconds_across_lap_crossings_when_within_one_lap() {
    let track = circle_track(50.0); // 周長 ≈ 314 m: 何周もさせやすい小さいトラック
    let length = track.length();
    let car_count = 2;
    let sim_dt = 0.1;
    let mut timing = RaceTiming::new(&track, car_count);
    let mut classification =
        Classification::new(length, track.start_finish_s(), car_count, 1_000_000);

    // 僅差（0.1 m/s）: 何周もの間ずっと 1 周未満の差を保つ。
    let v_leader = 31.0_f64;
    let v_follower = 30.9_f64;
    let mut s = [0.0_f64; 2];
    let mut laps = [0u32; 2];
    let mut saw_lap_mismatch_window = false;

    for tick in 0..20_000u64 {
        s[0] = track.wrap_s(s[0] + v_leader * sim_dt);
        s[1] = track.wrap_s(s[1] + v_follower * sim_dt);
        for (i, &s_i) in s.iter().enumerate() {
            if let Some(lap) = timing.update(i, &track, s_i, tick, MAX_DS) {
                laps[i] = lap.lap;
            }
        }
        let cars: Vec<CarInput> = (0..car_count)
            .map(|i| CarInput {
                laps: laps[i],
                s: s[i],
                retired: false,
            })
            .collect();
        let entries = classification.update(tick, sim_dt, &cars, &timing);

        if laps[0] != laps[1] {
            saw_lap_mismatch_window = true;
        }
        let leader_first = entries[0].laps > entries[1].laps
            || (entries[0].laps == entries[1].laps && entries[0].s >= entries[1].s);
        assert!(
            leader_first,
            "tick {tick}: ordering must still be dictionary order"
        );

        for e in &entries[1..] {
            match e.gap {
                None | Some(GapTime::Seconds(_)) => {}
                Some(GapTime::LapsDown(n)) => panic!(
                    "tick {tick}: gap wrongly reported as LapsDown({n}) for cars within one lap \
                     of each other (laps[0]={}, laps[1]={})",
                    laps[0], laps[1]
                ),
            }
        }
    }

    assert!(
        saw_lap_mismatch_window,
        "test must actually exercise a tick where lap counters differ"
    );
}

/// T-RACE-05: Fastest Lap / PB が `RaceTiming`（TASK-3-3 の唯一の正）と一致する。
#[test]
fn t_race_05_fastest_lap_and_personal_best_match_timing() {
    let track = circle_track(50.0);
    let length = track.length();
    let car_count = 2;
    let sim_dt = 0.1;
    let mut timing = RaceTiming::new(&track, car_count);
    let mut classification =
        Classification::new(length, track.start_finish_s(), car_count, 1_000_000);

    // car 0 は速く、car 1 は遅い: car 0 が常にファステストラップを更新するはず。
    let speeds = [20.0, 12.0];
    let mut s = [0.0_f64; 2];
    let mut laps = [0u32; 2];
    let mut last_entries = Vec::new();

    for tick in 0..4000u64 {
        for (i, (s_i, speed)) in s.iter_mut().zip(speeds.iter()).enumerate() {
            *s_i = track.wrap_s(*s_i + speed * sim_dt);
            if let Some(lap) = timing.update(i, &track, *s_i, tick, MAX_DS) {
                laps[i] = lap.lap;
            }
        }
        let cars: Vec<CarInput> = (0..car_count)
            .map(|i| CarInput {
                laps: laps[i],
                s: s[i],
                retired: false,
            })
            .collect();
        last_entries = classification.update(tick, sim_dt, &cars, &timing);

        // 突き合わせ: 各エントリの personal_best は timing.timer(car).personal_best() と一致。
        for e in &last_entries {
            assert_eq!(
                e.personal_best.as_ref(),
                timing.timer(e.car).personal_best()
            );
        }
        // ファステストラップの保持者は timing.fastest_lap() の car index と一致。
        let fastest_car = timing.fastest_lap().map(|(car, _)| car);
        for e in &last_entries {
            assert_eq!(e.is_fastest_lap, Some(e.car) == fastest_car);
        }
    }

    assert!(laps[0] >= 3, "car 0 should have completed several laps");
    let fastest_car = timing.fastest_lap().map(|(car, _)| car);
    assert_eq!(
        fastest_car,
        Some(0),
        "the faster car must hold the session fastest lap"
    );
    assert!(last_entries.iter().any(|e| e.car == 0 && e.is_fastest_lap));
}

/// `start_finish_s != 0` でも積算距離（S/F原点）が壊れず、僅差の2台の
/// Gap が `LapsDown` に化けない回帰テスト（監査 A1-1-26）。
#[test]
fn t_race_sf_nonzero_gap_stays_seconds() {
    const N: usize = 24;
    let radius = 50.0;
    let centerline: Vec<Vec3> = (0..N)
        .map(|i| {
            let a = std::f64::consts::TAU * i as f64 / N as f64;
            Vec3::new(radius * a.dcos(), 0.0, radius * a.dsin())
        })
        .collect();
    let def = TrackDefinition {
        name: "synthetic classification circle sf".to_string(),
        centerline,
        sections: vec![CrossSection::default(); N],
        closed: true,
        sector_splits: vec![1.0 / 3.0, 2.0 / 3.0],
        start_finish: 0.4,
    };
    let track = Track::build(&def).expect("synthetic circle builds");
    let length = track.length();
    assert!(track.start_finish_s() > 0.0, "test requires sf != 0");
    let car_count = 2;
    let sim_dt = 0.1;
    let mut timing = RaceTiming::new(&track, car_count);
    let mut classification =
        Classification::new(length, track.start_finish_s(), car_count, 1_000_000);

    let speeds = [31.0, 30.9];
    let mut s = [0.0_f64; 2];
    let mut laps = [0u32; 2];
    let mut saw_mismatch = false;
    let mut saw_origin_between = false;
    for tick in 0..12_000u64 {
        for (i, (s_i, speed)) in s.iter_mut().zip(speeds.iter()).enumerate() {
            let next = track.wrap_s(*s_i + speed * sim_dt);
            // Counted as `World` does: every forward crossing, the first one included.
            if detect_lap_crossing(&track, *s_i, next, MAX_DS) == LapCrossing::Forward {
                laps[i] += 1;
            }
            *s_i = next;
            timing.update(i, &track, next, tick, MAX_DS);
        }
        saw_mismatch |= laps[0] != laps[1];
        // Same lap, the arc origin between the cars: raw `s` would put car 1 first.
        saw_origin_between |= laps[0] == laps[1] && s[0] < s[1];
        let cars: Vec<CarInput> = (0..car_count)
            .map(|i| CarInput {
                laps: laps[i],
                s: s[i],
                retired: false,
            })
            .collect();
        let entries = classification.update(tick, sim_dt, &cars, &timing);
        // Car 0 is faster from the same start, so it leads on every tick: across the arc
        // origin (s wraps, laps do not change) and across the line (laps change, s does not).
        assert_eq!(
            entries.iter().map(|e| e.car).collect::<Vec<_>>(),
            [0, 1],
            "tick {tick}: laps {laps:?} s {s:?}"
        );
        for e in &entries[1..] {
            assert!(
                !matches!(e.gap, Some(GapTime::LapsDown(_))),
                "tick {tick}: gap must stay Seconds with sf != 0, got {:?} (laps {laps:?})",
                e.gap
            );
        }
    }
    assert!(saw_mismatch, "test must exercise differing lap counters");
    assert!(
        saw_origin_between,
        "test must exercise the arc origin between the cars"
    );
}

/// The Gap itself is right with S/F away from the arc origin: two cars at the same speed, 31 m
/// apart, are 1.0 s apart on every resolvable tick, across the origin and across the line.
#[test]
fn t_race_sf_nonzero_gap_is_the_time_gap() {
    let (length, sf) = (400.0, 150.0);
    let track = circle_track(50.0); // only its timing table is read here
    let timing = RaceTiming::new(&track, 2);
    let mut c = Classification::new(length, sf, 2, 1_000_000);
    let (v, dt, spacing) = (31.0, 0.1, 31.0);
    let mut checked = 0;
    for tick in 0..2_000u64 {
        // Distance past the line since lap 0 began; both start on lap 0 past the line.
        let car = |d: f64| CarInput {
            laps: (d / length) as u32,
            s: (sf + d) % length,
            retired: false,
        };
        let d1 = v * dt * tick as f64;
        let out = c.update(tick, dt, &[car(d1 + spacing), car(d1)], &timing);
        assert_eq!([out[0].car, out[1].car], [0, 1], "tick {tick}");
        if let Some(gap) = out[1].gap {
            let GapTime::Seconds(g) = gap else {
                panic!("tick {tick}: {gap:?}")
            };
            assert!((g - 1.0).abs() < 1e-6, "tick {tick}: gap {g}");
            checked += 1;
        }
    }
    assert!(checked > 1_900, "gap resolved on {checked} ticks");
}
