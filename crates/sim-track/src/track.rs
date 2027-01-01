//! トラック本体。Track Coordinate System の実装。

use crate::coord::{TrackCoord, TrackFrame};
use crate::definition::{CrossSection, TrackDefinition, TrackError};
use crate::surface::SurfaceKind;
use sim_math::{clamp, lerp, ArcLengthSpline, CubicSpline, Quat, Vec3, EPSILON};

/// 曲率の符号を決めるための、接線変化を見る微小弧長オフセット [m]。
const CURVATURE_SIGN_EPS: f64 = 0.05;

/// 断面パラメータを `s` で補間した結果。
struct SectionSample {
    width_left: f64,
    width_right: f64,
    banking: f64,
    camber: f64,
    kerb_left: f64,
    kerb_right: f64,
    runoff: SurfaceKind,
}

/// `control_s`（昇順）上で `s` を挟む区間 `(a, b, f)` を求める。
/// `b` は `a` の次の制御点（閉曲線かつ最終制御点の場合は 0 へ巡回）。
fn section_bracket(control_s: &[f64], closed: bool, length: f64, s: f64) -> (usize, usize, f64) {
    let n = control_s.len();
    let mut lo = 0usize;
    let mut hi = n - 1;
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if control_s[mid] <= s {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let i = lo;
    if i + 1 < n {
        let span = control_s[i + 1] - control_s[i];
        let f = if span > EPSILON {
            (s - control_s[i]) / span
        } else {
            0.0
        };
        (i, i + 1, f)
    } else if closed {
        let span = length - control_s[i];
        let f = if span > EPSILON {
            (s - control_s[i]) / span
        } else {
            0.0
        };
        (i, 0, f)
    } else {
        (i, i, 0.0)
    }
}

/// `s` における断面パラメータを線形補間で求める。
fn section_at(
    sections: &[CrossSection],
    control_s: &[f64],
    closed: bool,
    length: f64,
    s: f64,
) -> SectionSample {
    let (a, b, f) = section_bracket(control_s, closed, length, s);
    let sa = sections[a];
    let sb = sections[b];
    SectionSample {
        width_left: lerp(sa.width_left, sb.width_left, f),
        width_right: lerp(sa.width_right, sb.width_right, f),
        banking: lerp(sa.banking, sb.banking, f),
        camber: lerp(sa.camber, sb.camber, f),
        kerb_left: lerp(sa.kerb_left, sb.kerb_left, f),
        kerb_right: lerp(sa.kerb_right, sb.kerb_right, f),
        runoff: if f < 0.5 { sa.runoff } else { sb.runoff },
    }
}

/// トラック。Track Coordinate System の本体。
///
/// [`TrackDefinition`] から構築し、以降のレースロジックはすべて
/// この上のトラック局所座標（[`TrackCoord`]）で行う。
#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
pub struct Track {
    name: String,
    closed: bool,
    length: f64,
    centerline: ArcLengthSpline,
    control_s: Vec<f64>,
    sections: Vec<CrossSection>,
    sector_boundaries: Vec<f64>,
    start_finish_s: f64,

    // フレームテーブル（`FRAME_SPACING_M` 間隔、SoA）。
    frame_s: Vec<f64>,
    frame_pos: Vec<Vec3>,
    frame_tangent: Vec<Vec3>,
    // `frame_normal` は保持しない: `normal` は常に `tangent.cross(lateral)` から
    // 構成する（M-1 修正）。独立に補間・保持すると直交性が近似になってしまう。
    frame_lateral: Vec<Vec3>,
    frame_curvature: Vec<f64>,
    frame_banking: Vec<f64>,
    /// Ground-only bank smoothing (user 2026-12-09, a step in the bank launched the cars): the
    /// moving average of `frame_banking` over [`Self::GROUND_BANK_WINDOW_M`] minus the raw value, 0.0
    /// where it is negligible. Used by [`Track::ground_frame_at`] only; `frame_at` is unchanged.
    frame_bank_delta: Vec<f64>,
    frame_camber: Vec<f64>,
    frame_width_left: Vec<f64>,
    frame_width_right: Vec<f64>,
    /// Pit lane overlay (Phase 6B). `None` (the default) leaves `surface_at` bitwise unchanged.
    pit_lane: Option<crate::pit::PitLaneDef>,
    /// See [`Track::set_start_turn_exit_m`].
    start_turn_exit_m: f64,
    /// See [`Track::set_asphalt_grip`].
    asphalt_grip: f64,
}

impl Track {
    /// フレームテーブルのサンプル間隔 [m]。
    pub const FRAME_SPACING_M: f64 = 0.5;
    /// Length of the moving average that smooths the bank for the ground surface [m].
    pub const GROUND_BANK_WINDOW_M: f64 = 60.0;

    /// 定義から構築する。フレームテーブルを事前計算する。
    pub fn build(def: &TrackDefinition) -> Result<Track, TrackError> {
        let n = def.centerline.len();
        if def.sections.len() != n {
            return Err(TrackError::SectionCountMismatch {
                centerline: n,
                sections: def.sections.len(),
            });
        }
        for (i, sec) in def.sections.iter().enumerate() {
            if sec.width_left <= 0.0 || sec.width_right <= 0.0 {
                return Err(TrackError::NonPositiveWidth { index: i });
            }
        }
        {
            let mut prev = 0.0f64;
            for &x in &def.sector_splits {
                if !(x > 0.0 && x < 1.0) || x <= prev {
                    return Err(TrackError::InvalidSectorSplits);
                }
                prev = x;
            }
        }
        if !(def.start_finish >= 0.0 && def.start_finish < 1.0) {
            return Err(TrackError::InvalidStartFinish);
        }

        let cubic = CubicSpline::new(&def.centerline, def.closed).map_err(TrackError::Spline)?;
        let centerline = ArcLengthSpline::with_default_samples(cubic);
        let length = centerline.total_length();
        let closed = centerline.is_closed();

        let control_s: Vec<f64> = (0..n).map(|i| centerline.control_point_s(i)).collect();
        let sections = def.sections.clone();

        let sector_boundaries: Vec<f64> = def.sector_splits.iter().map(|f| f * length).collect();
        let start_finish_s = def.start_finish * length;

        let spacing = Self::FRAME_SPACING_M;
        let n_steps = (length / spacing).ceil() as usize;
        let num_frames = n_steps + 1;

        let mut frame_s = Vec::with_capacity(num_frames);
        let mut frame_pos = Vec::with_capacity(num_frames);
        let mut frame_tangent = Vec::with_capacity(num_frames);
        let mut frame_lateral = Vec::with_capacity(num_frames);
        let mut frame_curvature = Vec::with_capacity(num_frames);
        let mut frame_banking = Vec::with_capacity(num_frames);
        let mut frame_camber = Vec::with_capacity(num_frames);
        let mut frame_width_left = Vec::with_capacity(num_frames);
        let mut frame_width_right = Vec::with_capacity(num_frames);

        for i in 0..num_frames {
            let raw_s = if i == n_steps {
                length
            } else {
                i as f64 * spacing
            };
            let eval_s = if closed {
                centerline.wrap_s(raw_s)
            } else {
                clamp(raw_s, 0.0, length)
            };

            let (position, tangent) = centerline.pose_at(eval_s);
            let curvature_mag = centerline.curvature_at(eval_s);

            let sign = {
                let s_minus = centerline.wrap_s(eval_s - CURVATURE_SIGN_EPS);
                let s_plus = centerline.wrap_s(eval_s + CURVATURE_SIGN_EPS);
                let t_minus = centerline.tangent_at(s_minus);
                let t_plus = centerline.tangent_at(s_plus);
                let diff = t_plus.xz() - t_minus.xz();
                // TODO.md (corrected, credited to this implementation's review):
                // `sign = +1 if d(tangent)/ds.xz().perp_dot(tangent.xz()) > 0`.
                // `lateral = up.cross(tangent)` is the opposite handedness from the
                // standard CCW "left normal" convention, so the operand order here
                // is `diff.perp_dot(tangent)`, not `tangent.perp_dot(diff)`.
                if diff.perp_dot(tangent.xz()) > 0.0 {
                    1.0
                } else {
                    -1.0
                }
            };
            let curvature = sign * curvature_mag;

            let sec = section_at(&sections, &control_s, closed, length, eval_s);

            // `normal` はここでは保持しない。`frame_at` が常に
            // `tangent.cross(lateral)` から構成する（直交性の構造的保証。M-1 修正）。
            let up = Vec3::Y;
            let lateral_flat = up.cross(tangent).normalize();
            let bank_rot = Quat::from_axis_angle(tangent, sec.banking);
            let lateral = bank_rot.rotate_vec3(lateral_flat).normalize();

            frame_s.push(raw_s);
            frame_pos.push(position);
            frame_tangent.push(tangent);
            frame_lateral.push(lateral);
            frame_curvature.push(curvature);
            frame_banking.push(sec.banking);
            frame_camber.push(sec.camber);
            frame_width_left.push(sec.width_left);
            frame_width_right.push(sec.width_right);
        }

        let frame_bank_delta = smoothed_bank_delta(&frame_banking, closed, spacing);

        Ok(Track {
            name: def.name.clone(),
            closed,
            length,
            centerline,
            control_s,
            sections,
            sector_boundaries,
            start_finish_s,
            frame_s,
            frame_pos,
            frame_tangent,
            frame_lateral,
            frame_curvature,
            frame_banking,
            frame_bank_delta,
            frame_camber,
            frame_width_left,
            frame_width_right,
            pit_lane: None,
            start_turn_exit_m: 0.0,
            asphalt_grip: 1.0,
        })
    }

    /// Attaches the pit lane overlay (Phase 6B, `docs/phase-6b-pits.md` section 2): where the
    /// base surface is the runoff and `(s, t)` is on the lane or a bay, [`Track::surface_at`]
    /// returns `PitLane`. Asphalt and kerb always win. Generate the base racing lines first:
    /// `Corridor::from_track` searches the limits through `surface_at`.
    pub fn attach_pit_lane(&mut self, def: crate::pit::PitLaneDef) {
        self.pit_lane = Some(def);
    }

    /// The attached pit lane (read-only).
    #[inline]
    pub fn pit_lane(&self) -> Option<&crate::pit::PitLaneDef> {
        self.pit_lane.as_ref()
    }

    /// Distance from the start/finish line to the end of the first corner [m], up to where the two
    /// columns of a grid stay parallel after the start. `0.0` (the default): not measured, the
    /// columns end at the line.
    pub fn set_start_turn_exit_m(&mut self, distance: f64) {
        assert!((0.0..0.5 * self.length).contains(&distance));
        self.start_turn_exit_m = distance;
    }

    /// See [`Track::set_start_turn_exit_m`].
    #[inline]
    pub fn start_turn_exit_m(&self) -> f64 {
        self.start_turn_exit_m
    }

    /// Grip of this course's asphalt relative to the nominal surface (a street course is below 1).
    /// The wheel contacts and the speed plans both read it. `1.0` is the default.
    pub fn set_asphalt_grip(&mut self, grip: f64) {
        assert!((0.5..=1.0).contains(&grip));
        self.asphalt_grip = grip;
    }

    /// See [`Track::set_asphalt_grip`].
    #[inline]
    pub fn asphalt_grip(&self) -> f64 {
        self.asphalt_grip
    }

    /// The course's factor on the grip of `kind`: only its asphalt differs.
    #[inline]
    pub fn grip_scale(&self, kind: crate::surface::SurfaceKind) -> f64 {
        if kind == crate::surface::SurfaceKind::Asphalt {
            self.asphalt_grip
        } else {
            1.0
        }
    }

    /// トラック名。
    #[inline]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// 全長 [m]。
    #[inline]
    pub fn length(&self) -> f64 {
        self.length
    }

    /// Number of samples in the frame table ([`Track::FRAME_SPACING_M`] apart). Read-only.
    #[inline]
    pub fn frame_count(&self) -> usize {
        self.frame_s.len()
    }

    /// Bytes held by the frame table's element buffers (length times element size of every
    /// per-frame column, capacity slack excluded). Read-only; for memory budgets and tests.
    pub fn frame_table_bytes(&self) -> usize {
        use core::mem::size_of;
        let f64s = [
            &self.frame_s,
            &self.frame_curvature,
            &self.frame_banking,
            &self.frame_bank_delta,
            &self.frame_camber,
            &self.frame_width_left,
            &self.frame_width_right,
        ];
        let vec3s = [&self.frame_pos, &self.frame_tangent, &self.frame_lateral];
        f64s.iter()
            .map(|v| v.len() * size_of::<f64>())
            .sum::<usize>()
            + vec3s
                .iter()
                .map(|v| v.len() * size_of::<Vec3>())
                .sum::<usize>()
    }

    /// Sorted, deduplicated stations of the cached road-geometry partitions: every
    /// frame-table sample, every section control point, `0` and the lap length.
    /// Read-only; sampling these stations captures every point where the
    /// interpolated frame or section data changes slope.
    pub fn geometry_knots(&self) -> Vec<f64> {
        let mut knots = self.frame_s.clone();
        knots.extend(self.control_s.iter().copied());
        knots.push(0.0);
        knots.push(self.length);
        knots.sort_by(f64::total_cmp);
        knots.dedup();
        knots
    }

    /// 閉曲線か。
    #[inline]
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// フレームテーブル上で `s` を挟む区間 `(i, i+1, f)` を求める。
    fn frame_bracket(&self, s: f64) -> (usize, usize, f64) {
        let n = self.frame_s.len();
        if n < 2 {
            return (0, 0, 0.0);
        }
        let spacing = Self::FRAME_SPACING_M;
        // M4 (docs/sim-speedup.md): `floor(q) > 0` is `q >= 1`, and for finite `q > 0`
        // truncation is `floor`, so `q as usize` is the same index without the CRT `floor`
        // (`q` in `(0, 1)` truncates to 0 as before).
        let q = s / spacing;
        let mut idx = if q.is_finite() && q > 0.0 {
            q as usize
        } else {
            0
        };
        if idx > n - 2 {
            idx = n - 2;
        }
        while idx + 1 < n - 1 && self.frame_s[idx + 1] < s {
            idx += 1;
        }
        while idx > 0 && self.frame_s[idx] > s {
            idx -= 1;
        }
        let span = self.frame_s[idx + 1] - self.frame_s[idx];
        let f = if span > EPSILON {
            (s - self.frame_s[idx]) / span
        } else {
            0.0
        };
        (idx, idx + 1, f)
    }

    /// `s` における幾何フレーム。事前計算テーブルの線形補間で O(1)。
    pub fn frame_at(&self, s: f64) -> TrackFrame {
        let s = self.wrap_s(s);
        let (i, j, f) = self.frame_bracket(s);

        let position = self.frame_pos[i].lerp(self.frame_pos[j], f);
        // 独立に lerp + normalize すると、フレーム間の変換が複合回転
        // （バンク角の変化や標高変化による 3D のねじれ）のとき直交性が
        // 保たれない。Gram-Schmidt で明示的に直交化し、`normal` は
        // 外積から構成することで直交性を近似ではなく構造的に保証する。
        let tangent = self.frame_tangent[i]
            .lerp(self.frame_tangent[j], f)
            .normalize();
        let lateral_lerp = self.frame_lateral[i].lerp(self.frame_lateral[j], f);
        let lateral = (lateral_lerp - tangent * lateral_lerp.dot(tangent)).normalize();
        let normal = tangent.cross(lateral);
        let curvature = lerp(self.frame_curvature[i], self.frame_curvature[j], f);
        let banking = lerp(self.frame_banking[i], self.frame_banking[j], f);
        let camber = lerp(self.frame_camber[i], self.frame_camber[j], f);
        let width_left = lerp(self.frame_width_left[i], self.frame_width_left[j], f);
        let width_right = lerp(self.frame_width_right[i], self.frame_width_right[j], f);

        TrackFrame {
            position,
            tangent,
            normal,
            lateral,
            curvature,
            banking,
            camber,
            elevation: position.y,
            width_left,
            width_right,
        }
    }

    /// The frame the ground surface uses at `s`: [`Track::frame_at`] with the bank replaced by its
    /// moving average over [`Self::GROUND_BANK_WINDOW_M`], so a bank that changes within a few
    /// metres does not tilt the road under the wheels faster than the car can follow (it
    /// launched the cars at the corner exits). Bitwise equal to `frame_at` wherever the bank is
    /// constant over the window.
    pub fn ground_frame_at(&self, s: f64) -> TrackFrame {
        let mut frame = self.frame_at(s);
        let s = self.wrap_s(s);
        let (i, j, f) = self.frame_bracket(s);
        let delta = lerp(self.frame_bank_delta[i], self.frame_bank_delta[j], f);
        if delta != 0.0 {
            let rot = Quat::from_axis_angle(frame.tangent, delta);
            let lateral = rot.rotate_vec3(frame.lateral).normalize();
            frame.lateral = lateral;
            frame.normal = frame.tangent.cross(lateral);
            frame.banking += delta;
        }
        frame
    }

    /// `(frame_at(s).position, frame_at(s).tangent)`, bit for bit, without the rest of the
    /// frame (`docs/sim-speedup.md` M2): the same expressions on the same bracket.
    #[inline]
    fn frame_pos_tan(&self, s: f64) -> (Vec3, Vec3) {
        let s = self.wrap_s(s);
        let (i, j, f) = self.frame_bracket(s);
        let position = self.frame_pos[i].lerp(self.frame_pos[j], f);
        let tangent = self.frame_tangent[i]
            .lerp(self.frame_tangent[j], f)
            .normalize();
        (position, tangent)
    }

    /// トラック座標 -> ワールド座標。
    /// `position(s) + lateral(s) * t`（バンクにより t に応じて標高も変わる）。
    pub fn track_to_world(&self, c: TrackCoord) -> Vec3 {
        let f = self.frame_at(c.s);
        f.position + f.lateral * c.t
    }

    /// 固定点反復（8 回）が収束しなかった射影だけを続けて詰める減衰 Newton 法
    /// （Phase 5 Amendment 7）。`s -= g / max(1 - kappa t, 0.25)`、ステップ幅は固定点
    /// 反復と同じ `max_step` で制限、最大 8 回。入力 `s` で `|g| <= 1e-9` ならそのまま
    /// 返す（収束済みの結果はビット単位で不変）。非有限の `g` も触らない。
    fn newton_fallback(&self, p: Vec3, mut s: f64, max_step: f64) -> f64 {
        for _ in 0..8 {
            // M2: the convergence test needs only position and tangent; the full frame (same
            // `s`, so the same bits) only when the step is taken.
            let (position, tangent) = self.frame_pos_tan(s);
            let g = (position - p).dot(tangent);
            if g.abs() <= 1.0e-9 || !g.is_finite() {
                break;
            }
            let f = self.frame_at(s);
            let t = (p - f.position).dot(f.lateral);
            let slope = (1.0 - f.curvature * t).max(0.25);
            s = self.wrap_s(s + clamp(-g / slope, -max_step, max_step));
        }
        s
    }

    /// ワールド座標 -> トラック座標。
    /// `hint` に前 tick の `s` を渡すこと（毎 tick 全車で呼ばれる）。
    ///
    /// 固定点反復（8 回）で `|g| <= 1e-9` に収束しなかった場合だけ、減衰 Newton 法で
    /// 最大 8 回続ける（Phase 5 Amendment 7。ヘアピンのコース外点など）。
    pub fn world_to_track(&self, p: Vec3, hint: Option<f64>) -> TrackCoord {
        let (s, _) = self.project_s(p, hint);
        let f = self.frame_at(s);
        let t = (p - f.position).dot(f.lateral);
        TrackCoord::new(s, t)
    }

    /// The projection shared by [`Track::world_to_track`] and [`Track::world_to_track_checked`]
    /// (audit A1-1-06: one loop, so the two stay bitwise equal): `closest_s`, up to 8 fixed-point
    /// corrections, then the damped Newton fallback. Returns `(s, fixed-point corrections applied)`.
    #[inline]
    fn project_s(&self, p: Vec3, hint: Option<f64>) -> (f64, u32) {
        let mut s = self.centerline.closest_s(p, hint);
        let max_step = Self::FRAME_SPACING_M * 8.0;
        let mut iterations = 0u32;
        for _ in 0..8 {
            let (position, tangent) = self.frame_pos_tan(s);
            let g = (position - p).dot(tangent);
            if g.abs() <= 1.0e-9 {
                break;
            }
            s = self.wrap_s(s + clamp(-g, -max_step, max_step));
            iterations += 1;
        }
        (self.newton_fallback(p, s, max_step), iterations)
    }

    /// [`Track::world_to_track`] と同じ射影に収束情報を添えた監視用の変種。
    ///
    /// 返り値は `(座標, 収束したか, 補正反復回数)`。座標は `world_to_track` と
    /// ビット単位で一致する（固定点ループと Newton fallback は共通の内部関数）。
    /// 「収束」は最終 `s` での `|g| = |(position - p)·tangent| <= 1e-9`
    /// （非有限値は収束と見なさない）。反復回数は適用した固定点の補正ステップ数
    /// （0..=8。従来どおり。Newton fallback のステップは数えない）。
    pub fn world_to_track_checked(&self, p: Vec3, hint: Option<f64>) -> (TrackCoord, bool, u32) {
        let (s, iterations) = self.project_s(p, hint);
        let f = self.frame_at(s);
        let g = (f.position - p).dot(f.tangent);
        let t = (p - f.position).dot(f.lateral);
        (TrackCoord::new(s, t), g.abs() <= 1.0e-9, iterations)
    }

    /// `s` を `[0, length)` へ正規化する。ラップ処理は必ずこれを通す。
    #[inline]
    pub fn wrap_s(&self, s: f64) -> f64 {
        self.centerline.wrap_s(s)
    }

    /// 符号付き最短距離 `(-L/2, L/2]`。車間・前後判定は必ずこれを使う。
    #[inline]
    pub fn signed_delta_s(&self, from_s: f64, to_s: f64) -> f64 {
        self.centerline.signed_delta_s(from_s, to_s)
    }

    /// 与えられたトラック座標の路面種別。
    pub fn surface_at(&self, c: TrackCoord) -> SurfaceKind {
        let s = self.wrap_s(c.s);
        let sec = section_at(&self.sections, &self.control_s, self.closed, self.length, s);
        let runoff = |pit: &Option<crate::pit::PitLaneDef>| match pit {
            Some(p) if p.contains(s, c.t, self.length) => SurfaceKind::PitLane,
            _ => sec.runoff,
        };
        if c.t >= 0.0 {
            if c.t <= sec.width_left {
                SurfaceKind::Asphalt
            } else if c.t <= sec.width_left + sec.kerb_left {
                SurfaceKind::Kerb
            } else {
                runoff(&self.pit_lane)
            }
        } else {
            let at = -c.t;
            if at <= sec.width_right {
                SurfaceKind::Asphalt
            } else if at <= sec.width_right + sec.kerb_right {
                SurfaceKind::Kerb
            } else {
                runoff(&self.pit_lane)
            }
        }
    }

    /// track limits 内か（縁石は内側とみなす）。
    pub fn is_within_limits(&self, c: TrackCoord) -> bool {
        self.surface_at(c).properties().within_limits
    }

    /// `s` が属するセクター番号（0 始まり）。
    pub fn sector_of(&self, s: f64) -> usize {
        let s = self.wrap_s(s);
        self.sector_boundaries.iter().filter(|&&b| s >= b).count()
    }

    /// セクター境界の `s` 値（昇順、要素数 = セクター数 - 1）。
    #[inline]
    pub fn sector_boundaries(&self) -> &[f64] {
        &self.sector_boundaries
    }

    /// スタート/フィニッシュラインの `s`。
    #[inline]
    pub fn start_finish_s(&self) -> f64 {
        self.start_finish_s
    }
}

/// `moving_average(bank, window) - bank` per frame (the ground's bank smoothing), `0.0` where the
/// difference is below `1e-9` rad so that flat or constant-bank stretches stay bit-identical.
fn smoothed_bank_delta(bank: &[f64], closed: bool, spacing: f64) -> Vec<f64> {
    let n = bank.len();
    let half = (Track::GROUND_BANK_WINDOW_M / spacing / 2.0).round() as isize;
    // A closed track repeats frame 0 as the last frame: average over the unique frames.
    let m = if closed && n > 1 { n - 1 } else { n } as isize;
    let mut out = vec![0.0; n];
    if bank.iter().all(|b| *b == bank[0]) {
        return out;
    }
    for i in 0..n {
        let mut sum = 0.0;
        let mut cnt = 0.0;
        for k in -half..=half {
            let idx = i as isize + k;
            let idx = if closed {
                idx.rem_euclid(m)
            } else {
                idx.clamp(0, m - 1)
            };
            sum += bank[idx as usize];
            cnt += 1.0;
        }
        let d = sum / cnt - bank[i];
        out[i] = if d.abs() < 1.0e-9 { 0.0 } else { d };
    }
    out
}

#[cfg(test)]
mod projection_tests;

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
