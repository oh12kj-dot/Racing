//! 多車 traffic 候補索引（TASK-4-7b A-1）。
//!
//! `World::step_sim_tick_with_overrides` が `neighbours`（同一 tick の全車真値）を
//! 組んだ直後・Driver ループの前に 1 回だけ [`build_order`] で `(s, 添字)` 辞書順の
//! 索引を作る（60 Hz 側）。`contact.rs` の 240 Hz sweep-and-prune ソートとは
//! 独立で流用しない。各車の候補は [`collect_candidates`] が索引上を循環歩行して集める。

use sim_driver::NeighbourTruth;
use sim_track::Track;

/// 前方探索窓 [m]。
pub(crate) const CORE_FWD_WINDOW_M: f64 = 750.0;
/// 後方探索窓 [m]。
pub(crate) const CORE_REAR_WINDOW_M: f64 = 50.0;
/// 前方候補の最大収集件数。
pub(crate) const CORE_SCAN_CAP_FWD: usize = 12;
/// 後方候補の最大収集件数。
pub(crate) const CORE_SCAN_CAP_REAR: usize = 4;

/// `neighbours` の添字を `(s, 添字)` の辞書順でソートした索引を作る。
///
/// `order` は呼び出し側の使い回しバッファ（毎 tick 再確保しない）。
pub(crate) fn build_order(order: &mut Vec<usize>, neighbours: &[NeighbourTruth]) {
    order.clear();
    order.extend(0..neighbours.len());
    order.sort_by(|&a, &b| {
        neighbours[a]
            .s
            .partial_cmp(&neighbours[b].s)
            .unwrap_or(core::cmp::Ordering::Equal)
            .then(a.cmp(&b))
    });
}

/// 車 `i` の traffic 候補を `scratch` へ詰める（前方 → 後方。前方は `ds` 昇順、
/// 後方は `|ds|` 昇順の歩行順）。
///
/// `order` は [`build_order`] が作った索引。`order.len() <= 1`（自車のみ）なら
/// 候補は空のまま返す。
pub(crate) fn collect_candidates(
    i: usize,
    order: &[usize],
    neighbours: &[NeighbourTruth],
    track: &Track,
    scratch: &mut Vec<NeighbourTruth>,
) {
    scratch.clear();
    let n = order.len();
    if n <= 1 {
        return;
    }
    let pos = match order.iter().position(|&idx| idx == i) {
        Some(p) => p,
        None => return,
    };
    let s_i = neighbours[i].s;

    // 前方: 0 <= ds <= CORE_FWD_WINDOW_M の間、最大 CORE_SCAN_CAP_FWD 件。
    let mut p = pos;
    let mut steps = 0usize;
    let mut fwd_count = 0usize;
    while steps < n - 1 && fwd_count < CORE_SCAN_CAP_FWD {
        p = (p + 1) % n;
        steps += 1;
        let j = order[p];
        if j == i {
            continue;
        }
        let ds = track.signed_delta_s(s_i, neighbours[j].s);
        if !(0.0..=CORE_FWD_WINDOW_M).contains(&ds) {
            break;
        }
        scratch.push(neighbours[j]);
        fwd_count += 1;
    }

    // 後方: -CORE_REAR_WINDOW_M <= ds < 0 の間、最大 CORE_SCAN_CAP_REAR 件。
    let mut p = pos;
    let mut steps = 0usize;
    let mut rear_count = 0usize;
    while steps < n - 1 && rear_count < CORE_SCAN_CAP_REAR {
        p = (p + n - 1) % n;
        steps += 1;
        let j = order[p];
        if j == i {
            continue;
        }
        let ds = track.signed_delta_s(s_i, neighbours[j].s);
        if !(-CORE_REAR_WINDOW_M..0.0).contains(&ds) {
            break;
        }
        scratch.push(neighbours[j]);
        rear_count += 1;
    }
}
