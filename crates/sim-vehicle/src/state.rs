//! 観測される車両状態。
//!
//! **フィールドは公開するが、外部から書き換えてはならない。**
//! 書き換えるのは [`crate::Vehicle::step`] だけである。
//! この crate は状態を書き換える公開メソッドを一切持たない。

use sim_math::DetMath;
use crate::input::ControlInput;
use sim_math::{Quat, Vec3};

/// 車輪の識別子。配列添字としても使う。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WheelIndex {
    /// 左前。
    FrontLeft = 0,
    /// 右前。
    FrontRight = 1,
    /// 左後。
    RearLeft = 2,
    /// 右後。
    RearRight = 3,
}

impl WheelIndex {
    /// 全車輪。**反復順はこの順で固定**（決定性のため）。
    pub const ALL: [WheelIndex; 4] = [
        WheelIndex::FrontLeft,
        WheelIndex::FrontRight,
        WheelIndex::RearLeft,
        WheelIndex::RearRight,
    ];

    /// 前輪か。
    pub fn is_front(self) -> bool {
        matches!(self, WheelIndex::FrontLeft | WheelIndex::FrontRight)
    }

    /// 左輪か（車両ローカルの `-Z` 側）。
    pub fn is_left(self) -> bool {
        matches!(self, WheelIndex::FrontLeft | WheelIndex::RearLeft)
    }

    /// 同軸の反対側の車輪。アンチロールバーで使う。
    pub fn opposite(self) -> WheelIndex {
        match self {
            WheelIndex::FrontLeft => WheelIndex::FrontRight,
            WheelIndex::FrontRight => WheelIndex::FrontLeft,
            WheelIndex::RearLeft => WheelIndex::RearRight,
            WheelIndex::RearRight => WheelIndex::RearLeft,
        }
    }
}

/// 1 輪の状態。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WheelState {
    /// サスペンションの縮み量 [m]。`0` で伸びきり、正で縮む。
    pub compression: f64,
    /// 縮み速度 [m/s]。正で縮む方向。時定数 5 ms の一次遅れを通してある。
    pub compression_velocity: f64,
    /// 車輪の回転角速度 [rad/s]。
    pub spin: f64,
    /// 車輪の回転角 [rad]。見た目の回転に使う。`0..2pi`。
    pub rotation: f64,
    /// 実舵角 [rad]。正で右へ切る。
    pub steer_angle: f64,
    /// タイヤ垂直荷重 [N]。
    pub load: f64,
    /// 緩和後のスリップ比（無次元）。
    pub slip_ratio: f64,
    /// 緩和後のスリップ角 [rad]。正で接地点が右へ滑っている。
    pub slip_angle: f64,
    /// 接地しているか。
    pub grounded: bool,
    /// タイヤ力の縦成分（車輪の前方向が正）[N]。
    pub force_long: f64,
    /// タイヤ力の横成分（車輪の右方向が正）[N]。
    pub force_lat: f64,
    /// この tick の摩擦円の半径 `mu * load` [N]。
    ///
    /// `grip_usage` が `1.0` で飽和するため、摩擦円の検証（T-VEH-07）には
    /// 生の上限値が要る。テレメトリ表示にも使う。
    pub friction_limit: f64,
    /// 摩擦円の使用率 `0..1`。可視化とテレメトリ用。
    pub grip_usage: f64,
}

/// 1 輪ぶんのタイヤ熱・摩耗状態（Phase 6A、`docs/phase-6-tyres-fuel.md` §3.1）。
///
/// [`crate::Vehicle::step`] だけが書き換える。ドライバーは読まない（grip の推定に使わない）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TyreThermalState {
    /// トレッド / カーカスを集中定数で表した温度 [degC]。
    pub temp_c: f64,
    /// 摩耗。`0` = 新品、`1` = 設計寿命の終わり（`1` で頭打ち）。
    pub wear: f64,
    /// タイヤのグリップ係数 `g = mu_scale * f_T(temp) * f_w(wear)`。
    ///
    /// **直前のステップ末尾の値**で、次のステップの `step_tyre` の grip 入力に掛かる。
    pub grip_factor: f64,
    /// 累積スリップエネルギー [J]（テレメトリ用）。
    pub slip_energy_j: f64,
}

/// 消耗品（タイヤ熱・摩耗と燃料）の状態。
///
/// [`VehicleState::consumables`] が `None` のとき、この状態に関する演算は一切走らない。
/// 書き換えるのは [`crate::Vehicle::step`] だけ（不変条件 8）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConsumableState {
    /// 各車輪のタイヤ状態。添字は [`WheelIndex`]。
    pub tyres: [TyreThermalState; 4],
    /// 燃料 [kg]。`None` なら燃料モデルは無効で質量は一定。
    pub fuel_kg: Option<f64>,
    /// 乾燥質量 + 燃料 [kg]（テレメトリ用。毎ステップ再計算する）。
    pub mass_kg: f64,
}

/// 車両の状態。
///
/// `Debug` は手書きで、`consumables` が `None` のときはそのフィールドを出さない。
/// 既存の golden / digest は `{:?}` の文字列をハッシュするものがあり、off 経路の出力を
/// Phase 6A 以前とバイト単位で同一に保つため（契約: off 経路はビット同一）。
#[derive(Clone, PartialEq)]
pub struct VehicleState {
    /// **重心**のワールド座標。
    pub position: Vec3,
    /// 車体姿勢。
    pub orientation: Quat,
    /// 重心のワールド速度 [m/s]。
    pub velocity: Vec3,
    /// ワールド角速度 [rad/s]。
    pub angular_velocity: Vec3,
    /// 各車輪の状態。添字は [`WheelIndex`]。
    pub wheels: [WheelState; 4],
    /// エンジン回転数 [rpm]。
    pub engine_rpm: f64,
    /// 現在のギア。`-1` = リバース、`0` = ニュートラル。
    pub gear: i8,
    /// 直前に適用された（クランプ済みの）入力。テレメトリ用。
    pub last_input: ControlInput,
    /// この tick に作用した総ダウンフォース [N]。テレメトリと T-VEH-09 用。
    pub aero_downforce: f64,
    /// 破綻検知により更新を破棄した回数。
    ///
    /// **これは保険であり、増えること自体が不具合である。**
    /// 受け入れテストはこの値が `0` であることを要求する。
    pub recovered_steps: u64,
    /// タイヤ熱・摩耗と燃料（Phase 6A）。タイヤも燃料も有効でなければ `None`。
    ///
    /// `None` の経路では新しい演算を一切走らせない（既存の挙動とビット単位で同一）。
    pub consumables: Option<ConsumableState>,
}

impl std::fmt::Debug for VehicleState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut d = f.debug_struct("VehicleState");
        d.field("position", &self.position)
            .field("orientation", &self.orientation)
            .field("velocity", &self.velocity)
            .field("angular_velocity", &self.angular_velocity)
            .field("wheels", &self.wheels)
            .field("engine_rpm", &self.engine_rpm)
            .field("gear", &self.gear)
            .field("last_input", &self.last_input)
            .field("aero_downforce", &self.aero_downforce)
            .field("recovered_steps", &self.recovered_steps);
        if let Some(c) = &self.consumables {
            d.field("consumables", c);
        }
        d.finish()
    }
}

impl VehicleState {
    /// 車体の前方向（ワールド）。
    pub fn forward(&self) -> Vec3 {
        self.orientation * Vec3::X
    }

    /// 車体の上方向（ワールド）。
    pub fn up(&self) -> Vec3 {
        self.orientation * Vec3::Y
    }

    /// 車体の右方向（ワールド）。
    pub fn right(&self) -> Vec3 {
        self.orientation * Vec3::Z
    }

    /// ヨー角 [rad]。`+X` を 0 とし、左旋回が正（`+Y` まわりの右手系）。
    pub fn yaw(&self) -> f64 {
        let f = self.forward();
        (-f.z).datan2(f.x)
    }

    /// ピッチ角 [rad]。**正で機首上げ（スクワット）、負で機首下げ（ダイブ）。**
    ///
    /// `Quat::to_euler_yxz` の "pitch" は `+X` まわりであり、
    /// 車両ローカル（`+X` 前方）ではロールに相当する。混同しないこと。
    pub fn pitch(&self) -> f64 {
        self.forward().y.clamp(-1.0, 1.0).dasin()
    }

    /// ロール角 [rad]。**正で右側が沈む。**
    pub fn roll(&self) -> f64 {
        (-self.right().y).clamp(-1.0, 1.0).dasin()
    }

    /// 前進速度 [m/s]（車体前方向への射影）。
    pub fn forward_speed(&self) -> f64 {
        self.velocity.dot(self.forward())
    }

    /// 4 輪の垂直荷重の合計 [N]。
    pub fn total_load(&self) -> f64 {
        self.wheels.iter().map(|w| w.load).sum()
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
