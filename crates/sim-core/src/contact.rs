//! 車車間接触。TASK-3-7b（`docs/phase-3-contact.md` の設計を実装する）。
//!
//! ブロードフェーズ・ナローフェーズはここに置く。`sim-vehicle` は他車を知らず、
//! `sim-race` は `World` を知らないため、全車の [`VehicleEntry`] を一箇所で
//! 見渡せるのは `sim-core` だけである（設計文書 §1）。
//!
//! - **ブロードフェーズ**: `coord.s` でソートした隣接車のみを候補にする。
//!   `Track::signed_delta_s` を使うため S/F 跨ぎでも候補を見落とさない（§1）。
//! - **ナローフェーズ**: 水平面（XZ）上の OBB を分離軸定理（SAT）で判定する（§2）。
//! - **貫通回避**: ペナルティ法（バネ + ダンパ）。反復を伴わない 1 tick 内で
//!   閉じた純関数なので決定性を壊さない（§4）。
//! - **決定性**: 候補ペアは `(min(VehicleId), max(VehicleId))` へ正規化した後
//!   `VehicleId` 昇順にソートしてから力を適用する（§5）。

use sim_math::{Vec2, Vec3};
use sim_track::Track;
use sim_vehicle::ContactWrench;

use crate::world::VehicleEntry;

/// ペナルティ法のバネ定数 [N/m]。
///
/// 実測校正（T-RACE-06・接触 100 回で NaN ゼロ・貫通ゼロ・吹き飛びゼロ）に基づく値。
/// タイヤ 1 輪の静荷重（数千 N）と同オーダーの力が数 cm の貫入で立ち上がるよう選ぶ
/// （既存のタイヤ力と桁が揃うことで積分後の加速度が走行時と桁違いにならない）。
const PENALTY_STIFFNESS_N_PER_M: f64 = 3.0e5;

/// ブロードフェーズの `s` ゲートに足すバッファ [m]。車体寸法の最大値に加える。
const BROADPHASE_BUFFER_M: f64 = 2.0;

/// 横方向ゲートに足すバッファ [m]。
const LATERAL_BUFFER_M: f64 = 1.0;

/// 水平面（XZ）上の Oriented Bounding Box。
#[derive(Clone, Copy)]
struct Obb {
    center: Vec2,
    /// 車体前方向（単位ベクトル）。
    forward: Vec2,
    /// 車体右方向（単位ベクトル・`forward` と直交）。
    right: Vec2,
    half_length: f64,
    half_width: f64,
}

impl Obb {
    fn from_entry(entry: &VehicleEntry) -> Self {
        let state = entry.vehicle.state();
        let forward = (state.orientation * Vec3::X)
            .xz()
            .try_normalize()
            .unwrap_or(Vec2::X);
        let dims = entry.vehicle.params().dimensions;
        Obb {
            center: state.position.xz(),
            forward,
            right: forward.perp(),
            half_length: dims.length * 0.5,
            half_width: dims.width * 0.5,
        }
    }

    /// `axis`（単位ベクトル）への射影半径。
    fn project_radius(&self, axis: Vec2) -> f64 {
        (self.forward.dot(axis)).abs() * self.half_length
            + (self.right.dot(axis)).abs() * self.half_width
    }
}

/// `axis`（単位ベクトル）上での区間 `[center-radius, center+radius]` どうしの
/// 重なり区間の中点。呼び出し側は重なりがあることを既に確認済みであること。
fn overlap_center_on_axis(a_center: f64, a_radius: f64, b_center: f64, b_radius: f64) -> f64 {
    let lo = (a_center - a_radius).max(b_center - b_radius);
    let hi = (a_center + a_radius).min(b_center + b_radius);
    0.5 * (lo + hi)
}

/// SAT。重なっていれば `(貫入深度, a から b へ向かう単位法線, 接触点)` を返す。
///
/// 接触点は最小重なり軸とその垂直軸それぞれについて、2 つの OBB の投影区間の
/// 重なりの中点を取ることで近似する（Architect 裁定 D2・2026-09-22:
/// 両車中心の中点は縦にずれたペアで実在しないヨーモーメントを生むため不可）。
fn sat_overlap(a: &Obb, b: &Obb) -> Option<(f64, Vec2, Vec2)> {
    let delta = b.center - a.center;
    let axes = [a.forward, a.right, b.forward, b.right];

    let mut min_overlap = f64::INFINITY;
    let mut min_axis = Vec2::X;
    for &axis in &axes {
        let ra = a.project_radius(axis);
        let rb = b.project_radius(axis);
        let dist = delta.dot(axis).abs();
        let overlap = ra + rb - dist;
        if overlap <= 0.0 {
            return None;
        }
        if overlap < min_overlap {
            min_overlap = overlap;
            min_axis = axis;
        }
    }

    if delta.dot(min_axis) < 0.0 {
        min_axis = -min_axis;
    }

    let perp = min_axis.perp();
    let center_on_axis = overlap_center_on_axis(
        a.center.dot(min_axis),
        a.project_radius(min_axis),
        b.center.dot(min_axis),
        b.project_radius(min_axis),
    );
    let center_on_perp = overlap_center_on_axis(
        a.center.dot(perp),
        a.project_radius(perp),
        b.center.dot(perp),
        b.project_radius(perp),
    );
    // `{min_axis, perp}` は正規直交基底なので、この 1 次結合で XZ 座標へ戻せる。
    let point = min_axis * center_on_axis + perp * center_on_perp;

    Some((min_overlap, min_axis, point))
}

/// 全車ぶんの車車間接触外力を計算する。返り値 `out[i]` は
/// [`VehicleId`](crate::VehicleId)`(i)` に対応する `Vehicle::step` への
/// `external` 引数そのもの。接触が無い車は空スライス相当（`Vec::new()`）になる。
pub(crate) fn compute_external_forces(
    track: &Track,
    vehicles: &[VehicleEntry],
    withdrawn: &[bool],
) -> Vec<Vec<ContactWrench>> {
    let n = vehicles.len();
    let mut out = vec![Vec::new(); n];
    if n < 2 {
        return out;
    }

    // ブロードフェーズ: `coord.s` でソートした添字列（sweep-and-prune）。
    // 同一入力なら同一順序（`sort_by` は安定ソート）。
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| {
        vehicles[a]
            .coord
            .s
            .partial_cmp(&vehicles[b].coord.s)
            .unwrap_or(core::cmp::Ordering::Equal)
    });

    let max_dim = vehicles
        .iter()
        .map(|e| {
            let d = e.vehicle.params().dimensions;
            d.length.max(d.width)
        })
        .fold(0.0_f64, f64::max);
    // 縦方向ゲートは変更しない: `s_margin`（車長 ≒4.7m なら ≒6.7m）は
    // 外接円直径（`sqrt(length²+width²)` ≒5.0m）以上であり既に保守的（TASK-4-1）。
    let s_margin = max_dim + BROADPHASE_BUFFER_M;

    let obbs: Vec<Obb> = vehicles.iter().map(Obb::from_entry).collect();

    // 横ゲート用の水平外接円半径（車ごとに 1 回だけ計算）。大ヨー（スピン中）の
    // 車は `t` 方向の実半径が車体幅ではなく車長側に達するため、車体幅だけで
    // 切る旧ゲートは真の重なりを見落とす（TASK-3-8b Stage 4 裁定 §2 F5・
    // TASK-4-1）。外接円は全ヨー角で保守的（実 OBB を必ず内包する）。
    let bounding_radius: Vec<f64> = vehicles
        .iter()
        .map(|e| {
            let d = e.vehicle.params().dimensions;
            0.5 * (d.length * d.length + d.width * d.width).sqrt()
        })
        .collect();

    // `order` に沿った累積弧長（単調非減少）。S/F 跨ぎを含む隣接距離は
    // `signed_delta_s` で符号付きに取り、ソート済みなので非負のはず
    // （数値誤差の同着に備えて `max(0.0)` でクランプする）。
    let track_length = track.length();
    let mut pos = vec![0.0_f64; n];
    for k in 1..n {
        let d = track.signed_delta_s(vehicles[order[k - 1]].coord.s, vehicles[order[k]].coord.s);
        pos[k] = pos[k - 1] + d.max(0.0);
    }

    // sweep-and-prune: 各 `k` から `s` が近い間だけ前方へ走査する（Architect 裁定
    // D1・2026-09-22: 旧実装は `s` 順で隣接する 1 台としか判定しておらず、
    // 中間に横方向へ大きく離れた第 3 の車が入ると実際に重なる 2 台を
    // 永久に見落としていた）。`k` を `0..n` すべてから独立に走査するので、
    // S/F 跨ぎの物理的な隣接ペアも「短い側」を持つ側から必ず 1 回だけ発見される
    // （もう一方の側の累積距離は `track_length` 近くまで積み上がり `s_margin` を
    // 即座に超えるので、同じペアが両側から重複検出されることはない）。
    let mut candidates: Vec<(usize, usize)> = Vec::new();
    for k in 0..n {
        for step in 1..n {
            let idx_j = k + step;
            let j_local = idx_j % n;
            let wraps = (idx_j / n) as f64;
            let pos_j = pos[j_local] + wraps * track_length;
            let delta = pos_j - pos[k];
            if delta >= s_margin {
                break;
            }
            let i = order[k];
            let j = order[j_local];
            let t_gate = bounding_radius[i] + bounding_radius[j] + LATERAL_BUFFER_M;
            if (vehicles[i].coord.t - vehicles[j].coord.t).abs() >= t_gate {
                continue;
            }
            candidates.push(if i < j { (i, j) } else { (j, i) });
        }
    }
    candidates.sort_unstable();
    candidates.dedup();
    // Withdrawn cars take part in no contact (an all-false mask changes nothing).
    let gone = |i: usize| withdrawn.get(i).copied().unwrap_or(false);
    candidates.retain(|&(i, j)| !gone(i) && !gone(j));

    for (i, j) in candidates {
        let Some((depth, normal, point_xz)) = sat_overlap(&obbs[i], &obbs[j]) else {
            continue;
        };

        let y =
            (vehicles[i].vehicle.state().position.y + vehicles[j].vehicle.state().position.y) * 0.5;
        let point = Vec3::new(point_xz.x, y, point_xz.y);

        // 接触点での並進速度（`v + omega x r`）。重心の並進速度だけでは
        // 回転している車の接触点の実速度を捉えられない（Architect 裁定 D2）。
        let point_velocity = |idx: usize| -> Vec2 {
            let state = vehicles[idx].vehicle.state();
            let r = point - state.position;
            (state.velocity + state.angular_velocity.cross(r)).xz()
        };
        let vel_i = point_velocity(i);
        let vel_j = point_velocity(j);
        // 接近速度（正 = 近づいている）。`normal` は i -> j 向きなので、
        // j が i に近づく方向の相対速度成分は `-(vel_j - vel_i)・normal`。
        let closing_speed = -(vel_j - vel_i).dot(normal);

        let mass_i = vehicles[i].vehicle.params().mass.total_kg;
        let mass_j = vehicles[j].vehicle.params().mass.total_kg;
        let reduced_mass = (mass_i * mass_j) / (mass_i + mass_j);
        // 臨界減衰（ζ=1）: c = 2 * sqrt(k * m)。
        let damping = 2.0 * (PENALTY_STIFFNESS_N_PER_M * reduced_mass).sqrt();

        let force_mag =
            (PENALTY_STIFFNESS_N_PER_M * depth + damping * closing_speed.max(0.0)).max(0.0);
        if force_mag <= 0.0 {
            continue;
        }

        let force_on_j = normal * force_mag;
        let force_on_i = -force_on_j;

        out[i].push(ContactWrench {
            force: force_on_i.to_xz(),
            point,
        });
        out[j].push(ContactWrench {
            force: force_on_j.to_xz(),
            point,
        });
    }

    out
}

// TASK-4-1（F5・2026-09-24）回帰テスト。`compute_external_forces` は
// `pub(crate)` のため `crates/sim-core/tests/` からは呼べない
// （`VehicleEntry` 自体は公開だが、本関数は crate 外に出していない）。
// 変更対象そのものを直接検証できるよう、同一クレート内のユニットテストとして置く。
#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::FRAC_PI_2;
    use std::path::PathBuf;

    use sim_track::load_track;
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

    fn entry_at(x: f64, z: f64, yaw: f64, s: f64, t: f64) -> VehicleEntry {
        let vehicle = Vehicle::new(params(), Vec3::new(x, 0.3, z), yaw).expect("valid vehicle");
        VehicleEntry {
            vehicle,
            coord: sim_track::TrackCoord::new(s, t),
            laps_completed: 0,
            last_crossing: sim_track::LapCrossing::None,
        }
    }

    /// (a) 再現: 車体幅だけのゲート（旧実装）は捨てるが、外接円ゲート
    /// （新実装）は候補として残し、SAT が実際の重なりを検出する配置。
    ///
    /// `gt_proto_a`: length=4.72 / width=2.05。
    /// - 旧 `t_gate` = (2.05+2.05)/2 + 1.0 = 3.05 m
    /// - 新 `t_gate` = 2 * 0.5*sqrt(4.72² + 2.05²) + 1.0 ≈ 6.146 m
    /// - 真の SAT 重なり境界（yaw 差 90°）= half_width(1.025) + half_length(2.36) = 3.385 m
    ///
    /// `Δt = 3.2 m` は `3.05 < 3.2 < 3.385 < 6.146` を満たすので、旧ゲートでは
    /// 捨てられ・新ゲートでは候補に残り・SAT では実際に重なる。
    #[test]
    fn t_contact_f5_lateral_gate_keeps_high_yaw_overlap_candidate() {
        let track = track();
        let s = 100.0;
        let dt = 3.2;
        let a = entry_at(0.0, 0.0, 0.0, s, 0.0);
        let b = entry_at(0.0, dt, FRAC_PI_2, s, dt);

        let forces = compute_external_forces(&track, &[a, b], &[]);

        assert_eq!(
            forces[0].len(),
            1,
            "外接円ゲートは大ヨー車との実重なりを候補として残すはず（車 0）"
        );
        assert_eq!(
            forces[1].len(),
            1,
            "外接円ゲートは大ヨー車との実重なりを候補として残すはず（車 1）"
        );
        assert!(
            forces[0][0].force.length() > 0.0 && forces[1][0].force.length() > 0.0,
            "SAT が実重なりを検出し非ゼロの接触力を出すはず"
        );
    }

    /// (a) の対照: 車体を通常姿勢（yaw ≈ 0）に戻すと、同じ `Δt = 3.2 m` は
    /// 旧ゲート・新ゲートのどちらでも「重ならない」と正しく判定される
    /// （新ゲートが誤って過検出しないことの確認）。
    #[test]
    fn t_contact_f5_lateral_gate_still_rejects_non_overlapping_normal_attitude() {
        let track = track();
        let s = 100.0;
        let dt = 3.2;
        let a = entry_at(0.0, 0.0, 0.0, s, 0.0);
        let b = entry_at(0.0, dt, 0.0, s, dt);

        let forces = compute_external_forces(&track, &[a, b], &[]);

        assert!(forces[0].is_empty() && forces[1].is_empty());
    }
}

#[cfg(test)]
mod recoverer_rear_frozen_fixture {
    mod geom { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../recoverer-rear-geometry.rs")); }
    use super::*;
    use sim_vehicle::{ControlInput, FlatGround, Vehicle, VehicleParams};

    fn car(name: &str, x: f64, z: f64, fx: f64, fz: f64, vx: f64, vz: f64) -> VehicleEntry {
        let data=match name {
            "flare"=>include_str!("../../../assets/vehicles/gt3_flare.spec.json"),
            _=>include_str!("../../../assets/vehicles/gt3_ridge.spec.json"),
        };
        let p=VehicleParams::from_json_str(data).unwrap();
        let h=p.mass.cg_height;
        let v=Vehicle::new_with_velocity(p,Vec3::new(x,h,z),-fz.atan2(fx),Vec3::new(vx,0.,vz)).unwrap();
        VehicleEntry { vehicle:v, coord:sim_track::TrackCoord::new(3290.9+x,z),
            laps_completed:0, last_crossing:sim_track::LapCrossing::None }
    }

    // Small controlled physical replay: exact horizontal pose and velocity from the
    // witness, stock GT3 specs/tyres/force solver but not a warm session checkpoint.
    fn trial(brake: bool, moving_away: bool) -> (usize,f64,f64) {
        let track=sim_track::load_track(std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json")).unwrap();
        let d = if moving_away {-1.} else {1.};
        let mut cars=[
            car("flare",0.,0.,-0.96583174245,-0.25916991583,-2.198760373*d,-1.094000217*d),
            car("ridge",-6.527587685,-1.326293670,0.99206253,0.12574552,0.01999794,-0.00300023)
        ];
        let initial_body=|entry: &VehicleEntry| -> geom::Body {
            let car=&entry.vehicle;
            let s=car.state();
            let yaw=s.yaw();
            geom::Body { center:[s.position.x,s.position.z], forward:[yaw.cos(),-yaw.sin()],
                half:[car.params().dimensions.length/2.,car.params().dimensions.width/2.],
                vel:[s.velocity.x,s.velocity.z] }
        };
        // Fixture holds an emergency stop to t+1.5, not a production restart rule.
        let intercept = brake && geom::rear_conflict(initial_body(&cars[0]),initial_body(&cars[1]),[1.,0.]).is_some();
        let ground=FlatGround::asphalt(0.);
        let dt=1./240.;
        let mut contacts=0;let mut impulse=0.;
        for k in 0..360 {
            let forces=compute_external_forces(&track,&cars,&[]);
            if !forces[0].is_empty() {
                contacts+=1;
                impulse+=forces[0].iter().map(|w| w.force.length()).sum::<f64>()*dt;
            }
            let stopping=intercept && k>=43;
            let ego=ControlInput{steer:0.,throttle:if stopping {0.}else{0.5},
                brake:if stopping {0.50}else{0.},clutch:0.,gear:1,drs:false};
            let hold=ControlInput{steer:0.,throttle:0.,brake:0.35,clutch:0.,gear:1,drs:false};
            for (i,input) in [ego,hold].iter().enumerate() {
                cars[i].vehicle.step(input,&ground,&forces[i],dt);
                let pos=cars[i].vehicle.state().position;
                cars[i].coord=sim_track::TrackCoord::new(3290.9+pos.x,pos.z);
            }
        }
        (contacts,impulse,cars[0].vehicle.state().position.x)
    }
    #[test]
    fn rearward_recovery_roll_can_brake_before_a_stopped_car() {
        let plain=trial(false,false);
        let guarded=trial(true,false);
        eprintln!("unbraked {:?}, brake {:?}",plain,guarded);
        assert!(plain.0>0&&plain.1>0.);
        assert_eq!(guarded.0,0);
        assert_eq!(trial(false,true),trial(true,true),"moving away must remain bit-identical");
    }
    #[test]
    fn forward_aligned_backslide_stops_and_can_resume_in_existing_first_gear() {
        let track=sim_track::load_track(std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/tracks/aoyama_ring.track.json")).unwrap();
        let mut cars=[
            car("flare",0.,0.,1.,0.,-2.198760373,-1.094000217),
            car("ridge",-6.527587685,-1.326293670,0.99206253,0.12574552,0.01999794,-0.00300023),
        ];
        let ground=FlatGround::asphalt(0.);
        let dt=1./240.;
        let shape=|entry:&VehicleEntry| -> geom::Body{
            let car=&entry.vehicle;let s=car.state();let yaw=s.yaw();
            geom::Body{center:[s.position.x,s.position.z],forward:[yaw.cos(),-yaw.sin()],
                half:[car.params().dimensions.length/2.,car.params().dimensions.width/2.],
                vel:[s.velocity.x,s.velocity.z]}
        };
        assert!(geom::rear_conflict(shape(&cars[0]),shape(&cars[1]),[1.,0.]).is_some());
        let mut released=None;
        let mut min_x=0.0_f64;
        for k in 0..600 {
            let forces=compute_external_forces(&track,&cars,&[]);
            assert!(forces[0].is_empty(),"unexpected contact at {k}");
            let own=shape(&cars[0]);let peer=shape(&cars[1]);
            let safe=geom::forward_clear_frozen(own,peer);
            if k>=43 && released.is_none() && own.vel[0].hypot(own.vel[1])<0.35 && safe {
                released=Some(k);
            }
            let stop=k>=43 && released.is_none();
            let ego=ControlInput{steer:0.,throttle:if stop {0.}else{0.5},
                brake:if stop {0.50}else{0.},clutch:0.,gear:1,drs:false};
            let hold=ControlInput{steer:0.,throttle:0.,brake:0.35,clutch:0.,gear:1,drs:false};
            for (i,input) in [ego,hold].iter().enumerate(){
                cars[i].vehicle.step(input,&ground,&forces[i],dt);
                let pos=cars[i].vehicle.state().position;
                cars[i].coord=sim_track::TrackCoord::new(3290.9+pos.x,pos.z);
            }
            min_x=min_x.min(cars[0].vehicle.state().position.x);
        }
        let tick=released.expect("known forward escape must not deadlock");
        assert!(tick<240);
        assert!(cars[0].vehicle.state().position.x>min_x+1.5);
        eprintln!("restart at {:.3}s, stopped x {:.3}m, final x {:.3}m",tick as f64*dt,min_x,cars[0].vehicle.state().position.x);
    }
}
