use super::*;
impl sim_snapshot::State for Evidence {
    const KIND: sim_snapshot::Kind = sim_snapshot::Kind::Variant;
    fn write(&self, out: &mut sim_snapshot::Encoder<'_>) -> Result<(), sim_snapshot::Error> {
        out.u8(match self {
            Self::Yes => 1,
            Self::No => 2,
            Self::Unknown => 3,
        });
        Ok(())
    }
    fn read(input: &mut sim_snapshot::Decoder<'_>) -> Result<Self, sim_snapshot::Error> {
        match input.u8()? {
            1 => Ok(Self::Yes),
            2 => Ok(Self::No),
            3 => Ok(Self::Unknown),
            v => Err(sim_snapshot::Error::InvalidVariant(u16::from(v))),
        }
    }
}
impl sim_snapshot::State for BlueYieldObservation {
    const KIND: sim_snapshot::Kind = sim_snapshot::Kind::Variant;
    fn write(&self, out: &mut sim_snapshot::Encoder<'_>) -> Result<(), sim_snapshot::Error> {
        match self {
            Self::Unknown => out.u8(1),
            Self::NotYielding => out.u8(2),
            Self::YieldingTo(car) => {
                out.u8(3);
                sim_snapshot::State::write(car, out)?;
            }
        }
        Ok(())
    }
    fn read(input: &mut sim_snapshot::Decoder<'_>) -> Result<Self, sim_snapshot::Error> {
        match input.u8()? {
            1 => Ok(Self::Unknown),
            2 => Ok(Self::NotYielding),
            3 => Ok(Self::YieldingTo(sim_snapshot::State::read(input)?)),
            v => Err(sim_snapshot::Error::InvalidVariant(u16::from(v))),
        }
    }
}

// High-volume schema-3 history rows. The presence masks compact only their
// representation, never the payload. Floating values retain all IEEE bits.
// Exhaustive destructuring makes added fields a compile error.
fn pack_flag(x: Option<bool>) -> u32 {
    match x {
        None => 0,
        Some(false) => 1,
        Some(true) => 2,
    }
}
fn unpack_flag(v: u32) -> Result<Option<bool>, sim_snapshot::Error> {
    match v {
        0 => Ok(None),
        1 => Ok(Some(false)),
        2 => Ok(Some(true)),
        _ => Err(sim_snapshot::Error::InvalidText),
    }
}
impl sim_snapshot::State for VehicleObservation {
    const KIND: sim_snapshot::Kind = sim_snapshot::Kind::Bytes;
    fn write(&self, out: &mut sim_snapshot::Encoder<'_>) -> Result<(), sim_snapshot::Error> {
        let Self {
            tick,
            car,
            s,
            t,
            lap,
            speed_mps,
            forward_speed_mps,
            heading_error,
            yaw_rate,
            wheel_inside,
            center_on_track,
            rejoin_active,
            blue_yield,
            rank,
            first_corner,
            contact_this_tick,
            retired,
        } = self;
        out.u64(*tick);
        out.u8(u8::try_from(*car).map_err(|_| sim_snapshot::Error::LengthOutOfRange)?);
        out.u32(*lap);
        let floats = [s, t, speed_mps, forward_speed_mps, heading_error, yaw_rate];
        let mask = floats
            .iter()
            .enumerate()
            .fold(0u8, |m, (i, v)| m | ((v.is_some() as u8) << i));
        out.u8(mask);
        for v in floats.into_iter().flatten() {
            out.f64(*v);
        }
        let flags = [
            wheel_inside[0],
            wheel_inside[1],
            wheel_inside[2],
            wheel_inside[3],
            *center_on_track,
            *rejoin_active,
            *first_corner,
            *contact_this_tick,
            *retired,
        ];
        out.u32(
            flags
                .into_iter()
                .enumerate()
                .fold(0u32, |m, (i, v)| m | (pack_flag(v) << (2 * i))),
        );
        sim_snapshot::State::write(blue_yield, out)?;
        out.u8(match rank {
            None => 0,
            Some(r) if *r != 0 => {
                u8::try_from(*r).map_err(|_| sim_snapshot::Error::LengthOutOfRange)?
            }
            Some(_) => return Err(sim_snapshot::Error::InvalidText),
        });
        Ok(())
    }
    fn read(input: &mut sim_snapshot::Decoder<'_>) -> Result<Self, sim_snapshot::Error> {
        let tick = input.u64()?;
        let car = usize::from(input.u8()?);
        let lap = input.u32()?;
        let mask = input.u8()?;
        if mask & !0x3f != 0 {
            return Err(sim_snapshot::Error::InvalidText);
        }
        let mut f = [None; 6];
        for (i, v) in f.iter_mut().enumerate() {
            if mask & (1 << i) != 0 {
                *v = Some(input.f64()?);
            }
        }
        let flags = input.u32()?;
        if flags >> 18 != 0 {
            return Err(sim_snapshot::Error::InvalidText);
        }
        let flag = |i: u32| unpack_flag((flags >> (2 * i)) & 3);
        let blue_yield = sim_snapshot::State::read(input)?;
        let rank = match input.u8()? {
            0 => None,
            v => Some(u32::from(v)),
        };
        Ok(Self {
            tick,
            car,
            s: f[0],
            t: f[1],
            lap,
            speed_mps: f[2],
            forward_speed_mps: f[3],
            heading_error: f[4],
            yaw_rate: f[5],
            wheel_inside: [flag(0)?, flag(1)?, flag(2)?, flag(3)?],
            center_on_track: flag(4)?,
            rejoin_active: flag(5)?,
            blue_yield,
            rank,
            first_corner: flag(6)?,
            contact_this_tick: flag(7)?,
            retired: flag(8)?,
        })
    }
}

fn pack_evidence(x: Evidence) -> u32 {
    match x {
        Evidence::Unknown => 0,
        Evidence::No => 1,
        Evidence::Yes => 2,
    }
}
fn unpack_evidence(v: u32) -> Result<Evidence, sim_snapshot::Error> {
    match v {
        0 => Ok(Evidence::Unknown),
        1 => Ok(Evidence::No),
        2 => Ok(Evidence::Yes),
        _ => Err(sim_snapshot::Error::InvalidText),
    }
}
impl sim_snapshot::State for VehicleEvidence {
    const KIND: sim_snapshot::Kind = sim_snapshot::Kind::Bytes;
    fn write(&self, out: &mut sim_snapshot::Encoder<'_>) -> Result<(), sim_snapshot::Error> {
        let Self {
            observation,
            spin,
            all_wheels_off,
            all_wheels_inside,
            stopped_candidate,
            recovery_candidate,
            rejoin,
            first_corner,
            contact,
            retired,
        } = self;
        sim_snapshot::State::write(observation, out)?;
        let evidence = [
            *spin,
            *all_wheels_off,
            *all_wheels_inside,
            *stopped_candidate,
            *recovery_candidate,
            *rejoin,
            *first_corner,
            *contact,
            *retired,
        ];
        out.u32(
            evidence
                .into_iter()
                .enumerate()
                .fold(0u32, |m, (i, v)| m | (pack_evidence(v) << (2 * i))),
        );
        Ok(())
    }
    fn read(input: &mut sim_snapshot::Decoder<'_>) -> Result<Self, sim_snapshot::Error> {
        let observation = sim_snapshot::State::read(input)?;
        let bits = input.u32()?;
        if bits >> 18 != 0 {
            return Err(sim_snapshot::Error::InvalidText);
        }
        let evidence = |i: u32| unpack_evidence((bits >> (2 * i)) & 3);
        Ok(Self {
            observation,
            spin: evidence(0)?,
            all_wheels_off: evidence(1)?,
            all_wheels_inside: evidence(2)?,
            stopped_candidate: evidence(3)?,
            recovery_candidate: evidence(4)?,
            rejoin: evidence(5)?,
            first_corner: evidence(6)?,
            contact: evidence(7)?,
            retired: evidence(8)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_snapshot::{Decoder, Encoder, State};
    #[test]
    fn incident_snapshot_compact_row_bits_and_invalid_tags() {
        let observation = VehicleObservation {
            tick: 123,
            car: 1,
            s: Some(-0.0),
            t: None,
            lap: 4,
            speed_mps: Some(0.0),
            forward_speed_mps: Some(-0.0),
            heading_error: Some(0.125),
            yaw_rate: None,
            wheel_inside: [None, Some(false), Some(true), None],
            center_on_track: Some(true),
            rejoin_active: None,
            blue_yield: BlueYieldObservation::YieldingTo(0),
            rank: Some(2),
            first_corner: Some(false),
            contact_this_tick: Some(true),
            retired: None,
        };
        let original = VehicleEvidence::from_observation(observation, 2).unwrap();
        let mut bytes = Vec::new();
        original.write(&mut Encoder::new(&mut bytes)).unwrap();
        let mut d = Decoder::new(&bytes);
        let restored = VehicleEvidence::read(&mut d).unwrap();
        d.finish().unwrap();
        assert_eq!(restored, original);
        assert_eq!(
            restored.observation.s.unwrap().to_bits(),
            (-0.0f64).to_bits()
        );
        assert_eq!(
            restored.observation.forward_speed_mps.unwrap().to_bits(),
            (-0.0f64).to_bits()
        );
        let mut again = Vec::new();
        restored.write(&mut Encoder::new(&mut again)).unwrap();
        assert_eq!(bytes, again);
        assert!(bytes.len() < 80);
        // Presence mask reserved bits and evidence tag 3 are illegal.
        let mut bad = bytes.clone();
        bad[13] |= 0x80;
        assert!(VehicleEvidence::read(&mut Decoder::new(&bad)).is_err());
        let mut bad = bytes;
        let e = bad.len() - 4;
        bad[e] |= 3;
        assert!(VehicleEvidence::read(&mut Decoder::new(&bad)).is_err());
    }
}
