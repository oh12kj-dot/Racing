use super::{ServiceProgress, TyreMemory, Vehicle};
use crate::{
    CombinedSlip, ConsumableState, ControlInput, GroundHit, TyreCompoundParams, TyreThermalState, VehicleState,
    WheelState,
};
use sim_math::{Quat, Vec3};
use sim_snapshot::{Encoder, Error, Kind};

/// Owned, opaque vehicle checkpoint for in-memory reconstruction.
pub struct VehicleSnapshot(Vehicle);

impl VehicleSnapshot {
    /// Write the continuation fields for bitwise comparison within the same
    /// construction identity. Complete immutable inputs are compared by the session.
    pub fn write_continuation(&self, output: &mut Encoder<'_>) -> Result<(), Error> {
        self.0.write_continuation(output)
    }
}

impl Vehicle {
    /// Capture the entire vehicle between physics steps.
    pub fn save_snapshot(&self) -> VehicleSnapshot {
        VehicleSnapshot(self.clone())
    }

    /// Construct a new vehicle from an in-memory checkpoint.
    pub fn from_snapshot(snapshot: &VehicleSnapshot) -> Self {
        snapshot.0.clone()
    }

    /// Write all mutable and observable continuation values in canonical order.
    /// Vehicle parameters and derived tables are supplied by the snapshot's
    /// construction identity. The current combined-slip mode is mutable and included.
    pub fn write_continuation(&self, output: &mut Encoder<'_>) -> Result<(), Error> {
        let Self {
            params,
            derived: _,
            state,
            tyre,
            powertrain,
            contact_power_loss,
            applied_power_loss,
            compound,
            tyre_size: _,
            slip_energy_split_j,
            initialized,
            service,
            services_done,
            tyre_fits,
            last_wheel_ground,
            snapshot_applied_chassis_constraint,
        } = self;
        let mut record = output.record();
        write_field(&mut record, 1, state)?;
        write_field(&mut record, 2, tyre)?;
        record.field(3, Kind::Record, |out| powertrain.write_continuation(out))?;
        write_field(&mut record, 4, contact_power_loss)?;
        write_field(&mut record, 5, applied_power_loss)?;
        write_field(&mut record, 6, slip_energy_split_j)?;
        write_field(&mut record, 7, initialized)?;
        write_field(&mut record, 8, service)?;
        write_field(&mut record, 9, services_done)?;
        write_field(&mut record, 10, tyre_fits)?;
        write_field(&mut record, 11, last_wheel_ground)?;
        record.field(12, Kind::Variant, |out| {
            out.u8(match params.tyre.combined_slip {
                CombinedSlip::Scaled => 0,
                CombinedSlip::Similarity => 1,
            });
            Ok(())
        })?;
        write_field(&mut record, 13, snapshot_applied_chassis_constraint)?;
        write_field(&mut record, 14, compound)
    }
}

// Wire identifiers are local to each record. The exhaustive patterns flag new
// fields here even if all values happen to stay at their initial values in tests.
trait Value {
    const KIND: Kind;

    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error>;
}

fn write_field<T: Value>(
    record: &mut sim_snapshot::RecordEncoder<'_>,
    id: u16,
    value: &T,
) -> Result<(), Error> {
    record.field(id, T::KIND, |out| value.write(out))
}

macro_rules! scalar {
    ($type:ty, $kind:ident, $write:ident) => {
        impl Value for $type {
            const KIND: Kind = Kind::$kind;

            fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
                out.$write(*self);
                Ok(())
            }
        }
    };
}

scalar!(f64, Float64, f64);
scalar!(bool, Bool, flag);
scalar!(i8, Signed, i8);
scalar!(u32, Unsigned, u32);
scalar!(u64, Unsigned, u64);

impl<T: Value, const N: usize> Value for [T; N] {
    const KIND: Kind = Kind::Sequence;

    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        out.count(N)?;
        let mut elements = out.record();
        for (index, value) in self.iter().enumerate() {
            let id = u16::try_from(index + 1).map_err(|_| Error::LengthOutOfRange)?;
            write_field(&mut elements, id, value)?;
        }
        Ok(())
    }
}

impl<T: Value> Value for Option<T> {
    const KIND: Kind = Kind::Variant;

    fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        match self {
            None => out.u8(0),
            Some(value) => {
                out.u8(1);
                value.write(out)?;
            }
        }
        Ok(())
    }
}

macro_rules! record_value {
    ($type:ty; $($id:literal => $field:ident),+ $(,)?) => {
        impl Value for $type {
            const KIND: Kind = Kind::Record;

            fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
                let Self { $($field),+ } = self;
                let mut record = out.record();
                $(write_field(&mut record, $id, $field)?;)+
                Ok(())
            }
        }
    };
}

record_value!(Vec3; 1 => x, 2 => y, 3 => z);
record_value!(Quat; 1 => x, 2 => y, 3 => z, 4 => w);
record_value!(ControlInput;
    1 => steer, 2 => throttle, 3 => brake, 4 => clutch, 5 => gear, 6 => drs,
);
record_value!(VehicleState;
    1 => position, 2 => orientation, 3 => velocity, 4 => angular_velocity,
    5 => wheels, 6 => engine_rpm, 7 => gear, 8 => last_input,
    9 => aero_downforce, 10 => recovered_steps, 11 => consumables,
);
record_value!(WheelState;
    1 => compression, 2 => compression_velocity, 3 => spin, 4 => rotation,
    5 => steer_angle, 6 => load, 7 => slip_ratio, 8 => slip_angle, 9 => grounded,
    10 => force_long, 11 => force_lat, 12 => friction_limit, 13 => grip_usage,
);
record_value!(ConsumableState; 1 => tyres, 2 => fuel_kg, 3 => mass_kg);
record_value!(TyreThermalState;
    1 => temp_c, 2 => wear, 3 => grip_factor, 4 => slip_energy_j,
);
record_value!(TyreMemory; 1 => slip_ratio, 2 => slip_angle, 3 => stick_long, 4 => stick_lat);
record_value!(TyreCompoundParams; 1 => mu_scale, 2 => c_th_j_per_k, 3 => h0_w_per_k, 4 => h1_w_per_k_per_mps, 5 => c_flex, 6 => eta_heat, 7 => t_env_c, 8 => t_opt_c, 9 => d_t_cold_c, 10 => d_t_hot_c, 11 => k_t, 12 => f_t_min, 13 => k_wear_per_j, 14 => k_hot_per_c, 15 => d_w, 16 => w_cliff, 17 => d_cliff);
record_value!(ServiceProgress; 1 => tyre_left_s, 2 => fuel_left_kg, 3 => fit_temp_c, 4 => compound);
record_value!(GroundHit; 1 => point, 2 => normal, 3 => grip, 4 => rolling_resistance, 5 => roughness);
