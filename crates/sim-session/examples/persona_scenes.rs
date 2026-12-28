//! Short scenes that show whether a persona type drives differently
//! (docs/personality/2026-12-27/DESIGN-CONTRACT.md, section 5). Prints one CSV row per run.
//!
//! ```text
//! persona_scenes cost  CLASS                  one solo run and one two-car scene, timed
//! persona_scenes pilot CLASS A|B              type-blind: which start gap and length to use
//! persona_scenes ab    CLASS A|B GAP SECONDS  attack / defence, every person from 8 places
//! persona_scenes solo  CLASS SEEDS            one car, 10 laps, every person as every type
//! ```
//! CLASS is formula, gt3 or road. Set PERSONA_THREADS to limit the threads (default 8).
use sim_core::{ConsumablesConfig, VehicleId, World};
use sim_driver::DriverModel;
use sim_math::Rng;
use sim_session::{personas, Pb2Config};
use sim_track::Track;
use sim_vehicle::VehicleParams;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

const HZ: f64 = 60.0;
const PLACES: usize = 8;
const SOLO_LAPS: u32 = 10;
/// The reference car is this much slower (A) or faster (B) in pace and cornering.
const REFERENCE_STEP: f64 = 0.15;

type AnyError = Box<dyn std::error::Error + Send + Sync>;

#[derive(Clone, Copy, PartialEq)]
enum Class {
    Formula,
    Gt3,
    Road,
}

struct Setup {
    class: Class,
    track: String,
    car: VehicleParams,
}

impl Setup {
    fn new(name: &str) -> Result<Setup, AnyError> {
        let (class, spec) = match name {
            "formula" => (Class::Formula, "formula_x"),
            "gt3" => (Class::Gt3, "gt3_crest"),
            "road" => (Class::Road, "road_supra"),
            _ => return Err("CLASS is formula, gt3 or road".into()),
        };
        let read = |p: String| std::fs::read_to_string(p);
        Ok(Setup {
            class,
            track: read("assets/tracks/aoyama_ring.track.json".into())?,
            car: VehicleParams::from_json_str(&read(format!("assets/vehicles/{spec}.spec.json"))?)?,
        })
    }

    fn config(&self) -> Pb2Config {
        match self.class {
            Class::Formula => Pb2Config::app(false, 5),
            Class::Gt3 => Pb2Config::app_gt3(true, 5),
            Class::Road => Pb2Config::app_road_laps(5),
        }
    }

    /// A world with its lines and settings, before any car (contract 5.1).
    fn world(&self) -> Result<World, AnyError> {
        let def = sim_track::track_from_json_str(&self.track)?;
        let mut w = World::new(Track::build(&def).map_err(|e| format!("{e:?}"))?);
        w.enable_overtaking_foundation();
        let step = sim_core::RacingLine::DEFAULT_STEP_M;
        let cars = std::slice::from_ref(&self.car);
        match self.class {
            Class::Formula => w.attach_spectator_formula_line(&self.car, step),
            Class::Gt3 => w.attach_spectator_gt3_lines(cars, step),
            Class::Road => w.attach_road_grid_lines(cars, step),
        }
        .map_err(|e| format!("{e:?}"))?;
        self.config().apply_world_settings(&mut w);
        w.set_consumables(Some(match self.class {
            Class::Road => ConsumablesConfig::road_summer(),
            _ => ConsumablesConfig::race_default(),
        }));
        Ok(w)
    }

    /// What the product prepares for the class once the cars are on the track.
    fn prepare(&self, w: &mut World) {
        match self.class {
            Class::Formula => {
                w.prepare_formula_grid(&self.car);
                w.set_close_runoff_escape(true);
            }
            Class::Gt3 => {
                w.set_green_pass_preparation(true);
                w.enable_divider_recovery();
                w.enable_runoff_overturn_retirement();
            }
            Class::Road => {
                w.prepare_road_grid();
                w.prepare_observed_grid_torque();
            }
        }
        for i in 0..w.vehicles().len() {
            // Past the opening lap, or nobody ever covers a line.
            w.set_lap_credit(VehicleId(i), 2);
        }
    }

    fn manners(&self, mut m: DriverModel) -> DriverModel {
        if self.class == Class::Road {
            m.aggression *= 0.80;
            m.risk_tolerance *= 0.75;
            m.error_rate *= 0.30;
        }
        m
    }

    /// Puts `models` rolling at 0.9 of the line's speed, `ds` metres from `s0` each.
    fn place(
        &self,
        w: &mut World,
        s0: f64,
        cars: &[(DriverModel, f64)],
        seed: u64,
    ) -> Result<(), AnyError> {
        let race = Rng::from_seed(seed);
        for (i, (model, ds)) in cars.iter().enumerate() {
            let s = w.track().wrap_s(s0 + ds);
            let line = w.racing_line().ok_or("no line")?;
            let (t, v) = (
                line.trajectory().t_at(s),
                0.9 * line.speed_profile().v_at(s),
            );
            let rng = sim_core::rng::driver_rng(&race, VehicleId(i));
            w.spawn_with_driver_rolling(self.car.clone(), s, t, self.manners(*model), rng, v)
                .map_err(|e| format!("{e:?}"))?;
        }
        Ok(())
    }
}

fn heading_error(w: &World, i: usize) -> f64 {
    let car = &w.vehicles()[i];
    let f = car.vehicle.state().forward();
    let t = w.track().frame_at(car.coord.s).tangent;
    (f.x * t.z - f.z * t.x).atan2(f.x * t.x + f.z * t.z)
}

#[derive(Default, Clone, Copy)]
struct Spins {
    count: u32,
    yawed: bool,
}

impl Spins {
    fn observe(&mut self, heading: f64) {
        if !self.yawed && heading.abs() > 1.3 {
            self.yawed = true;
            self.count += 1;
        } else if heading.abs() < 0.5 {
            self.yawed = false;
        }
    }
}

/// The reference car of a two-car scene: the person's own car control, no mistakes of its own,
/// slower (`step` < 0) or faster in pace and cornering.
fn reference(person: &DriverModel, step: f64) -> DriverModel {
    DriverModel {
        braking_skill: person.braking_skill,
        cornering_skill: (person.cornering_skill + step).clamp(0.0, 1.0),
        pace: (person.pace + step).clamp(0.0, 1.0),
        reaction_time: person.reaction_time,
        spatial_awareness: person.spatial_awareness,
        error_rate: 0.0,
        consistency: 1.0,
        ..DriverModel::balanced()
    }
}

/// The result of a two-car scene, seen from the person.
struct Duel {
    alongside: bool,
    contact: bool,
    ahead_at_end: bool,
    passed: bool,
    covered: u32,
    spins: u32,
    mistakes: u32,
    reference_mistakes: u32,
}

/// Attack: the person behind a slower reference. Defence: ahead of a faster one.
fn duel(
    setup: &Setup,
    person: &DriverModel,
    attack: bool,
    place: usize,
    gap_s: f64,
    seconds: f64,
) -> Result<Duel, AnyError> {
    let mut w = setup.world()?;
    let lap = w.track().length();
    let s0 = lap * (place as f64 + 0.5) / PLACES as f64;
    let v = 0.9 * w.racing_line().ok_or("no line")?.speed_profile().v_at(s0);
    let gap = (gap_s * v).max(setup.car.dimensions.length + 1.0);
    let step = if attack {
        -REFERENCE_STEP
    } else {
        REFERENCE_STEP
    };
    let other = reference(person, step);
    let cars = if attack {
        [(*person, 0.0), (other, gap)]
    } else {
        [(*person, gap), (other, 0.0)]
    };
    setup.place(&mut w, s0, &cars, 1000 + place as u64)?;
    setup.prepare(&mut w);
    let (length, width) = (setup.car.dimensions.length, setup.car.dimensions.width);
    let mut spins = Spins::default();
    let (mut alongside, mut contact) = (false, false);
    let mut lead = 0.0;
    for _ in 0..(seconds * HZ) as u64 {
        w.step_sim_tick();
        let (me, them) = (w.vehicles()[0].coord, w.vehicles()[1].coord);
        lead = w.track().signed_delta_s(them.s, me.s);
        alongside |= lead.abs() < length && (me.t - them.t).abs() > 0.5 * width;
        contact |= (0..2).any(|i| {
            w.last_vehicle_contact(VehicleId(i))
                .is_some_and(|c| c.force.length() > 0.0)
        });
        spins.observe(heading_error(&w, 0));
    }
    let me = w.driver(VehicleId(0)).ok_or("no driver")?;
    Ok(Duel {
        alongside,
        contact,
        ahead_at_end: lead > 0.0,
        passed: attack && lead > length && !contact,
        covered: me.racecraft_counters().chosen[3],
        spins: spins.count,
        mistakes: me.corner_mistakes(),
        reference_mistakes: w.driver(VehicleId(1)).ok_or("no driver")?.corner_mistakes(),
    })
}

struct Solo {
    laps: Vec<f64>,
    wear_5_to_8: f64,
    hot_s: f64,
    mistakes: u32,
    spins: u32,
    brakings: u32,
}

/// One car: 10 laps from the line; the first two are warm-up.
fn solo(setup: &Setup, model: &DriverModel, seed: u64) -> Result<Solo, AnyError> {
    let mut w = setup.world()?;
    let line = w.track().start_finish_s();
    setup.place(&mut w, line, &[(*model, -5.0)], seed)?;
    setup.prepare(&mut w);
    let id = VehicleId(0);
    let t_opt = w
        .consumables()
        .and_then(|c| c.compound)
        .map_or(f64::INFINITY, |c| c.t_opt_c);
    let mut crossings: Vec<u64> = Vec::new();
    let mut wear: Vec<f64> = Vec::new();
    let mut spins = Spins::default();
    let (mut last_count, mut hot, mut brakings, mut braking) = (0, 0u64, 0, false);
    let mut mistakes_at_3 = 0;
    let mut spins_at_3 = 0;
    for tick in 0..(1500.0 * HZ) as u64 {
        w.step_sim_tick();
        spins.observe(heading_error(&w, 0));
        let brake = w.last_tick_inputs()[0].brake;
        let tyres = w.vehicles()[0]
            .vehicle
            .state()
            .consumables
            .as_ref()
            .ok_or("no consumables")?
            .tyres;
        let measured = crossings.len() >= 3;
        if measured {
            hot += u64::from(tyres.iter().map(|t| t.temp_c).sum::<f64>() / 4.0 > t_opt + 3.0);
            if !braking && brake > 0.3 {
                brakings += 1;
                braking = true;
            } else if brake < 0.05 {
                braking = false;
            }
        }
        let count = w.vehicles()[0].laps_completed;
        if count > last_count {
            last_count = count;
            crossings.push(tick);
            wear.push(tyres.iter().map(|t| t.wear).sum::<f64>() / 4.0);
            if crossings.len() == 3 {
                mistakes_at_3 = w.driver(id).ok_or("no driver")?.corner_mistakes();
                spins_at_3 = spins.count;
            }
            if crossings.len() > SOLO_LAPS as usize {
                break;
            }
        }
    }
    let laps = crossings
        .windows(2)
        .map(|c| (c[1] - c[0]) as f64 / HZ)
        .collect();
    // crossings[k] is the end of lap k (crossings[0] is the start line).
    let wear_at = |k: usize| wear.get(k).copied().unwrap_or(f64::NAN);
    Ok(Solo {
        laps,
        wear_5_to_8: wear_at(8) - wear_at(4),
        hot_s: hot as f64 / HZ,
        mistakes: w.driver(id).ok_or("no driver")?.corner_mistakes() - mistakes_at_3,
        spins: spins.count - spins_at_3,
        brakings,
    })
}

/// Runs `jobs` on a few threads and prints their rows in job order.
fn run<J: Send + Sync>(
    header: &str,
    jobs: Vec<J>,
    f: impl Fn(&J) -> Result<String, AnyError> + Sync,
) -> Result<(), AnyError> {
    let threads = std::env::var("PERSONA_THREADS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8usize)
        .max(1);
    let next = AtomicUsize::new(0);
    let rows = Mutex::new(vec![None; jobs.len()]);
    let failed = Mutex::new(None);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(job) = jobs.get(i) else { break };
                match f(job) {
                    Ok(row) => rows.lock().unwrap()[i] = Some(row),
                    Err(e) => {
                        failed.lock().unwrap().get_or_insert(e.to_string());
                        break;
                    }
                }
            });
        }
    });
    if let Some(e) = failed.into_inner().unwrap() {
        return Err(e.into());
    }
    println!("{header}");
    for row in rows.into_inner().unwrap().into_iter().flatten() {
        println!("{row}");
    }
    Ok(())
}

const DUEL_HEADER: &str = "person,persona,place,gap_s,seconds,alongside,contact,ahead_at_end,passed,covered,spins,mistakes,reference_mistakes";

fn duel_row(p: usize, persona: usize, place: usize, gap: f64, secs: f64, d: &Duel) -> String {
    format!(
        "{p},{persona},{place},{gap},{secs},{},{},{},{},{},{},{},{}",
        u8::from(d.alongside),
        u8::from(d.contact),
        u8::from(d.ahead_at_end),
        u8::from(d.passed),
        d.covered,
        d.spins,
        d.mistakes,
        d.reference_mistakes
    )
}

/// A person with every typed ability at the middle: the pilot must not see the types.
fn blind(m: DriverModel) -> DriverModel {
    let b = DriverModel::balanced();
    DriverModel {
        racecraft: b.racecraft,
        aggression: b.aggression,
        consistency: b.consistency,
        overtaking_skill: b.overtaking_skill,
        defending_skill: b.defending_skill,
        tyre_management: b.tyre_management,
        risk_tolerance: b.risk_tolerance,
        error_rate: b.error_rate,
        ..m
    }
}

fn main() -> Result<(), AnyError> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).map(String::as_str).ok_or("missing argument");
    let setup = Setup::new(arg(1)?)?;
    let people = personas::people();
    let kind = |p: usize| usize::from(personas::ASSIGNMENT[p]);
    match arg(0)? {
        "cost" => {
            let started = std::time::Instant::now();
            let s = solo(&setup, &people[0], 1)?;
            println!(
                "solo_s={:.2} laps={:?}",
                started.elapsed().as_secs_f64(),
                s.laps
            );
            println!(
                "hot_s={} wear={} brakings={}",
                s.hot_s, s.wear_5_to_8, s.brakings
            );
            let started = std::time::Instant::now();
            let d = duel(&setup, &people[0], true, 0, 0.6, 40.0)?;
            println!("duel_s={:.2}", started.elapsed().as_secs_f64());
            println!("{DUEL_HEADER}\n{}", duel_row(0, kind(0), 0, 0.6, 40.0, &d));
        }
        "pilot" => {
            let attack = arg(2)? == "A";
            let gaps: &[f64] = if attack {
                &[1.0, 0.6, 0.3]
            } else {
                &[0.6, 0.3]
            };
            let mut jobs = Vec::new();
            for secs in [40.0, 60.0] {
                for &gap in gaps {
                    for p in 0..personas::PEOPLE {
                        for place in 0..PLACES {
                            jobs.push((p, place, gap, secs));
                        }
                    }
                }
            }
            run(DUEL_HEADER, jobs, |&(p, place, gap, secs)| {
                let d = duel(&setup, &blind(people[p]), attack, place, gap, secs)?;
                Ok(duel_row(p, kind(p), place, gap, secs, &d))
            })?;
        }
        "ab" => {
            let attack = arg(2)? == "A";
            let (gap, secs): (f64, f64) = (arg(3)?.parse()?, arg(4)?.parse()?);
            let jobs: Vec<(usize, usize)> = (0..personas::PEOPLE)
                .flat_map(|p| (0..PLACES).map(move |place| (p, place)))
                .collect();
            run(DUEL_HEADER, jobs, |&(p, place)| {
                let d = duel(&setup, &people[p], attack, place, gap, secs)?;
                Ok(duel_row(p, kind(p), place, gap, secs, &d))
            })?;
        }
        "solo" => {
            let seeds: u64 = arg(2)?.parse()?;
            let as_type: Vec<Vec<DriverModel>> = personas::TYPES
                .iter()
                .map(|t| personas::people_of(|_| t))
                .collect();
            let mut jobs = Vec::new();
            for p in 0..personas::PEOPLE {
                for t in 0..personas::TYPES.len() {
                    for seed in 0..seeds {
                        jobs.push((p, t, seed));
                    }
                }
            }
            let header = "person,persona,as_type,seed,laps,lap_times,wear_5_to_8,hot_s,mistakes,spins,brakings";
            run(header, jobs, |&(p, t, seed)| {
                // Each person has their own streams; the six types of one person share them.
                let s = solo(&setup, &as_type[t][p], 7000 + 100 * p as u64 + seed)?;
                let times: Vec<String> = s.laps.iter().map(|t| format!("{t:.4}")).collect();
                Ok(format!(
                    "{p},{},{t},{seed},{},{},{:.9},{:.2},{},{},{}",
                    kind(p),
                    s.laps.len(),
                    times.join(";"),
                    s.wear_5_to_8,
                    s.hot_s,
                    s.mistakes,
                    s.spins,
                    s.brakings
                ))
            })?;
        }
        _ => return Err("mode: cost, pilot, ab or solo".into()),
    }
    Ok(())
}
