//! 空力ウェイク（スリップストリーム / ダーティエア）。TASK-4-6
//! （`docs/phase-4-aero-wake.md` の設計・`TODO.md`「## TASK-4-6」契約 N1〜N9 で確定）。
//!
//! `sim-vehicle` は他車を知らないため（原則 4・8）、全車を見渡して各車の
//! ウェイク係数を計算できるのはここだけ（`contact.rs` と同じ分離規律）。
//! 計算結果は `sim_vehicle::AeroWake` として `Vehicle::step_with_wake` へ渡す。

use sim_track::Track;
use sim_vehicle::AeroWake;

use crate::world::VehicleEntry;

/// ウェイクの芯（これより近い距離特有の非線形性はモデル化しない）[m]。
/// `docs/phase-4-aero-wake.md` §1.3。
const WAKE_NEAR_M: f64 = 5.0;
/// 抗力低減（スリップストリーム）が届く距離の上限 [m]。同 §1.3。
const WAKE_FAR_M: f64 = 40.0;
/// ダウンフォース低減（ダーティエア）が届く距離の上限 [m]（抗力より短い——
/// 乱流はスリップストリームの空力コアより早く拡散する）。同 §1.5。
const WAKE_FAR_DIRTY_M: f64 = 25.0;
/// ウェイク幅の初期値（ほぼ真後ろのみ）[m]。同 §1.4。
const WAKE_HALF_WIDTH_M0: f64 = 1.2;
/// ウェイク幅の下流拡散率（無次元）。同 §1.4。
const WAKE_SPREAD_RATE: f64 = 0.05;
/// 抗力低減の最大値（GT3 級の近接走行のドラフト効果の目安・15%）。同 §1.5。
const DRAG_REDUCTION_MAX: f64 = 0.15;
/// 前輪ダウンフォース低減の最大値。同 §1.5。
const DOWNFORCE_LOSS_FRONT_MAX: f64 = 0.10;
/// 後輪ダウンフォース低減の最大値（リアウイングは乱流の影響をより強く受ける）。同 §1.5。
const DOWNFORCE_LOSS_REAR_MAX: f64 = 0.20;
/// 乗数のクランプ下限（`aero_loads` の不変条件——有限・非負のダウンフォース——を
/// 構造的に保証する安全ガード）。同 §1.5。
const WAKE_MULT_MIN: f64 = 0.4;
const WAKE_MULT_MAX: f64 = 1.0;
/// 空力荷重が実質的に消える低速では wake を中立に保つ（TASK-4-6b）。
const V_WAKE_MIN_MPS: f64 = 0.5;

/// 1 ペア（フォロワー・車 `i`）ぶんの `(wake_factor, wake_factor_dirty)`。
/// 単体テストしやすいよう核計算を分離する（契約 5）。
fn pair_wake_factor(gap_s: f64, gap_t: f64, v_follow: f64, v_lead: f64) -> (f64, f64) {
    if !(gap_s.is_finite() && gap_t.is_finite() && gap_s > 0.0 && gap_s < WAKE_FAR_M) {
        return (0.0, 0.0);
    }
    let r_v = if v_follow.is_finite() && v_lead.is_finite() && v_follow >= V_WAKE_MIN_MPS {
        (v_lead / v_follow).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let sigma = WAKE_HALF_WIDTH_M0 + WAKE_SPREAD_RATE * gap_s;
    let g = 1.0 - sim_math::smoothstep(0.0, sigma, gap_t.abs());
    let h = 1.0 - sim_math::smoothstep(WAKE_NEAR_M, WAKE_FAR_M, gap_s);
    let h_d = 1.0 - sim_math::smoothstep(WAKE_NEAR_M, WAKE_FAR_DIRTY_M, gap_s);
    (h * g * r_v, h_d * g * r_v)
}

/// 全車ぶんのウェイク係数を tick 先頭のスナップショットから一括計算する
/// （`contact::compute_external_forces` と同じ形。車ループ内で逐次更新しない）。
pub(crate) fn compute_aero_wakes(track: &Track, vehicles: &[VehicleEntry]) -> Vec<AeroWake> {
    let n = vehicles.len();
    if n < 2 {
        return vec![AeroWake::NEUTRAL; n];
    }

    let mut out = Vec::with_capacity(n);
    for (j, follower) in vehicles.iter().enumerate() {
        let v_follow = follower.vehicle.state().velocity.length();
        let mut wf = 0.0_f64;
        let mut wf_d = 0.0_f64;
        for (i, leader) in vehicles.iter().enumerate() {
            if i == j {
                continue;
            }
            let gap_s = track.signed_delta_s(follower.coord.s, leader.coord.s);
            let gap_t = leader.coord.t - follower.coord.t;
            let v_lead = leader.vehicle.state().velocity.length();
            let (f, f_d) = pair_wake_factor(gap_s, gap_t, v_follow, v_lead);
            if f > wf {
                wf = f;
            }
            if f_d > wf_d {
                wf_d = f_d;
            }
        }
        let cd_mult = (1.0 - DRAG_REDUCTION_MAX * wf).clamp(WAKE_MULT_MIN, WAKE_MULT_MAX);
        let cl_front_mult =
            (1.0 - DOWNFORCE_LOSS_FRONT_MAX * wf_d).clamp(WAKE_MULT_MIN, WAKE_MULT_MAX);
        let cl_rear_mult =
            (1.0 - DOWNFORCE_LOSS_REAR_MAX * wf_d).clamp(WAKE_MULT_MIN, WAKE_MULT_MAX);
        out.push(AeroWake {
            cd_mult,
            cl_front_mult,
            cl_rear_mult,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    use sim_track::{load_track, TrackCoord};
    use sim_vehicle::{Vehicle, VehicleParams};

    const SPEC_JSON: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");

    fn track() -> Track {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("assets")
            .join("tracks")
            .join("aoyama_ring.track.json");
        load_track(path).expect("bundled circuit loads and validates")
    }

    fn params() -> VehicleParams {
        VehicleParams::from_json_str(SPEC_JSON).expect("gt_proto_a.spec.json loads and validates")
    }

    /// `(s, t, forward_speed)` から `VehicleEntry` を作る（世界座標はテストの
    /// 目的に無関係なので原点付近の適当な値を使う。`coord`/`velocity` だけが
    /// `compute_aero_wakes` の入力）。
    fn entry_at(s: f64, t: f64, speed: f64) -> VehicleEntry {
        let vehicle = Vehicle::new_with_velocity(
            params(),
            sim_math::Vec3::new(0.0, 0.3, 0.0),
            0.0,
            sim_math::Vec3::new(speed, 0.0, 0.0),
        )
        .expect("valid vehicle");
        VehicleEntry {
            vehicle,
            coord: TrackCoord::new(s, t),
            laps_completed: 0,
            last_crossing: sim_track::LapCrossing::None,
        }
    }

    /// The driver's slipstream estimate (Phase 5, `sim_driver::engagement`) mirrors
    /// the wake model: constants and the factor are bit-equal to this file's.
    #[test]
    fn t_wake_phase5_driver_estimate_mirrors_the_model() {
        assert_eq!(
            sim_driver::SLIPSTREAM_DRAG_REDUCTION_MAX,
            DRAG_REDUCTION_MAX
        );
        assert_eq!(sim_driver::SLIPSTREAM_NEAR_M, WAKE_NEAR_M);
        assert_eq!(sim_driver::SLIPSTREAM_FAR_M, WAKE_FAR_M);
        assert_eq!(sim_driver::SLIPSTREAM_HALF_WIDTH_M0, WAKE_HALF_WIDTH_M0);
        assert_eq!(sim_driver::SLIPSTREAM_SPREAD_RATE, WAKE_SPREAD_RATE);
        assert_eq!(sim_driver::SLIPSTREAM_V_MIN_MPS, V_WAKE_MIN_MPS);
        assert_eq!(sim_driver::SLIPSTREAM_MULT_MIN, WAKE_MULT_MIN);
        assert_eq!(sim_driver::SLIPSTREAM_MULT_MAX, WAKE_MULT_MAX);
        let mut n = 0;
        for gap_s in [-1.0, 0.0, 3.0, 5.0, 12.5, 20.0, 39.9, 40.0, 60.0] {
            for gap_t in [-3.0, -1.0, -0.2, 0.0, 0.5, 1.0, 2.5] {
                for (vf, vl) in [
                    (0.0, 10.0),
                    (0.4, 50.0),
                    (50.0, 50.0),
                    (50.0, 40.0),
                    (40.0, 55.0),
                ] {
                    let (w, _) = pair_wake_factor(gap_s, gap_t, vf, vl);
                    let e = sim_driver::slipstream_wake_factor(gap_s, gap_t, vf, vl);
                    assert_eq!(w.to_bits(), e.to_bits(), "{gap_s} {gap_t} {vf} {vl}");
                    // And the multiplier the car receives is the estimate's.
                    let cd = (1.0 - DRAG_REDUCTION_MAX * w).clamp(WAKE_MULT_MIN, WAKE_MULT_MAX);
                    assert_eq!(cd.to_bits(), sim_driver::slipstream_cd_mult(e).to_bits());
                    n += 1;
                }
            }
        }
        assert_eq!(n, 9 * 7 * 5);
    }

    /// (i) 単独車 → NEUTRAL。
    #[test]
    fn t_wake_w1_solo_car_is_neutral() {
        let track = track();
        let entries = vec![entry_at(100.0, 0.0, 30.0)];
        let wakes = compute_aero_wakes(&track, &entries);
        assert_eq!(wakes, vec![AeroWake::NEUTRAL]);
    }

    /// (ii) `gap_s >= WAKE_FAR_M` → NEUTRAL。
    #[test]
    fn t_wake_w2_far_leader_is_neutral() {
        let track = track();
        let entries = vec![
            entry_at(100.0, 0.0, 30.0),
            entry_at(100.0 + WAKE_FAR_M, 0.0, 30.0),
        ];
        let wakes = compute_aero_wakes(&track, &entries);
        assert_eq!(wakes[0], AeroWake::NEUTRAL, "follower must see NEUTRAL");
    }

    /// (iii) `|gap_t| >= sigma` → NEUTRAL。
    #[test]
    fn t_wake_w3_lateral_offset_beyond_sigma_is_neutral() {
        let track = track();
        let gap_s = 10.0;
        let sigma = WAKE_HALF_WIDTH_M0 + WAKE_SPREAD_RATE * gap_s;
        let entries = vec![
            entry_at(100.0, 0.0, 30.0),
            entry_at(100.0 + gap_s, sigma + 0.5, 30.0),
        ];
        let wakes = compute_aero_wakes(&track, &entries);
        assert_eq!(wakes[0], AeroWake::NEUTRAL);
    }

    /// (iv) 前方車が S/F 線の向こう側でも非中立（巡回が効く）。
    #[test]
    fn t_wake_w4_wraps_across_start_finish() {
        let track = track();
        let length = track.length();
        let follower_s = length - 5.0;
        let leader_s = 5.0; // signed_delta_s は "follower_s -> leader_s" が短い側（+10m）を返すはず。
        let entries = vec![
            entry_at(follower_s, 0.0, 30.0),
            entry_at(leader_s, 0.0, 30.0),
        ];
        let wakes = compute_aero_wakes(&track, &entries);
        assert_ne!(
            wakes[0],
            AeroWake::NEUTRAL,
            "wrap-around gap must still register as a wake source"
        );
    }

    /// (v) 横並び車（`gap_s=1m`・`|gap_t|=3m`）と真後ろ 15m の車が同時にいるとき、
    /// 結果が真後ろ車単独のときと一致する（最大値選択・横の車が隠さない）。
    #[test]
    fn t_wake_w5_max_selection_not_hidden_by_side_by_side_car() {
        let track = track();
        let both = vec![
            entry_at(100.0, 0.0, 30.0), // follower
            entry_at(101.0, 3.0, 30.0), // side-by-side (weak source)
            entry_at(115.0, 0.0, 30.0), // directly ahead 15m (strong source)
        ];
        let solo_strong = vec![entry_at(100.0, 0.0, 30.0), entry_at(115.0, 0.0, 30.0)];
        let wakes_both = compute_aero_wakes(&track, &both);
        let wakes_solo = compute_aero_wakes(&track, &solo_strong);
        assert_eq!(wakes_both[0], wakes_solo[0]);
    }

    /// (vi) リーダー速度 0 → NEUTRAL（`r_v = 0`）。
    #[test]
    fn t_wake_w6_stationary_leader_is_neutral() {
        let track = track();
        let entries = vec![entry_at(100.0, 0.0, 30.0), entry_at(110.0, 0.0, 0.0)];
        let wakes = compute_aero_wakes(&track, &entries);
        assert_eq!(wakes[0], AeroWake::NEUTRAL);
    }

    /// (vii) リーダー側は NEUTRAL（非対称——後ろの車から前の車への影響はない）。
    #[test]
    fn t_wake_w7_leader_itself_is_neutral() {
        let track = track();
        let entries = vec![entry_at(100.0, 0.0, 30.0), entry_at(110.0, 0.0, 30.0)];
        let wakes = compute_aero_wakes(&track, &entries);
        assert_eq!(
            wakes[1],
            AeroWake::NEUTRAL,
            "the leader is not itself waked"
        );
    }
}
