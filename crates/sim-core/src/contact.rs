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

/// A read-only observation of one positive-force vehicle contact.
/// The wrenches are copied from the values sent to the vehicle solver.
#[derive(Clone, Copy, Debug)]
pub struct ContactPair {
    /// First vehicle ID (lower ID).
    pub a: usize,
    /// Second vehicle ID (higher ID).
    pub b: usize,
    /// Magnitude of the force actually applied, in newtons.
    pub force_n: f64,
    /// Relative approach speed at the contact point, in metres per second.
    pub closing_mps: f64,
    /// Penetration depth, in metres.
    pub depth_m: f64,
    /// Contact point in world coordinates.
    pub point: Vec3,
    /// Contact normal pointing from the first car towards the second.
    pub normal: Vec3,
    /// Wrench actually applied to the first car.
    pub wrench_a: ContactWrench,
    /// Wrench actually applied to the second car.
    pub wrench_b: ContactWrench,
    /// Longitudinal contact coordinate relative to the box centre of `a`.
    pub local_x_a: f64,
    /// Longitudinal contact coordinate relative to the box centre of `b`.
    pub local_x_b: f64,
    /// Collision-box length of `a`, in metres.
    pub length_a: f64,
    /// Collision-box length of `b`, in metres.
    pub length_b: f64,
    /// Signed track distance from `a` to `b`, in metres.
    pub signed_delta_s: Option<f64>,
}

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
        let body = entry.vehicle.params().collision_box();
        Obb {
            center: state.position.xz() + forward * body.center_x,
            forward,
            right: forward.perp(),
            half_length: body.length * 0.5,
            half_width: body.width * 0.5,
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
    compute_external_forces_observed(track, vehicles, withdrawn, None)
}

/// Sort key comparison that keeps the comparator a total preorder when a value is NaN:
/// two non-NaN values compare by `finite` (the caller's `partial_cmp`, unchanged, so every
/// order without NaN is bit-identical to before), NaN sorts after every non-NaN value and
/// equal to another NaN. `sort_by` may panic on a comparator that is not a total order
/// (audit A3-3ab-09). Not `f64::total_cmp`: that orders -0.0 before 0.0 and would change the
/// order of such ties.
pub(crate) fn nan_last(
    a: f64,
    b: f64,
    finite: impl FnOnce() -> core::cmp::Ordering,
) -> core::cmp::Ordering {
    match (a.is_nan(), b.is_nan()) {
        (false, false) => finite(),
        (true, true) => core::cmp::Ordering::Equal,
        (true, false) => core::cmp::Ordering::Greater,
        (false, true) => core::cmp::Ordering::Less,
    }
}

/// Optional consequence sample from calculated vehicle-to-vehicle wrench and point closing
/// velocity, never from render geometry, trajectory estimates, or proximity.
pub(crate) fn compute_external_forces_observed(
    track: &Track,
    vehicles: &[VehicleEntry],
    withdrawn: &[bool],
    loss: Option<&mut [f64]>,
) -> Vec<Vec<ContactWrench>> {
    compute_external_forces_inner(track, vehicles, withdrawn, loss, None, |_, _, _| {})
}

/// Failure to reserve observation storage before advancing the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PairObservationError {
    /// The required capacity overflows or cannot be allocated.
    Capacity,
    /// A recorded contact disagreed with the wrench selected by the solver.
    WrenchMismatch,
}

/// One physics-step contact within a simulation tick.
#[derive(Clone, Copy, Debug)]
pub struct ContactSubstep {
    /// Zero-based physics step inside the simulation tick.
    pub substep: u8,
    /// Original same-instant contact and collision-box geometry.
    pub pair: ContactPair,
}

pub(crate) fn maximum_pairs(vehicle_count: usize) -> Result<usize, PairObservationError> {
    vehicle_count
        .checked_mul(vehicle_count.saturating_sub(1))
        .map(|n| n / 2)
        .ok_or(PairObservationError::Capacity)
}

/// Reserve before a simulation tick. A failure leaves prior observations intact.
pub(crate) fn prepare_pair_storage(
    pairs: &mut Vec<ContactPair>,
    vehicle_count: usize,
) -> Result<(), PairObservationError> {
    let maximum = maximum_pairs(vehicle_count)?;
    pairs
        .try_reserve(maximum.saturating_sub(pairs.len()))
        .map_err(|_| PairObservationError::Capacity)
}

/// Observe pairs without feeding any observation back into force calculation.
/// The caller must reserve enough pair storage before advancing the tick.
#[cfg(test)]
pub(crate) fn compute_external_forces_with_pairs(
    track: &Track,
    vehicles: &[VehicleEntry],
    withdrawn: &[bool],
    loss: Option<&mut [f64]>,
    pairs: &mut Vec<ContactPair>,
) -> Result<Vec<Vec<ContactWrench>>, PairObservationError> {
    compute_external_forces_with_pairs_observed(
        track,
        vehicles,
        withdrawn,
        loss,
        pairs,
        |_, _, _| {},
    )
}

pub(crate) fn compute_external_forces_with_pairs_observed<F: FnMut(usize, usize, f64)>(
    track: &Track,
    vehicles: &[VehicleEntry],
    withdrawn: &[bool],
    loss: Option<&mut [f64]>,
    pairs: &mut Vec<ContactPair>,
    observe: F,
) -> Result<Vec<Vec<ContactWrench>>, PairObservationError> {
    if pairs.capacity() < maximum_pairs(vehicles.len())? {
        return Err(PairObservationError::Capacity);
    }
    pairs.clear();
    let forces =
        compute_external_forces_inner(track, vehicles, withdrawn, loss, Some(&mut *pairs), observe);
    // This is an observation after the solver has finished, not an input to it.
    for pair in pairs {
        pair.force_n = pair.wrench_a.force.length();
    }
    Ok(forces)
}

pub(crate) fn compute_external_forces_pairs<F: FnMut(usize, usize, f64)>(
    track: &Track,
    vehicles: &[VehicleEntry],
    withdrawn: &[bool],
    loss: Option<&mut [f64]>,
    pair: F,
) -> Vec<Vec<ContactWrench>> {
    compute_external_forces_inner(track, vehicles, withdrawn, loss, None, pair)
}

fn compute_external_forces_inner<F: FnMut(usize, usize, f64)>(
    track: &Track,
    vehicles: &[VehicleEntry],
    withdrawn: &[bool],
    mut loss: Option<&mut [f64]>,
    mut pairs: Option<&mut Vec<ContactPair>>,
    mut pair: F,
) -> Vec<Vec<ContactWrench>> {
    let n = vehicles.len();
    let mut out = vec![Vec::new(); n];
    if n < 2 {
        return out;
    }

    // ブロードフェーズ: `coord.s` でソートした添字列（sweep-and-prune）。
    // 同一入力なら同一順序（`sort_by` は安定ソート）。NaN の車は末尾（`nan_last`）。
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| {
        let (sa, sb) = (vehicles[a].coord.s, vehicles[b].coord.s);
        nan_last(sa, sb, || {
            sa.partial_cmp(&sb).unwrap_or(core::cmp::Ordering::Equal)
        })
    });

    let max_dim = vehicles
        .iter()
        .map(|e| {
            // From the CG (`coord`) to the farther end of the box, doubled.
            let b = e.vehicle.params().collision_box();
            (b.length + 2.0 * b.center_x.abs()).max(b.width)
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
            let b = e.vehicle.params().collision_box();
            b.center_x.abs() + 0.5 * (b.length * b.length + b.width * b.width).sqrt()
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

        if let Some(loss) = loss.as_deref_mut() {
            let closing_energy = 0.5 * reduced_mass * closing_speed * closing_speed;
            // Both predicates matter: deep static overlaps and high-speed tangential
            // scrapes must not manufacture longitudinal damage. This is conservative
            // tuning for the existing penalty solver, not a crash-rating model.
            if force_mag >= 100_000.0 && closing_speed >= 8.0 && closing_energy >= 24_000.0 {
                let limited =
                    0.06 + 0.06 * ((closing_energy - 24_000.0) / 80_000.0).clamp(0.0, 1.0);
                loss[i] = loss[i].max(limited);
                loss[j] = loss[j].max(limited);
            }
        }
        let force_on_j = normal * force_mag;
        let force_on_i = -force_on_j;
        pair(i, j, force_on_j.to_xz().length());

        out[i].push(ContactWrench {
            force: force_on_i.to_xz(),
            point,
        });
        out[j].push(ContactWrench {
            force: force_on_j.to_xz(),
            point,
        });
        if let Some(pairs) = pairs.as_deref_mut() {
            // Recording only: check both actual positions at this physics
            // substep. The solver's candidate coordinates may be stale or
            // unprojectable. Never use them to manufacture a contact order.
            let (a_coord, a_valid, _) = track.world_to_track_checked(
                vehicles[i].vehicle.state().position,
                Some(vehicles[i].coord.s),
            );
            let (b_coord, b_valid, _) = track.world_to_track_checked(
                vehicles[j].vehicle.state().position,
                Some(vehicles[j].coord.s),
            );
            pairs.push(ContactPair {
                a: i,
                b: j,
                force_n: 0.0,
                closing_mps: closing_speed,
                depth_m: depth,
                point,
                normal: normal.to_xz(),
                wrench_a: out[i][out[i].len() - 1],
                wrench_b: out[j][out[j].len() - 1],
                local_x_a: (point_xz - obbs[i].center).dot(obbs[i].forward),
                local_x_b: (point_xz - obbs[j].center).dot(obbs[j].forward),
                length_a: obbs[i].half_length * 2.0,
                length_b: obbs[j].half_length * 2.0,
                signed_delta_s: (a_valid && b_valid)
                    .then(|| track.signed_delta_s(a_coord.s, b_coord.s)),
            });
        }
    }

    out
}

// TASK-4-1（F5・2026-09-24）回帰テスト。`compute_external_forces` は
// `pub(crate)` のため `crates/sim-core/tests/` からは呼べない
// （`VehicleEntry` 自体は公開だが、本関数は crate 外に出していない）。
// 変更対象そのものを直接検証できるよう、同一クレート内のユニットテストとして置く。
#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    use std::f64::consts::{FRAC_PI_2, PI};
    use std::path::PathBuf;

    use sim_track::load_track;
    use sim_vehicle::{Vehicle, VehicleParams};

    const SPEC_JSON: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");

    /// A3-3ab-09: the broad-phase order is the `partial_cmp` order (stable, -0.0 tied with 0.0)
    /// for non-NaN values, and a NaN no longer breaks the total order `sort_by` needs.
    #[test]
    fn nan_last_keeps_the_finite_order_and_puts_nan_last() {
        let sort = |v: &[f64]| {
            let mut order: Vec<usize> = (0..v.len()).collect();
            order.sort_by(|&a, &b| {
                nan_last(v[a], v[b], || {
                    v[a].partial_cmp(&v[b])
                        .unwrap_or(core::cmp::Ordering::Equal)
                })
            });
            order
        };
        // -0.0 and 0.0 tie and keep their input order (total_cmp would swap 2 and 1).
        assert_eq!(sort(&[3.0, 0.0, -0.0, 1.0]), vec![1, 2, 3, 0]);
        let mut v: Vec<f64> = (0..40).map(|i| f64::from((i * 17) % 23)).collect();
        v[5] = f64::NAN;
        v[30] = f64::NAN;
        let order = sort(&v);
        assert_eq!(&order[38..], &[5, 30]);
        assert!(order[..38].windows(2).all(|w| v[w[0]] <= v[w[1]]));
    }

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

    /// The 19 cars of the three shipped classes; each has its own collision box.
    pub(crate) fn bundled() -> Vec<VehicleParams> {
        let mut names: Vec<String> = ["crest", "flare", "ridge", "mesa", "ion"]
            .map(|n| format!("gt3_{n}"))
            .to_vec();
        names.extend(
            [
                "supra",
                "z",
                "mustang",
                "m2",
                "718",
                "r8",
                "gtr",
                "fl5",
                "gr86",
                "zr1",
                "camaro_zl1",
                "db11",
                "mc20",
            ]
            .map(|n| format!("road_{n}")),
        );
        names.push("formula_x".into());
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/vehicles");
        names
            .iter()
            .map(|n| VehicleParams::from_json_file(dir.join(format!("{n}.spec.json"))).unwrap())
            .collect()
    }

    /// Stage 2 V1: the box leaves every baked line and dive limit valid, and a spec without one
    /// keeps its dimensions centred on the CG.
    #[test]
    fn a_collision_box_does_not_change_the_spec_hash() {
        for p in bundled() {
            assert!(p.collision.is_some(), "{}", p.name);
            let mut plain = p.clone();
            plain.collision = None;
            assert_eq!(crate::spec_hash(&p), crate::spec_hash(&plain), "{}", p.name);
            let (b, d) = (plain.collision_box(), plain.dimensions);
            assert_eq!(
                (b.center_x, b.length, b.width, b.height),
                (0.0, d.length, d.width, d.height)
            );
            let mut wrong = p.clone();
            wrong.collision.as_mut().unwrap().center_x = p.dimensions.length;
            assert!(wrong.validate().is_err(), "the CG must stay inside the box");
        }
    }

    /// Stage 2 V2: nose to tail, nose to nose, tail to tail and nose to side, contact starts where
    /// the two bodies end. A box centred on the CG fails this for every off-centre car.
    #[test]
    fn off_centre_bodies_touch_where_they_end() {
        let track = track();
        let cars = bundled();
        let entry = |p: &VehicleParams, x: f64, yaw: f64| VehicleEntry {
            vehicle: Vehicle::new(p.clone(), Vec3::new(x, 0.3, 0.0), yaw).unwrap(),
            ..entry_at(x, 0.0, yaw, 100.0 + x, 0.0)
        };
        for (i, a) in cars.iter().enumerate() {
            let b = &cars[(i + 1) % cars.len()];
            let ends = |p: &VehicleParams| {
                let c = p.collision_box();
                (c.length * 0.5 + c.center_x, c.length * 0.5 - c.center_x)
            };
            let ((a_nose, a_tail), (b_nose, b_tail)) = (ends(a), ends(b));
            for (yaw_a, yaw_b, reach) in [
                (0.0, 0.0, a_nose + b_tail),
                (0.0, PI, a_nose + b_nose),
                (PI, 0.0, a_tail + b_tail),
                (0.0, FRAC_PI_2, a_nose + b.collision_box().width * 0.5),
            ] {
                let touching = |x: f64| {
                    let f = compute_external_forces(
                        &track,
                        &[entry(a, 0.0, yaw_a), entry(b, x, yaw_b)],
                        &[],
                    );
                    !f[0].is_empty()
                };
                let what = format!("{} yaw {yaw_a} - {} yaw {yaw_b}", a.name, b.name);
                assert!(!touching(reach + 0.01), "{what}: early");
                assert!(touching(reach - 0.01), "{what}: late");
            }
        }
    }

    fn entry_at(x: f64, z: f64, yaw: f64, s: f64, t: f64) -> VehicleEntry {
        let vehicle = Vehicle::new(params(), Vec3::new(x, 0.3, z), yaw).expect("valid vehicle");
        VehicleEntry {
            vehicle,
            coord: sim_track::TrackCoord::new(s, t),
            laps_completed: 0,
            line_count: sim_track::LineCounter::default(),
            last_crossing: sim_track::LapCrossing::None,
        }
    }

    fn wrench_bits(w: &ContactWrench) -> [u64; 6] {
        [
            w.force.x.to_bits(),
            w.force.y.to_bits(),
            w.force.z.to_bits(),
            w.point.x.to_bits(),
            w.point.y.to_bits(),
            w.point.z.to_bits(),
        ]
    }

    #[test]
    fn pair_observation_preserves_solver_wrenches_and_withdrawal() {
        let tr = track();
        let field = [
            entry_at(0.0, 0.0, 0.0, 100.0, 0.0),
            entry_at(1.0, 0.0, 0.0, 101.0, 0.0),
            entry_at(2.0, 0.0, 0.0, 102.0, 0.0),
        ];
        let mut unprepared = Vec::new();
        let mut unchanged_loss = [0.0; 3];
        assert!(matches!(
            compute_external_forces_with_pairs(
                &tr,
                &field,
                &[],
                Some(&mut unchanged_loss),
                &mut unprepared
            ),
            Err(PairObservationError::Capacity)
        ));
        assert!(unprepared.is_empty());
        assert_eq!(unchanged_loss, [0.0; 3]);
        for withdrawn in [[false, false, false], [false, true, false]] {
            let mut original_loss = [0.0; 3];
            let mut observed_loss = [0.0; 3];
            let original =
                compute_external_forces_observed(&tr, &field, &withdrawn, Some(&mut original_loss));
            let mut pairs = Vec::new();
            prepare_pair_storage(&mut pairs, field.len()).unwrap();
            let reserved_capacity = pairs.capacity();
            let observed = compute_external_forces_with_pairs(
                &tr,
                &field,
                &withdrawn,
                Some(&mut observed_loss),
                &mut pairs,
            )
            .unwrap();
            assert_eq!(pairs.capacity(), reserved_capacity);
            assert_eq!(
                original_loss.map(f64::to_bits),
                observed_loss.map(f64::to_bits)
            );
            for (before, after) in original.iter().zip(&observed) {
                assert_eq!(
                    before.iter().map(wrench_bits).collect::<Vec<_>>(),
                    after.iter().map(wrench_bits).collect::<Vec<_>>()
                );
            }
            let expected = if withdrawn[1] {
                vec![(0, 2)]
            } else {
                vec![(0, 1), (0, 2), (1, 2)]
            };
            assert_eq!(
                pairs.iter().map(|p| (p.a, p.b)).collect::<Vec<_>>(),
                expected
            );
            let original_pairs = pairs
                .iter()
                .map(|p| (p.a, p.b, p.force_n.to_bits()))
                .collect::<Vec<_>>();
            assert_eq!(
                prepare_pair_storage(&mut pairs, usize::MAX),
                Err(PairObservationError::Capacity)
            );
            assert_eq!(
                original_pairs,
                pairs
                    .iter()
                    .map(|p| (p.a, p.b, p.force_n.to_bits()))
                    .collect::<Vec<_>>()
            );
            for p in pairs {
                assert!(p.depth_m > 0.0 && p.normal.length() > 0.99);
                assert_eq!(p.closing_mps, 0.0);
                assert_eq!(p.force_n.to_bits(), p.wrench_a.force.length().to_bits());
                assert_eq!(p.point, p.wrench_a.point);
                assert_eq!(p.point, p.wrench_b.point);
                assert!(observed[p.a]
                    .iter()
                    .any(|w| wrench_bits(w) == wrench_bits(&p.wrench_a)));
                assert!(observed[p.b]
                    .iter()
                    .any(|w| wrench_bits(w) == wrench_bits(&p.wrench_b)));
            }
        }
        for count in 0..=1 {
            let mut pairs = Vec::new();
            prepare_pair_storage(&mut pairs, count).unwrap();
            let forces =
                compute_external_forces_with_pairs(&tr, &field[..count], &[], None, &mut pairs)
                    .unwrap();
            assert_eq!(forces.len(), count);
            assert!(forces.iter().all(Vec::is_empty));
            assert!(pairs.is_empty());
        }
    }

    #[test]
    fn pair_storage_preflight_handles_full_field_without_losing_previous_pairs() {
        let tr = track();
        let field: Vec<_> = (0..24)
            .map(|_| entry_at(0.0, 0.0, 0.0, 100.0, 0.0))
            .collect();
        let mut pairs = Vec::new();
        prepare_pair_storage(&mut pairs, 2).unwrap();
        compute_external_forces_with_pairs(&tr, &field[..2], &[], None, &mut pairs).unwrap();
        assert_eq!(pairs.len(), 1);
        let previous = (pairs[0].a, pairs[0].b, wrench_bits(&pairs[0].wrench_a));
        assert!(pairs.capacity() < 276);
        let mut loss = [0.0; 24];
        assert!(matches!(
            compute_external_forces_with_pairs(&tr, &field, &[], Some(&mut loss), &mut pairs),
            Err(PairObservationError::Capacity)
        ));
        assert_eq!(pairs.len(), 1);
        assert_eq!(
            previous,
            (pairs[0].a, pairs[0].b, wrench_bits(&pairs[0].wrench_a))
        );
        assert_eq!(loss, [0.0; 24]);

        prepare_pair_storage(&mut pairs, field.len()).unwrap();
        let capacity = pairs.capacity();
        compute_external_forces_with_pairs(&tr, &field, &[], Some(&mut loss), &mut pairs).unwrap();
        assert_eq!(pairs.len(), 276);
        assert_eq!(pairs.capacity(), capacity);
        assert!(pairs
            .windows(2)
            .all(|w| (w[0].a, w[0].b) < (w[1].a, w[1].b)));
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

    #[test]
    fn consequence_accepts_substantial_actual_impact_but_not_static_overlap_or_parallel_rub() {
        let tr = track();
        let car = |x, z, vx| {
            let mut e = entry_at(x, z, 0.0, 100.0 + x, z);
            e.vehicle = Vehicle::new_with_velocity(
                params(),
                Vec3::new(x, 0.3, z),
                0.0,
                Vec3::new(vx, 0.0, 0.0),
            )
            .unwrap();
            e
        };
        for (a, b, expect_loss, withdrawn) in [
            (
                car(0.0, 0.0, 38.0),
                car(4.60, 0.0, 22.0),
                true,
                [false, false],
            ),
            (
                car(0.0, 0.0, 32.0),
                car(4.60, 0.0, 30.0),
                false,
                [false, false],
            ),
            (
                car(0.0, 0.0, 30.0),
                car(0.0, 1.98, 27.0),
                false,
                [false, false],
            ),
            (
                car(0.0, 0.0, 0.0),
                car(3.80, 0.0, 0.0),
                false,
                [false, false],
            ),
            (
                car(0.0, 0.0, 38.0),
                car(6.00, 0.0, 22.0),
                false,
                [false, false],
            ),
            (
                car(0.0, 0.0, 38.0),
                car(4.60, 0.0, 22.0),
                false,
                [false, true],
            ),
        ] {
            let field = [a, b];
            let mut loss = [0.0_f64; 2];
            let existing = compute_external_forces(&tr, &field, &withdrawn);
            let measured =
                compute_external_forces_observed(&tr, &field, &withdrawn, Some(&mut loss));
            let mut pair_loss = [0.0_f64; 2];
            let mut pairs = Vec::new();
            prepare_pair_storage(&mut pairs, field.len()).unwrap();
            let observed = compute_external_forces_with_pairs(
                &tr,
                &field,
                &withdrawn,
                Some(&mut pair_loss),
                &mut pairs,
            )
            .unwrap();
            assert_eq!(existing, measured);
            assert_eq!(measured, observed);
            for (before, after) in measured.iter().zip(&observed) {
                assert_eq!(
                    before.iter().map(wrench_bits).collect::<Vec<_>>(),
                    after.iter().map(wrench_bits).collect::<Vec<_>>()
                );
            }
            assert_eq!(loss.map(f64::to_bits), pair_loss.map(f64::to_bits));
            assert_eq!(pairs.len(), measured[0].len());
            if let Some(pair) = pairs.first() {
                assert_eq!(
                    pair.force_n.to_bits(),
                    measured[0][0].force.length().to_bits()
                );
                if expect_loss {
                    assert!(pair.closing_mps >= 8.0);
                }
            }
            assert_eq!(loss[0], loss[1]);
            assert_eq!(loss[0] >= 0.06, expect_loss);
            assert!(loss[0] <= 0.12);
        }
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
