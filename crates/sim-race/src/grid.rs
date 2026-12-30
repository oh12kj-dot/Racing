//! スターティンググリッドの生成。TASK-3-4 契約。
//!
//! `Grid::build` は `start_finish` を基準に **左右交互 2 列** で `N` 台ぶんの
//! [`TrackCoord`] を決定的に生成する。トラック形状（`Track::wrap_s` /
//! `Track::signed_delta_s`）以外の一切を呼び出し側から**閉包**として受け取る:
//! `sim-race` は `sim-line`（`Corridor` / `Trajectory`）を知らない
//! （`lib.rs` の依存契約）ため、白線境界と基準線横位置を関数として渡してもらう。
//!
//! 列間の縦方向オフセットと左右列の横方向分離は、いずれも**定数表ではなく
//! 車体寸法から導出した係数**で決める（TASK-3-4 契約「グリッド枠を定数表で
//! ハードコードしない」）。各スロットは、白線境界の内側へ車半幅ぶんの余白を
//! 確保できないと判明した時点で `Err` を返す（クランプで押し込まない）。

use sim_track::{Track, TrackCoord};

/// 同じ列（左または右）内でのスロット間の縦方向（`s`）間隔を車長の何倍に
/// 取るか。`1.0` だと前後の車がちょうど車長ぶんの隙間なしで並ぶため、`2.0`
/// （車長 1 台ぶんの隙間を残す）を既定とする。トラック固有の数値を
/// 埋め込まない、車体寸法だけから決まる係数。
///
/// 左右 2 列は縦方向に**半列分だけ千鳥（互い違い）に**配置する
/// （実際のグリッドと同じ配列）。これは見た目の再現だけでなく、
/// `d_lat`（横方向振幅）がステアリング機構飽和の制約で小さく抑えられている
/// 場合に、同じ `s` で横に並ぶ 2 台の中心間距離が車体対角長を割り込む
/// （左右分離だけでは対角長を確保できない）ことを防ぐために**必須**である。
pub const ROW_SPACING_FACTOR: f64 = 2.0;

/// 先頭列（ポールポジション）と S/F ラインとの間に残す縦方向ギャップを、
/// 車長の何倍に取るか。ライン上に頭を出さないための余裕。
pub const HEAD_GAP_FACTOR: f64 = 1.0;

/// 左右 2 列の間に、車幅の合計に加えて残す横方向の安全マージン [m]。
/// [`sim_line::Corridor`] の `DEFAULT_SAFETY_M`（白線とのマージン）と
/// 同じ桁の値を、独立した定数として持つ（`sim-race` は `sim-line` に
/// 依存しない）。
pub const LATERAL_SAFETY_M: f64 = 0.15;

/// S/F ラインより手前と判定するための最小許容量 [m]。N4 の assert に使う。
const ON_LINE_EPS_M: f64 = 1e-6;

/// [`build`] の失敗。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GridError {
    /// 台数がゼロ。
    EmptyGrid,
    /// 車体寸法が非有限または非正。
    InvalidDimensions {
        /// 問題のあったフィールド名。
        field: &'static str,
        /// 実際の値。
        value: f64,
    },
    /// `d_lat` が車半幅 + 安全マージンを左右に確保するには小さすぎる
    /// （左右 2 列が重なる）。
    InsufficientLateralSeparation {
        /// 与えられた `d_lat`。
        d_lat: f64,
        /// 重ならずに済む最小の `d_lat`。
        required: f64,
    },
    /// あるスロットで、白線境界の内側に車半幅ぶんの余白を確保できなかった。
    InsufficientWidth {
        /// 0 始まりのスロット番号。
        slot: usize,
        /// そのスロットの弧長。
        s: f64,
        /// 車半幅を確保するのに必要な白線内側の幅。
        needed_m: f64,
        /// 実際に確保できた幅（負なら白線の内外が逆転＝極端に狭い）。
        available_m: f64,
    },
}

impl core::fmt::Display for GridError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            GridError::EmptyGrid => write!(f, "grid requires at least one car"),
            GridError::InvalidDimensions { field, value } => {
                write!(
                    f,
                    "car dimension {field} must be finite and positive (got {value})"
                )
            }
            GridError::InsufficientLateralSeparation { d_lat, required } => write!(
                f,
                "d_lat={d_lat:.3} m is too small to separate the two columns \
                 (need >= {required:.3} m)"
            ),
            GridError::InsufficientWidth {
                slot,
                s,
                needed_m,
                available_m,
            } => write!(
                f,
                "slot {slot} at s={s:.3} cannot fit car half-width inside white bounds \
                 (needed {needed_m:.3} m, available {available_m:.3} m)"
            ),
        }
    }
}

impl std::error::Error for GridError {}

/// [`build`] の入力パラメータ。引数個数を抑えるための束ね役（意味は持たない）。
#[derive(Debug, Clone, Copy)]
pub struct GridSpec {
    /// 台数（`1..=24` を想定するが上限はここでは強制しない）。
    pub n: usize,
    /// 車体長 [m]（`VehicleParams::dimensions::length`）。
    pub car_length: f64,
    /// 車体幅 [m]（`VehicleParams::dimensions::width`）。
    pub car_width: f64,
    /// 基準線 `t_ref(s)` からの左右列の横方向振幅 [m]。
    /// ハードコードした定数表ではなく、呼び出し側が渡すパラメータ
    /// （TASK-3-4 契約: 基準線の未収束区間が残る間の暫定制約を Phase 3 の
    /// 恒久制約として呼び出し側で固定する）。
    pub d_lat: f64,
    /// S/F ラインの弧長。グリッドはここから**手前**
    /// （`signed_delta_s(start_finish_s, slot_s) < 0`）へ並ぶ。
    pub start_finish_s: f64,
}

/// [`GridSpec`] と `Track` から `N` 台ぶんのグリッド枠を決定的に生成する。
///
/// * `t_ref` — 基準走行ラインの横位置 [`sim_line::Trajectory::t_at`] 相当。
/// * `white_bounds` — 白線境界 `(t_right, t_left)`
///   [`sim_line::Corridor::white_bounds`] 相当（`t_right <= t_left`）。
///
/// 出力は `VehicleId` 昇順（＝スロット番号昇順）で、スロット `0` が
/// ポールポジション（S/F に最も近い）。奇数スロットは基準線の右側、
/// 偶数スロットは左側（`+t` が左）。純関数（乱数・時刻・内部状態を持たない）
/// なので、同じ入力に対して常にビット一致する出力を返す。
pub fn build<TRef, WhiteBounds>(
    track: &Track,
    spec: GridSpec,
    t_ref: TRef,
    white_bounds: WhiteBounds,
) -> Result<Vec<TrackCoord>, GridError>
where
    TRef: Fn(f64) -> f64,
    WhiteBounds: Fn(f64) -> (f64, f64),
{
    build_with_row_spacing(track, spec, None, t_ref, white_bounds)
}

/// [`build`] with the spacing between slots of one column given in metres (`None`:
/// [`ROW_SPACING_FACTOR`] car lengths, exactly [`build`]). The other column stays staggered by
/// half of it. APP1: a real grid puts successive positions 8 m apart (16 m within a column).
pub fn build_with_row_spacing<TRef, WhiteBounds>(
    track: &Track,
    spec: GridSpec,
    row_spacing_m: Option<f64>,
    t_ref: TRef,
    white_bounds: WhiteBounds,
) -> Result<Vec<TrackCoord>, GridError>
where
    TRef: Fn(f64) -> f64,
    WhiteBounds: Fn(f64) -> (f64, f64),
{
    let GridSpec {
        n,
        car_length,
        car_width,
        d_lat,
        start_finish_s,
    } = spec;

    if n == 0 {
        return Err(GridError::EmptyGrid);
    }
    for (field, value) in [("car_length", car_length), ("car_width", car_width)] {
        if !(value.is_finite() && value > 0.0) {
            return Err(GridError::InvalidDimensions { field, value });
        }
    }
    if !d_lat.is_finite() {
        return Err(GridError::InvalidDimensions {
            field: "d_lat",
            value: d_lat,
        });
    }

    let car_half_width = 0.5 * car_width;
    let required_d_lat = car_half_width + LATERAL_SAFETY_M;
    if d_lat < required_d_lat {
        return Err(GridError::InsufficientLateralSeparation {
            d_lat,
            required: required_d_lat,
        });
    }

    let row_spacing = row_spacing_m.unwrap_or(ROW_SPACING_FACTOR * car_length);
    let head_gap = HEAD_GAP_FACTOR * car_length;
    if row_spacing_m.is_some() {
        if !row_spacing.is_finite() || row_spacing <= 0.0 {
            return Err(GridError::InvalidDimensions {
                field: "row_spacing_m",
                value: row_spacing,
            });
        }
        let last_slot = n - 1;
        let last_stagger = if last_slot % 2 == 1 {
            0.5 * row_spacing
        } else {
            0.0
        };
        let span = head_gap + (last_slot / 2) as f64 * row_spacing + last_stagger;
        let limit = if track.is_closed() {
            track.length() * 0.5
        } else {
            start_finish_s
        };
        if !start_finish_s.is_finite() || !span.is_finite() || span >= limit {
            return Err(GridError::InvalidDimensions {
                field: "grid_span_m",
                value: span,
            });
        }
    }

    let mut coords = Vec::with_capacity(n);
    for slot in 0..n {
        let col_index = (slot / 2) as f64; // その列（左 or 右）内での何番目か
        let is_right = slot % 2 == 1;
        let side = if is_right { -1.0 } else { 1.0 }; // 偶数=左(+t)・奇数=右(-t)
                                                      // 右列は左列に対して半列分だけ後方へ千鳥配置する（doc 参照）。
        let stagger = if is_right { 0.5 * row_spacing } else { 0.0 };

        let s = track.wrap_s(start_finish_s - head_gap - col_index * row_spacing - stagger);
        if row_spacing_m.is_some()
            && !(s.is_finite() && track.signed_delta_s(start_finish_s, s) < -ON_LINE_EPS_M)
        {
            return Err(GridError::InvalidDimensions {
                field: "grid_slot_s",
                value: s,
            });
        }
        debug_assert!(
            track.signed_delta_s(start_finish_s, s) < -ON_LINE_EPS_M,
            "N4 violated: grid slot {slot} at s={s} is not strictly behind start_finish_s={start_finish_s}"
        );

        let (right, left) = white_bounds(s);
        let lo = right + car_half_width;
        let hi = left - car_half_width;
        if lo > hi {
            return Err(GridError::InsufficientWidth {
                slot,
                s,
                needed_m: car_width,
                available_m: left - right,
            });
        }

        // `d_lat` の全振幅を確保できないスロットはクランプで中央へ押し込まず
        // `Err` にする。クランプすると左右 2 列の分離が縮み、`required_d_lat`
        // で保証したはずの不重複マージンが崩れる（監査 B1）。
        let raw_t = t_ref(s) + side * d_lat;
        if raw_t < lo || raw_t > hi {
            return Err(GridError::InsufficientWidth {
                slot,
                s,
                needed_m: car_width,
                available_m: left - right,
            });
        }

        coords.push(TrackCoord::new(s, raw_t));
    }

    Ok(coords)
}
