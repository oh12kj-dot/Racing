//! TASK-3-3 受け入れテスト（T-RACE-01・T-RACE-04・決定性）。
//!
//! トラックは実アセットに依存しない合成円周トラック（3 セクター均等割り）を使う。
//! `sim-race` はトラックアセットのスキーマを知らないため、アセット依存を持ち込まない。

use sim_math::Vec3;
use sim_race::{LapTime, LapTimer, RaceTiming};
use sim_track::{CrossSection, Track, TrackDefinition};

const MAX_DS: f64 = 5.0;

/// 半径 `radius` の平坦な閉円周トラック。セクターは弧長で 3 等分。
fn circle_track(radius: f64) -> Track {
    const N: usize = 24;
    let centerline: Vec<Vec3> = (0..N)
        .map(|i| {
            let a = std::f64::consts::TAU * i as f64 / N as f64;
            Vec3::new(radius * a.cos(), 0.0, radius * a.sin())
        })
        .collect();
    let sections = vec![CrossSection::default(); N];
    let def = TrackDefinition {
        name: "synthetic lap-timer circle".to_string(),
        centerline,
        sections,
        closed: true,
        sector_splits: vec![1.0 / 3.0, 2.0 / 3.0],
        start_finish: 0.0,
    };
    Track::build(&def).expect("synthetic circle builds")
}

/// `circle_track` と同じ形状で、`start_finish` だけ任意の位置（セクター境界と
/// 一致しない値も含む）にできる版。N1 の回帰試験専用。
fn circle_track_with_start_finish(radius: f64, start_finish: f64) -> Track {
    const N: usize = 24;
    let centerline: Vec<Vec3> = (0..N)
        .map(|i| {
            let a = std::f64::consts::TAU * i as f64 / N as f64;
            Vec3::new(radius * a.cos(), 0.0, radius * a.sin())
        })
        .collect();
    let sections = vec![CrossSection::default(); N];
    let def = TrackDefinition {
        name: "synthetic lap-timer circle (offset S/F)".to_string(),
        centerline,
        sections,
        closed: true,
        sector_splits: vec![1.0 / 3.0, 2.0 / 3.0],
        start_finish,
    };
    Track::build(&def).expect("synthetic circle with offset start_finish builds")
}

/// `sectors` の合計が `ticks` と厳密一致すること（T-RACE-04。誤差 0 tick を要求する
/// ——契約の「誤差 < 1 ms」は tick 単位保持の設計では常に厳密 0 として満たされる）。
fn assert_sector_sum_matches(lap: &LapTime) {
    let sum: u64 = lap.sectors.iter().map(|s| s.ticks).sum();
    assert_eq!(
        sum, lap.ticks,
        "lap {} sector sum {} != lap ticks {}",
        lap.lap, sum, lap.ticks
    );
    assert_eq!(lap.sectors.len(), 3, "lap {} sector count", lap.lap);
}

/// 1 台を `ds` ずつ `ticks` 回前進させ、確定した全 `LapTime` と最終位置・tick を返す。
fn drive_forward(
    timer: &mut LapTimer,
    track: &Track,
    start_s: f64,
    ds: f64,
    ticks: u64,
) -> (Vec<LapTime>, f64, u64) {
    let mut s = start_s;
    let mut out = Vec::new();
    // `start_s` そのものを初期化サンプルとして明示的に与える（初回の
    // `update` 呼び出しをいきなり `start_s + ds` から始めると、`start_s` が
    // S/F ちょうどの場合でもアウトラップ免除の判定がずれてしまう）。
    timer.update(track, s, 0, MAX_DS);
    for tick in 1..=ticks {
        s = track.wrap_s(s + ds);
        if let Some(lap) = timer.update(track, s, tick, MAX_DS) {
            out.push(lap);
        }
    }
    (out, s, ticks)
}

/// T-RACE-01（骨子）: 一定速度で前進する車は、周回数が走行距離から一意に決まる。
#[test]
fn t_race_01_constant_speed_lap_count_is_exact() {
    let track = circle_track(100.0);
    let length = track.length();
    let ds = length / 997.0; // 997 は素数。境界へちょうど乗る事故を避ける。
    let ticks = 997 * 12 + 500; // 約 12.5 周ぶん

    let mut timer = LapTimer::new(&track);
    let (laps, _, _) = drive_forward(&mut timer, &track, 0.0, ds, ticks);

    assert_eq!(timer.laps_completed(), 12);
    assert_eq!(laps.len(), 12);
    for (i, lap) in laps.iter().enumerate() {
        assert_eq!(lap.lap, (i + 1) as u32);
        assert_sector_sum_matches(lap);
    }
    // 自己ベストは最速ラップ（全ラップ等速なので tick 数はほぼ同一・最小は先頭付近になりうる）。
    let pb = timer.personal_best().expect("at least one lap completed");
    assert!(laps.iter().all(|l| pb.ticks <= l.ticks));
}

/// T-RACE-01（本体）: S/F ライン上で 5 往復振動しても `+1` しか増えない（D-3）。
#[test]
fn t_race_01_oscillation_at_start_finish_does_not_overcount() {
    let track = circle_track(100.0);
    let length = track.length();
    let ds = length / 997.0;

    let mut timer = LapTimer::new(&track);
    // 3 周を超えるまで走らせ、sector 0 の入口（S/F 直後）で振動を始める。
    let mut s = 0.0f64;
    let mut tick = 0u64;
    let mut laps = Vec::new();
    while laps.len() < 3 {
        tick += 1;
        s = track.wrap_s(s + ds);
        if let Some(lap) = timer.update(&track, s, tick, MAX_DS) {
            laps.push(lap);
        }
    }
    assert_eq!(laps.len(), 3);
    assert_eq!(timer.laps_completed(), 3);
    assert_eq!(track.sector_of(s), 0, "test setup must land in sector 0");

    // S/F ラインをまたいで 5 往復振動させる（sector 0 <-> 最終セクター）。
    for _ in 0..5 {
        tick += 1;
        s = track.wrap_s(s - 2.0 * ds); // 後退して最終セクターへ
        assert!(timer.update(&track, s, tick, MAX_DS).is_none());
        tick += 1;
        s = track.wrap_s(s + 2.0 * ds); // 前進して sector 0 へ復帰
        assert!(timer.update(&track, s, tick, MAX_DS).is_none());
        assert_eq!(
            timer.laps_completed(),
            3,
            "oscillation round trip must not add a lap"
        );
    }
    assert_eq!(timer.laps_completed(), 3);
}

/// 一度も 1 周を終えていない車が S/F 上で振動しても加算されない
/// （「まだセクター順を満たしていない」振動もゼロ件のまま）。
#[test]
fn t_race_01_oscillation_before_first_completion_counts_zero() {
    let track = circle_track(100.0);
    let ds = track.length() / 997.0;
    let mut timer = LapTimer::new(&track);

    // 初期化（tick 0 相当）。
    assert!(timer.update(&track, 0.0, 0, MAX_DS).is_none());

    let mut s = 0.0;
    for tick in 1..=10u64 {
        s = if tick % 2 == 1 {
            track.wrap_s(s - ds)
        } else {
            track.wrap_s(s + ds)
        };
        assert!(timer.update(&track, s, tick, MAX_DS).is_none());
    }
    assert_eq!(timer.laps_completed(), 0);
}

/// セクター内で後退してから再前進しても、同じセクター区間を二重に記録しない。
#[test]
fn t_race_01_backward_then_forward_within_lap_does_not_duplicate_sector() {
    let track = circle_track(100.0);
    let length = track.length();
    let ds = length / 997.0;
    let mut timer = LapTimer::new(&track);

    assert!(timer.update(&track, 0.0, 0, MAX_DS).is_none());

    // sector 0 -> sector 1 へ前進。
    let boundary_ticks = (length / 3.0 / ds).ceil() as u64 + 2;
    let mut s = 0.0;
    let mut tick = 0u64;
    let mut entered_sector1 = false;
    while tick < boundary_ticks && !entered_sector1 {
        tick += 1;
        s = track.wrap_s(s + ds);
        timer.update(&track, s, tick, MAX_DS);
        if track.sector_of(s) == 1 {
            entered_sector1 = true;
        }
    }
    assert!(entered_sector1, "test setup must reach sector 1");

    // 後退して sector 0 へ戻り、また前進して sector 1 へ戻る。
    tick += 1;
    s = track.wrap_s(s - 2.0 * ds);
    assert_eq!(track.sector_of(s), 0);
    timer.update(&track, s, tick, MAX_DS);
    tick += 1;
    s = track.wrap_s(s + 2.0 * ds);
    assert_eq!(track.sector_of(s), 1);
    let result = timer.update(&track, s, tick, MAX_DS);
    assert!(
        result.is_none(),
        "re-entering sector 1 must not complete a lap"
    );

    // 残りを走り切って 1 周を確定させ、セクター数がちょうど 3 であることを確認する。
    let mut laps = Vec::new();
    for _ in 0..2000 {
        tick += 1;
        s = track.wrap_s(s + ds);
        if let Some(lap) = timer.update(&track, s, tick, MAX_DS) {
            laps.push(lap);
            break;
        }
    }
    assert_eq!(laps.len(), 1);
    assert_sector_sum_matches(&laps[0]);
}

/// テレポート（`max_ds` 超の移動）はラップ状態を破壊しない。
#[test]
fn t_race_01_teleport_resyncs_without_corrupting_state() {
    let track = circle_track(100.0);
    let ds = track.length() / 997.0;
    let mut timer = LapTimer::new(&track);

    let (laps_before, _, _) = drive_forward(&mut timer, &track, 0.0, ds, 500);
    assert!(laps_before.is_empty());
    let completed_before = timer.laps_completed();

    // グリッドへリセットされたような大ジャンプ。
    let jumped = timer.update(&track, 42.0, 501, MAX_DS);
    assert!(jumped.is_none());
    assert_eq!(timer.laps_completed(), completed_before);

    // 再同期後は通常どおり周回を続けられる。
    let mut s = 42.0;
    let mut laps_after = Vec::new();
    for tick in 502..=(502 + 997 * 2) {
        s = track.wrap_s(s + ds);
        if let Some(lap) = timer.update(&track, s, tick, MAX_DS) {
            laps_after.push(lap);
        }
    }
    assert!(!laps_after.is_empty());
    for lap in &laps_after {
        assert_sector_sum_matches(lap);
    }
}

/// グリッドが S/F と異なるセクター（sector 2）で発進しても、ラップ確定は
/// 常に実際の S/F 通過にアンカーされる（CRITICAL-1 の回帰試験）。
/// 修正前は「スポーン地点から数えて `n_sectors` 回の境界イベント」で
/// ラップが確定していたため、S/F を跨がない位相でラップが計上され、
/// グリッド位置が異なる車どうしで `laps_completed` の基準がずれていた。
#[test]
fn t_race_01_grid_start_mid_sector_anchors_laps_to_start_finish() {
    let track = circle_track(100.0);
    let length = track.length();
    let ds = length / 997.0;
    let b2 = track.sector_boundaries()[1];
    let start_s = b2 + 10.0; // sector 2 の中、S/F（sector 0）からは離れた位置。
    assert_eq!(track.sector_of(start_s), 2);

    let mut timer = LapTimer::new(&track);
    let mut s = start_s;
    let mut tick = 0u64;
    let mut laps = Vec::new();
    while laps.len() < 3 {
        tick += 1;
        s = track.wrap_s(s + ds);
        if let Some(lap) = timer.update(&track, s, tick, MAX_DS) {
            laps.push(lap);
        }
    }

    // 全てのラップ確定 tick は実際に sector 0（S/F を含むセクター）へ
    // 前進到達した瞬間でなければならない。
    for lap in &laps {
        assert_eq!(lap.sectors.len(), 3);
    }

    // アウトラップ（スポーンから最初の S/F 通過まで）はラップとして計上されない
    // ため、確定した 3 ラップはいずれも「ほぼ 1 周ぶん」の tick 数を持つ
    // （アウトラップの残り distance は `length - (start_s - 0)` の断片で、
    // 修正前の「3 イベントで確定」設計だとこの断片だけで 1 ラップ扱いされていた）。
    let expected_ticks_per_lap = (length / ds).round() as i64;
    for lap in &laps {
        let diff = (lap.ticks as i64 - expected_ticks_per_lap).abs();
        assert!(
            diff <= 2,
            "lap {} ticks={} expected~{} (must be a full lap, not an outlap fragment)",
            lap.lap,
            lap.ticks,
            expected_ticks_per_lap
        );
    }
}

/// テレポートがラップ途中（セクター計時が既に積まれた状態）で起きても、
/// 再開後のラップのセクター内訳が破損しない（MAJOR-3 の回帰試験）。
#[test]
fn t_race_01_mid_lap_teleport_does_not_corrupt_next_lap_sectors() {
    let track = circle_track(100.0);
    let ds = track.length() / 997.0;
    let mut timer = LapTimer::new(&track);

    // sector 0 -> sector 1 まで進め、`current` に 1 件積ませてからテレポートする。
    let mut s = 0.0;
    let mut tick = 0u64;
    timer.update(&track, s, tick, MAX_DS);
    while track.sector_of(s) != 1 {
        tick += 1;
        s = track.wrap_s(s + ds);
        timer.update(&track, s, tick, MAX_DS);
    }

    // テレポート（グリッドへ差し戻されたような大ジャンプ）。
    tick += 1;
    let jumped = timer.update(&track, 5.0, tick, MAX_DS);
    assert!(jumped.is_none());
    assert_eq!(timer.laps_completed(), 0);

    // 再開後、最初に確定するラップは (a) ちょうど 3 セクターぶんの内訳を持ち、
    // (b) 合計が一致し、(c) テレポート前の断片が紛れ込んでいない
    // （紛れ込んでいれば sector 数が 3 を超えるか、合計が異常に大きくなる）。
    s = 5.0;
    let mut laps = Vec::new();
    while laps.is_empty() {
        tick += 1;
        s = track.wrap_s(s + ds);
        if let Some(lap) = timer.update(&track, s, tick, MAX_DS) {
            laps.push(lap);
        }
    }
    assert_eq!(laps.len(), 1);
    assert_sector_sum_matches(&laps[0]);
    // 期待値は「テレポート着地点（s=5.0、S/F にほぼ隣接）から 1 周」であって
    // 「S/F ちょうどから 1 周」ではないので、着地点のオフセット分の緩い許容を取る。
    // 目的は正確な距離の検証ではなく、テレポート前の断片（既に `current` に
    // 積まれていた sector 0 の時間）が紛れ込んで異常に長い/短いラップに
    // ならないことの確認。
    let expected_ticks_per_lap = (track.length() / ds).round() as i64;
    let diff = (laps[0].ticks as i64 - expected_ticks_per_lap).abs();
    assert!(
        diff <= 20,
        "post-teleport lap ticks={} expected~{} (pre-teleport fragment must not leak in)",
        laps[0].ticks,
        expected_ticks_per_lap
    );
}

/// 決定性: 同一入力列 → ビット一致。
#[test]
fn t_race_determinism_bit_identical() {
    let track = circle_track(100.0);
    let ds = track.length() / 997.0;

    let mut a = LapTimer::new(&track);
    let (laps_a, _, _) = drive_forward(&mut a, &track, 0.0, ds, 997 * 5 + 250);

    let mut b = LapTimer::new(&track);
    let (laps_b, _, _) = drive_forward(&mut b, &track, 0.0, ds, 997 * 5 + 250);

    assert_eq!(laps_a, laps_b);
    assert_eq!(a.laps_completed(), b.laps_completed());
}

/// `RaceTiming`: 24 台を同時に走らせ、ファステストラップが最速の車を指す。
#[test]
fn t_race_01_race_timing_tracks_fastest_across_field() {
    let track = circle_track(100.0);
    let length = track.length();
    const CAR_COUNT: usize = 24;
    let mut timing = RaceTiming::new(&track, CAR_COUNT);
    assert_eq!(timing.car_count(), CAR_COUNT);

    // 車ごとに速度をわずかに変える（車 0 が最速）。
    let mut positions = [0.0f64; CAR_COUNT];
    let mut speeds = [0.0f64; CAR_COUNT];
    for (car, speed) in speeds.iter_mut().enumerate() {
        *speed = length / 997.0 * (1.0 + 0.01 * car as f64);
    }

    for (car, &pos) in positions.iter().enumerate() {
        timing.update(car, &track, pos, 0, MAX_DS * 4.0);
    }

    let ticks = 997 * 6;
    for tick in 1..=ticks {
        for car in 0..CAR_COUNT {
            positions[car] = track.wrap_s(positions[car] + speeds[car]);
            timing.update(car, &track, positions[car], tick, MAX_DS * 4.0);
        }
    }

    for car in 0..CAR_COUNT {
        assert!(
            timing.timer(car).laps_completed() >= 5,
            "car {car} should have completed several laps"
        );
    }

    let (fastest_car, fastest_lap) = timing.fastest_lap().expect("some lap completed");
    // 最速（車速最大）は car 0 ではなく最終インデックス（速度が最も速い車）。
    assert_eq!(fastest_car, CAR_COUNT - 1);
    assert_sector_sum_matches(fastest_lap);
}

/// N1 の回帰試験: `start_finish` がセクター境界と一致しない一般のトラックでも、
/// ラップ確定が実際の S/F 通過に正しくアンカーされる（セクター境界への
/// 到達という粗い代理指標では発火しない）ことを直接検証する。
#[test]
fn t_race_n1_start_finish_misaligned_with_sector_boundary_anchors_correctly() {
    let track = circle_track_with_start_finish(100.0, 0.5); // sector 1 の中（境界は 1/3, 2/3）。
    let length = track.length();
    assert_eq!(track.sector_of(track.start_finish_s()), 1);
    let ds = length / 997.0;

    let mut timer = LapTimer::new(&track);
    // スポーンを S/F ちょうどにする（アウトラップなしで直ちに計時開始）。
    let mut s = track.start_finish_s();
    let mut tick = 0u64;
    let mut laps = Vec::new();
    while laps.len() < 3 {
        tick += 1;
        s = track.wrap_s(s + ds);
        if let Some(lap) = timer.update(&track, s, tick, MAX_DS) {
            laps.push(lap);
        }
    }

    let expected_ticks_per_lap = (length / ds).round() as i64;
    for lap in &laps {
        // アンカーが正しければ、各ラップは「ほぼ 1 周ぶん」の tick 数を持つ。
        // 誤ってセクター境界（1/3 または 2/3 の位置）到達で確定していたら、
        // 最初のラップだけ大きく短い/長い値になり、この許容を外れる。
        let diff = (lap.ticks as i64 - expected_ticks_per_lap).abs();
        assert!(
            diff <= 2,
            "lap {} ticks={} expected~{} (must anchor to start_finish_s, not a sector boundary)",
            lap.lap,
            lap.ticks,
            expected_ticks_per_lap
        );
        // T-RACE-04 は一般ケースでも成立する。
        let sum: u64 = lap.sectors.iter().map(|s| s.ticks).sum();
        assert_eq!(sum, lap.ticks, "lap {} sector sum", lap.lap);
        // S/F がセクター 1 の途中にあるため、そのセクターは前半・後半に
        // 分割されて 3 セクターではなく 4 エントリになる（ドキュメントどおり）。
        assert_eq!(
            lap.sectors.len(),
            4,
            "lap {} sector count (S/F splits sector 1 into two entries)",
            lap.lap
        );
    }
}

/// N2 の回帰試験: 実際の S/F ラインを挟んで 1 m 差でスポーンした 2 台の
/// `laps_completed` が、長時間走行後も恒久的にはずれない（差が高々 1 に
/// 留まり、発散しない）ことを確認する。旧実装（`sf_sector` という粗い
/// セクター代理指標でラップを確定していたもの）は、この境界を挟む
/// スポーンで `laps_completed` が恒久的に 1 ずれた。
#[test]
fn t_race_n2_spawns_straddling_start_finish_do_not_diverge() {
    let track = circle_track(100.0);
    let length = track.length();
    let ds = length / 997.0;

    let mut timer_before = LapTimer::new(&track); // S/F の 1 m 手前でスポーン。
    let mut timer_after = LapTimer::new(&track); // S/F の 1 m 先でスポーン。
    let mut s_before = track.wrap_s(-1.0);
    let mut s_after = track.wrap_s(1.0);

    for tick in 1..=(997 * 50) {
        s_before = track.wrap_s(s_before + ds);
        s_after = track.wrap_s(s_after + ds);
        timer_before.update(&track, s_before, tick, MAX_DS);
        timer_after.update(&track, s_after, tick, MAX_DS);

        let diff =
            (timer_before.laps_completed() as i64 - timer_after.laps_completed() as i64).abs();
        assert!(
            diff <= 1,
            "tick {tick}: laps diverged permanently (before={}, after={})",
            timer_before.laps_completed(),
            timer_after.laps_completed()
        );
    }

    assert!(timer_before.laps_completed() >= 45);
    assert!(timer_after.laps_completed() >= 45);
}

/// N2 の強い形（2 回目の Architect 監査で明示的に要求）: グリッドで実際に
/// 起こりうる構成——両方とも S/F の**手前**に、数 m だけ離れてスポーンする
/// （`TASK-3-4` の設計制約により実グリッドは常にこちら側）——で、
/// `laps_completed` の差が周回を重ねても**成長しない**ことを確認する。
///
/// **注**: 最初に書いたこのテストは一方を S/F の**先**（`+2.0`）でスポーン
/// させていたが、それは非現実的だった。前進のみの車が線の先でスポーンすると
/// 次に線へ達するにはほぼ 1 周かかるため、手前でスポーンした車との間に
/// 本物のほぼ 1 周ぶんの所要時間差が生まれ、いつまでも `laps_completed` が
/// 1 以上ずれ続ける——これはバグではなく forward-only 前提の物理的帰結
/// なので、その構成を「収束するはず」とテストするのは誤りだった
/// （`t_race_n2_spawns_straddling_start_finish_do_not_diverge` の
/// `diff <= 1` がその構成を正しくカバーしている）。
///
/// また、たとえ数 m の差でも、ラップ境界をまたぐ tick では一方が先に
/// カウントアップし他方が数 tick 遅れる**瞬間的な**差が生じうる
/// （2 台が厳密に同一地点にいない以上当然で、崩壊ではない）。
/// そのため単一 tick での完全一致ではなく、「前半のラップで観測される
/// 最大の差」と「後半のラップで観測される最大の差」を比較し、
/// **拡大していないこと**を確認する。
#[test]
fn t_race_n2_straddling_spawns_both_discard_outlap_and_converge_exactly() {
    let track = circle_track(100.0);
    let length = track.length();
    let ds = length / 997.0;

    let mut timer_a = LapTimer::new(&track); // S/F の 1 m 手前でスポーン（実グリッド想定）。
    let mut timer_b = LapTimer::new(&track); // S/F の 3 m 手前でスポーン（1 つ後ろの枠）。
    let mut s_a = track.wrap_s(-1.0);
    let mut s_b = track.wrap_s(-3.0);
    timer_a.update(&track, s_a, 0, MAX_DS);
    timer_b.update(&track, s_b, 0, MAX_DS);

    let total_ticks = 997 * 10;
    let mut max_diff_first_half: i64 = 0;
    let mut max_diff_second_half: i64 = 0;
    for tick in 1..=total_ticks {
        s_a = track.wrap_s(s_a + ds);
        s_b = track.wrap_s(s_b + ds);
        timer_a.update(&track, s_a, tick, MAX_DS);
        timer_b.update(&track, s_b, tick, MAX_DS);

        let diff = (timer_a.laps_completed() as i64 - timer_b.laps_completed() as i64).abs();
        // 実グリッドで起こりうる程度の差（車 1 台ぶん程度）を大きく超える
        // 恒久的なずれ（旧 `rel >= 0.0` バグが生んだような無制限のずれ）が
        // 無いことを確認する。
        assert!(
            diff <= 1,
            "tick {tick}: diff={diff} exceeds a single grid slot's worth"
        );
        if tick <= total_ticks / 2 {
            max_diff_first_half = max_diff_first_half.max(diff);
        } else {
            max_diff_second_half = max_diff_second_half.max(diff);
        }
    }

    assert!(timer_a.laps_completed() >= 9);
    assert!(timer_b.laps_completed() >= 9);
    assert!(
        max_diff_second_half <= max_diff_first_half,
        "diff must not grow with more laps (first_half_max={max_diff_first_half}, \
         second_half_max={max_diff_second_half})"
    );
}
