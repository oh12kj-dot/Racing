//! TASK-3-5 受け入れテスト（`RaceControl` の純状態機械・`sim-race` 単体で検証可能な部分）。

use sim_race::{release_tick, CarSnapshot, RaceConfig, RaceControl, RaceState};

const ALL_STATES: [RaceState; 8] = [
    RaceState::Formation,
    RaceState::Gridded,
    RaceState::Countdown,
    RaceState::Green,
    RaceState::Finished,
    RaceState::Aborted,
    RaceState::SafetyCar,
    RaceState::RedFlag,
];

/// Phase 3 で `RaceControl::try_transition` が実際に到達できる状態のみ
/// （`SafetyCar`/`RedFlag` へは遷移する経路がないので `from` として作れない）。
const REACHABLE_FROM_STATES: [RaceState; 6] = [
    RaceState::Formation,
    RaceState::Gridded,
    RaceState::Countdown,
    RaceState::Green,
    RaceState::Finished,
    RaceState::Aborted,
];

fn cfg() -> RaceConfig {
    RaceConfig {
        sim_dt: 1.0 / 60.0,
        countdown_ticks: 180,
        total_laps: 3,
        retire_stall_ticks: 600,
        retire_stall_ds: 0.5,
    }
}

/// T-RACE-07: 全 (from, to) の組を総当たりし、許可されている遷移だけが成功し、
/// それ以外は必ず `Err` を返す（不正な状態遷移ゼロ）。
#[test]
fn t_race_state_07_illegal_transitions_are_all_rejected() {
    let allowed: &[(RaceState, RaceState)] = &[
        (RaceState::Formation, RaceState::Gridded),
        (RaceState::Gridded, RaceState::Countdown),
        (RaceState::Countdown, RaceState::Green),
        (RaceState::Formation, RaceState::Aborted),
        (RaceState::Gridded, RaceState::Aborted),
        (RaceState::Countdown, RaceState::Aborted),
        (RaceState::Green, RaceState::Aborted),
        (RaceState::Green, RaceState::Finished),
    ];

    for &from in &REACHABLE_FROM_STATES {
        for &to in &ALL_STATES {
            // `from` を初期状態として作れる経路のみ検証する（`force_state` 参照）。
            // `to` 側は `SafetyCar`/`RedFlag` も含む全状態を検証し、
            // 「そこへの遷移は常に拒否される」ことも確認する。
            let mut rc = RaceControl::new(&[], cfg());
            force_state(&mut rc, from);
            let result = rc.try_transition(to);
            let should_succeed = allowed.contains(&(from, to));
            assert_eq!(
                result.is_ok(),
                should_succeed,
                "transition {from:?} -> {to:?}: expected ok={should_succeed}, got {result:?}"
            );
            if should_succeed {
                assert_eq!(rc.state(), to, "{from:?} -> {to:?} did not update state");
            } else {
                assert_eq!(
                    rc.state(),
                    from,
                    "{from:?} -> {to:?} incorrectly changed state despite Err"
                );
            }
        }
    }
}

/// `try_transition` を積み重ねて任意の状態へ強制的に移動させる（テスト専用の踏み台）。
/// `SafetyCar` / `RedFlag` は Phase 3 でどこからも到達できない（契約どおり）ため、
/// テストの初期状態としては使わず遷移表の判定のみで検証する
/// （`t_race_state_07` 内の `force_state` 呼び出しは到達可能な 6 状態にのみ意味を持つ）。
fn force_state(rc: &mut RaceControl, target: RaceState) {
    match target {
        RaceState::Formation => {}
        RaceState::Gridded => {
            rc.try_transition(RaceState::Gridded).unwrap();
        }
        RaceState::Countdown => {
            rc.try_transition(RaceState::Gridded).unwrap();
            rc.try_transition(RaceState::Countdown).unwrap();
        }
        RaceState::Green => {
            rc.try_transition(RaceState::Gridded).unwrap();
            rc.try_transition(RaceState::Countdown).unwrap();
            rc.try_transition(RaceState::Green).unwrap();
        }
        RaceState::Finished => {
            rc.try_transition(RaceState::Gridded).unwrap();
            rc.try_transition(RaceState::Countdown).unwrap();
            rc.try_transition(RaceState::Green).unwrap();
            rc.try_transition(RaceState::Finished).unwrap();
        }
        RaceState::Aborted => {
            rc.try_transition(RaceState::Aborted).unwrap();
        }
        // 到達不能な状態はテーブル判定の対象としてだけ扱う（初期状態には使わない）。
        RaceState::SafetyCar | RaceState::RedFlag => {}
    }
}

#[test]
fn t_race_state_reject_does_not_mutate_state() {
    let mut rc = RaceControl::new(&[], cfg());
    assert!(rc.try_transition(RaceState::Green).is_err());
    assert_eq!(rc.state(), RaceState::Formation);
}

#[test]
fn t_race_state_countdown_auto_advances_to_green_after_fixed_ticks() {
    let mut rc = RaceControl::new(&[0.0, 0.0], cfg());
    rc.try_transition(RaceState::Gridded).unwrap();
    rc.try_transition(RaceState::Countdown).unwrap();

    let cars = [
        CarSnapshot { laps: 0, s: 0.0 },
        CarSnapshot { laps: 0, s: 0.0 },
    ];
    for tick in 0..cfg().countdown_ticks {
        rc.update(tick, &cars);
        assert_eq!(
            rc.state(),
            RaceState::Countdown,
            "tick {tick} too early for Green"
        );
    }
    rc.update(cfg().countdown_ticks, &cars);
    assert_eq!(rc.state(), RaceState::Green);
    assert_eq!(rc.green_sim_tick(), Some(cfg().countdown_ticks));
}

#[test]
fn t_race_state_countdown_length_is_independent_of_when_it_started() {
    // 「決定的な tick カウント」は Countdown 突入 tick からの相対量であることを検証する。
    let mut rc = RaceControl::new(&[], cfg());
    rc.try_transition(RaceState::Gridded).unwrap();
    let cars: [CarSnapshot; 0] = [];
    // Gridded で何 tick か足踏みしてから Countdown に入る。
    for tick in 0..50 {
        rc.update(tick, &cars);
    }
    rc.try_transition(RaceState::Countdown).unwrap();
    for tick in 50..50 + cfg().countdown_ticks {
        rc.update(tick, &cars);
        assert_eq!(rc.state(), RaceState::Countdown);
    }
    rc.update(50 + cfg().countdown_ticks, &cars);
    assert_eq!(rc.state(), RaceState::Green);
    assert_eq!(rc.green_sim_tick(), Some(50 + cfg().countdown_ticks));
}

/// 反応時間差でスタート順位（解放 tick の順序）が入れ替わり、揃えると入れ替わりが消える。
#[test]
fn t_race_state_release_tick_ordering_emerges_from_reaction_time_and_vanishes_when_equal() {
    let sim_dt = cfg().sim_dt;
    let green = 1000u64;
    let fast = release_tick(green, 0.10, sim_dt);
    let slow = release_tick(green, 0.40, sim_dt);
    assert!(fast < slow, "faster reaction_time must release earlier");

    let a = release_tick(green, 0.25, sim_dt);
    let b = release_tick(green, 0.25, sim_dt);
    assert_eq!(a, b, "equal reaction_time must release on the same tick");
}

#[test]
fn t_race_state_release_tick_rounds_up_and_never_before_green() {
    let sim_dt = 1.0 / 60.0;
    assert_eq!(release_tick(500, 0.0, sim_dt), 500);
    // 0.20 s / (1/60 s) = 12.0 ちょうど -> 12 tick。
    assert_eq!(release_tick(500, 0.20, sim_dt), 512);
    // わずかに端数が出るケースは切り上げる（少なくとも reaction_time ぶん経過してから解放）。
    let with_epsilon = release_tick(500, 0.20 + 1e-9, sim_dt);
    assert!(with_epsilon >= 512);
}

/// T-RACE-09: 長時間 `s` が進まない車は `Retired` になり、以後 `is_held` が恒久的に真になる。
#[test]
fn t_race_state_09_stalled_car_is_retired_and_stays_held() {
    let c = cfg();
    let mut rc = RaceControl::new(&[0.0], c);
    rc.try_transition(RaceState::Gridded).unwrap();
    rc.try_transition(RaceState::Countdown).unwrap();
    let mut cars = [CarSnapshot { laps: 0, s: 0.0 }];
    for tick in 0..=c.countdown_ticks {
        rc.update(tick, &cars);
    }
    assert_eq!(rc.state(), RaceState::Green);
    assert!(!rc.is_retired(0));

    // Green 後、car は s=0.0 のまま stall_ticks を超えて動かない。
    let green_tick = rc.green_sim_tick().unwrap();
    for tick in (green_tick + 1)..=(green_tick + c.retire_stall_ticks + 1) {
        rc.update(tick, &cars);
    }
    assert!(
        rc.is_retired(0),
        "car stalled past retire_stall_ticks must retire"
    );
    assert!(rc.is_held(0), "retired car must be held");

    // リタイア後に急に進んでも復帰しない（恒久的な除外）。
    cars[0].s = 500.0;
    rc.update(green_tick + c.retire_stall_ticks + 2, &cars);
    assert!(rc.is_retired(0), "retirement must be permanent");
}

/// リタイアしていない車が十分に進み続ける限り、`retire_stall_ticks` を超えても
/// リタイアしない（誤検出防止・T-RACE-09 の対照条件）。
#[test]
fn t_race_state_moving_car_does_not_retire() {
    let c = cfg();
    let mut rc = RaceControl::new(&[0.0], c);
    rc.try_transition(RaceState::Gridded).unwrap();
    rc.try_transition(RaceState::Countdown).unwrap();
    let mut cars = [CarSnapshot { laps: 0, s: 0.0 }];
    for tick in 0..=c.countdown_ticks {
        rc.update(tick, &cars);
    }
    let green_tick = rc.green_sim_tick().unwrap();

    for step in 1..=(c.retire_stall_ticks * 2) {
        cars[0].s += 1.0; // 十分に大きい前進（stall_ds を毎 tick 超える）
        rc.update(green_tick + step, &cars);
    }
    assert!(!rc.is_retired(0));
}

/// 首位が規定周回を完了すると `Finished` へ遷移する。
#[test]
fn t_race_state_leader_finishing_regulation_laps_transitions_to_finished() {
    let c = cfg();
    let mut rc = RaceControl::new(&[0.0, 0.0], c);
    rc.try_transition(RaceState::Gridded).unwrap();
    rc.try_transition(RaceState::Countdown).unwrap();
    let mut cars = [
        CarSnapshot { laps: 0, s: 0.0 },
        CarSnapshot { laps: 0, s: 0.0 },
    ];
    for tick in 0..=c.countdown_ticks {
        rc.update(tick, &cars);
    }
    assert_eq!(rc.state(), RaceState::Green);

    let green_tick = rc.green_sim_tick().unwrap();
    cars[0].laps = c.total_laps;
    cars[0].s = 100.0;
    cars[1].laps = c.total_laps - 1;
    cars[1].s = 50.0;
    rc.update(green_tick + 1, &cars);

    assert_eq!(rc.state(), RaceState::Finished);
    // Finished では保持しない（チェッカーまで走り切る）。
    assert!(!rc.is_held(0));
    assert!(!rc.is_held(1));
}

/// `is_held` は `Green` で解放 tick 到達前は真・到達後は恒久的に偽。
#[test]
fn t_race_state_is_held_flips_exactly_at_release_tick() {
    let c = cfg();
    let mut rc = RaceControl::new(&[0.20], c); // 0.20 s / (1/60) = 12 ticks ちょうど
    rc.try_transition(RaceState::Gridded).unwrap();
    rc.try_transition(RaceState::Countdown).unwrap();
    let cars = [CarSnapshot { laps: 0, s: 0.0 }];
    for tick in 0..=c.countdown_ticks {
        rc.update(tick, &cars);
    }
    let green_tick = rc.green_sim_tick().unwrap();
    let release = rc.release_sim_tick(0).unwrap();
    assert_eq!(release, green_tick + 12);

    rc.update(release - 1, &cars);
    assert!(rc.is_held(0), "must still be held one tick before release");
    rc.update(release, &cars);
    assert!(
        !rc.is_held(0),
        "must be released exactly at release_sim_tick"
    );
    rc.update(release + 100, &cars);
    assert!(!rc.is_held(0), "release must be permanent");
}

/// 保持系の状態（Formation/Gridded/Countdown/Aborted）では全車が保持される。
#[test]
fn t_race_state_all_cars_held_before_green_and_when_aborted() {
    let mut rc = RaceControl::new(&[0.0, 0.5], cfg());
    assert!(rc.is_held(0) && rc.is_held(1));
    rc.try_transition(RaceState::Gridded).unwrap();
    assert!(rc.is_held(0) && rc.is_held(1));
    rc.try_transition(RaceState::Countdown).unwrap();
    assert!(rc.is_held(0) && rc.is_held(1));
    rc.try_transition(RaceState::Aborted).unwrap();
    assert!(rc.is_held(0) && rc.is_held(1));
}

#[test]
fn post_finish_stall_timer_retires_only_confirmed_unfinished_blocker() {
    let mut rc = RaceControl::new(&[0.0; 4], cfg());
    force_state(&mut rc, RaceState::Green);
    let mut cars = [
        CarSnapshot { laps: 2, s: 0.0 },
        CarSnapshot { laps: 2, s: 50.0 },
        CarSnapshot { laps: 2, s: 43.0 },
        CarSnapshot { laps: 2, s: 38.0 },
    ];
    rc.update(100, &cars);
    cars[0].laps = 3;
    rc.update(300, &cars);
    assert_eq!(rc.state(), RaceState::Finished);
    let suspects = [true, true, false, true];
    rc.update(699, &cars);
    cars[3].s += 0.6;
    rc.retire_confirmed_post_finish_stalls(&cars, &suspects);
    assert!((0..4).all(|i| !rc.is_retired(i)));
    rc.update(700, &cars);
    rc.retire_confirmed_post_finish_stalls(&cars, &suspects);
    assert!(rc.is_retired(1));
    assert!(!rc.is_retired(0), "the winner is already classified");
    assert!(
        !rc.is_retired(2),
        "the stationary queued follower is not a blocker"
    );
    assert!(
        !rc.is_retired(3),
        "moving crew must reset the progress timeout"
    );
    assert_eq!(rc.state(), RaceState::Finished);
}

#[test]
fn green_timer_excuses_confirmed_follower_not_blocker_or_later_unexplained_stop() {
    let mut race = RaceControl::new(&[0.; 4], cfg());
    force_state(&mut race, RaceState::Green);
    let mut cars = [
        CarSnapshot { laps: 0, s: 100. },
        CarSnapshot { laps: 0, s: 94. },
        CarSnapshot { laps: 0, s: 88. },
        CarSnapshot { laps: 0, s: 70. },
    ];
    race.update(100, &cars);
    let mut reviewed = vec![];
    race.update_with_queue_wait(700, &cars, |i| {
        reviewed.push(i);
        matches!(i, 1 | 2)
    });
    assert_eq!(reviewed, vec![0, 1, 2, 3]);
    assert!(race.is_retired(0) && race.is_retired(3));
    assert!(!race.is_retired(1) && !race.is_retired(2));
    cars[1].s = 99.;
    race.update(950, &cars);
    race.update(1300, &cars);
    assert!(!race.is_retired(1));
    assert!(
        race.is_retired(2),
        "a released or unconfirmed hold retains the ordinary timeout"
    );
}
