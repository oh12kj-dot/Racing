use sim_session::{snapshot_file, RaceSession};
use std::{error::Error, path::PathBuf};

pub struct Window {
    file: PathBuf,
    pub ticks: u32,
}

impl Window {
    pub fn parse(args: &mut Vec<String>) -> Result<Option<Self>, Box<dyn Error>> {
        let Some(start) = args
            .iter()
            .position(|value| value == "--from" || value == "--for")
        else {
            return Ok(None);
        };
        let tail = args.split_off(start);
        let [from, file, duration, seconds] = tail.as_slice() else {
            return Err("expected --from FILE --for SECONDS after positional arguments".into());
        };
        if from != "--from" || duration != "--for" {
            return Err("expected --from FILE --for SECONDS after positional arguments".into());
        }
        let seconds: u32 = seconds.parse()?;
        let ticks = seconds
            .checked_mul(60)
            .filter(|&ticks| ticks != 0)
            .ok_or("expected a positive interval in whole seconds")?;
        Ok(Some(Self {
            file: file.into(),
            ticks,
        }))
    }

    pub fn resume(&self, expected: &RaceSession) -> Result<RaceSession, Box<dyn Error>> {
        let info = snapshot_file::snapshot_file_info(&self.file)?;
        if info.carry_over {
            return Err("diagnostic runner requires a strict source snapshot".into());
        }
        let id = snapshot_file::SnapshotIdentity::from_race(info.case(), expected)?;
        // A different example executable always differs in binary identity.
        // The native build, assets, settings and constructed race must still match.
        let (saved, _, differences) = snapshot_file::load_snapshot_file(&self.file, &id, true)?;
        if differences.iter().any(|&field| field != "executable") {
            return Err(format!("diagnostic inputs differ: {differences:?}").into());
        }
        Ok(RaceSession::resume(&expected.resume_inputs()?, &saved)?)
    }
}
