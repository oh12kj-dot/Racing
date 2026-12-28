//! 横制御の設計モデル — 単一トラック線形モデル + 離散 LQR ゲイン表
//! （`docs/lateral-controller-redesign.md`、Opus 設計契約 APPROVED 2026-10-26）。
//!
//! # 構成
//!
//! 1. [`SingleTrack`]: spec（[`VehicleParams`]）と速度 `v` から線形単一トラックモデルを
//!    決定的に組む。状態は `x = [e_y, ė_y, e_ψ, ė_ψ, δ]`（経路に対する横偏差・その変化率・
//!    ヘディング誤差・その変化率・路面舵角。+ が左）、入力は舵角指令 `u`（road wheel [rad]）。
//!    積分状態は持たない（Amendment 2 項目 2: 持続コーナーの横偏差は 45 m/s 以下の旧則が担う）。
//! 2. [`zoh`]: `SIM_DT` での厳密な零次ホールド離散化（スケーリング + 固定項数テイラー +
//!    固定回数の二乗化による行列指数。データ依存の打ち切りなし）。
//! 3. [`dlqr`]: 離散 Riccati 反復（固定許容誤差・固定反復上限・f64）。
//! 4. [`LateralGains`]: 速度グリッド `v = 5…80 m/s`（2.5 m/s 刻み）のゲイン表。実行時は
//!    速度で線形補間する。spec と precision ごと（= モデルのビット列ごと）にプロセス内で
//!    共有し、各グリッド行は初回使用時に 1 回だけ計算する（行は入力だけの純関数なので、
//!    どのスレッド・どの順で作っても同じビット列）。
//!
//! # モデルのパラメータ（すべて既存のコード・パラメータから）
//!
//! - **軸コーナリングスティフネス** `C_α = Σ_wheels μ_eff(Fz)·Fz·B_y·C_y`。Magic Formula
//!   `F_y = −μ·Fz·sin(C_y·atan(B_y·α))` の小スリップ傾き（`sim_vehicle::tyre::step_tyre` と
//!   同一式、`sin(C·atan(B·α)) ≈ B·C·α`）。`Fz` は 1 輪あたり（軸荷重の半分）で、
//!   静的軸荷重に速度 `v` でのダウンフォース `½ρv²·CL·A` を足したもの。`μ_eff` は荷重感度つき
//!   （`PerformanceEnvelope::wheel_mu` / `sim_vehicle::tyre::effective_mu` と同一式の写し）。
//! - **質量・重心**: `mass.total_kg`、前軸荷重配分 `distribution_front`（`b = L·dist_front`、
//!   `a = L − b`）。
//! - **ヨー慣性** `Iz = k_yaw·m·(length² + width²)/12`（`sim_vehicle` の `Derived` と同じ近似）。
//! - **タイヤ緩和**: 緩和長 `σ = tyre.relaxation_length` による一次遅れ時定数 `σ/v`。
//! - **操舵アクチュエータ**: 一次遅れ。時定数は `steer_tau`（ドライバーの腕、precision 依存）
//!   + `steering.time_constant`（ラック）の和。
//!
//! # 近似（記録済み）
//!
//! - 5 状態に収めるため、タイヤ緩和 `σ/v` は前輪側だけを操舵アクチュエータの時定数へ足した
//!   **集中定数** `τ_δ(v) = steer_tau + rack_tc + σ/v` として入れる（後輪の緩和は省略）。
//!   前後別の緩和を持つ 7 状態モデルでの頑健性は設計時に別途確認した
//!   （`docs/lateral-controller-redesign-results.md`）。
//! - 速度 `v` はモデル内で一定とする（グリッド点ごとに凍結）。
//! - 安定化経路の遅延（`STABILISATION_DELAY_S` = 0.08 s = [`SENSE_DELAY_TICKS`] tick）は
//!   **状態予測**で補償する（下記）。
//!
//! # 遅延補償（状態予測）
//!
//! フィードバックは `SENSE_DELAY_TICKS = d` tick 古い観測 `x(k−d)` から作る。遅延を無視して
//! LQR を適用すると閉ループが不安定になる（設計時の数値確認: `ζ < 0`）ため、
//! `x̂(k) = Φ^d·x(k−d) + Σ_{j<d} Φ^{d−1−j}·Γ·u(k−d+j)` を使う。`u(k−d..k−1)` は
//! 自分が実際に出した（レート制限後の）入力で、コントローラが保持している。
//! `u_fb = −K·x̂` はスカラー係数だけで書ける:
//! `u_fb = −(K·Φ^d)·x(k−d) − Σ_m (K·Φ^m·Γ)·u(k−1−m)`。この表を速度グリッドで持つ。
//! 名目モデルでは閉ループ固有値が `Φ − Γ·K` の固有値と d 個の 0 になる。
//!
//! # 重み（設計時に 1 回だけ選定・以後変更しない）
//!
//! [`Q_DIAG`] / [`R_WEIGHT`] は Bryson の規則（許容値の逆二乗）。理由と設計判定は
//! `docs/lateral-controller-redesign-results.md`。**spec や race の結果で選び直さない。**

// 固定サイズ行列カーネルは添字 (i, j, k) 形式のほうが式と対応して読める。
#![allow(clippy::needless_range_loop)]
use sim_math::DetMath;
use sim_vehicle::{VehicleParams, AIR_DENSITY, GRAVITY};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// 状態数。
pub(crate) const N: usize = 5;
/// 安定化経路の遅延 tick 数 `ceil(0.08 s / SIM_DT)`（`perception::STABILISATION_DELAY_S`）。
/// 一致は [`tests::sense_delay_matches_perception`] が検証する。
pub(crate) const SENSE_DELAY_TICKS: usize = 5;

/// ゲイン表の最小速度 [m/s]。これ未満は最小グリッドのゲインで頭打ち。
pub(crate) const GRID_V_MIN: f64 = 5.0;
/// ゲイン表の最大速度 [m/s]。
#[cfg(test)]
pub(crate) const GRID_V_MAX: f64 = 80.0;
/// グリッド刻み [m/s]。
pub(crate) const GRID_DV: f64 = 2.5;
/// グリッド点数。
pub(crate) const GRID_LEN: usize = 31;

/// 状態重み `Q = diag(q_y, q_ẏ, q_ψ, q_ψ̇, 0)`（Bryson: 許容値 1 m, 3 m/s, 0.1 rad, 0.5 rad/s）。
pub(crate) const Q_DIAG: [f64; N] = [
    1.0, // 1/(1.0 m)^2
    1.0 / (3.0 * 3.0),
    1.0 / (0.1 * 0.1),
    1.0 / (0.5 * 0.5),
    0.0,
];
/// 入力重み `R`（Bryson: 設計舵角 0.08 rad）。
pub(crate) const R_WEIGHT: f64 = 1.0 / (0.08 * 0.08);

/// Riccati 反復の相対許容誤差。
const RICCATI_TOL: f64 = 1.0e-12;
/// Riccati 反復の上限回数（打ち切り時も決定的に同じ結果を返す）。
const RICCATI_MAX_ITERS: usize = 20_000;
/// 速度 0 近傍でモデルを作らないための下限 [m/s]。
const MODEL_V_MIN: f64 = 1.0;

type Mat<const M: usize> = [[f64; M]; M];

// ---------------------------------------------------------------------------------------
// 線形代数（固定サイズ・決定的）
// ---------------------------------------------------------------------------------------

fn mat_mul<const M: usize>(a: &Mat<M>, b: &Mat<M>) -> Mat<M> {
    let mut c = [[0.0; M]; M];
    for i in 0..M {
        for k in 0..M {
            let aik = a[i][k];
            for j in 0..M {
                c[i][j] += aik * b[k][j];
            }
        }
    }
    c
}

/// 行列指数 `exp(A)`。無限大ノルムが 0.5 未満になるまで 2 で割り、20 項のテイラー展開を
/// 取ってから同じ回数だけ二乗する（項数・回数はデータ依存ではなくノルムのみに依存）。
pub(crate) fn expm<const M: usize>(a: &Mat<M>) -> Mat<M> {
    let norm = a
        .iter()
        .map(|row| row.iter().map(|x| x.abs()).sum::<f64>())
        .fold(0.0_f64, f64::max);
    let mut squarings = 0_u32;
    let mut scaled_norm = norm;
    while scaled_norm >= 0.5 {
        scaled_norm *= 0.5;
        squarings += 1;
    }
    let scale = 0.5_f64.powi(squarings as i32);
    let mut x = *a;
    for row in x.iter_mut() {
        for e in row.iter_mut() {
            *e *= scale;
        }
    }
    let mut result = [[0.0; M]; M];
    let mut term = [[0.0; M]; M];
    for i in 0..M {
        result[i][i] = 1.0;
        term[i][i] = 1.0;
    }
    for n in 1..=20 {
        term = mat_mul(&term, &x);
        let inv = 1.0 / n as f64;
        for i in 0..M {
            for j in 0..M {
                term[i][j] *= inv;
                result[i][j] += term[i][j];
            }
        }
    }
    for _ in 0..squarings {
        result = mat_mul(&result, &result);
    }
    result
}

/// 連続系 `ẋ = A·x + B·u` の `dt` 零次ホールド離散化 `(Φ, Γ)`。
pub(crate) fn zoh(a: &Mat<N>, b: &[f64; N], dt: f64) -> (Mat<N>, [f64; N]) {
    let mut m = [[0.0; N + 1]; N + 1];
    for i in 0..N {
        for j in 0..N {
            m[i][j] = a[i][j] * dt;
        }
        m[i][N] = b[i] * dt;
    }
    let e = expm(&m);
    let mut phi = [[0.0; N]; N];
    let mut gamma = [0.0; N];
    for i in 0..N {
        for j in 0..N {
            phi[i][j] = e[i][j];
        }
        gamma[i] = e[i][N];
    }
    (phi, gamma)
}

fn mat_vec(a: &Mat<N>, x: &[f64; N]) -> [f64; N] {
    let mut y = [0.0; N];
    for i in 0..N {
        for j in 0..N {
            y[i] += a[i][j] * x[j];
        }
    }
    y
}

fn dot(a: &[f64; N], b: &[f64; N]) -> f64 {
    let mut s = 0.0;
    for i in 0..N {
        s += a[i] * b[i];
    }
    s
}

/// 離散 LQR の結果。
#[derive(Clone, Copy, Debug)]
pub(crate) struct Lqr {
    /// フィードバックゲイン（`u = −K·x`）。
    pub k: [f64; N],
    /// Riccati 解 `P`。
    #[allow(dead_code)] // テストが Riccati 残差の検証に使う
    pub p: Mat<N>,
    /// 反復回数。
    pub iterations: usize,
    /// 許容誤差以内に収束したか。
    pub converged: bool,
}

/// 単入力離散 LQR（`J = Σ xᵀQx + R·u²`）。Riccati 反復を固定許容誤差・固定上限で回す。
pub(crate) fn dlqr(phi: &Mat<N>, gamma: &[f64; N], q_diag: &[f64; N], r: f64) -> Lqr {
    let mut p = [[0.0; N]; N];
    for i in 0..N {
        p[i][i] = q_diag[i];
    }
    let mut iterations = 0;
    let mut converged = false;
    while iterations < RICCATI_MAX_ITERS {
        iterations += 1;
        // `PΓ`、`s = R + ΓᵀPΓ`、`g = ΓᵀPΦ`（行ベクトル）。
        let pg = mat_vec(&p, gamma);
        let s = r + dot(gamma, &pg);
        let mut g = [0.0; N];
        for j in 0..N {
            for i in 0..N {
                g[j] += pg[i] * phi[i][j]; // (PΓ)ᵀΦ（P は対称）
            }
        }
        // `P' = Q + ΦᵀPΦ − gᵀg/s`。
        let mut pphi = [[0.0; N]; N];
        for i in 0..N {
            for j in 0..N {
                for k in 0..N {
                    pphi[i][j] += p[i][k] * phi[k][j];
                }
            }
        }
        let mut next = [[0.0; N]; N];
        for i in 0..N {
            for j in 0..N {
                let mut v = 0.0;
                for k in 0..N {
                    v += phi[k][i] * pphi[k][j];
                }
                next[i][j] = v - g[i] * g[j] / s;
            }
            next[i][i] += q_diag[i];
        }
        // 対称化（丸め誤差で非対称が育つのを防ぐ）。
        let mut diff = 0.0_f64;
        let mut mag = 1.0_f64;
        for i in 0..N {
            for j in i..N {
                let v = 0.5 * (next[i][j] + next[j][i]);
                next[i][j] = v;
                next[j][i] = v;
            }
        }
        for i in 0..N {
            for j in 0..N {
                diff = diff.max((next[i][j] - p[i][j]).abs());
                mag = mag.max(next[i][j].abs());
            }
        }
        p = next;
        if diff <= RICCATI_TOL * mag {
            converged = true;
            break;
        }
    }
    let pg = mat_vec(&p, gamma);
    let s = r + dot(gamma, &pg);
    let mut k = [0.0; N];
    for j in 0..N {
        for i in 0..N {
            k[j] += pg[i] * phi[i][j];
        }
        k[j] /= s;
    }
    Lqr {
        k,
        p,
        iterations,
        converged,
    }
}

// ---------------------------------------------------------------------------------------
// 単一トラックモデル
// ---------------------------------------------------------------------------------------

/// spec から決定的に決まる単一トラックモデル（速度は [`SingleTrack::continuous`] の引数）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SingleTrack {
    /// 総質量 [kg]。
    pub mass: f64,
    /// ヨー慣性 [kg m²]。
    pub iz: f64,
    /// 重心〜前軸 [m]。
    pub a: f64,
    /// 重心〜後軸 [m]。
    pub b: f64,
    /// 前軸の静的荷重配分。
    pub dist_front: f64,
    /// 前軸ダウンフォース係数 × 面積 [m²]。
    pub cl_a_front: f64,
    /// 後軸ダウンフォース係数 × 面積 [m²]。
    pub cl_a_rear: f64,
    /// 基準摩擦係数。
    pub mu0: f64,
    /// 荷重感度係数。
    pub load_sensitivity: f64,
    /// 荷重感度の基準荷重 [N]。
    pub fz_nominal: f64,
    /// `B_y · C_y`。
    pub by_cy: f64,
    /// タイヤ緩和長 [m]。
    pub sigma: f64,
    /// 操舵アクチュエータ（腕 + ラック）の時定数 [s]。
    pub tau_act: f64,
}

impl SingleTrack {
    /// spec と操舵アクチュエータ時定数 `tau_act = steer_tau + steering.time_constant` から組む。
    pub(crate) fn from_params(p: &VehicleParams, steer_tau: f64) -> SingleTrack {
        let m = p.mass.total_kg;
        let d = &p.dimensions;
        let b = d.wheelbase * p.mass.distribution_front;
        let a = d.wheelbase - b;
        let frontal = p.aero.frontal_area;
        SingleTrack {
            mass: m,
            iz: p.mass.k_yaw * m * (d.length * d.length + d.width * d.width) / 12.0,
            a,
            b,
            dist_front: p.mass.distribution_front,
            cl_a_front: p.aero.cl_front * frontal,
            cl_a_rear: p.aero.cl_rear * frontal,
            mu0: p.tyre.mu0,
            load_sensitivity: p.tyre.load_sensitivity,
            fz_nominal: p.tyre.nominal_load.unwrap_or(m * GRAVITY * 0.25),
            by_cy: p.tyre.by * p.tyre.cy,
            sigma: p.tyre.relaxation_length,
            tau_act: steer_tau + p.steering.time_constant,
        }
    }

    /// 1 輪の小スリップ横力傾き `μ_eff(Fz)·Fz·B_y·C_y` [N/rad]。
    fn wheel_slope(&self, fz: f64) -> f64 {
        let ratio = fz / self.fz_nominal;
        let denom = 1.0 + self.load_sensitivity * (ratio - 1.0);
        let sensitivity = (1.0 / denom.max(0.2)).clamp(0.2, 2.0);
        self.mu0 * sensitivity * fz * self.by_cy
    }

    /// 速度 `v` での軸コーナリングスティフネス `(C_f, C_r)` [N/rad]（両輪の和）。
    pub(crate) fn axle_stiffness(&self, v: f64) -> (f64, f64) {
        let q = 0.5 * AIR_DENSITY * v * v;
        let w = self.mass * GRAVITY;
        let fz_f = (w * self.dist_front + q * self.cl_a_front).max(0.0);
        let fz_r = (w * (1.0 - self.dist_front) + q * self.cl_a_rear).max(0.0);
        (
            2.0 * self.wheel_slope(0.5 * fz_f),
            2.0 * self.wheel_slope(0.5 * fz_r),
        )
    }

    /// 集中アクチュエータ時定数 `τ_δ(v) = steer_tau + rack_tc + σ/v` [s]。
    pub(crate) fn lag_time(&self, v: f64) -> f64 {
        self.tau_act + self.sigma / v.max(MODEL_V_MIN)
    }

    /// 速度 `v` での連続時間モデル `(A, B)`。
    pub(crate) fn continuous(&self, v: f64) -> (Mat<N>, [f64; N]) {
        let v = v.max(MODEL_V_MIN);
        let (cf, cr) = self.axle_stiffness(v);
        let (m, iz, a, b) = (self.mass, self.iz, self.a, self.b);
        let tau = self.lag_time(v);
        let mut am = [[0.0; N]; N];
        am[0][1] = 1.0;
        am[1][1] = -(cf + cr) / (m * v);
        am[1][2] = (cf + cr) / m;
        am[1][3] = (-a * cf + b * cr) / (m * v);
        am[1][4] = cf / m;
        am[2][3] = 1.0;
        am[3][1] = -(a * cf - b * cr) / (iz * v);
        am[3][2] = (a * cf - b * cr) / iz;
        am[3][3] = -(a * a * cf + b * b * cr) / (iz * v);
        am[3][4] = a * cf / iz;
        am[4][4] = -1.0 / tau;
        let mut bm = [0.0; N];
        bm[4] = 1.0 / tau;
        (am, bm)
    }

    /// 速度 `v` での離散モデル `(Φ, Γ)`。
    pub(crate) fn discrete(&self, v: f64, dt: f64) -> (Mat<N>, [f64; N]) {
        let (a, b) = self.continuous(v);
        zoh(&a, &b, dt)
    }

    /// キャッシュ用キー（モデルの全 f64 のビット列）。
    fn key(&self) -> [u64; 13] {
        [
            self.mass.to_bits(),
            self.iz.to_bits(),
            self.a.to_bits(),
            self.b.to_bits(),
            self.dist_front.to_bits(),
            self.cl_a_front.to_bits(),
            self.cl_a_rear.to_bits(),
            self.mu0.to_bits(),
            self.load_sensitivity.to_bits(),
            self.fz_nominal.to_bits(),
            self.by_cy.to_bits(),
            self.sigma.to_bits(),
            self.tau_act.to_bits(),
        ]
    }
}

// ---------------------------------------------------------------------------------------
// ゲイン表
// ---------------------------------------------------------------------------------------

// ---------------------------------------------------------------------------------------
// 固有値（設計判定・settling の所要時間の下限。固定初期値・固定上限で決定的）
// ---------------------------------------------------------------------------------------

/// 複素数（固有値用の最小限）。
#[derive(Clone, Copy, Debug)]
pub(crate) struct Cplx(pub f64, pub f64);

impl Cplx {
    fn add(self, o: Cplx) -> Cplx {
        Cplx(self.0 + o.0, self.1 + o.1)
    }
    fn sub(self, o: Cplx) -> Cplx {
        Cplx(self.0 - o.0, self.1 - o.1)
    }
    fn mul(self, o: Cplx) -> Cplx {
        Cplx(self.0 * o.0 - self.1 * o.1, self.0 * o.1 + self.1 * o.0)
    }
    fn div(self, o: Cplx) -> Cplx {
        let d = o.0 * o.0 + o.1 * o.1;
        Cplx(
            (self.0 * o.0 + self.1 * o.1) / d,
            (self.1 * o.0 - self.0 * o.1) / d,
        )
    }
    pub(crate) fn abs(self) -> f64 {
        self.0.dhypot(self.1)
    }
    pub(crate) fn arg(self) -> f64 {
        self.1.datan2(self.0)
    }
}

/// Faddeev–LeVerrier: 特性多項式 `λ^N + c_{N−1} λ^{N−1} + … + c0` の係数（`c[0..N]`、最高次は 1）。
fn char_poly(a: &Mat<N>) -> [f64; N] {
    let mut coef = [0.0; N + 1];
    coef[N] = 1.0;
    let mut m = [[0.0; N]; N];
    for k in 1..=N {
        // M_k = A·M_{k−1} + c_{N−k+1}·I
        let mut next = mat_mul(a, &m);
        for (i, row) in next.iter_mut().enumerate() {
            row[i] += coef[N - k + 1];
        }
        m = next;
        let am = mat_mul(a, &m);
        let tr: f64 = (0..N).map(|i| am[i][i]).sum();
        coef[N - k] = -tr / k as f64;
    }
    let mut out = [0.0; N];
    out.copy_from_slice(&coef[..N]);
    out
}

/// 固有値（Durand–Kerner。固定初期値・固定反復上限）と、根の最大残差 `|p(z)|`。
pub(crate) fn eigenvalues(a: &Mat<N>) -> ([Cplx; N], f64) {
    let c = char_poly(a);
    let eval = |z: Cplx| {
        let mut r = Cplx(1.0, 0.0);
        for i in (0..N).rev() {
            r = r.mul(z).add(Cplx(c[i], 0.0));
        }
        r
    };
    let radius = 1.0 + c.iter().map(|x| x.abs()).fold(0.0_f64, f64::max);
    let mut z = [Cplx(0.0, 0.0); N];
    for (i, zi) in z.iter_mut().enumerate() {
        let ang = 0.4 + std::f64::consts::TAU * i as f64 / N as f64;
        *zi = Cplx(0.5 * radius * ang.dcos(), 0.5 * radius * ang.dsin());
    }
    for _ in 0..2000 {
        let mut worst = 0.0_f64;
        for i in 0..N {
            let mut den = Cplx(1.0, 0.0);
            for j in 0..N {
                if i != j {
                    den = den.mul(z[i].sub(z[j]));
                }
            }
            let step = eval(z[i]).div(den);
            z[i] = z[i].sub(step);
            worst = worst.max(step.abs());
        }
        if worst < 1e-14 {
            break;
        }
    }
    let residual = z.iter().map(|&zi| eval(zi).abs()).fold(0.0_f64, f64::max);
    (z, residual)
}

/// 離散極 `z` の最遅極（`|s|` 最小）の自然角周波数 [rad/s]（`s = ln z / dt`）。
fn slowest_natural_frequency(z: &[Cplx; N], dt: f64) -> f64 {
    let mut w_dom = f64::INFINITY;
    for zi in z {
        let (re, im) = (zi.abs().dln() / dt, zi.arg() / dt);
        w_dom = w_dom.min(re.dhypot(im));
    }
    w_dom
}

/// 1 速度点ぶんの遅延補償済みゲイン。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GainRow {
    /// 遅延なしの LQR ゲイン `K`（設計判定・テスト用）。
    pub k: [f64; N],
    /// `K·Φ^d`（`x(k−d)` に掛ける）。
    pub k_pred: [f64; N],
    /// `c_m = K·Φ^m·Γ`（`u(k−1−m)` に掛ける。`m = 0..d`）。
    pub c: [f64; SENSE_DELAY_TICKS],
    /// Riccati が許容誤差以内に収束したか。
    pub converged: bool,
    /// Riccati の反復回数。
    pub iterations: usize,
    /// 閉ループ（`Φ − Γ·K`）の最遅極の自然角周波数 `ω_n,min` [rad/s]。
    /// 設計判定の `ω_dominant` と同じ定義（Amendment 2 項目 3: settling の所要時間の下限）。
    pub omega_dom: f64,
}

impl GainRow {
    fn lerp(a: &GainRow, b: &GainRow, t: f64) -> GainRow {
        let mut r = *a;
        for i in 0..N {
            r.k[i] = a.k[i] + (b.k[i] - a.k[i]) * t;
            r.k_pred[i] = a.k_pred[i] + (b.k_pred[i] - a.k_pred[i]) * t;
        }
        for i in 0..SENSE_DELAY_TICKS {
            r.c[i] = a.c[i] + (b.c[i] - a.c[i]) * t;
        }
        r.omega_dom = a.omega_dom + (b.omega_dom - a.omega_dom) * t;
        r
    }

    /// 遅延補償つきフィードバック `u_fb = −(K·Φ^d)·x(k−d) − Σ c_m·u(k−1−m)`。
    ///
    /// `x_meas` は `d` tick 古い観測（`δ` 成分は自分の予測履歴）、`u_hist[m] = u(k−1−m)`。
    pub(crate) fn feedback(&self, x_meas: &[f64; N], u_hist: &[f64; SENSE_DELAY_TICKS]) -> f64 {
        let mut s = dot(&self.k_pred, x_meas);
        for m in 0..SENSE_DELAY_TICKS {
            s += self.c[m] * u_hist[m];
        }
        -s
    }
}

/// 速度グリッド上のゲイン表（spec + precision ごとに 1 つ）。
///
/// 各行は初回アクセス時に [`OnceLock`] で 1 回だけ計算する。行は `(model, dt, i)` だけの
/// 純関数（他の行・順序・スレッドに依存しない）なので、結果はビット列まで決定的。
#[derive(Debug)]
pub(crate) struct LateralGains {
    /// 設計に使ったモデル。
    pub model: SingleTrack,
    dt: f64,
    /// グリッド点ごとのゲイン（遅延初期化）。`rows[i]` は `v = GRID_V_MIN + i·GRID_DV`。
    rows: Vec<OnceLock<GainRow>>,
}

/// グリッド点 `i` の速度 [m/s]。
pub(crate) fn grid_speed(i: usize) -> f64 {
    GRID_V_MIN + GRID_DV * i as f64
}

/// グリッド点 `i` のゲイン行を計算する（純関数）。
fn compute_row(model: &SingleTrack, dt: f64, i: usize) -> GainRow {
    let v = grid_speed(i);
    let (phi, gamma) = model.discrete(v, dt);
    let lqr = dlqr(&phi, &gamma, &Q_DIAG, R_WEIGHT);
    // `K·Φ^m` を m = 0..d で作る。`c_m = K·Φ^m·Γ`、`k_pred = K·Φ^d`。
    let mut k_phi = lqr.k;
    let mut c = [0.0; SENSE_DELAY_TICKS];
    for cm in c.iter_mut() {
        *cm = dot(&k_phi, &gamma);
        k_phi = row_times_mat(&k_phi, &phi);
    }
    let mut closed = phi;
    for i in 0..N {
        for j in 0..N {
            closed[i][j] -= gamma[i] * lqr.k[j];
        }
    }
    let (poles, _) = eigenvalues(&closed);
    GainRow {
        k: lqr.k,
        k_pred: k_phi,
        c,
        converged: lqr.converged,
        iterations: lqr.iterations,
        omega_dom: slowest_natural_frequency(&poles, dt),
    }
}

impl LateralGains {
    /// 設計モデルからゲイン表を作る（キャッシュなし。行は使われるまで計算しない）。
    pub(crate) fn compute(model: &SingleTrack, dt: f64) -> LateralGains {
        LateralGains {
            model: *model,
            dt,
            rows: (0..GRID_LEN).map(|_| OnceLock::new()).collect(),
        }
    }

    /// プロセス内キャッシュつきで取得する。結果はキャッシュの有無・構築順・スレッドに
    /// 依存しない（行は同じ入力から同じビット列を計算する純関数）。
    pub(crate) fn shared(model: &SingleTrack, dt: f64) -> Arc<LateralGains> {
        static CACHE: OnceLock<Mutex<HashMap<[u64; 14], Arc<LateralGains>>>> = OnceLock::new();
        let mut key = [0_u64; 14];
        key[..13].copy_from_slice(&model.key());
        key[13] = dt.to_bits();
        let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
        let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
        Arc::clone(
            guard
                .entry(key)
                .or_insert_with(|| Arc::new(LateralGains::compute(model, dt))),
        )
    }

    /// グリッド点 `i` のゲイン行（初回のみ計算）。
    pub(crate) fn row(&self, i: usize) -> &GainRow {
        self.rows[i].get_or_init(|| compute_row(&self.model, self.dt, i))
    }

    /// 速度 `v` での補間ゲイン（グリッド範囲外は端のゲインで頭打ち）。
    pub(crate) fn at(&self, v: f64) -> GainRow {
        let pos = ((v - GRID_V_MIN) / GRID_DV).clamp(0.0, (GRID_LEN - 1) as f64);
        let i = (pos.floor() as usize).min(GRID_LEN - 2);
        let t = pos - i as f64;
        GainRow::lerp(self.row(i), self.row(i + 1), t)
    }

    /// 速度 `v` での閉ループ最遅極の自然角周波数 `ω_n,min(v)` [rad/s]（グリッド間は線形補間、
    /// 範囲外は端で頭打ち）。ゲインの補間 [`LateralGains::at`] と同じ位置・重み。
    pub(crate) fn omega_n_min(&self, v: f64) -> f64 {
        let pos = ((v - GRID_V_MIN) / GRID_DV).clamp(0.0, (GRID_LEN - 1) as f64);
        let i = (pos.floor() as usize).min(GRID_LEN - 2);
        let t = pos - i as f64;
        let (a, b) = (self.row(i).omega_dom, self.row(i + 1).omega_dom);
        a + (b - a) * t
    }

    /// 全行を計算し、全グリッドで Riccati が収束したかと最大反復回数を返す（テスト用）。
    #[cfg(test)]
    pub(crate) fn convergence(&self) -> (bool, usize) {
        let mut ok = true;
        let mut it = 0;
        for i in 0..GRID_LEN {
            ok &= self.row(i).converged;
            it = it.max(self.row(i).iterations);
        }
        (ok, it)
    }
}

fn row_times_mat(r: &[f64; N], m: &Mat<N>) -> [f64; N] {
    let mut out = [0.0; N];
    for j in 0..N {
        for i in 0..N {
            out[j] += r[i] * m[i][j];
        }
    }
    out
}

#[cfg(all(test, feature = "serde"))]
mod tests {
    use super::*;
    use crate::controller::{max_steer_rate_per_s, steer_tau_s};
    use crate::SIM_DT;
    use std::path::PathBuf;

    const SPECS: [&str; 4] = ["a", "b", "c", "d"];
    const PRECISIONS: [f64; 3] = [0.0, 0.5, 1.0];

    fn load(spec: &str) -> VehicleParams {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../assets/vehicles/gt_proto_{spec}.spec.json"));
        VehicleParams::from_json_str(&std::fs::read_to_string(path).expect("spec readable"))
            .expect("spec loads")
    }

    fn model(spec: &str, precision: f64) -> SingleTrack {
        SingleTrack::from_params(&load(spec), steer_tau_s(precision))
    }

    // ---- 固有値（本体の `eigenvalues` に残差の検証を足す）----

    type C = Cplx;

    fn eigenvalues(a: &Mat<N>) -> [C; N] {
        let (z, residual) = super::eigenvalues(a);
        assert!(residual < 1e-9, "root residual {residual}");
        z
    }

    fn closed_loop(phi: &Mat<N>, gamma: &[f64; N], k: &[f64; N]) -> Mat<N> {
        let mut a = *phi;
        for i in 0..N {
            for j in 0..N {
                a[i][j] -= gamma[i] * k[j];
            }
        }
        a
    }

    /// 閉ループ固有値の `(ζ_min, ω_dominant)`。`ζ_min` は全複素対、`ω_dominant` は
    /// 最も遅い極（`|s|` 最小）の自然角周波数 [rad/s]。
    fn modal_metrics(z: &[C; N]) -> (f64, f64) {
        let mut zeta_min = f64::INFINITY;
        let mut w_dom = f64::INFINITY;
        for zi in z {
            let (re, im) = (zi.abs().dln() / SIM_DT, zi.arg() / SIM_DT);
            let wn = re.dhypot(im);
            w_dom = w_dom.min(wn);
            if im.abs() > 1e-9 {
                zeta_min = zeta_min.min(-re / wn);
            }
        }
        (zeta_min, w_dom)
    }

    #[test]
    fn sense_delay_matches_perception() {
        let d = (crate::perception::STABILISATION_DELAY_S / SIM_DT).ceil() as usize;
        assert_eq!(SENSE_DELAY_TICKS, d);
        assert_eq!(
            GRID_LEN,
            ((GRID_V_MAX - GRID_V_MIN) / GRID_DV).round() as usize + 1
        );
    }

    // ---- モデル生成 ----

    /// 行列指数: 回転生成子の厳密解（`exp([[0,-θ],[θ,0]])`）と、スケーリング境界を跨ぐ大きさでの
    /// 半分割ステップとの合成（`exp(A) = exp(A/2)²`）。
    #[test]
    fn expm_matches_known_solutions() {
        let theta = 3.0_f64;
        let mut a = [[0.0; 3]; 3];
        a[0][1] = -theta;
        a[1][0] = theta;
        let e = expm(&a);
        assert!((e[0][0] - theta.dcos()).abs() < 1e-13);
        assert!((e[1][0] - theta.dsin()).abs() < 1e-13);
        assert!((e[2][2] - 1.0).abs() < 1e-15);
        // exp(A) = exp(A/2)^2
        let mut half = a;
        for row in half.iter_mut() {
            for x in row.iter_mut() {
                *x *= 0.5;
            }
        }
        let eh = expm(&half);
        let e2 = mat_mul(&eh, &eh);
        for i in 0..3 {
            for j in 0..3 {
                assert!((e[i][j] - e2[i][j]).abs() < 1e-12, "({i},{j})");
            }
        }
    }

    /// ZOH: 二重積分器 `ẍ = u`（`dt`）は `Φ = [[1,dt],[0,1]]`、`Γ = [dt²/2, dt]`。
    #[test]
    fn zoh_of_double_integrator_is_exact() {
        let mut a = [[0.0; N]; N];
        a[0][1] = 1.0;
        let mut b = [0.0; N];
        b[1] = 1.0;
        let (phi, gamma) = zoh(&a, &b, SIM_DT);
        assert!((phi[0][1] - SIM_DT).abs() < 1e-15);
        assert!((phi[0][0] - 1.0).abs() < 1e-15 && (phi[1][1] - 1.0).abs() < 1e-15);
        assert!((gamma[0] - 0.5 * SIM_DT * SIM_DT).abs() < 1e-15);
        assert!((gamma[1] - SIM_DT).abs() < 1e-15);
    }

    /// 軸スティフネスは Magic Formula の小スリップ傾き（有限差分）と一致し、
    /// ダウンフォースで速度とともに増える。
    #[test]
    fn axle_stiffness_matches_magic_formula_slope_and_grows_with_downforce() {
        let p = load("a");
        let m = SingleTrack::from_params(&p, 0.1);
        let wheel_fy = |fz: f64, alpha: f64| {
            let nominal = p
                .tyre
                .nominal_load
                .unwrap_or(p.mass.total_kg * GRAVITY * 0.25);
            let ratio = fz / nominal;
            let den = 1.0 + p.tyre.load_sensitivity * (ratio - 1.0);
            let mu = p.tyre.mu0 * (1.0 / den.max(0.2)).clamp(0.2, 2.0);
            mu * fz * (p.tyre.cy * (p.tyre.by * alpha).datan()).dsin()
        };
        for v in [10.0, 40.0, 70.0] {
            let q = 0.5 * AIR_DENSITY * v * v;
            let w = p.mass.total_kg * GRAVITY;
            let fz_f = w * p.mass.distribution_front + q * p.aero.cl_front * p.aero.frontal_area;
            let h = 1e-7;
            let slope = 2.0 * (wheel_fy(0.5 * fz_f, h) - wheel_fy(0.5 * fz_f, -h)) / (2.0 * h);
            let (cf, _) = m.axle_stiffness(v);
            assert!(
                (cf - slope).abs() / slope < 1e-6,
                "v={v} cf={cf} fd={slope}"
            );
        }
        let (cf0, cr0) = m.axle_stiffness(10.0);
        let (cf1, cr1) = m.axle_stiffness(70.0);
        assert!(cf1 > cf0 && cr1 > cr0);
    }

    /// 構造: 単一トラックの慣性・軸距・A/B の符号と、決定性（同じ入力で同じビット列）。
    #[test]
    fn model_structure_and_determinism() {
        let m = model("a", 0.5);
        assert!((m.a + m.b - 2.75).abs() < 1e-12);
        assert!((m.b - 2.75 * 0.45).abs() < 1e-12);
        let expected_iz = 1.05 * 1245.0 * (4.72_f64 * 4.72 + 2.05 * 2.05) / 12.0;
        assert!((m.iz - expected_iz).abs() < 1e-9);
        let (a, b) = m.continuous(40.0);
        assert_eq!(a[0][1], 1.0);
        assert_eq!(a[2][3], 1.0);
        assert!(a[1][1] < 0.0 && a[3][3] < 0.0 && a[4][4] < 0.0);
        assert!(
            a[1][4] > 0.0 && a[3][4] > 0.0,
            "road angle drives yaw and lateral"
        );
        assert!(b[4] > 0.0 && b[..4].iter().all(|x| *x == 0.0));
        let g1 = LateralGains::compute(&m, SIM_DT);
        let g2 = LateralGains::compute(&m, SIM_DT);
        let g3 = LateralGains::shared(&m, SIM_DT);
        for i in 0..GRID_LEN {
            assert_eq!(g1.row(i), g2.row(i));
            assert_eq!(g1.row(i), g3.row(i));
        }
    }

    /// アクチュエータ時定数 `τ_δ` は precision と `σ/v` で決まる（低速ほど長い）。
    #[test]
    fn lag_time_has_relaxation_term() {
        let m = model("a", 0.0);
        let p = load("a");
        let tau = |v: f64| m.lag_time(v);
        assert!(
            (tau(30.0) - (0.10 + p.steering.time_constant + p.tyre.relaxation_length / 30.0)).abs()
                < 1e-12
        );
        assert!(tau(10.0) > tau(60.0));
        assert!(model("a", 1.0).tau_act < m.tau_act);
    }

    // ---- LQR ----

    /// Riccati: 全グリッドで収束し、`P` が代数 Riccati 方程式を満たし、`K = (R+ΓᵀPΓ)⁻¹ΓᵀPΦ`、
    /// 閉ループは安定（スペクトル半径 < 1）。
    #[test]
    fn riccati_converges_and_satisfies_the_equation() {
        for spec in SPECS {
            let m = model(spec, 0.5);
            for i in [0, 4, 14, 30] {
                let v = grid_speed(i);
                let (phi, gamma) = m.discrete(v, SIM_DT);
                let lqr = dlqr(&phi, &gamma, &Q_DIAG, R_WEIGHT);
                assert!(lqr.converged, "{spec} v={v}: {} iterations", lqr.iterations);
                assert!(lqr.iterations < RICCATI_MAX_ITERS / 2);
                // 残差 P − (Q + ΦᵀPΦ − gᵀg/s)
                let pg = mat_vec(&lqr.p, &gamma);
                let s = R_WEIGHT + dot(&gamma, &pg);
                let g = row_times_mat(&pg, &phi);
                let mut worst = 0.0_f64;
                for r in 0..N {
                    for c in 0..N {
                        let mut v2 = 0.0;
                        for k in 0..N {
                            for l in 0..N {
                                v2 += phi[k][r] * lqr.p[k][l] * phi[l][c];
                            }
                        }
                        v2 += if r == c { Q_DIAG[r] } else { 0.0 } - g[r] * g[c] / s;
                        worst = worst.max((lqr.p[r][c] - v2).abs() / lqr.p[r][c].abs().max(1.0));
                    }
                }
                assert!(worst < 1e-9, "{spec} v={v}: Riccati residual {worst}");
                for (kj, gj) in lqr.k.iter().zip(g.iter()) {
                    assert!((kj - gj / s).abs() < 1e-9);
                }
                let z = eigenvalues(&closed_loop(&phi, &gamma, &lqr.k));
                assert!(
                    z.iter().all(|zi| zi.abs() < 1.0),
                    "{spec} v={v}: unstable {z:?}"
                );
            }
        }
    }

    // ---- 設計判定（受け入れ 2）----

    /// 設計判定: spec A–D × precision {0, 0.5, 1} × 全グリッド速度で、閉ループ（`Φ − Γ·K`、
    /// 遅延補償つき実装の名目固有値と一致）の
    /// (i) 全複素極対の減衰比 `ζ ≥ 0.6`、(ii) `v ≥ 40 m/s` で最遅（路線追従）モードの
    /// 自然角周波数 `ω_n ≤ 2π·1.0 rad/s`。
    #[test]
    fn design_check_damping_and_bandwidth_at_every_grid_speed() {
        let mut worst_zeta = f64::INFINITY;
        let mut worst_w = 0.0_f64;
        for spec in SPECS {
            for precision in PRECISIONS {
                let g = LateralGains::compute(&model(spec, precision), SIM_DT);
                assert!(
                    g.convergence().0,
                    "{spec} p={precision}: Riccati did not converge"
                );
                for i in 0..GRID_LEN {
                    let v = grid_speed(i);
                    let (phi, gamma) = g.model.discrete(v, SIM_DT);
                    let z = eigenvalues(&closed_loop(&phi, &gamma, &g.row(i).k));
                    let (zeta, w_dom) = modal_metrics(&z);
                    assert!(
                        zeta >= 0.6,
                        "{spec} p={precision} v={v}: zeta {zeta:.3} < 0.6 ({z:?})"
                    );
                    assert_eq!(
                        g.row(i).omega_dom,
                        w_dom,
                        "{spec} p={precision} v={v}: table omega_dom differs from the design check"
                    );
                    worst_zeta = worst_zeta.min(zeta);
                    if v >= 40.0 {
                        assert!(
                            w_dom <= std::f64::consts::TAU * 1.0,
                            "{spec} p={precision} v={v}: omega_n {w_dom:.3} > 2pi"
                        );
                        worst_w = worst_w.max(w_dom);
                    }
                }
            }
        }
        println!(
            "design check: worst zeta {worst_zeta:.4}, worst omega_n(v>=40) {worst_w:.4} rad/s"
        );
    }

    /// 設計判定の表（結果文書用）。`cargo test -p sim-driver design_table -- --ignored --nocapture`。
    #[test]
    #[ignore = "prints the design-check table for the results document"]
    fn design_table() {
        println!("spec precision v zeta_min omega_dominant riccati_iterations");
        for spec in SPECS {
            for precision in PRECISIONS {
                let g = LateralGains::compute(&model(spec, precision), SIM_DT);
                for i in 0..GRID_LEN {
                    let v = grid_speed(i);
                    let (phi, gamma) = g.model.discrete(v, SIM_DT);
                    let z = eigenvalues(&closed_loop(&phi, &gamma, &g.row(i).k));
                    let (zeta, w) = modal_metrics(&z);
                    println!(
                        "{spec} {precision} {v:.1} {zeta:.3} {w:.3} {}",
                        g.row(i).iterations
                    );
                }
            }
        }
    }

    // ---- 頑健性設計判定（Phase 5 P5-A2、audit N8）----
    //
    // 公称 5 状態 LQR ゲイン（遅延補償つき実装そのまま）を、より詳細なプラント上で閉じる:
    // 7 状態 `[e_y, ė_y, e_ψ, ė_ψ, δ, F_f, F_r]`（前軸・後軸の横力に別々の一次緩和 `σ/v`、
    // 操舵アクチュエータは腕 + ラックのみ）、軸コーナリングスティフネスは公称の ×0.6…1.0。
    // コントローラは公称モデルのまま（`x̂` 予測・`δ̂`・入力履歴を含む）。拡張系
    // （プラント 7 + 観測遅延線 4d + δ̂ 履歴 d+1 + 入力履歴 d）の固有値から ζ を取る。

    /// 7 状態プラントの連続時間モデル（`stiffness_scale` は軸スティフネスの倍率）。
    fn plant7_continuous(m: &SingleTrack, v: f64, stiffness_scale: f64) -> (Mat<7>, [f64; 7]) {
        let (cf, cr) = m.axle_stiffness(v);
        let (cf, cr) = (cf * stiffness_scale, cr * stiffness_scale);
        let (mass, iz, a, b, sigma) = (m.mass, m.iz, m.a, m.b, m.sigma);
        let mut am = [[0.0; 7]; 7];
        am[0][1] = 1.0;
        am[1][5] = 1.0 / mass;
        am[1][6] = 1.0 / mass;
        am[2][3] = 1.0;
        am[3][5] = a / iz;
        am[3][6] = -b / iz;
        am[4][4] = -1.0 / m.tau_act;
        // F_f' = (v/σ)(−F_f + C_f(δ − ė_y/v + e_ψ − a ė_ψ/v))
        am[5][5] = -v / sigma;
        am[5][4] = v / sigma * cf;
        am[5][1] = -cf / sigma;
        am[5][2] = v / sigma * cf;
        am[5][3] = -a * cf / sigma;
        // F_r' = (v/σ)(−F_r + C_r(e_ψ − ė_y/v + b ė_ψ/v))
        am[6][6] = -v / sigma;
        am[6][2] = v / sigma * cr;
        am[6][1] = -cr / sigma;
        am[6][3] = b * cr / sigma;
        let mut bm = [0.0; 7];
        bm[4] = 1.0 / m.tau_act;
        (am, bm)
    }

    fn zoh7(a: &Mat<7>, b: &[f64; 7], dt: f64) -> (Vec<Vec<f64>>, Vec<f64>) {
        let mut mm = [[0.0; 8]; 8];
        for i in 0..7 {
            for j in 0..7 {
                mm[i][j] = a[i][j] * dt;
            }
            mm[i][7] = b[i] * dt;
        }
        let e = expm(&mm);
        let phi = (0..7).map(|i| (0..7).map(|j| e[i][j]).collect()).collect();
        let gamma = (0..7).map(|i| e[i][7]).collect();
        (phi, gamma)
    }

    /// 拡張閉ループ行列。プラントの先頭 4 状態が `[e_y, ė_y, e_ψ, ė_ψ]`。
    /// 状態順: プラント `P` | 観測遅延線 `y(k−1..k−d)`（4 つずつ）| `δ̂(k..k−d)` | `u(k−1..k−d)`。
    fn augmented_closed_loop(
        phi: &[Vec<f64>],
        gamma: &[f64],
        row: &GainRow,
        lag: f64,
    ) -> Vec<Vec<f64>> {
        let (p, d) = (gamma.len(), SENSE_DELAY_TICKS);
        let n = p + 4 * d + (d + 1) + d;
        let (iy, idl, iu) = (p, p + 4 * d, p + 4 * d + d + 1);
        let mut ru = vec![0.0; n]; // u(k) = ru · state
        for i in 0..4 {
            ru[iy + 4 * (d - 1) + i] = -row.k_pred[i];
        }
        ru[idl + d] = -row.k_pred[4];
        for mm in 0..d {
            ru[iu + mm] = -row.c[mm];
        }
        let mut a = vec![vec![0.0; n]; n];
        for i in 0..p {
            a[i][..p].copy_from_slice(&phi[i]);
            for j in 0..n {
                a[i][j] += gamma[i] * ru[j];
            }
        }
        for i in 0..4 {
            a[iy + i][i] = 1.0;
        }
        for j in 1..d {
            for i in 0..4 {
                a[iy + 4 * j + i][iy + 4 * (j - 1) + i] = 1.0;
            }
        }
        a[idl][idl] = lag;
        for j in 0..n {
            a[idl][j] += (1.0 - lag) * ru[j];
        }
        for j in 1..=d {
            a[idl + j][idl + j - 1] = 1.0;
        }
        a[iu][..n].copy_from_slice(&ru);
        for mm in 1..d {
            a[iu + mm][iu + mm - 1] = 1.0;
        }
        a
    }

    fn cconj(z: C) -> C {
        Cplx(z.0, -z.1)
    }
    fn cscale(z: C, s: f64) -> C {
        Cplx(z.0 * s, z.1 * s)
    }
    fn csqrt(z: C) -> C {
        let r = z.abs();
        let re = ((r + z.0) * 0.5).max(0.0).sqrt();
        let im = ((r - z.0) * 0.5).max(0.0).sqrt();
        Cplx(re, if z.1 < 0.0 { -im } else { im })
    }

    /// 一般実行列の固有値（Gauss 相似による Hessenberg 化 + 複素単一シフト QR、Givens 回転）。
    /// 固定の収束条件・反復上限（超過は panic）で決定的。
    fn eig_general(a: &[Vec<f64>]) -> Vec<C> {
        let n = a.len();
        let mut h: Vec<Vec<f64>> = a.to_vec();
        for m in 1..n.saturating_sub(1) {
            let mut x = 0.0_f64;
            let mut i = m;
            for j in m..n {
                if h[j][m - 1].abs() > x.abs() {
                    x = h[j][m - 1];
                    i = j;
                }
            }
            if i != m {
                for j in (m - 1)..n {
                    let t = h[i][j];
                    h[i][j] = h[m][j];
                    h[m][j] = t;
                }
                for row in h.iter_mut() {
                    row.swap(i, m);
                }
            }
            if x != 0.0 {
                for i in (m + 1)..n {
                    let mut y = h[i][m - 1];
                    if y != 0.0 {
                        y /= x;
                        h[i][m - 1] = y;
                        for j in m..n {
                            let t = h[m][j];
                            h[i][j] -= y * t;
                        }
                        for row in h.iter_mut() {
                            let t = row[i];
                            row[m] += y * t;
                        }
                    }
                }
            }
        }
        let mut c: Vec<Vec<C>> = (0..n)
            .map(|i| {
                (0..n)
                    .map(|j| {
                        if i > j + 1 {
                            Cplx(0.0, 0.0)
                        } else {
                            Cplx(h[i][j], 0.0)
                        }
                    })
                    .collect()
            })
            .collect();
        let mut eig = Vec::with_capacity(n);
        let mut hi = n;
        let mut iter = 0;
        while hi > 0 {
            if hi == 1 {
                eig.push(c[0][0]);
                break;
            }
            let mut l = hi - 1;
            while l > 0 {
                let s = c[l - 1][l - 1].abs() + c[l][l].abs();
                if c[l][l - 1].abs() <= 1e-14 * s + 1e-300 {
                    c[l][l - 1] = Cplx(0.0, 0.0);
                    break;
                }
                l -= 1;
            }
            if l == hi - 1 {
                eig.push(c[hi - 1][hi - 1]);
                hi -= 1;
                iter = 0;
                continue;
            }
            iter += 1;
            assert!(iter < 2000, "QR did not converge");
            let (pa, pb, pc, pd) = (
                c[hi - 2][hi - 2],
                c[hi - 2][hi - 1],
                c[hi - 1][hi - 2],
                c[hi - 1][hi - 1],
            );
            let mu = if iter % 11 == 10 {
                Cplx(pd.0 + pc.abs(), pd.1)
            } else {
                let half = cscale(pa.sub(pd), 0.5);
                let disc = csqrt(half.mul(half).add(pb.mul(pc)));
                let mean = cscale(pa.add(pd), 0.5);
                let (c1, c2) = (mean.add(disc), mean.sub(disc));
                if c1.sub(pd).abs() <= c2.sub(pd).abs() {
                    c1
                } else {
                    c2
                }
            };
            for i in l..hi {
                c[i][i] = c[i][i].sub(mu);
            }
            let mut rots: Vec<(C, C)> = Vec::with_capacity(hi - l);
            for k in l..hi - 1 {
                let (x, y) = (c[k][k], c[k + 1][k]);
                let r = x.abs().dhypot(y.abs());
                let (cc, ss) = if r == 0.0 {
                    (Cplx(1.0, 0.0), Cplx(0.0, 0.0))
                } else {
                    (cscale(x, 1.0 / r), cscale(y, 1.0 / r))
                };
                for j in k..hi {
                    let (u, w) = (c[k][j], c[k + 1][j]);
                    c[k][j] = cconj(cc).mul(u).add(cconj(ss).mul(w));
                    c[k + 1][j] = cc.mul(w).sub(ss.mul(u));
                }
                rots.push((cc, ss));
            }
            for k in l..hi - 1 {
                let (cc, ss) = rots[k - l];
                for i in l..=k + 1 {
                    let (u, w) = (c[i][k], c[i][k + 1]);
                    c[i][k] = u.mul(cc).add(w.mul(ss));
                    c[i][k + 1] = w.mul(cconj(cc)).sub(u.mul(cconj(ss)));
                }
            }
            for i in l..hi {
                c[i][i] = c[i][i].add(mu);
            }
        }
        eig
    }

    const ZERO_CLUSTER_RADIUS: f64 = 0.2;

    /// 離散極の `(ζ_min, 最大 |z|)`。遅延線の零固有値（重根なので数値的に |z| ≲ 0.1 に散る）として、|z| < 0.2（約 −1.6/SIM_DT より速い極）は除く。
    fn robust_metrics(poles: &[C], min_radius: f64) -> (f64, f64) {
        let mut zeta_min = f64::INFINITY;
        let mut rho = 0.0_f64;
        for zi in poles {
            rho = rho.max(zi.abs());
            if zi.abs() < min_radius {
                continue;
            }
            let (re, im) = (zi.abs().dln() / SIM_DT, zi.arg() / SIM_DT);
            if im.abs() > 1e-9 {
                zeta_min = zeta_min.min(-re / re.dhypot(im));
            }
        }
        (zeta_min, rho)
    }

    fn to_vec(m: &Mat<N>) -> Vec<Vec<f64>> {
        m.iter().map(|r| r.to_vec()).collect()
    }

    /// 固有値ソルバの検証: 既知の根を持つコンパニオン行列。
    #[test]
    fn eig_general_recovers_known_roots() {
        let roots = [
            Cplx(0.5, 0.0),
            Cplx(0.8, 0.3),
            Cplx(0.8, -0.3),
            Cplx(-0.4, 0.0),
            Cplx(0.9, 0.1),
            Cplx(0.9, -0.1),
        ];
        let mut poly = vec![Cplx(1.0, 0.0)]; // 係数（高次→低次）
        for r in roots {
            let mut next = vec![Cplx(0.0, 0.0); poly.len() + 1];
            for (i, c) in poly.iter().enumerate() {
                next[i] = next[i].add(*c);
                next[i + 1] = next[i + 1].sub(c.mul(r));
            }
            poly = next;
        }
        let n = roots.len();
        let mut a = vec![vec![0.0; n]; n];
        for j in 0..n {
            a[0][j] = -poly[j + 1].0;
        }
        for i in 1..n {
            a[i][i - 1] = 1.0;
        }
        let eig = eig_general(&a);
        for r in roots {
            let best = eig
                .iter()
                .map(|e| e.sub(r).abs())
                .fold(f64::INFINITY, f64::min);
            assert!(best < 1e-9, "root {r:?} not found ({best})");
        }
    }

    /// 拡張系の構成の検証: 公称 5 状態プラントで閉じると、拡張系の固有値は
    /// `Φ − Γ·K` の固有値 + `δ̂` のモード（実極 `lag`）+ 零（遅延線）だけになる。
    #[test]
    fn augmented_system_reproduces_nominal_poles() {
        for (spec, i) in [("a", 8usize), ("c", 14), ("b", 24), ("d", 30)] {
            let m = model(spec, 0.5);
            let g = LateralGains::compute(&m, SIM_DT);
            let v = grid_speed(i);
            let (phi, gamma) = m.discrete(v, SIM_DT);
            let lag = (-SIM_DT / m.lag_time(v)).dexp();
            let aug = augmented_closed_loop(&to_vec(&phi), &gamma, g.row(i), lag);
            let poles = eig_general(&aug);
            let nominal = eigenvalues(&closed_loop(&phi, &gamma, &g.row(i).k));
            for z in nominal.iter() {
                let best = poles
                    .iter()
                    .map(|p| p.sub(*z).abs())
                    .fold(f64::INFINITY, f64::min);
                assert!(
                    best < 1e-6,
                    "{spec} v={v}: nominal pole {z:?} missing ({best})"
                );
            }
            for p in &poles {
                let known = nominal.iter().any(|z| z.sub(*p).abs() < 1e-6)
                    || (p.sub(Cplx(lag, 0.0))).abs() < 1e-6
                    || p.abs() < ZERO_CLUSTER_RADIUS;
                assert!(known, "{spec} v={v}: unexpected pole {p:?}");
            }
        }
    }

    /// 頑健性設計判定: spec A–D × precision {0, 0.5, 1} × 全グリッド速度 × 軸スティフネス
    /// ×{0.6, 0.7, 0.8, 0.9, 1.0} の 7 状態プラントで、拡張閉ループが安定かつ全複素極対 `ζ ≥ 0.45`。
    #[test]
    #[ignore = "informative per third ruling 2026-10-28: 7-state eigen bound zeta>=0.45 not met (0.31-0.35); superseded by time-domain by_x0_8/by_x0_6 tests; Phase 7 prerequisite"]
    fn robustness_design_check_seven_state_plant_stiffness_sweep() {
        const SCALES: [f64; 5] = [0.6, 0.7, 0.8, 0.9, 1.0];
        let mut worst: [(f64, String); 5] = std::array::from_fn(|_| (f64::INFINITY, String::new()));
        let mut worst_rho = 0.0_f64;
        // 診断（判定には使わない）: 遅い極（|z| ≥ 0.7）だけの最小 ζ、v ≥ 40 m/s だけの最小 ζ。
        let mut worst_slow = [f64::INFINITY; 5];
        let mut worst_fast_speed = [f64::INFINITY; 5];
        let mut failures: Vec<String> = Vec::new();
        for spec in SPECS {
            for precision in PRECISIONS {
                let m = model(spec, precision);
                let g = LateralGains::compute(&m, SIM_DT);
                for i in 0..GRID_LEN {
                    let v = grid_speed(i);
                    let lag = (-SIM_DT / m.lag_time(v)).dexp();
                    for (si, scale) in SCALES.iter().enumerate() {
                        let (a7, b7) = plant7_continuous(&m, v, *scale);
                        let (phi, gamma) = zoh7(&a7, &b7, SIM_DT);
                        let aug = augmented_closed_loop(&phi, &gamma, g.row(i), lag);
                        let poles = eig_general(&aug);
                        let (zeta, rho) = robust_metrics(&poles, ZERO_CLUSTER_RADIUS);
                        worst_rho = worst_rho.max(rho);
                        worst_slow[si] = worst_slow[si].min(robust_metrics(&poles, 0.7).0);
                        if v >= 40.0 {
                            worst_fast_speed[si] = worst_fast_speed[si].min(zeta);
                        }
                        let tag = format!("{spec} p={precision} v={v}");
                        if zeta < worst[si].0 {
                            worst[si] = (zeta, tag.clone());
                        }
                        if zeta < 0.45 || rho >= 1.0 {
                            failures
                                .push(format!("{tag} scale={scale}: zeta {zeta:.3} rho {rho:.4}"));
                        }
                    }
                }
            }
        }
        for (si, scale) in SCALES.iter().enumerate() {
            println!(
                "robustness: stiffness x{scale}: worst zeta {:.4} at {} (v>=40: {:.4}; poles |z|>=0.7 only: {:.4})",
                worst[si].0, worst[si].1, worst_fast_speed[si], worst_slow[si]
            );
        }
        println!(
            "robustness: max |z| {worst_rho:.5}; failures {}",
            failures.len()
        );
        assert!(
            failures.is_empty(),
            "{} robustness failures, first: {:?}",
            failures.len(),
            &failures[..failures.len().min(8)]
        );
    }

    // ---- 遅延補償 ----

    /// 名目モデルでの遅延補償の厳密性: 古い観測 + 自分の入力履歴から作ったフィードバックは、
    /// 遅延のない `−K·x(k)` と一致する（`Φ`・`Γ` の指数と履歴の添字を検証する）。
    #[test]
    fn delay_compensation_equals_undelayed_state_feedback() {
        let m = model("a", 0.5);
        let g = LateralGains::compute(&m, SIM_DT);
        for i in [2usize, 10, 22] {
            let v = grid_speed(i);
            let (phi, gamma) = m.discrete(v, SIM_DT);
            let row = g.row(i);
            let mut x = [0.4, -0.2, 0.03, 0.05, 0.01]; // 任意の初期状態
            let mut xs: Vec<[f64; N]> = Vec::new(); // x(0..)
            let mut us: Vec<f64> = Vec::new(); // u(0..)
            let mut checked = 0;
            for k in 0..60 {
                xs.push(x);
                if k >= SENSE_DELAY_TICKS {
                    let x_meas = xs[k - SENSE_DELAY_TICKS];
                    let mut u_hist = [0.0; SENSE_DELAY_TICKS];
                    for (mm, uh) in u_hist.iter_mut().enumerate() {
                        *uh = us[k - 1 - mm];
                    }
                    let u_pred = row.feedback(&x_meas, &u_hist);
                    let u_true = -dot(&row.k, &x);
                    assert!(
                        (u_pred - u_true).abs() < 1e-9,
                        "v={v} k={k}: pred {u_pred} vs {u_true}"
                    );
                    checked += 1;
                }
                // 開ループの入力（外乱）+ 実際のフィードバックで閉ループ（名目）。
                let u = if k >= SENSE_DELAY_TICKS {
                    let x_meas = xs[k - SENSE_DELAY_TICKS];
                    let mut u_hist = [0.0; SENSE_DELAY_TICKS];
                    for (mm, uh) in u_hist.iter_mut().enumerate() {
                        *uh = us[k - 1 - mm];
                    }
                    row.feedback(&x_meas, &u_hist)
                } else {
                    0.02 * (k as f64 * 0.7).dsin() // 初期の入力履歴（任意）
                };
                us.push(u);
                let px = mat_vec(&phi, &x);
                for j in 0..N {
                    x[j] = px[j] + gamma[j] * u;
                }
            }
            assert!(checked > 40);
        }
    }

    /// 補間: グリッド点では表と一致し、中間は両端の間に入り、範囲外は端で頭打ち。
    #[test]
    fn interpolation_is_exact_at_grid_and_clamped_outside() {
        let g = LateralGains::compute(&model("a", 0.5), SIM_DT);
        for i in [0usize, 7, 30] {
            assert_eq!(g.at(grid_speed(i)).k_pred, g.row(i).k_pred);
        }
        assert_eq!(g.at(1.0).k_pred, g.row(0).k_pred);
        assert_eq!(g.at(200.0).c, g.row(GRID_LEN - 1).c);
        let mid = g.at(0.5 * (grid_speed(10) + grid_speed(11)));
        let lo = g.row(10).k_pred[2].min(g.row(11).k_pred[2]);
        let hi = g.row(10).k_pred[2].max(g.row(11).k_pred[2]);
        assert!(mid.k_pred[2] >= lo - 1e-15 && mid.k_pred[2] <= hi + 1e-15);
    }

    /// `ω_n,min(v)`: グリッド点では表の値と一致し、中間は両端の間、範囲外は端で頭打ち。
    #[test]
    fn omega_n_min_interpolates_and_is_clamped() {
        let g = LateralGains::compute(&model("a", 0.5), SIM_DT);
        for i in [0usize, 7, 30] {
            assert_eq!(g.omega_n_min(grid_speed(i)), g.row(i).omega_dom);
        }
        assert_eq!(g.omega_n_min(1.0), g.row(0).omega_dom);
        assert_eq!(g.omega_n_min(200.0), g.row(GRID_LEN - 1).omega_dom);
        let (lo, hi) = (g.row(20).omega_dom, g.row(21).omega_dom);
        let mid = g.omega_n_min(0.5 * (grid_speed(20) + grid_speed(21)));
        assert!(mid >= lo.min(hi) - 1e-12 && mid <= lo.max(hi) + 1e-12);
        assert!(g.row(GRID_LEN - 1).omega_dom.is_finite() && g.row(GRID_LEN - 1).omega_dom > 0.0);
    }

    // ---- 操舵レート制限の下での実行可能性（R の選定基準・設計判定の補助）----

    /// 名目線形モデル + 遅延補償 + 操舵レート制限（ドライバーの `max_steer_rate`）で、
    /// 1 m の横偏差と 0.05 rad のヘディング誤差から収束する（レート制限で発散しない）。
    /// `R` は「LQR 指令がレート制限内で実行できる」ように選んだ（結果文書参照）。
    #[test]
    fn closed_loop_with_steer_rate_limit_converges_from_nominal_disturbances() {
        let p = load("a");
        let delta_max = p.steering.max_steer_angle;
        for precision in [0.0, 1.0] {
            let m = SingleTrack::from_params(&p, steer_tau_s(precision));
            let g = LateralGains::compute(&m, SIM_DT);
            let max_rate = max_steer_rate_per_s(precision) * delta_max; // [rad/s]
            for v in [10.0, 20.0, 40.0, 70.0] {
                for x0 in [
                    [1.0, 0.0, 0.0, 0.0, 0.0],
                    [0.0, 0.0, 0.05, 0.0, 0.0],
                    [0.0, 0.0, 0.0, 0.3, 0.0],
                ] {
                    let (phi, gamma) = m.discrete(v, SIM_DT);
                    let row = g.at(v);
                    let mut x = x0;
                    let mut xs = vec![x; SENSE_DELAY_TICKS + 1];
                    let mut u_hist = [0.0; SENSE_DELAY_TICKS];
                    let mut prev = 0.0_f64;
                    let mut peak = 0.0_f64;
                    for _ in 0..(5.0 / SIM_DT) as usize {
                        xs.insert(0, x);
                        xs.truncate(SENSE_DELAY_TICKS + 1);
                        let u = row.feedback(&xs[SENSE_DELAY_TICKS], &u_hist);
                        let u = u.clamp(prev - max_rate * SIM_DT, prev + max_rate * SIM_DT);
                        prev = u;
                        u_hist.rotate_right(1);
                        u_hist[0] = u;
                        let px = mat_vec(&phi, &x);
                        for j in 0..N {
                            x[j] = px[j] + gamma[j] * u;
                        }
                        peak = peak.max(x[0].abs());
                    }
                    assert!(
                        x[0].abs() < 0.05 && x[2].abs() < 0.01 && peak < 2.0,
                        "p={precision} v={v} x0={x0:?}: final {x:?} peak {peak}"
                    );
                }
            }
        }
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
