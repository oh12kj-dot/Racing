//! 試乗（テストドライブ）: 人間が操作する1台の入力補助。
//!
//! 設計契約は docs/test-drive.md。人間の入力は `ControlInput`（steer / throttle / brake /
//! clutch / gear / drs）へ変換され、`World::step_sim_tick_with_overrides` の override として
//! `Vehicle::step` にだけ渡る。位置・速度・姿勢は一切書き換えない（不変条件 1・8）。
//! `sim-driver` と `sim-vehicle` は変更しない。変速とクラッチの論理は
//! `sim-driver/src/controller.rs` を手本に、ここで独立に書いている。

use sim_core::SIM_DT;
use sim_vehicle::{ControlInput, Vehicle, WheelIndex};

/// `PlayerRaw::flags`: 自動変速。
pub const PLAYER_AUTO_GEAR: u32 = 1;
/// `PlayerRaw::flags`: ステアリングがキーボード（左/中立/右の3値に近い）。
pub const PLAYER_DIGITAL_STEER: u32 = 2;
/// `PlayerRaw::flags`: ペダルがキーボード（0 か 1）。
pub const PLAYER_DIGITAL_PEDALS: u32 = 4;

/// 1 tick の生入力（UE から毎 tick 渡る）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerRaw {
    /// -1 = 左いっぱい .. +1 = 右いっぱい。
    pub steer: f64,
    /// 0..1。
    pub throttle: f64,
    /// 0..1。
    pub brake: f64,
    /// `PLAYER_*` フラグ。
    pub flags: u32,
    /// 単調増加（wrapping）カウンタ。60 Hz より速い押下を落とさない。
    pub shift_up_count: u8,
    /// ダウンシフトのカウンタ。
    pub shift_down_count: u8,
}

/// キーボード舵の速度 [1/s]（切り込み・戻し）。
const STEER_RATE_IN: f64 = 4.0;
const STEER_RATE_OUT: f64 = 5.0;
/// デジタルペダルの立ち上がり・立ち下がり [1/s]。
const PEDAL_RISE: f64 = 5.0;
const PEDAL_FALL: f64 = 10.0;
const DIGITAL_BRAKE_CAP: f64 = 0.92;
const UPSHIFT_FRACTION: f64 = 0.95;
const DOWNSHIFT_TRIGGER_FRACTION: f64 = 0.50;
const DOWNSHIFT_TARGET_FRACTION: f64 = 0.92;
const MIN_GEAR_DWELL_TICKS: u32 = 30;
const LAUNCH_SPEED_MS: f64 = 3.0;
const LAUNCH_CLUTCH_BITE: f64 = 0.6;
/// 踏んでも進まない状態がこの tick 続いたらクラッチを全接続へ閉じる。
const STALL_TICKS: u32 = 60;
const STALL_RAMP_TICKS: f64 = 30.0;
/// 停止中にブレーキを踏み続けるとバックへ入る tick。
const REVERSE_ENGAGE_TICKS: u32 = 24;

/// 舵角上限の見積り: タイヤのピークスリップ角 [rad] と、当てにする横加速度 [m/s^2]。
const PEAK_SLIP_ANGLE: f64 = 0.08;
const GRIP_ACCEL: f64 = 7.0;
const TC_SLIP_START: f64 = 0.15;
const TC_SLIP_RANGE: f64 = 0.25;
const TC_MIN: f64 = 0.4;

/// 入力補助の状態（セッションが1台ぶん持つ）。
#[derive(Clone, Debug)]
pub struct PlayerAssist {
    raw: PlayerRaw,
    steer: f64,
    throttle: f64,
    brake: f64,
    gear: i8,
    dwell: u32,
    last_up: u8,
    last_down: u8,
    reverse: bool,
    stopped_braking: u32,
    stall: u32,
    tc: f64,
}

impl PlayerAssist {
    /// 1速・中立の状態で始める。
    pub fn new() -> Self {
        Self {
            raw: PlayerRaw::default(),
            steer: 0.0,
            throttle: 0.0,
            brake: 0.0,
            gear: 1,
            dwell: 0,
            last_up: 0,
            last_down: 0,
            reverse: false,
            stopped_braking: 0,
            stall: 0,
            tc: 1.0,
        }
    }

    /// 次の tick から使う生入力。
    pub fn set_raw(&mut self, raw: PlayerRaw) {
        self.raw = raw;
    }

    #[cfg(test)]
    pub(crate) fn gear(&self) -> i8 {
        self.gear
    }

    /// 生入力 → `ControlInput`。1 sim tick に 1 回だけ呼ぶ。車の状態は読み取りのみ。
    pub fn control(&mut self, car: &Vehicle) -> ControlInput {
        let sanitize = |x: f64, lo: f64, hi: f64, fallback: f64| {
            if x.is_finite() {
                x.clamp(lo, hi)
            } else {
                fallback
            }
        };
        let raw_steer = sanitize(self.raw.steer, -1.0, 1.0, 0.0);
        let raw_throttle = sanitize(self.raw.throttle, 0.0, 1.0, 0.0);
        // A non-finite brake falls to the safe side, as `ControlInput::sanitized` does.
        let raw_brake = sanitize(self.raw.brake, 0.0, 1.0, 1.0);
        // A non-finite input is a fault, not a command: hold the wheel, close the throttle and
        // brake, and change nothing else (no reverse, no shift), exactly one tick at a time.
        if !(self.raw.steer.is_finite()
            && self.raw.throttle.is_finite()
            && self.raw.brake.is_finite())
        {
            self.throttle = 0.0;
            self.brake = 1.0;
            self.stopped_braking = 0;
            return ControlInput {
                steer: self.steer,
                throttle: 0.0,
                brake: 1.0,
                clutch: 0.0,
                gear: self.gear,
                drs: false,
            };
        }
        let state = car.state();
        let params = car.params();
        let forward = state.orientation.rotate_vec3(sim_math::Vec3::X);
        let signed_speed = state.velocity.dot(forward);
        let speed = signed_speed.abs();
        let n = params.drivetrain.gear_ratios.len() as i8;
        let limiter = params.engine.limiter_rpm;

        // --- 後退（停止中にブレーキを踏み続ける／アクセルで前進へ戻す）
        if speed < 0.6 && raw_brake > 0.3 && raw_throttle < 0.05 && !self.reverse {
            self.stopped_braking = self.stopped_braking.saturating_add(1);
            if self.stopped_braking >= REVERSE_ENGAGE_TICKS {
                self.reverse = true;
                self.gear = -1;
                self.dwell = 0;
            }
        } else if raw_brake < 0.1 || speed >= 0.6 {
            self.stopped_braking = 0;
        }
        if self.reverse && raw_throttle > 0.3 && signed_speed > -1.5 {
            self.reverse = false;
            self.gear = 1;
            self.dwell = 0;
        }
        // 後退中はペダルを入れ替える（ブレーキキー = 後ろへ加速、アクセルキー = 止める）。
        let (want_throttle, want_brake) = if self.reverse {
            (raw_brake, raw_throttle)
        } else {
            (raw_throttle, raw_brake)
        };

        // --- ペダル（キーボードは立ち上がりをなだらかに）
        if self.raw.flags & PLAYER_DIGITAL_PEDALS != 0 {
            self.throttle = ramp(self.throttle, want_throttle, PEDAL_RISE, PEDAL_FALL);
            self.brake = ramp(
                self.brake,
                want_brake.min(DIGITAL_BRAKE_CAP),
                PEDAL_RISE * 1.6,
                PEDAL_FALL,
            );
        } else {
            self.throttle = want_throttle;
            self.brake = want_brake;
        }

        // --- ステアリング（速度で舵角を絞る。キーボードは舵速を制限）
        // 舵角の上限は「タイヤが飽和しない最大の舵角」: 定常旋回に要る角 + ピークスリップ角。
        // 全舵を一気に入れてもフロントが飽和して曲がらない／滑る、を防ぐ。
        let v = speed.max(6.0);
        let usable = (PEAK_SLIP_ANGLE + GRIP_ACCEL * 2.7 / (v * v))
            / params.steering.max_steer_angle.max(0.05);
        let lock = if self.raw.flags & PLAYER_DIGITAL_STEER != 0 {
            usable * 0.9
        } else {
            usable
        }
        .clamp(0.12, 1.0);
        let target = raw_steer * lock;
        if self.raw.flags & PLAYER_DIGITAL_STEER != 0 {
            let toward_centre = target.abs() < self.steer.abs() || target * self.steer < 0.0;
            let rate = if toward_centre {
                STEER_RATE_OUT
            } else {
                STEER_RATE_IN
            } * SIM_DT;
            self.steer += (target - self.steer).clamp(-rate, rate);
        } else {
            self.steer = target;
        }

        // --- 変速
        let ratios = &params.drivetrain.gear_ratios;
        let est = |gear: i8, v: f64| -> f64 {
            if gear < 1 || ratios.is_empty() {
                return 0.0;
            }
            let r = ratios[(gear as usize - 1).min(ratios.len() - 1)];
            let radius = params.tyre_radius(WheelIndex::RearLeft).max(1e-3);
            v / radius / (2.0 * std::f64::consts::PI) * r * params.drivetrain.final_drive * 60.0
        };
        let ups = self.raw.shift_up_count.wrapping_sub(self.last_up);
        let downs = self.raw.shift_down_count.wrapping_sub(self.last_down);
        self.last_up = self.raw.shift_up_count;
        self.last_down = self.raw.shift_down_count;
        if !self.reverse {
            if self.raw.flags & PLAYER_AUTO_GEAR != 0 {
                if self.dwell >= MIN_GEAR_DWELL_TICKS {
                    // The slower of the two readings is wrong when a wheel spins; use the higher.
                    // Wheel-speed rpm only: the real engine rpm spikes while the clutch slips.
                    let cur = est(self.gear, speed).max(if speed > 6.0 {
                        state.engine_rpm.min(limiter * 1.05)
                    } else {
                        0.0
                    });
                    // Never upshift into an rpm that the downshift rule would undo (hunting).
                    let lands_ok = self.gear < n
                        && cur
                            * (if self.gear < n {
                                ratios[self.gear as usize] / ratios[self.gear as usize - 1]
                            } else {
                                1.0
                            })
                            > (DOWNSHIFT_TRIGGER_FRACTION + 0.05) * limiter;
                    if lands_ok && cur > UPSHIFT_FRACTION * limiter {
                        self.gear += 1;
                        self.dwell = 0;
                    } else if self.gear > 1 {
                        let post = est(self.gear - 1, speed);
                        if cur < DOWNSHIFT_TRIGGER_FRACTION * limiter
                            && post < DOWNSHIFT_TARGET_FRACTION * limiter
                        {
                            self.gear -= 1;
                            self.dwell = 0;
                        }
                    }
                }
            } else if self.dwell >= 6 {
                if ups > 0 && self.gear < n {
                    self.gear += 1;
                    self.dwell = 0;
                } else if downs > 0 && self.gear > 1 {
                    self.gear -= 1;
                    self.dwell = 0;
                }
            }
        }
        self.dwell = self.dwell.saturating_add(1);

        // --- クラッチ（発進は半クラッチ。踏んでも進まない固定点は全接続で破る）
        if speed < 0.3 && self.throttle > 0.1 && self.brake < 0.05 {
            self.stall = self.stall.saturating_add(1);
        } else {
            self.stall = 0;
        }
        let stall_release =
            (f64::from(self.stall.saturating_sub(STALL_TICKS)) / STALL_RAMP_TICKS).clamp(0.0, 1.0);
        let launch = speed < LAUNCH_SPEED_MS && (self.gear == 1 || self.gear == -1);
        let clutch = if launch {
            LAUNCH_CLUTCH_BITE
                * (1.0 - (speed / LAUNCH_SPEED_MS).clamp(0.0, 1.0))
                * (1.0 - stall_release)
        } else {
            0.0
        };

        // --- トラクションコントロール（自動変速＝ビギナー補助のときだけ）。
        // 駆動輪のスリップ比が大きいほどスロットルを絞る（前輪駆動で全開にすると空転して進まない）。
        let mut out_throttle = self.throttle;
        if self.raw.flags & PLAYER_AUTO_GEAR != 0 && !self.reverse && speed > 4.0 {
            use sim_vehicle::DrivetrainLayout as L;
            let driven = |i: usize| match params.drivetrain.layout {
                L::Rwd => i >= 2,
                L::Fwd => i < 2,
                _ => true,
            };
            let slip = state
                .wheels
                .iter()
                .enumerate()
                .filter(|(i, _)| driven(*i))
                .map(|(_, w)| w.slip_ratio)
                .fold(0.0_f64, f64::max);
            let target = (1.0 - (slip - TC_SLIP_START) / TC_SLIP_RANGE).clamp(TC_MIN, 1.0);
            self.tc = if target < self.tc {
                target
            } else {
                (self.tc + 3.0 * SIM_DT).min(target)
            };
            out_throttle *= self.tc;
        } else {
            self.tc = 1.0;
        }

        ControlInput {
            steer: self.steer,
            throttle: out_throttle,
            brake: self.brake,
            clutch,
            gear: self.gear,
            drs: false,
        }
        .sanitized(n.max(1) as usize)
    }
}

impl Default for PlayerAssist {
    fn default() -> Self {
        Self::new()
    }
}

fn ramp(cur: f64, target: f64, rise: f64, fall: f64) -> f64 {
    let step = if target > cur { rise } else { fall } * SIM_DT;
    cur + (target - cur).clamp(-step, step)
}
