#![cfg(feature = "snapshot-tools")]
//! One bounded measurement reproducing the actual page budget failure only.
//! No resumed branch, Formula fixture, product digest gate, or full race.

#[path = "snapshot_long/history.rs"]
mod history;

use sim_session::{Pb2Config, RaceSession, StrategyArm};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{BufWriter, Write},
    path::Path,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Costs = BTreeMap<(u16, u16), (usize, usize)>;

const LIMIT: usize = 527_668_216; // Exact gate error, retained pages excluding observation reserve.
const FAIL_TICK: u64 = 340;
const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");

fn accumulate(sum: &mut Costs, frame: &Costs) {
    for (&k, &(raw, new)) in frame {
        let e = sum.entry(k).or_default();
        e.0 += raw;
        e.1 += new;
    }
}

#[test]
#[ignore = "One bounded A-only diagnostic, specifically approved after history capacity error"]
fn gt3_5_history_capacity_cause() -> Result<()> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/snapshot-20261228");
    let file = dir.join(format!(
        "takeover-capacity-diagnostic-{}.csv",
        std::process::id()
    ));
    let mut log = BufWriter::new(File::create(&file)?);
    writeln!(
        log,
        "tick,raw_body,new_pages,cumulative_pages,nested_candidate_pages"
    )?;
    let mut prior = Vec::new();
    let mut current = Vec::new();
    let mut all = Costs::new();
    let mut nested_all = Costs::new();
    let mut a = RaceSession::new_with_config(
        TRACK,
        SPEC,
        PIT,
        0x6C0A_0051,
        StrategyArm::All,
        &Pb2Config::app_gt3(true, 5).with_desktop_pits(),
    )?;
    let mut reached = None;
    for tick in 0..=FAIL_TICK {
        assert_eq!(a.sim_tick(), tick);
        a.write_continuation(&mut current)?;
        if tick == 0 {
            let original =
                std::fs::read(dir.join("runs/focused-20261228-155524/gt3_5/pre-green-T-A.state"))?;
            assert!(
                original == current,
                "initial body differs from the actual failed gate"
            );
            eprintln!("initial_raw_matches_failed_gate=true");
        }
        let (frame, nested) = history::diagnostic_churn(&prior, &current)?;
        // All these ticks precede the original retention cutoff, so no
        // eviction can reduce the cumulative pages allocated by History.
        accumulate(&mut all, &frame);
        accumulate(&mut nested_all, &nested);
        let new: usize = frame.values().map(|x| x.1).sum();
        let total: usize = all.values().map(|x| x.1).sum();
        let candidate: usize = all
            .iter()
            .filter(|(k, _)| **k != (1, 7) && **k != (1, 8))
            .map(|(_, x)| x.1)
            .sum::<usize>()
            + nested_all.values().map(|x| x.1).sum::<usize>();
        writeln!(log, "{tick},{},{new},{total},{candidate}", current.len())?;
        if tick % 60 == 0 || total > LIMIT || tick == FAIL_TICK {
            eprintln!("capacity tick={tick}, raw={}, new_pages={new}, retained={total}, nested_candidate={candidate}", current.len());
            log.flush()?;
        }
        if total > LIMIT {
            reached = Some(tick);
            break;
        }
        std::mem::swap(&mut prior, &mut current);
        if tick < FAIL_TICK {
            a.step(1);
        }
    }
    writeln!(log, "root_id,world_id,raw_over_ticks,allocated_page_bytes")?;
    for ((root, world), (raw, bytes)) in &all {
        writeln!(log, "{root},{world},{raw},{bytes}")?;
    }
    writeln!(
        log,
        "owner_id,field_id,raw_over_ticks,nested_candidate_new_page_bytes"
    )?;
    for ((owner, field), (raw, bytes)) in &nested_all {
        writeln!(log, "{owner},{field},{raw},{bytes}")?;
    }
    log.flush()?;
    eprintln!("diagnostic_file={}", file.display());
    eprintln!("capacity_crossed_at={reached:?}");
    // The calculation must independently reproduce the actual observed stop.
    assert_eq!(reached, Some(FAIL_TICK));
    Ok(())
}
