use super::{Launch, Powertrain};
use sim_snapshot::{Encoder, Error, Kind};

impl Powertrain {
    pub(crate) fn write_continuation(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
        let Self {
            engine_omega,
            gear,
            shift_timer,
            limiter_active,
            speed_limiter_active,
            engine_power_w,
            launch,
        } = *self;
        let mut record = out.record();
        record.field(1, Kind::Float64, |out| {
            out.f64(engine_omega);
            Ok(())
        })?;
        record.field(2, Kind::Signed, |out| {
            out.i8(gear);
            Ok(())
        })?;
        record.field(3, Kind::Float64, |out| {
            out.f64(shift_timer);
            Ok(())
        })?;
        record.field(4, Kind::Bool, |out| {
            out.flag(limiter_active);
            Ok(())
        })?;
        record.field(5, Kind::Bool, |out| {
            out.flag(speed_limiter_active);
            Ok(())
        })?;
        record.field(6, Kind::Float64, |out| {
            out.f64(engine_power_w);
            Ok(())
        })?;
        record.field(7, Kind::Variant, |out| {
            out.u8(match launch {
                Launch::Off => 0,
                Launch::Slipping => 1,
                Launch::Coupled => 2,
            });
            Ok(())
        })
    }
}
