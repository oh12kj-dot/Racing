//! Rejudge recorded Stage 2/3 evidence without rerunning physics.
use sim_session::stewards::{rejudge, write_penalties, write_rulings, Outcome, Thresholds};
use std::{
    fs::{self, File},
    io::{BufReader, BufWriter, Write},
    path::Path,
};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<_> = std::env::args().collect();
    if !(3..=5).contains(&a.len()) {
        return Err("penalty_rejudge INPUT_DIR TAG [FORCE_N [CLOSING_MPS]]".into());
    }
    let src = Path::new(&a[1]);
    let tag = &a[2];
    if tag.is_empty()
        || !tag
            .bytes()
            .all(|x| x.is_ascii_alphanumeric() || x == b'_' || x == b'-')
    {
        return Err("invalid tag".into());
    }
    let threshold = Thresholds {
        force_n: a.get(3).map_or(Ok(30_000.0), |x| x.parse())?,
        closing_mps: a.get(4).map_or(Ok(3.0), |x| x.parse())?,
    };
    let events = BufReader::new(File::open(src.join("incidents.csv"))?);
    let raw_path = src.join("contacts.csv");
    let raw = if raw_path.exists() {
        Some(BufReader::new(File::open(raw_path)?))
    } else {
        None
    };
    let evaluated = rejudge::evaluate(events, raw, threshold)?;
    let output = Path::new("target/penalty-20261228/rulings").join(tag);
    fs::create_dir_all(&output)?;
    let new_file = |name: &str| File::create_new(output.join(name)).map(BufWriter::new);
    write_rulings(new_file("rulings.csv")?, &evaluated.rulings)?;
    write_penalties(new_file("penalties.csv")?, &evaluated.penalties)?;
    let mut txt = new_file("review.md")?;
    writeln!(txt,"# {tag}\n\nThresholds: force {} N, closing {} m/s. Complete contacts only. Review pending events in original source.\n\n| Incident | Start tick | Decision tick | Cars (zero-based IDs) | Rule | Responsible | Outcome |\n|---|---:|---:|---|---|---|---|",threshold.force_n,threshold.closing_mps)?;
    for r in &evaluated.rulings {
        writeln!(
            txt,
            "| {} | {} | {} | {} / {} | {:?} | {} | {:?} |",
            r.incident_id,
            r.start_tick,
            r.decision_tick,
            r.cars[0],
            r.cars[1],
            r.decision.rule,
            r.decision.responsible.map_or("—".into(), |v| v.to_string()),
            r.decision.outcome
        )?;
    }
    writeln!(txt,"\n## Time additions for review\n\n| Incident | Car | Start tick (2s before) | Seconds of clip | Addition |\n|---|---:|---:|---:|---:|")?;
    for p in evaluated.penalties.iter().filter(|p| p.seconds >= 5) {
        let r = evaluated
            .rulings
            .iter()
            .find(|r| r.incident_id == p.incident_id)
            .expect("ruling");
        let start = r.start_tick.saturating_sub(120);
        writeln!(
            txt,
            "| {} | {} | {} | {:.2} | {}s |",
            r.incident_id,
            p.car,
            start,
            (r.decision_tick - start) as f64 / 60.0,
            p.seconds
        )?;
    }
    let count = |o| {
        evaluated
            .rulings
            .iter()
            .filter(|r| r.decision.outcome == o)
            .count()
    };
    println!(
        "{tag}: rulings {} warnings {} five {} ten {} no_penalty {} unknown {} time_additions {}",
        evaluated.rulings.len(),
        count(Outcome::Warning),
        count(Outcome::FiveSeconds),
        count(Outcome::TenSeconds),
        count(Outcome::NoPenalty),
        count(Outcome::Unknown),
        evaluated.penalties.iter().filter(|x| x.seconds > 0).count()
    );
    Ok(())
}
