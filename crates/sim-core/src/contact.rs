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
    let s_margin = max_dim + BROADPHASE_BUFFER_M;

    let obbs: Vec<Obb> = vehicles.iter().map(Obb::from_entry).collect();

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
            let width_i = vehicles[i].vehicle.params().dimensions.width;
            let width_j = vehicles[j].vehicle.params().dimensions.width;
            let t_gate = (width_i + width_j) * 0.5 + LATERAL_BUFFER_M;
            if (vehicles[i].coord.t - vehicles[j].coord.t).abs() >= t_gate {
                continue;
            }
            candidates.push(if i < j { (i, j) } else { (j, i) });
        }
    }
    candidates.sort_unstable();
    candidates.dedup();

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
