//! Driver personalities (ADR-0019, docs/personality/2026-12-27/DESIGN-CONTRACT.md).
//!
//! A person is an entry of the 64-name pool in `ue/Source/RaceSpectator/RaceRoster.h`: the person's
//! type and abilities are fixed, and do not depend on the race, the class or the seed. A race uses
//! them only when its configuration asks for personas (`Pb2Config::personas`).

use sim_core::DriverModel;
use sim_math::Rng;

/// Surnames in the pool.
pub const PEOPLE: usize = 64;
/// Cars in a full field; `draw` seats this many.
pub const SEATS: usize = 24;

const PERSONA_SEED: u64 = 0x5045_5253_4F4E_4131;
/// `RaceRoster::Build`'s stream: `seed ^ "ROSTER_1"`.
const ROSTER_STREAM: u64 = 0x524f_5354_4552_5f31;
/// Half width of a person's variation around the type's value.
const TYPE_SPREAD: f64 = 0.05;

/// One personality type: the abilities it fixes. The others are the person's own.
pub struct PersonaType {
    /// Stable name for tests and tools. The names on screen are the app's.
    pub key: &'static str,
    /// `DriverModel::aggression`.
    pub aggression: f64,
    /// `DriverModel::risk_tolerance`.
    pub risk_tolerance: f64,
    /// `DriverModel::overtaking_skill`.
    pub overtaking_skill: f64,
    /// `DriverModel::defending_skill`.
    pub defending_skill: f64,
    /// `DriverModel::racecraft`.
    pub racecraft: f64,
    /// `DriverModel::consistency`.
    pub consistency: f64,
    /// `DriverModel::error_rate`.
    pub error_rate: f64,
    /// `DriverModel::tyre_management`.
    pub tyre_management: f64,
    /// `None`: the person's own.
    pub spatial_awareness: Option<f64>,
}

#[allow(clippy::too_many_arguments)]
const fn kind(
    key: &'static str,
    aggression: f64,
    risk_tolerance: f64,
    overtaking_skill: f64,
    defending_skill: f64,
    racecraft: f64,
    consistency: f64,
    error_rate: f64,
    tyre_management: f64,
    spatial_awareness: Option<f64>,
) -> PersonaType {
    PersonaType {
        key,
        aggression,
        risk_tolerance,
        overtaking_skill,
        defending_skill,
        racecraft,
        consistency,
        error_rate,
        tyre_management,
        spatial_awareness,
    }
}

/// The types. A type's index is kept by saved series, logs and voice lines: add at the end only,
/// never reorder or remove (contract §2.1).
///
/// Columns: aggression, risk, overtaking, defending, racecraft, consistency, error rate, tyre,
/// spatial.
#[rustfmt::skip]
pub const TYPES: &[PersonaType] = &[
    kind("attacker", 0.90, 0.85, 0.95, 0.25, 0.50, 0.65, 0.12, 0.43, None),
    kind("wall", 0.35, 0.35, 0.30, 0.95, 0.80, 0.82, 0.06, 0.54, None),
    kind("metronome", 0.25, 0.20, 0.50, 0.55, 0.60, 0.98, 0.01, 0.54, None),
    kind("tyre_whisperer", 0.30, 0.30, 0.50, 0.50, 0.60, 0.80, 0.05, 0.65, None),
    kind("tactician", 0.55, 0.50, 0.80, 0.70, 0.95, 0.80, 0.05, 0.54, Some(0.90)),
    kind("wildcard", 0.80, 0.90, 0.60, 0.45, 0.20, 0.50, 0.20, 0.43, None),
];

/// The type of each pool entry, in pool order. Hand-kept: the four of one nation all differ, and
/// the types' head counts differ by at most one (contract §2).
#[rustfmt::skip]
pub const ASSIGNMENT: [u8; PEOPLE] = [
    0, 1, 2,        // 0..=2   JPN
    4, 5, 0, 1,     // 3..=6   USA
    2, 3, 4, 5,     // 7..=10  DEU
    0, 1, 2, 3,     // 11..=14 FRA
    4, 5, 0, 1,     // 15..=18 ITA
    2, 3, 4, 5,     // 19..=22 ESP
    0, 1, 2,        // 23..=25 NOR
    4, 5, 0,        // 26..=28 SWE
    2, 3, 4,        // 29..=31 DNK
    0, 1, 2,        // 32..=34 FIN
    4, 5, 0,        // 35..=37 NLD
    2, 3, 4,        // 38..=40 POL
    0, 1, 2,        // 41..=43 POR
    4, 5, 0,        // 44..=46 KOR
    2, 3, 4,        // 47..=49 IND
    0, 1, 2,        // 50..=52 IRL
    3, 3, 1, 5,     // 53..=56 JPN NOR SWE DNK
    3, 1, 5, 3,     // 57..=60 FIN NLD POL POR
    1, 5, 3,        // 61..=63 KOR IND IRL
];

/// The 64 people, by pool index.
pub fn people() -> Vec<DriverModel> {
    people_of(|p| &TYPES[usize::from(ASSIGNMENT[p])])
}

/// The 64 people with the type `kind_of` gives each pool index: a person's own abilities and
/// variation stay, whatever the type. For measurements and for types still being tried.
pub fn people_of<'a>(kind_of: impl Fn(usize) -> &'a PersonaType) -> Vec<DriverModel> {
    let mut rng = Rng::from_seed(PERSONA_SEED).derive("person");
    (0..PEOPLE).map(|p| person(kind_of(p), &mut rng)).collect()
}

/// One draw per field of `DriverModel`, in declaration order, whatever the type: a new type does
/// not move anyone else's own abilities.
fn person(kind: &PersonaType, rng: &mut Rng) -> DriverModel {
    let mut unit = || rng.range_f64(0.0, 1.0);
    let own = |u: f64, lo: f64, hi: f64| lo + u * (hi - lo);
    let typed =
        |u: f64, base: f64, lo: f64, hi: f64| (base + (2.0 * u - 1.0) * TYPE_SPREAD).clamp(lo, hi);
    // The ranges of `abilities()` for a person's own values; the typed ones are cut as
    // `seeded_field` cuts them, and to 0..1 where it does not.
    DriverModel {
        pace: own(unit(), 0.4, 0.9),
        braking_skill: own(unit(), 0.4, 0.9),
        cornering_skill: own(unit(), 0.4, 0.9),
        racecraft: typed(unit(), kind.racecraft, 0.0, 1.0),
        aggression: typed(unit(), kind.aggression, 0.1, 0.9),
        consistency: typed(unit(), kind.consistency, 0.5, 1.0),
        overtaking_skill: typed(unit(), kind.overtaking_skill, 0.0, 1.0),
        defending_skill: typed(unit(), kind.defending_skill, 0.0, 1.0),
        wet_skill: own(unit(), 0.3, 0.8),
        tyre_management: typed(unit(), kind.tyre_management, 0.0, 1.0),
        risk_tolerance: typed(unit(), kind.risk_tolerance, 0.1, 0.9),
        reaction_time: own(unit(), 0.15, 0.35),
        spatial_awareness: {
            let u = unit();
            match kind.spatial_awareness {
                Some(base) => typed(u, base, 0.0, 1.0),
                None => own(u, 0.6, 1.0),
            }
        },
        error_rate: typed(unit(), kind.error_rate, 0.0, 0.2),
    }
}

/// Car index (car number - 1) with a female radio voice, as `RaceRoster::DriverVoiceFemale`.
fn female_car(car: usize) -> bool {
    matches!(car, 2 | 7 | 12 | 18 | 22)
}

/// The pool index of each car's driver, as `RaceRoster::Build` draws it for `roster_seed`.
pub fn draw(roster_seed: u64) -> [usize; SEATS] {
    let mut state = roster_seed ^ ROSTER_STREAM;
    let mut next = move || {
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut x = state;
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^ (x >> 31)
    };
    let mut perm: [usize; PEOPLE] = std::array::from_fn(|i| i);
    for i in (1..PEOPLE).rev() {
        let j = (next() % (i as u64 + 1)) as usize;
        perm.swap(i, j);
    }
    let mut pool_of = [0; SEATS];
    let cars = (0..SEATS)
        .filter(|&c| !female_car(c))
        .chain((0..SEATS).filter(|&c| female_car(c)));
    for (at, car) in cars.enumerate() {
        pool_of[car] = perm[at];
    }
    pool_of
}

/// The people of a race in grid order, as `(pool index, abilities for this race)`.
///
/// `roster_seed` draws who starts (car `i` of the draw, for the first `n` cars) and, in
/// `seeded` races, the order they qualify in; the form of the day comes from the race `seed`.
/// With equal seeds this is `seeded_field` applied to the drawn people.
pub(crate) fn seated(
    n: usize,
    seed: u64,
    roster_seed: u64,
    seeded: bool,
) -> Vec<(usize, DriverModel)> {
    let people = people();
    let drawn = draw(roster_seed);
    let entrants = drawn.iter().take(n).map(|&p| (p, people[p]));
    if !seeded {
        return entrants.collect();
    }
    let mut form = Rng::from_seed(seed).derive("field");
    let mut order = Rng::from_seed(roster_seed).derive("field");
    let mut scored: Vec<(f64, (usize, DriverModel))> = entrants
        .map(|(p, m)| {
            let (today, _) = crate::day_form(&mut form, m);
            let (_, quali) = crate::day_form(&mut order, m);
            (quali, (p, today))
        })
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    scored.into_iter().map(|(_, who)| who).collect()
}

/// The score of the draw that orders a seeded grid, per person, as [`seated`] computes it.
pub(crate) fn draw_scores(roster_seed: u64, n: usize) -> Vec<(usize, f64)> {
    let people = people();
    let mut order = Rng::from_seed(roster_seed).derive("field");
    draw(roster_seed)
        .iter()
        .take(n)
        .map(|&p| (p, crate::day_form(&mut order, people[p]).1))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pool indices of each nation, in pool order: `RaceRoster::Pool`.
    const NATIONS: [[usize; 4]; 16] = [
        [0, 1, 2, 53],
        [3, 4, 5, 6],
        [7, 8, 9, 10],
        [11, 12, 13, 14],
        [15, 16, 17, 18],
        [19, 20, 21, 22],
        [23, 24, 25, 54],
        [26, 27, 28, 55],
        [29, 30, 31, 56],
        [32, 33, 34, 57],
        [35, 36, 37, 58],
        [38, 39, 40, 59],
        [41, 42, 43, 60],
        [44, 45, 46, 61],
        [47, 48, 49, 62],
        [50, 51, 52, 63],
    ];

    /// Values printed by the C++ of `RaceRoster::Build`, compiled on its own.
    #[test]
    fn the_draw_matches_the_apps_roster() {
        let cases: [(u64, [usize; SEATS]); 3] = [
            (
                1,
                [
                    53, 21, 52, 35, 48, 18, 12, 60, 24, 14, 32, 44, 49, 57, 22, 58, 3, 40, 11, 7,
                    41, 42, 4, 2,
                ],
            ),
            (
                42,
                [
                    1, 27, 49, 3, 38, 62, 61, 33, 42, 2, 34, 58, 39, 63, 7, 14, 13, 44, 22, 28, 19,
                    32, 43, 46,
                ],
            ),
            (
                1_812_594_824,
                [
                    1, 54, 60, 56, 48, 41, 33, 42, 3, 10, 22, 27, 6, 61, 19, 62, 18, 52, 8, 17, 30,
                    16, 11, 0,
                ],
            ),
        ];
        for (seed, expected) in cases {
            assert_eq!(draw(seed), expected, "seed {seed}");
        }
    }

    #[test]
    fn the_types_of_one_nation_differ_and_the_counts_are_even() {
        for nation in NATIONS {
            let mut types: Vec<u8> = nation.iter().map(|&p| ASSIGNMENT[p]).collect();
            types.sort_unstable();
            types.dedup();
            assert_eq!(types.len(), 4, "nation of pool {}", nation[0]);
        }
        let mut counts = vec![0usize; TYPES.len()];
        for &t in &ASSIGNMENT {
            counts[usize::from(t)] += 1;
        }
        let (lo, hi) = (counts.iter().min(), counts.iter().max());
        assert!(hi.unwrap() - lo.unwrap() <= 1, "{counts:?}");
    }

    /// The literal table is the contract's rule for the first six types.
    #[test]
    fn the_table_is_the_contracts() {
        for (n, nation) in NATIONS.iter().enumerate() {
            for (r, &p) in nation.iter().enumerate() {
                assert_eq!(usize::from(ASSIGNMENT[p]), (4 * n + r) % 6, "pool {p}");
            }
        }
    }

    #[test]
    fn a_person_is_the_types_values_within_the_spread() {
        let people = people();
        assert_eq!(people.len(), PEOPLE);
        for (p, m) in people.iter().enumerate() {
            let k = &TYPES[usize::from(ASSIGNMENT[p])];
            for (got, base) in [
                (m.aggression, k.aggression),
                (m.risk_tolerance, k.risk_tolerance),
                (m.overtaking_skill, k.overtaking_skill),
                (m.defending_skill, k.defending_skill),
                (m.racecraft, k.racecraft),
                (m.consistency, k.consistency),
                (m.error_rate, k.error_rate),
                (m.tyre_management, k.tyre_management),
            ] {
                assert!(
                    (got - base).abs() <= TYPE_SPREAD + 1e-12,
                    "pool {p}: {got} {base}"
                );
                assert!((0.0..=1.0).contains(&got), "pool {p}: {got}");
            }
            for own in [m.pace, m.braking_skill, m.cornering_skill] {
                assert!((0.4..=0.9).contains(&own), "pool {p}: {own}");
            }
            assert!((0.15..=0.35).contains(&m.reaction_time), "pool {p}");
        }
    }
}
