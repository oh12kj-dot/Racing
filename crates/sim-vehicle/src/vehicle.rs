//! 車両本体。[`Vehicle::step`] が唯一の状態遷移である。
//!
//! # 1 ステップの処理順（決定性のため順序を変えないこと）
//!
//! 1. 入力のクランプ（[`ControlInput::sanitized`]）
//! 2. ステアリングラックの一次遅れ -> 実舵角
//! 3. サスペンション: 接地探索 -> `compression` -> 減衰速度の平滑化 -> `load`
//! 4. パワートレイン: エンジン -> クラッチ -> ギア -> LSD -> 各輪の駆動トルク
//! 5. 車輪 / タイヤを [`crate::WHEEL_SUBSTEPS`] 分割して 960 Hz で解く
//! 6. 空力と重力を足し、剛体を半陰的オイラーで 240 Hz 積分
//! 7. 消耗品（任意。Phase 6A）: タイヤ熱・摩耗・グリップ係数と燃料を進める
//! 8. 破綻検知。不変条件が破れていたらこの tick の更新を丸ごと破棄する
//!
//! 消耗品（[`VehicleState::consumables`]）が `None` の経路では、手順 7 を含め新しい演算は
//! 一切走らない（`Option` で分岐するだけ。`1.0` を掛けず、既存の演算順序も変えない）。

use sim_math::DetMath;
use crate::aero::{aero_loads, AeroWake};
use crate::consumable::{tyre_design_loads, tyre_size_factors, TyreCompoundParams, VehicleInit};
use crate::contact::{ChassisConstraint, ChassisMotion, ContactWrench};
use crate::ground::GroundProbe;
use crate::input::ControlInput;
use crate::params::{need_range, CombinedSlip, Derived, VehicleParams, VehicleParamsError};
use crate::powertrain::{step_powertrain, Powertrain, RPM_TO_RAD_PER_S};
use crate::state::{ConsumableState, VehicleState, WheelIndex, WheelState};
use crate::tyre::{step_tyre, TyreInput, TyreMemory};
use crate::{GRAVITY, PHYSICS_DT, WHEEL_SUBSTEPS};
use sim_math::util::approach_exponential;
use sim_math::{Quat, Vec3};

/// `compression_velocity` の平滑化時定数 [s]。
///
/// 生の差分は縁石で数値的に跳ね、ダンパ力が発散する。
pub const COMPRESSION_VELOCITY_TIME_CONSTANT: f64 = 0.005;

/// ダンパ力の安全弁。静的荷重に対する倍率。
pub const DAMPER_FORCE_LIMIT_RATIO: f64 = 8.0;

/// 破綻とみなす速度 [m/s]。
pub const MAX_SPEED: f64 = 200.0;

/// 破綻とみなす角速度 [rad/s]。
pub const MAX_ANGULAR_SPEED: f64 = 50.0;

/// 1 輪ぶんの接地情報。1 ステップの中だけで使う。
#[derive(Clone, Copy)]
struct Contact {
    grounded: bool,
    point: Vec3,
    normal: Vec3,
    grip: f64,
    rolling_resistance: f64,
    /// 車輪の前方向を接地面へ射影して正規化したもの。
    forward: Vec3,
    /// 車輪の右方向（接地面内）。
    right: Vec3,
    /// 接地点のワールド速度 [m/s]。
    velocity: Vec3,
}

impl Default for Contact {
    fn default() -> Self {
        Contact {
            grounded: false,
            point: Vec3::ZERO,
            normal: Vec3::Y,
            grip: 1.0,
            rolling_resistance: 0.0,
            forward: Vec3::X,
            right: Vec3::Z,
            velocity: Vec3::ZERO,
        }
    }
}

/// 1 ステップ内でサブステップ平均したタイヤの発熱入力（タイヤモデル有効時のみ作る）。
#[derive(Clone, Copy)]
struct WheelHeat {
    /// `|Fx (v_long - spin r)| + |Fy v_lat|` のサブステップ平均 [W]。
    slip_power_w: [f64; 4],
    /// `|v_long|` のサブステップ平均 [m/s]。
    v_abs: [f64; 4],
    /// `slip_power_w` のうち縦成分 `|Fx (v_long - spin r)|` [W]（読み取り専用テレメトリ、較正の診断用）。
    slip_power_long_w: [f64; 4],
    /// `slip_power_w` のうち横成分 `|Fy v_lat|` [W]（同上）。
    slip_power_lat_w: [f64; 4],
}

/// The service condition: speed below this [m/s] ...
const SERVICE_MAX_SPEED_MPS: f64 = 0.1;
/// ... and the brake at or above this.
const SERVICE_MIN_BRAKE: f64 = 0.5;

/// A pit service in progress.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ServiceProgress {
    tyre_left_s: Option<f64>,
    fuel_left_kg: f64,
    fit_temp_c: f64,
}

/// 車両。
///
/// 状態を変える公開メソッドは [`Vehicle::step`] のみである。
/// Transform / Position / Velocity を外部から書き換える経路は存在しない。
#[derive(Clone, Debug)]
pub struct Vehicle {
    params: VehicleParams,
    derived: Derived,
    state: VehicleState,
    tyre: [TyreMemory; 4],
    powertrain: Powertrain,
    contact_power_loss: f64,
    standing_slip_feedback: bool,
    applied_power_loss: f64,
    /// タイヤモデルが有効ならそのコンパウンド（構築時に決まり、以後不変）。
    compound: Option<TyreCompoundParams>,
    /// タイヤサイズ係数 `s_i`（設計荷重 = 静的 + v_ref=50 m/s の空力ダウンフォース、/ 4 輪平均、§12b）。構築時に決まる
    /// パラメータで状態ではない。タイヤモデル有効時の熱・摩耗更新にだけ使う。
    tyre_size: [f64; 4],
    /// 読み取り専用テレメトリ: タイヤモデル有効時のみ積算するスリップ仕事 [J] の縦/横内訳
    /// （`[wheel][0 = 縦, 1 = 横]`）。物理にも `consumables` にも一切フィードバックしない。
    slip_energy_split_j: [[f64; 2]; 4],
    /// 最初の step でサスペンションの差分速度に偽のスパイクを出さないためのフラグ。
    initialized: bool,
    /// Pit service in progress (Phase 6B). `None` runs nothing.
    service: Option<ServiceProgress>,
    /// Completed services.
    services_done: u32,
    /// Tyre sets fitted by service.
    tyre_fits: u32,
    last_wheel_ground: [Option<crate::ground::GroundHit>;4],
}

impl Vehicle {
    /// パラメータと初期姿勢から構築する。`params.validate()` を内部で呼ぶ。
    ///
    /// `position` は**重心**のワールド座標。`yaw` は `+X` を 0 とし左回りが正。
    pub fn new(
        params: VehicleParams,
        position: Vec3,
        yaw: f64,
    ) -> Result<Self, VehicleParamsError> {
        Self::new_with_velocity(params, position, yaw, Vec3::ZERO)
    }

    /// 初速つきで構築する。ローリングスタートと単体テスト用。
    ///
    /// 車輪は転がり状態（スリップ 0）で初期化される。
    /// これは初期条件の指定であって、外部からの状態書き換え経路ではない
    /// （構築後に速度を与える手段は存在しない）。
    pub fn new_with_velocity(
        params: VehicleParams,
        position: Vec3,
        yaw: f64,
        velocity: Vec3,
    ) -> Result<Self, VehicleParamsError> {
        Self::new_with_init(params, position, yaw, velocity, VehicleInit::default())
    }

    /// 初速と消耗品の初期条件つきで構築する（Phase 6A）。
    ///
    /// `init` に `compound` も `fuel_kg` も無ければ [`Self::new_with_velocity`] と完全に同じ
    /// （`consumables` は `None`）。これも初期条件の指定であって、構築後に状態を書き換える
    /// 経路ではない。
    pub fn new_with_init(
        params: VehicleParams,
        position: Vec3,
        yaw: f64,
        velocity: Vec3,
        init: VehicleInit,
    ) -> Result<Self, VehicleParamsError> {
        params.validate()?;
        if let Some(c) = &init.compound {
            c.validate()?;
        }
        if let Some(f) = init.fuel_kg {
            need_range("init.fuel_kg", f, 0.0, params.fuel.capacity_kg)?;
        }
        if let Some(t) = init.start_tyre_temp_c {
            need_range("init.start_tyre_temp_c", t, -50.0, 300.0)?;
        }
        need_range("init.start_tyre_wear", init.start_tyre_wear, 0.0, 1.0)?;
        let derived = Derived::new(&params);
        // Only a compound reads the size factors; skip the arithmetic on the off path.
        let tyre_size = if init.compound.is_some() {
            tyre_size_factors(tyre_design_loads(&params))
        } else {
            [1.0; 4]
        };
        let orientation = Quat::from_axis_angle(Vec3::Y, yaw);
        let forward = orientation * Vec3::X;
        let forward_speed = velocity.dot(forward);

        let mut wheels = [WheelState::default(); 4];
        for w in WheelIndex::ALL {
            let i = w as usize;
            wheels[i].spin = forward_speed / derived.tyre_radius[i];
        }

        let mut state = VehicleState {
            position,
            orientation,
            velocity,
            angular_velocity: Vec3::ZERO,
            wheels,
            engine_rpm: params.engine.idle_rpm,
            gear: 0,
            last_input: ControlInput::default(),
            aero_downforce: 0.0,
            recovered_steps: 0,
            consumables: None,
        };
        if init.compound.is_some() || init.fuel_kg.is_some() {
            let compound = init.compound.unwrap_or_default();
            let temp = init.start_tyre_temp_c.unwrap_or(compound.t_env_c);
            let mut tyre = compound.initial_state(temp, init.start_tyre_wear);
            if init.compound.is_none() {
                // タイヤモデル無効（燃料のみ）。grip 係数は使われないので中立値で置く。
                tyre.grip_factor = 1.0;
            }
            state.consumables = Some(ConsumableState {
                tyres: [tyre; 4],
                fuel_kg: init.fuel_kg,
                mass_kg: params.mass.total_kg + init.fuel_kg.unwrap_or(0.0),
            });
        }

        Ok(Vehicle {
            powertrain: Powertrain::new(params.engine.idle_rpm),
            contact_power_loss: 0.0,
            standing_slip_feedback: false,
            applied_power_loss: 0.0,
            params,
            derived,
            state,
            tyre: [TyreMemory::default(); 4],
            compound: init.compound,
            tyre_size,
            slip_energy_split_j: [[0.0; 2]; 4],
            initialized: false,
            service: None,
            services_done: 0,
            tyre_fits: 0,
            last_wheel_ground: [None;4],
        })
    }

    /// Requests a pit service (Phase 6B). It progresses inside [`Vehicle::step`] only while the
    /// car is stationary with the brake held; a lapse pauses it and does not reset it. Ignored
    /// when the consumables model is off.
    pub fn request_service(&mut self, req: crate::consumable::ServiceRequest) {
        if self.state.consumables.is_some() {
            self.service = Some(ServiceProgress {
                tyre_left_s: req.tyre_time_s,
                fuel_left_kg: req.refuel_kg.max(0.0),
                fit_temp_c: req.fit_temp_c,
            });
        }
    }

    /// Completed services (read-only).
    #[inline]
    pub fn services_done(&self) -> u32 {
        self.services_done
    }

    /// Tyre sets fitted by service (read-only).
    #[inline]
    pub fn tyre_fits(&self) -> u32 {
        self.tyre_fits
    }

    /// Whether a service is requested and not finished (read-only).
    #[inline]
    pub fn service_active(&self) -> bool {
        self.service.is_some()
    }

    /// Actual grounded wheel probe used by the most recent integration tick.
    pub fn last_wheel_ground(&self, wheel: WheelIndex) -> Option<crate::ground::GroundHit> {
        self.last_wheel_ground[wheel as usize]
    }

    /// 現在の状態。
    pub fn state(&self) -> &VehicleState {
        &self.state
    }

    /// パラメータ。
    pub fn params(&self) -> &VehicleParams {
        &self.params
    }

    /// Arm first-gear reflected inertia once when placed on the starting grid.
    pub fn prepare_grid_launch(&mut self) {
        self.powertrain.arm_grid();
    }

    /// Evaluate dry/wet standing launch traction feedback until first upshift.
    /// No throttle addition or change to this vehicle's mechanical grip.
    pub fn arm_standing_slip_feedback(&mut self) {
        self.standing_slip_feedback = true;
    }

    /// How the tyres combine slips from now on (a parameter, not a state;
    /// `docs/overtaking-v3-s1.md`).
    pub fn set_combined_slip(&mut self, mode: CombinedSlip) {
        self.params.tyre.combined_slip = mode;
    }

    /// タイヤモデルが有効ならそのコンパウンド。
    pub fn compound(&self) -> Option<&TyreCompoundParams> {
        self.compound.as_ref()
    }

    /// タイヤサイズ係数 `s_i`（WheelIndex 順、平均 1）。読み取り専用。
    pub fn tyre_size_factors(&self) -> [f64; 4] {
        // The stored copy is only filled when a compound is present; derive it on demand.
        tyre_size_factors(tyre_design_loads(&self.params))
    }

    /// 読み取り専用テレメトリ: 車輪ごとの累積スリップ仕事 [J] の `[縦, 横]` 内訳
    /// （タイヤモデル有効時のみ積算。無効なら常に 0）。和は `TyreThermalState::slip_energy_j`。
    pub fn slip_energy_split_j(&self) -> [[f64; 2]; 4] {
        self.slip_energy_split_j
    }

    /// 車輪の取り付け点（車体ローカル）。可視化とデバッグ用。
    pub fn wheel_mount_local(&self, w: WheelIndex) -> Vec3 {
        self.derived.mount_local[w as usize]
    }

    /// サスペンションの自由長 [m]。`wheel_world_transform` の検証に使う。
    pub fn suspension_rest_length(&self) -> f64 {
        self.derived.rest_length
    }

    /// 車輪の現在のワールド姿勢。
    ///
    /// **Visual Suspension はこれを使う**（物理と別系統で偽装しないこと）。
    /// 位置は取り付け点から車体上方向へ `rest_length - compression` だけ下げた点であり、
    /// `compression` は物理が決めた値そのものである（T-VEH-11）。
    pub fn wheel_world_transform(&self, w: WheelIndex) -> (Vec3, Quat) {
        let i = w as usize;
        let s = &self.state;
        let mount_world = s.position + s.orientation * self.derived.mount_local[i];
        let travel = self.derived.rest_length - s.wheels[i].compression;
        let center = mount_world - s.up() * travel;
        // ステアは +Y まわり。+Y 正回転は左向きなので実舵角（右が正）を反転する。
        let steer = Quat::from_axis_angle(Vec3::Y, -s.wheels[i].steer_angle);
        // 転がりは車軸（車輪ローカル +Z）まわり。前進で -Z 回転。
        let spin = Quat::from_axis_angle(Vec3::Z, -s.wheels[i].rotation);
        (center, s.orientation * steer * spin)
    }

    /// 1 物理ステップ進める。`dt` は必ず [`PHYSICS_DT`]。
    ///
    /// `external` は車車間接触などの外力（`docs/phase-3-contact.md`）。空スライスなら
    /// 接触が無い場合と完全に等価（`integrate_body` で加算ループが 0 回になるだけ）。
    ///
    /// `dt` が非有限または非正の場合、状態を変えずに戻る。
    ///
    /// `Self::step_with_wake(input, ground, external, AeroWake::NEUTRAL, dt)` と
    /// 厳密に等価（TASK-4-6）。
    pub fn step(
        &mut self,
        input: &ControlInput,
        ground: &dyn GroundProbe,
        external: &[ContactWrench],
        dt: f64,
    ) {
        self.step_with_wake(input, ground, external, AeroWake::NEUTRAL, dt);
    }

    /// [`Self::step`] のウェイク（TASK-4-6・スリップストリーム/ダーティエア）付き版。
    /// `wake` 以外の引数・挙動は [`Self::step`] と同一。
    pub fn step_with_wake(
        &mut self,
        input: &ControlInput,
        ground: &dyn GroundProbe,
        external: &[ContactWrench],
        wake: AeroWake,
        dt: f64,
    ) {
        self.step_with_constraint(input, ground, external, wake, dt, None);
    }

    /// Local half extents (forward, up, right) and centre offset from the CG [m]
    /// of the static-barrier collision box. Queries and impacts use the same shape.
    #[inline]
    pub fn chassis_box(&self) -> (Vec3, Vec3) {
        let dims = self.params.dimensions;
        let clearance = 0.10_f64.min(dims.height * 0.25);
        let height = dims.height - clearance;
        (
            Vec3::new(dims.length * 0.5, height * 0.5, dims.width * 0.5),
            Vec3::Y * (clearance + height * 0.5 - self.params.mass.cg_height),
        )
    }

    /// Record a bounded power loss supplied by the actual vehicle contact solver. A
    /// multi-sample impact cannot add loss repeatedly: only the largest severity is retained.
    pub fn record_contact_power_loss(&mut self, loss: f64) {
        if loss.is_finite() {
            self.contact_power_loss = self.contact_power_loss.max(loss.clamp(0.0, 0.12));
        }
    }

    /// Maximum recorded power loss; no torque restriction at low speed.
    pub fn contact_power_loss(&self) -> f64 {
        self.contact_power_loss
    }

    /// Run the existing fixed-step vehicle update, optionally resolving static
    /// chassis contacts after the ordinary forces and before writing the pose.
    pub fn step_with_constraint(
        &mut self,
        input: &ControlInput,
        ground: &dyn GroundProbe,
        external: &[ContactWrench],
        wake: AeroWake,
        dt: f64,
        constraint: Option<&dyn ChassisConstraint>,
    ) {
        debug_assert!(
            !(dt.is_finite() && dt > 0.0) || (dt - PHYSICS_DT).abs() < 1.0e-12,
            "sim-vehicle は固定タイムステップのみを受け付ける"
        );
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }

        let mut input = input.sanitized(self.params.drivetrain.gear_ratios.len());
        let snapshot = self.state.clone();
        let tyre_snapshot = self.tyre;
        let powertrain_snapshot = self.powertrain;
        let slip_energy_snapshot = self.slip_energy_split_j;
        let service_snapshot = (self.service, self.services_done, self.tyre_fits);

        self.apply_steering(&input, dt);
        let contacts = self.solve_suspension(ground, dt);
        if self.standing_slip_feedback {
            // A subsequent pit release or first-gear corner must not re-arm it.
            if input.gear > 1 || self.powertrain.gear > 1 {
                self.standing_slip_feedback = false;
            } else if external.is_empty() {
                input.throttle = self.locked_launch_throttle(input, &contacts, dt);
            }
        }
        let heat = self.solve_wheels(&input, &contacts, dt);
        self.integrate_body(&contacts, external, wake, dt, constraint);
        // 消耗品は `None` なら分岐だけで何も走らない。質量・慣性（積分）は更新前の燃料を使う。
        if self.state.consumables.is_some() {
            self.update_consumables(heat, dt);
        }
        if self.service.is_some() {
            self.update_service(&input, dt);
        }

        self.state.last_input = input;
        self.state.gear = self.powertrain.gear;

        if !self.invariants_hold() {
            self.state = snapshot;
            self.tyre = tyre_snapshot;
            self.powertrain = powertrain_snapshot;
            self.slip_energy_split_j = slip_energy_snapshot;
            (self.service, self.services_done, self.tyre_fits) = service_snapshot;
            self.state.recovered_steps += 1;
        }
        self.initialized = true;
    }

    // ----------------------------------------------------------------------------------
    // ステアリング
    // ----------------------------------------------------------------------------------

    fn apply_steering(&mut self, input: &ControlInput, dt: f64) {
        let target = input.steer * self.params.steering.max_steer_angle;
        let tc = self.params.steering.time_constant;
        for w in WheelIndex::ALL {
            let i = w as usize;
            let angle = if w.is_front() { target } else { 0.0 };
            self.state.wheels[i].steer_angle =
                approach_exponential(self.state.wheels[i].steer_angle, angle, tc, dt);
        }
    }

    // ----------------------------------------------------------------------------------
    // サスペンション
    // ----------------------------------------------------------------------------------

    /// 接地探索と荷重の算出。**荷重移動を直接計算して代入しない。**
    /// ピッチ / ロール / 荷重移動はここで生じる力の合力から創発する。
    fn solve_suspension(&mut self, ground: &dyn GroundProbe, dt: f64) -> [Contact; 4] {
        self.last_wheel_ground = [None;4];
        let mut contacts = [Contact::default(); 4];
        let mut compression = [0.0f64; 4];

        let position = self.state.position;
        let orientation = self.state.orientation;
        let velocity = self.state.velocity;
        let omega = self.state.angular_velocity;
        let susp = self.params.suspension;
        let travel_up = susp.travel_up;
        let probe_extra = self.derived.rest_length + susp.travel_down;

        // --- 1st pass: 幾何と縮み量 -----------------------------------------------------
        for w in WheelIndex::ALL {
            let i = w as usize;
            let radius = self.derived.tyre_radius[i];
            let mount_world = position + orientation * self.derived.mount_local[i];
            let hit = ground.probe(mount_world, probe_extra + radius);

            let Some(hit) = hit else {
                self.state.wheels[i].grounded = false;
                self.tyre[i].reset();
                continue;
            };

            let drop = mount_world.y - hit.point.y;
            let raw = (self.derived.rest_length + radius) - drop;
            let c = raw.clamp(0.0, travel_up);
            compression[i] = c;

            if c <= 0.0 {
                self.state.wheels[i].grounded = false;
                self.tyre[i].reset();
                continue;
            }

            let normal = hit.normal.try_normalize().unwrap_or(Vec3::Y);
            // 車輪の前方向（車体ローカル）。実舵角は右が正なので +Z 側へ向ける。
            let steer = self.state.wheels[i].steer_angle;
            let fwd_body = Vec3::new(steer.dcos(), 0.0, steer.dsin());
            let fwd_world = orientation * fwd_body;
            let fwd_plane = (fwd_world - normal * fwd_world.dot(normal))
                .try_normalize()
                .unwrap_or(fwd_world);
            let right_plane = fwd_plane.cross(normal);

            self.last_wheel_ground[i] = Some(hit);
            contacts[i] = Contact {
                grounded: true,
                point: hit.point,
                normal,
                grip: hit.grip.max(0.0),
                rolling_resistance: hit.rolling_resistance.max(0.0),
                forward: fwd_plane,
                right: right_plane,
                velocity: velocity + omega.cross(hit.point - position),
            };
        }

        // --- 2nd pass: 減衰速度とばね力 -------------------------------------------------
        // アンチロールバーが対輪の縮み量を必要とするため 2 段に分ける。
        for w in WheelIndex::ALL {
            let i = w as usize;
            let wheel = &mut self.state.wheels[i];

            if !contacts[i].grounded {
                wheel.compression = 0.0;
                wheel.compression_velocity = 0.0;
                wheel.load = 0.0;
                wheel.grounded = false;
                wheel.slip_ratio = 0.0;
                wheel.slip_angle = 0.0;
                wheel.force_long = 0.0;
                wheel.force_lat = 0.0;
                wheel.friction_limit = 0.0;
                wheel.grip_usage = 0.0;
                continue;
            }

            let c = compression[i];
            let raw_velocity = if self.initialized {
                (c - wheel.compression) / dt
            } else {
                0.0
            };
            let cv = approach_exponential(
                wheel.compression_velocity,
                raw_velocity,
                COMPRESSION_VELOCITY_TIME_CONSTANT,
                dt,
            );

            let k = self.derived.spring_rate[i];
            let f_spring = k * c * (1.0 + susp.progressive * c / travel_up);
            let damper_coeff = if cv > 0.0 {
                self.derived.damper_bump[i]
            } else {
                self.derived.damper_rebound[i]
            };
            let damper_limit = self.derived.static_load[i] * DAMPER_FORCE_LIMIT_RATIO;
            let f_damper = (damper_coeff * cv).clamp(-damper_limit, damper_limit);
            let f_arb = self.derived.arb[i] * (c - compression[w.opposite() as usize]);

            wheel.compression = c;
            wheel.compression_velocity = cv;
            // **負の荷重（引っ張り）を許すと車体が路面に吸着する。**
            wheel.load = (f_spring + f_damper + f_arb).max(0.0);
            wheel.grounded = true;
        }

        contacts
    }

    // ----------------------------------------------------------------------------------
    // 車輪とタイヤ（サブステップ）
    // ----------------------------------------------------------------------------------

    /// Tire slip feedback at the same 240 Hz update as the delivered torque.
    /// It cannot grant a throttle increase, touch a braking command, or change
    /// tyre forces. Evaluate the actual axle torque with a cloned engine state.
    fn locked_launch_throttle(&self, input: ControlInput, contacts: &[Contact; 4], dt: f64) -> f64 {
        let requested = input.throttle;
        if input.brake > 0.0 || requested <= 0.0 || input.clutch > 0.0 || input.gear != 1
            || self.powertrain.gear != 1 || self.powertrain.shift_timer > 0.0
            || self.powertrain.limiter_active || self.contact_power_loss > 0.0
            || !matches!(self.params.drivetrain.layout, crate::params::DrivetrainLayout::Rwd)
            || !contacts[2..].iter().all(|c| c.grounded)
        { return requested; }
        let tyre = &self.params.tyre;
        let peak = self.derived.kappa_peak;
        let mut omega = [0.0; 4];
        let mut error = [0.0; 4];
        let mut response = [1.0; 4];
        let mut force_long = [0.0; 4];
        let scale = |i: usize| match (&self.compound, &self.state.consumables) {
            (Some(_), Some(c)) => c.tyres[i].grip_factor,
            _ => 1.0,
        };
        let h = dt / f64::from(WHEEL_SUBSTEPS);
        for i in 2..4 {
            let c = &contacts[i];
            let v = c.velocity.dot(c.forward);
            if v < crate::tyre::LOW_SPEED_BLEND { return requested; }
            let radius = self.derived.tyre_radius[i];
            omega[i] = self.state.wheels[i].spin;
            let allowed_omega = v * (1.0 + peak) / radius;
            let raw_excess = omega[i] - allowed_omega;
            // Relaxed slip is the actual model state; raw slip anticipates
            // overshoot that hasn't reached the relaxed tyre state yet.
            let relaxed_excess = (self.tyre[i].slip_ratio - peak) * v / radius;
            error[i] = raw_excess.max(relaxed_excess).max(0.0);
            response[i] = (tyre.relaxation_length / v).max(dt);
            if error[i] > 0.0 || i == 2 || error[2] > 0.0 {
                let mut memory = self.tyre[i];
                let out = step_tyre(tyre, &self.derived, &TyreInput {
                    load: self.state.wheels[i].load,
                    grip: c.grip * scale(i), v_long: v,
                    v_lat: c.velocity.dot(c.right), spin: omega[i], radius,
                }, &mut memory, h);
                force_long[i] = out.force_long;
            }
        }
        if error[2] == 0.0 && error[3] == 0.0 { return requested; }
        let total = (force_long[2] + force_long[3]).max(0.0);
        // With the existing force still applied, keep the driven wheel at
        // tyre peak as the chassis accelerates. Remove excess spin over one
        // tyre relaxation length, never through the service brakes.
        let mass = self.effective_mass_inertia().0;
        let mut torque = [f64::INFINITY; 4];
        for i in 2..4 {
            if error[i] == 0.0 { continue; }
            let r = self.derived.tyre_radius[i];
            let growth = (1.0 + peak) * total / (mass * r);
            let omega_dot = growth - error[i] / response[i];
            torque[i] = force_long[i] * r + self.derived.wheel_inertia[i] * omega_dot;
        }
        omega[0] = self.state.wheels[0].spin;
        omega[1] = self.state.wheels[1].spin;
        let forecast = |throttle| {
            let mut p = self.powertrain;
            let trial = ControlInput { throttle, ..input };
            step_powertrain(&self.params, &self.derived, &mut p, &trial, &omega,
                self.state.consumables.and_then(|c| c.fuel_kg), dt, 1.0).wheel_torque
        };
        let fits = |throttle| {
            let axle = forecast(throttle);
            axle[2] <= torque[2] && axle[3] <= torque[3]
        };
        if fits(requested) { return requested; }
        // Constraint is monotone in nonnegative throttle under normal first
        // gear drive. Bisection resolution is finer than one pedal percent.
        let mut lo = 0.0;
        let mut hi = requested;
        for _ in 0..8 {
            let mid = 0.5 * (lo + hi);
            if fits(mid) { lo = mid; } else { hi = mid; }
        }
        lo
    }

    /// タイヤモデルが有効なら、サブステップ平均のスリップ仕事率などを返す。
    fn solve_wheels(
        &mut self,
        input: &ControlInput,
        contacts: &[Contact; 4],
        dt: f64,
    ) -> Option<WheelHeat> {
        let mut spins = [0.0f64; 4];
        for w in WheelIndex::ALL {
            spins[w as usize] = self.state.wheels[w as usize].spin;
        }

        let drive_scale = if self.contact_power_loss > 0.0 {
            self.applied_power_loss = (self.applied_power_loss + 0.08 * dt).min(self.contact_power_loss);
            // Full authority for stationary/rejoining cars, reverse, and all service braking.
            let frac = ((self.state.forward_speed() - 15.0) / 15.0).clamp(0.0, 1.0);
            if input.gear > 0 { 1.0 - self.applied_power_loss * frac * frac * (3.0 - 2.0 * frac) } else { 1.0 }
        } else {
            1.0
        };
        let drive = step_powertrain(
            &self.params,
            &self.derived,
            &mut self.powertrain,
            input,
            &spins,
            self.state.consumables.and_then(|c| c.fuel_kg),
            dt,
            drive_scale,
        );
        self.state.engine_rpm = drive.engine_rpm;

        // タイヤモデル有効時だけ、前ステップ末尾のグリップ係数を grip 入力に掛ける。
        let grip_scale: Option<[f64; 4]> = match (&self.compound, &self.state.consumables) {
            (Some(_), Some(c)) => Some([
                c.tyres[0].grip_factor,
                c.tyres[1].grip_factor,
                c.tyres[2].grip_factor,
                c.tyres[3].grip_factor,
            ]),
            _ => None,
        };
        let mut acc_slip_power = [0.0f64; 4];
        let mut acc_v_abs = [0.0f64; 4];
        let mut acc_slip_long = [0.0f64; 4];
        let mut acc_slip_lat = [0.0f64; 4];

        let launch_inertia = self.powertrain.launch_inertia(
            &self.params, self.derived.driven_count, input.clutch,
        );
        let sub_dt = dt / f64::from(WHEEL_SUBSTEPS);
        let mut acc_long = [0.0f64; 4];
        let mut acc_lat = [0.0f64; 4];
        let mut acc_limit = [0.0f64; 4];
        let mut acc_usage = [0.0f64; 4];
        let substeps = f64::from(WHEEL_SUBSTEPS);

        for _ in 0..WHEEL_SUBSTEPS {
            for w in WheelIndex::ALL {
                let i = w as usize;
                let inertia = self.derived.wheel_inertia[i]
                    + if self.derived.driven[i] { launch_inertia } else { 0.0 };
                let radius = self.derived.tyre_radius[i];
                let contact = &contacts[i];

                let (force_long, resist) = if contact.grounded {
                    let load = self.state.wheels[i].load;
                    let v_long = contact.velocity.dot(contact.forward);
                    let v_lat = contact.velocity.dot(contact.right);
                    let spin_now = self.state.wheels[i].spin;
                    let grip = match grip_scale {
                        Some(g) => contact.grip * g[i],
                        None => contact.grip,
                    };
                    let out = step_tyre(
                        &self.params.tyre,
                        &self.derived,
                        &TyreInput {
                            load,
                            grip,
                            v_long,
                            v_lat,
                            spin: spin_now,
                            radius,
                        },
                        &mut self.tyre[i],
                        sub_dt,
                    );
                    if grip_scale.is_some() {
                        // 接地点の滑り速度に対する仕事率 |Fx (v_long - spin r)| + |Fy v_lat|。
                        let p_long = (out.force_long * (v_long - spin_now * radius)).abs();
                        let p_lat = (out.force_lat * v_lat).abs();
                        acc_slip_power[i] += p_long + p_lat;
                        acc_slip_long[i] += p_long;
                        acc_slip_lat[i] += p_lat;
                        acc_v_abs[i] += v_long.abs();
                    }
                    acc_long[i] += out.force_long;
                    acc_lat[i] += out.force_lat;
                    acc_limit[i] += out.friction_limit;
                    acc_usage[i] += out.grip_usage;
                    let rolling = contact.rolling_resistance * load * radius;
                    (out.force_long, rolling)
                } else {
                    (0.0, 0.0)
                };

                // I * dspin/dt = T_drive - Fx * r  (ここまでが加速方向)
                let mut spin = self.state.wheels[i].spin
                    + (drive.wheel_torque[i] - force_long * radius) / inertia * sub_dt;

                // ブレーキと転がり抵抗は常に減速方向。
                // **|spin| * I / dt で頭打ちにすることで符号反転による振動を防ぐ。**
                // ロックアップはこの結果として創発する（専用の判定は存在しない）。
                let brake = input.brake * self.derived.brake_torque[i];
                let opposing = (brake + resist).min(spin.abs() * inertia / sub_dt);
                let sign = if spin > 0.0 {
                    1.0
                } else if spin < 0.0 {
                    -1.0
                } else {
                    0.0
                };
                spin -= opposing * sign * sub_dt / inertia;

                self.state.wheels[i].spin = spin;
                self.state.wheels[i].rotation = (self.state.wheels[i].rotation + spin * sub_dt)
                    .rem_euclid(std::f64::consts::TAU);
            }
        }

        for w in WheelIndex::ALL {
            let i = w as usize;
            let wheel = &mut self.state.wheels[i];
            if contacts[i].grounded {
                wheel.force_long = acc_long[i] / substeps;
                wheel.force_lat = acc_lat[i] / substeps;
                wheel.friction_limit = acc_limit[i] / substeps;
                wheel.grip_usage = acc_usage[i] / substeps;
                wheel.slip_ratio = self.tyre[i].slip_ratio;
                wheel.slip_angle = self.tyre[i].slip_angle;
            }
        }

        if grip_scale.is_some() {
            Some(WheelHeat {
                slip_power_w: acc_slip_power.map(|x| x / substeps),
                v_abs: acc_v_abs.map(|x| x / substeps),
                slip_power_long_w: acc_slip_long.map(|x| x / substeps),
                slip_power_lat_w: acc_slip_lat.map(|x| x / substeps),
            })
        } else {
            None
        }
    }

    // ----------------------------------------------------------------------------------
    // 消耗品（Phase 6A）
    // ----------------------------------------------------------------------------------

    /// タイヤ熱・摩耗・グリップ係数と燃料を 1 ステップ進める（`consumables` が `Some` のときだけ呼ぶ）。
    ///
    /// 書き換えるのは `self.state.consumables` だけ。`step_with_wake` のスナップショットが
    /// 状態全体を含むため、破綻検知のロールバックにも自動で含まれる。
    fn update_consumables(&mut self, heat: Option<WheelHeat>, dt: f64) {
        let Some(mut c) = self.state.consumables else {
            return;
        };

        if let (Some(compound), Some(heat)) = (&self.compound, heat) {
            for w in WheelIndex::ALL {
                let i = w as usize;
                let wheel = &self.state.wheels[i];
                if wheel.grounded {
                    self.slip_energy_split_j[i][0] += heat.slip_power_long_w[i] * dt;
                    self.slip_energy_split_j[i][1] += heat.slip_power_lat_w[i] * dt;
                    compound.step_thermal(
                        &mut c.tyres[i],
                        self.tyre_size[i],
                        heat.slip_power_w[i],
                        wheel.load,
                        heat.v_abs[i],
                        true,
                        dt,
                    );
                } else {
                    // 接地していない車輪は発熱 0 のまま放熱だけ続ける（接地点速度は定義できないので 0）。
                    compound.step_thermal(
                        &mut c.tyres[i],
                        self.tyre_size[i],
                        0.0,
                        0.0,
                        0.0,
                        false,
                        dt,
                    );
                }
            }
        }

        if let Some(fuel) = c.fuel_kg {
            let burn = self.params.fuel.burn_kg(self.powertrain.engine_power_w, dt);
            c.fuel_kg = Some(if fuel > 0.0 {
                (fuel - burn).max(0.0)
            } else {
                0.0
            });
        }
        c.mass_kg = self.derived.mass + c.fuel_kg.unwrap_or(0.0);

        self.state.consumables = Some(c);
    }

    /// Advances the pit service one step (Phase 6B). Only with a request pending; the condition
    /// is the contract's: stationary with the brake held.
    fn update_service(&mut self, input: &ControlInput, dt: f64) {
        let (Some(mut sv), Some(mut c)) = (self.service, self.state.consumables) else {
            return;
        };
        if self.state.velocity.length() >= SERVICE_MAX_SPEED_MPS || input.brake < SERVICE_MIN_BRAKE
        {
            return;
        }
        if let Some(left) = sv.tyre_left_s {
            let left = left - dt;
            if left <= 0.0 {
                sv.tyre_left_s = None;
                if let Some(compound) = &self.compound {
                    for tyre in &mut c.tyres {
                        let energy = tyre.slip_energy_j;
                        *tyre = compound.initial_state(sv.fit_temp_c, 0.0);
                        tyre.slip_energy_j = energy;
                    }
                }
                self.tyre_fits += 1;
            } else {
                sv.tyre_left_s = Some(left);
            }
        }
        if sv.fuel_left_kg > 0.0 {
            let add = (crate::consumable::REFUEL_RATE_KG_S * dt).min(sv.fuel_left_kg);
            sv.fuel_left_kg -= add;
            if let Some(fuel) = c.fuel_kg {
                let room = self.params.fuel.capacity_kg - fuel;
                if room <= 0.0 {
                    sv.fuel_left_kg = 0.0;
                } else {
                    c.fuel_kg = Some(fuel + add.min(room));
                }
            } else {
                sv.fuel_left_kg = 0.0;
            }
            c.mass_kg = self.derived.mass + c.fuel_kg.unwrap_or(0.0);
        }
        self.state.consumables = Some(c);
        if sv.tyre_left_s.is_none() && sv.fuel_left_kg <= 0.0 {
            self.service = None;
            self.services_done += 1;
        } else {
            self.service = Some(sv);
        }
    }

    /// 剛体積分に使う質量と慣性（燃料込み）。
    ///
    /// 燃料モデルが無効なら乾燥値をそのまま返す。有効なら
    /// `m = m_dry + fuel`、`I = I_dry + fuel * k_tank^2 * (1, 1, 1)`（契約 §3.3）。
    /// 燃料 0 のときは乾燥値とビット単位で一致する（`x + 0.0 == x`）。
    fn effective_mass_inertia(&self) -> (f64, Vec3, Vec3) {
        match self.state.consumables.and_then(|c| c.fuel_kg) {
            None => (
                self.derived.mass,
                self.derived.inertia,
                self.derived.inv_inertia,
            ),
            Some(fuel) => {
                let k2 = self.params.fuel.tank_gyration_m * self.params.fuel.tank_gyration_m;
                let add = fuel * k2;
                let inertia = Vec3::new(
                    self.derived.inertia.x + add,
                    self.derived.inertia.y + add,
                    self.derived.inertia.z + add,
                );
                let inv = Vec3::new(1.0 / inertia.x, 1.0 / inertia.y, 1.0 / inertia.z);
                (self.derived.mass + fuel, inertia, inv)
            }
        }
    }

    // ----------------------------------------------------------------------------------
    // 剛体積分
    // ----------------------------------------------------------------------------------

    fn integrate_body(
        &mut self,
        contacts: &[Contact; 4],
        external: &[ContactWrench],
        wake: AeroWake,
        dt: f64,
        constraint: Option<&dyn ChassisConstraint>,
    ) {
        let position = self.state.position;
        let (mass, inertia, inv_inertia) = self.effective_mass_inertia();

        let mut force = Vec3::new(0.0, -mass * GRAVITY, 0.0);
        let mut torque = Vec3::ZERO;

        for w in WheelIndex::ALL {
            let i = w as usize;
            if !contacts[i].grounded {
                continue;
            }
            let wheel = &self.state.wheels[i];
            let contact = &contacts[i];
            let f = contact.normal * wheel.load
                + contact.forward * wheel.force_long
                + contact.right * wheel.force_lat;
            force += f;
            torque += (contact.point - position).cross(f);
        }

        let aero = aero_loads(
            &self.params.aero,
            self.state.orientation,
            self.state.velocity,
            wake,
        );
        force += aero.force;
        torque += aero.torque;
        self.state.aero_downforce = aero.downforce;

        // 車車間接触などの外力（`docs/phase-3-contact.md` §3）。`external` が空なら
        // ループは 0 回実行され、force/torque は既存経路とビット単位で不変になる。
        for c in external {
            force += c.force;
            torque += (c.point - position).cross(c.force);
        }

        // --- 並進（半陰的オイラー）------------------------------------------------------
        self.state.velocity += force * (dt / mass);
        if constraint.is_none() {
            self.state.position += self.state.velocity * dt;
        }

        // --- 回転（車体ローカルの主軸系で解く）------------------------------------------
        let inv_orientation = self.state.orientation.inverse();
        let omega_body = inv_orientation * self.state.angular_velocity;
        let torque_body = inv_orientation * torque;
        let i_omega = Vec3::new(
            inertia.x * omega_body.x,
            inertia.y * omega_body.y,
            inertia.z * omega_body.z,
        );
        let gyroscopic = omega_body.cross(i_omega);
        let alpha = Vec3::new(
            (torque_body.x - gyroscopic.x) * inv_inertia.x,
            (torque_body.y - gyroscopic.y) * inv_inertia.y,
            (torque_body.z - gyroscopic.z) * inv_inertia.z,
        );
        let omega_body = omega_body + alpha * dt;
        self.state.angular_velocity = self.state.orientation * omega_body;
        if let Some(constraint) = constraint {
            let (half_extents, box_offset) = self.chassis_box();
            if let Some(resolved) = constraint.resolve(ChassisMotion {
                position,
                orientation: self.state.orientation,
                velocity: self.state.velocity,
                angular_velocity: self.state.angular_velocity,
                mass,
                inverse_inertia: inv_inertia,
                half_extents,
                box_offset,
                dt,
            }) {
                self.state.position = resolved.position;
                self.state.orientation = resolved.orientation;
                self.state.velocity = resolved.velocity;
                self.state.angular_velocity = resolved.angular_velocity;
                return;
            }
            self.state.position += self.state.velocity * dt;
        }

        // dq/dt = 0.5 * omega_world * q。**毎ステップ正規化する**（ノルムが漂流する）。
        let w = self.state.angular_velocity;
        let q = self.state.orientation;
        let dq = Quat::new(w.x, w.y, w.z, 0.0) * q;
        self.state.orientation = Quat::new(
            q.x + 0.5 * dq.x * dt,
            q.y + 0.5 * dq.y * dt,
            q.z + 0.5 * dq.z * dt,
            q.w + 0.5 * dq.w * dt,
        )
        .normalize();
    }

    // ----------------------------------------------------------------------------------
    // 破綻検知
    // ----------------------------------------------------------------------------------

    /// 不変条件。破れていたらこの tick の更新を破棄する。
    ///
    /// **これは「破綻しても走り続ける」ための保険であり、
    /// `recovered_steps` が増えること自体を不具合として扱う。**
    fn invariants_hold(&self) -> bool {
        let s = &self.state;
        if !(s.position.is_finite() && s.velocity.is_finite() && s.orientation.is_finite()) {
            return false;
        }
        if !s.angular_velocity.is_finite() {
            return false;
        }
        if s.velocity.length() >= MAX_SPEED || s.angular_velocity.length() >= MAX_ANGULAR_SPEED {
            return false;
        }
        for w in WheelIndex::ALL {
            let wheel = &s.wheels[w as usize];
            if !wheel.load.is_finite() || wheel.load < 0.0 {
                return false;
            }
            if !(wheel.spin.is_finite()
                && wheel.compression.is_finite()
                && wheel.force_long.is_finite()
                && wheel.force_lat.is_finite())
            {
                return false;
            }
        }
        if !s.engine_rpm.is_finite() {
            return false;
        }
        true
    }
}

/// エンジン回転数 [rpm] を角速度 [rad/s] へ。テストと診断用。
pub fn rpm_to_rad_per_s(rpm: f64) -> f64 {
    rpm * RPM_TO_RAD_PER_S
}

#[cfg(test)]
pub(crate) mod tests_support {
    use crate::consumable::FuelParams;
    use crate::params::*;

    /// `assets/vehicles/gt_proto_a.spec.json` と同じ値をコードで組んだもの。
    ///
    /// serde feature 無効でも単体テストが回るようにするため。
    /// JSON 側との一致は `tests/params.rs` が検証する。
    pub(crate) fn sample_params() -> VehicleParams {
        VehicleParams {
            name: "GT Proto A".to_string(),
            dimensions: Dimensions {
                length: 4.72,
                width: 2.05,
                height: 1.18,
                wheelbase: 2.75,
                track_front: 1.68,
                track_rear: 1.64,
                front_overhang: 0.98,
                rear_overhang: 0.99,
                ride_height_front: 0.075,
                ride_height_rear: 0.085,
            },
            mass: MassParams {
                total_kg: 1245.0,
                distribution_front: 0.45,
                cg_height: 0.42,
                unsprung_kg_per_wheel: 42.0,
                k_roll: DEFAULT_K_ROLL,
                k_pitch: DEFAULT_K_PITCH,
                k_yaw: DEFAULT_K_YAW,
            },
            tyre: TyreParams {
                front: TyreSize {
                    radius: 0.345,
                    width: 0.30,
                    rim_diameter_in: 18.0,
                },
                rear: TyreSize {
                    radius: 0.355,
                    width: 0.31,
                    rim_diameter_in: 18.0,
                },
                mu0: 1.50,
                load_sensitivity: 0.28,
                nominal_load: None,
                bx: 12.0,
                cx: 1.65,
                by: 9.0,
                cy: 1.35,
                relaxation_length: 0.30,
                stick_stiffness_per_n: 40.0,
                stick_damping_ratio: 0.5,
                wheel_inertia_factor: 0.35,
                combined_slip: CombinedSlip::Scaled,
            },
            engine: EngineParams {
                idle_rpm: 1200.0,
                max_rpm: 7500.0,
                limiter_rpm: 7600.0,
                torque_curve: vec![
                    [1000.0, 380.0],
                    [3000.0, 520.0],
                    [5000.0, 560.0],
                    [6500.0, 530.0],
                    [7500.0, 470.0],
                ],
                inertia: 0.22,
                engine_brake_torque: 55.0,
            },
            drivetrain: DrivetrainParams {
                layout: DrivetrainLayout::Rwd,
                gear_ratios: vec![3.15, 2.19, 1.63, 1.29, 1.03, 0.84],
                final_drive: 3.44,
                reverse_ratio: 3.00,
                shift_time_s: 0.06,
                lsd_power_ratio: 0.45,
                lsd_coast_ratio: 0.25,
                driveline_efficiency: 0.92,
                lsd_torque_per_rad: 30.0,
                lsd_preload: 60.0,
            },
            aero: AeroParams {
                frontal_area: 1.95,
                cd: 0.62,
                cl_front: 1.05,
                cl_rear: 1.55,
                cop_front_x: 1.20,
                cop_rear_x: -1.35,
            },
            brakes: BrakeParams {
                max_torque_front: 3600.0,
                max_torque_rear: 2100.0,
                bias_front: 0.62,
                disc_radius_front: 0.190,
                disc_radius_rear: 0.180,
            },
            suspension: SuspensionParams {
                spring_rate_front: 145000.0,
                spring_rate_rear: 160000.0,
                damper_bump_front: 6500.0,
                damper_rebound_front: 9500.0,
                damper_bump_rear: 7000.0,
                damper_rebound_rear: 10500.0,
                arb_front: 32000.0,
                arb_rear: 24000.0,
                travel_up: 0.055,
                travel_down: 0.070,
                progressive: 0.50,
                rest_length: None,
            },
            steering: SteeringParams::default(),
            fuel: FuelParams::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::tests_support::sample_params;
    use super::*;
    use crate::ground::FlatGround;

    #[test]
    fn locked_grid_feedback_respects_pedals_and_disarms_after_first_shift() {
        let params = VehicleParams::from_json_str(include_str!(
            "../../../assets/vehicles/gt_proto_a.spec.json"
        )).unwrap();
        let cg = params.mass.cg_height;
        let mut v = Vehicle::new_with_velocity(
            params, Vec3::new(0.0, cg, 0.0), 0.0, Vec3::new(18.0, 0.0, 0.0),
        ).unwrap();
        v.powertrain.gear = 1;
        v.arm_standing_slip_feedback();
        let r = v.derived.tyre_radius;
        for i in 2..4 {
            v.state.wheels[i].spin = 27.0 / r[i];
            v.tyre[i].slip_ratio = 0.4;
        }
        let ground = FlatGround::asphalt(0.0);
        let input = ControlInput { gear: 1, throttle: 0.8, ..ControlInput::default() };
        v.step(&input, &ground, &[], PHYSICS_DT);
        assert!(v.state().last_input.throttle < input.throttle);
        assert_eq!(v.state().last_input.brake, 0.0);
        assert_eq!(v.state().last_input.clutch, input.clutch);
        let with_brake = ControlInput { brake: 0.2, ..input };
        v.step(&with_brake, &ground, &[], PHYSICS_DT);
        assert_eq!(v.state().last_input.throttle, input.throttle);
        assert_eq!(v.state().last_input.brake, 0.2);
        v.step(&ControlInput { gear: 2, ..input }, &ground, &[], PHYSICS_DT);
        assert!(!v.standing_slip_feedback);
    }

    #[test]
    fn sample_params_are_valid() {
        sample_params().validate().expect("sample params valid");
    }

    #[test]
    fn rejects_non_positive_mass() {
        let mut p = sample_params();
        p.mass.total_kg = 0.0;
        assert!(p.validate().is_err());
    }

    #[test]
    fn rejects_non_decreasing_gear_ratios() {
        let mut p = sample_params();
        p.drivetrain.gear_ratios = vec![3.0, 3.0, 2.0];
        assert!(p.validate().is_err());
    }

    #[test]
    fn zero_dt_does_not_change_state() {
        let p = sample_params();
        let mut v = Vehicle::new(p, Vec3::new(0.0, 0.42, 0.0), 0.0).unwrap();
        let before = v.state().clone();
        v.step(
            &ControlInput::default(),
            &FlatGround::asphalt(0.0),
            &[],
            0.0,
        );
        assert_eq!(&before, v.state());
    }

    #[test]
    fn rpm_conversion_round_trips() {
        assert!((rpm_to_rad_per_s(60.0) - std::f64::consts::TAU).abs() < 1.0e-12);
    }

    // ----------------------------------------------------------------------------------
    // Phase 6A 消耗品（燃料と質量。U5 / U6）
    // ----------------------------------------------------------------------------------

    fn rolling_car(speed: f64, init: VehicleInit) -> Vehicle {
        Vehicle::new_with_init(
            sample_params(),
            Vec3::new(0.0, 0.42, 0.0),
            0.0,
            Vec3::new(speed, 0.0, 0.0),
            init,
        )
        .unwrap()
    }

    fn full_throttle() -> ControlInput {
        ControlInput {
            throttle: 1.0,
            gear: 3,
            ..Default::default()
        }
    }

    fn fuel_of(v: &Vehicle) -> f64 {
        v.state().consumables.unwrap().fuel_kg.unwrap()
    }

    #[test]
    fn no_compound_and_no_fuel_means_no_consumables() {
        let v = rolling_car(10.0, VehicleInit::default());
        assert!(v.state().consumables.is_none());
        assert!(v.compound().is_none());
    }

    /// U5: 消費量 = 積分(P / (eta LHV)) + アイドル流量（相対誤差 1e-9）。燃料は負にならない。
    #[test]
    fn u5_fuel_consumed_equals_engine_power_integral() {
        let g = FlatGround::asphalt(0.0);
        let start = 10.0;
        let mut v = rolling_car(
            30.0,
            VehicleInit {
                fuel_kg: Some(start),
                ..Default::default()
            },
        );
        let fp = v.params().fuel;
        let dry = v.params().mass.total_kg;
        let mut expected = 0.0;
        let mut powered_steps = 0;
        for _ in 0..(240 * 10) {
            let before = fuel_of(&v);
            v.step(&full_throttle(), &g, &[], PHYSICS_DT);
            let p = v.powertrain.engine_power_w;
            assert!(p >= 0.0);
            if p > 1.0e4 {
                powered_steps += 1;
            }
            expected +=
                (p / (fp.thermal_efficiency * fp.lhv_j_per_kg) + fp.idle_flow_kg_s) * PHYSICS_DT;
            let after = fuel_of(&v);
            assert!((0.0..=before).contains(&after));
            assert_eq!(v.state().consumables.unwrap().mass_kg, dry + after);
        }
        assert!(
            powered_steps > 600,
            "engine barely produced power: {powered_steps} steps"
        );
        let consumed = start - fuel_of(&v);
        let rel = ((consumed - expected) / expected).abs();
        assert!(rel < 1.0e-9, "consumed {consumed} vs integral {expected}");
        // 実消費は 10 秒で数百 g 〜 1 kg 台（レース消費 ~1.4 kg/周 の桁）。
        assert!(
            consumed > 0.05 && consumed < 1.0,
            "consumed {consumed} kg in 10 s"
        );
        assert_eq!(v.state().recovered_steps, 0);
    }

    /// U5: 燃料が尽きたらちょうど 0 で止まり、エンジントルクは 0（加速できない）。
    #[test]
    fn u5_empty_tank_cuts_engine_torque_and_never_goes_negative() {
        let g = FlatGround::asphalt(0.0);
        let mut v = rolling_car(
            30.0,
            VehicleInit {
                fuel_kg: Some(0.002),
                ..Default::default()
            },
        );
        let mut emptied_at = None;
        let mut speed_when_empty = 0.0;
        for i in 0..(240 * 4) {
            v.step(&full_throttle(), &g, &[], PHYSICS_DT);
            let f = fuel_of(&v);
            assert!(f >= 0.0);
            if f == 0.0 && emptied_at.is_none() {
                emptied_at = Some(i);
                speed_when_empty = v.state().velocity.length();
            }
            if emptied_at.is_some_and(|e| i > e + 1) {
                assert_eq!(v.powertrain.engine_power_w, 0.0, "tick {i}");
                assert_eq!(f, 0.0);
            }
        }
        let e = emptied_at.expect("0.002 kg should be burnt within 4 s at full throttle");
        assert!(e > 10, "emptied implausibly early at tick {e}");
        assert!(
            v.state().velocity.length() < speed_when_empty,
            "no torque -> must decelerate (drag, rolling resistance)"
        );
    }

    #[test]
    fn u5_zero_fuel_start_cannot_accelerate_but_fuelled_car_can() {
        let g = FlatGround::asphalt(0.0);
        let run = |fuel: f64| {
            let mut v = rolling_car(
                30.0,
                VehicleInit {
                    fuel_kg: Some(fuel),
                    ..Default::default()
                },
            );
            for _ in 0..(240 * 3) {
                v.step(&full_throttle(), &g, &[], PHYSICS_DT);
            }
            v.state().velocity.x
        };
        assert!(run(0.0) < 30.0, "empty tank must not accelerate");
        assert!(run(5.0) > 30.0, "fuelled car must accelerate");
    }

    /// U6: 燃料 0 の質量・慣性は乾燥値とビット単位で等しい。燃料を積めば質量と慣性が増える。
    #[test]
    fn u6_zero_fuel_mass_and_inertia_are_dry_bitwise() {
        let v0 = rolling_car(
            0.0,
            VehicleInit {
                fuel_kg: Some(0.0),
                ..Default::default()
            },
        );
        let (m, i, inv) = v0.effective_mass_inertia();
        assert_eq!(m.to_bits(), v0.derived.mass.to_bits());
        for (a, b) in [
            (i.x, v0.derived.inertia.x),
            (i.y, v0.derived.inertia.y),
            (i.z, v0.derived.inertia.z),
        ] {
            assert_eq!(a.to_bits(), b.to_bits());
        }
        for (a, b) in [
            (inv.x, v0.derived.inv_inertia.x),
            (inv.y, v0.derived.inv_inertia.y),
            (inv.z, v0.derived.inv_inertia.z),
        ] {
            assert_eq!(a.to_bits(), b.to_bits());
        }
        // 燃料なし（モデル無効）も乾燥値。
        let off = rolling_car(0.0, VehicleInit::default());
        assert_eq!(
            off.effective_mass_inertia().0.to_bits(),
            off.derived.mass.to_bits()
        );

        // 積めば増える（質量は m_dry + fuel、慣性は + fuel * k^2 を 3 軸に）。
        let full = rolling_car(
            0.0,
            VehicleInit {
                fuel_kg: Some(90.0),
                ..Default::default()
            },
        );
        let (m, i, inv) = full.effective_mass_inertia();
        assert_eq!(m, full.derived.mass + 90.0);
        let add = 90.0 * 0.35 * 0.35;
        assert!((i.x - (full.derived.inertia.x + add)).abs() < 1.0e-9);
        assert!((i.y - (full.derived.inertia.y + add)).abs() < 1.0e-9);
        assert!((i.z - (full.derived.inertia.z + add)).abs() < 1.0e-9);
        assert!(inv.x < full.derived.inv_inertia.x);
    }

    /// 質量が剛体積分に使われている: 重い車は同じトルクで加速が鈍い。
    #[test]
    fn u6_fuel_mass_slows_acceleration() {
        let g = FlatGround::asphalt(0.0);
        let run = |fuel: f64| {
            let mut v = rolling_car(
                30.0,
                VehicleInit {
                    fuel_kg: Some(fuel),
                    ..Default::default()
                },
            );
            for _ in 0..(240 * 3) {
                v.step(&full_throttle(), &g, &[], PHYSICS_DT);
            }
            v.state().velocity.x
        };
        assert!(run(1.0) > run(90.0) + 0.5);
    }
}
