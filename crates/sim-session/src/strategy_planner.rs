//! Pure opt-in team strategy. Inputs are one car's own telemetry and published timing only.
//! The lap-time/maximum-wear curves below are measured dry single-car traces, not hard-coded
//! race rankings or changes to physical pace. Source: stage2/{v0,v1,v3,v4,boundary} laps.csv.
//! Their domain is limited; extrapolation is conservative and is not a safety proof.
use crate::race_setup::RaceClass;
use sim_race::PaceMode;

/// One immutable team preference, seeded once by the caller.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TeamPreference {
    pub aggression: f64,
    pub wear_tolerance: f64,
}
impl TeamPreference {
    pub fn from_uniforms(u: f64, u2: f64, class_grid_rank0: usize, class_n: usize) -> Self {
        let back = if class_n <= 1 {
            0.5
        } else {
            (class_grid_rank0 as f64 / (class_n - 1) as f64).clamp(0.0, 1.0)
        };
        Self {
            aggression: (0.15 + 0.55 * u.clamp(0.0, 1.0) + 0.30 * back).clamp(0.0, 1.0),
            wear_tolerance: (0.25 + 0.55 * u2.clamp(0.0, 1.0) + 0.20 * back).clamp(0.0, 1.0),
        }
    }
    fn margin(self) -> f64 {
        0.10 + 0.45 * (1.0 - self.aggression)
    }
}
/// Per-class constraints. First/last are the actual legal window and fuel deadline;
/// a missing window means no stop. `fixed_trial` is a diagnostic control, never product policy.
#[derive(Clone, Copy, Debug)]
pub struct Rules {
    pub class: RaceClass,
    pub rain: bool,
    pub race_laps: u32,
    pub first: Option<u32>,
    pub last: Option<u32>,
    pub mandatory: bool,
    pub compound_threshold: u32,
    pub fixed_trial: bool,
}
impl Rules {
    fn ids(self) -> &'static [u32] {
        match (self.class, self.rain) {
            (RaceClass::Road, _) => &[3],
            (_, true) => &[2],
            (RaceClass::Gt3, false) => &[1, 4, 5],
            (RaceClass::Formula, false) => &[7, 6, 8],
            _ => &[1],
        }
    }
    fn needs_two(self) -> bool {
        self.mandatory
            && !self.fixed_trial
            && self.ids().len() > 1
            && self.race_laps >= self.compound_threshold
    }
}
/// Own fuel feasibility and real measured mass sensitivity, supplied by the existing resolver.
#[derive(Clone, Copy, Debug)]
pub struct FuelBudget {
    pub fuel_kg: f64,
    pub burn_kg_per_lap: f64,
    pub fuel_laps_remaining: f64,
    pub allow_refuel: bool,
    pub tank_kg: f64,
    pub refuel_rate_s_per_kg: f64,
    pub sec_per_kg_per_lap: f64,
}
/// Timestamped public summaries (the caller is responsible for rejecting stale observations).
/// A None gap is unknown; infinity means the roster proves that no such car exists.
/// Merge delay estimates are seconds derived from public timing and visible lane occupancy only.
#[derive(Clone, Copy, Debug, Default)]
pub struct PublicReading {
    pub front_gap_s: Option<f64>,
    pub rear_gap_s: Option<f64>,
    pub visible_pit_cars: u32,
    pub expected_merge_loss_s: f64,
    pub next_merge_loss_s: f64,
}
/// Current car only. `lap` is the one-based active racing lap, not laps_completed.
#[derive(Clone, Copy, Debug)]
pub struct OwnReading {
    pub compound: u32,
    pub used_mask: u32,
    pub stops: u32,
    pub lap: u32,
    pub stint_laps: u32,
    pub wear: f64,
    pub wear_scale: f64,
    pub hot: bool,
    pub pace_loss_s: f64,
    pub fuel: Option<FuelBudget>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Wait,
    TyreBenefit,
    EscapeTraffic,
    CleanRejoin,
    Deadline,
    RequiredCompound,
    ExtraStop,
    FixedTrial,
    NoFeasiblePlan,
}
#[derive(Clone, Copy, Debug)]
pub struct Decision {
    pub call: bool,
    pub compound: u32,
    pub reason: Reason,
    pub now_cost: f64,
    pub wait_cost: f64,
    pub planned_stops: u32,
    /// First future stop in the compared plan.
    pub next_stop_lap: Option<u32>,
    /// Second future stop, if the chosen plan really contains it.
    pub following_stop_lap: Option<u32>,
    pub refuel_kg: f64,
}
/// What the circuit adds to a forecast. A bare pit loss means the circuit the curves come from.
#[derive(Clone, Copy, Debug)]
pub struct Forecast {
    /// Time a stop costs [s].
    pub pit_loss_s: f64,
    /// Stretch of the measured lap times.
    pub lap_scale: f64,
    /// Wear of one lap against the measured one.
    pub wear_ratio: f64,
}
impl From<f64> for Forecast {
    fn from(pit_loss_s: f64) -> Self {
        Self {
            pit_loss_s,
            lap_scale: 1.0,
            wear_ratio: 1.0,
        }
    }
}
#[derive(Clone, Copy)]
struct Profile {
    scale: f64,
    samples: &'static [(f64, f64)],
}
fn profile(id: u32, laps: u32) -> Profile {
    // Wet/Road have only one compound; use a conservative dry-medium wear shape proxy only.
    // No relative compound speed is inferred. The actual current timing corrects its wait cost.
    let id = match id {
        2 | 3 => 1,
        _ => id,
    };
    let laps = if laps <= 11 {
        8
    } else if laps <= 22 {
        15
    } else {
        30
    };
    match (id, laps) {
        (1, 8) => Profile {
            scale: 7.91,
            samples: &[
                (0.04891, 90.383),
                (0.10344, 85.767),
                (0.16678, 85.633),
                (0.24509, 86.083),
                (0.33281, 86.917),
                (0.42409, 87.817),
                (0.51881, 88.583),
                (0.61684, 89.367),
            ],
        },
        (1, 15) => Profile {
            scale: 4.218666666666667,
            samples: &[
                (0.02624, 90.217),
                (0.05553, 85.417),
                (0.09010, 85.183),
                (0.13345, 85.517),
                (0.18203, 86.267),
                (0.23192, 86.933),
                (0.28328, 87.383),
                (0.33483, 87.750),
                (0.38710, 88.067),
                (0.43903, 88.733),
                (0.49293, 88.700),
                (0.54708, 89.050),
                (0.60218, 89.450),
                (0.65736, 90.267),
                (0.71332, 90.267),
            ],
        },
        (1, 30) => Profile {
            scale: 2.1093333333333333,
            samples: &[
                (0.01315, 90.083),
                (0.02782, 85.250),
                (0.04538, 84.883),
                (0.06758, 85.317),
                (0.09194, 85.900),
                (0.11742, 86.500),
                (0.14349, 86.800),
                (0.16951, 87.100),
                (0.19581, 87.217),
                (0.22172, 87.817),
                (0.24828, 87.450),
                (0.27503, 87.667),
                (0.30181, 87.800),
                (0.32773, 88.167),
                (0.35462, 88.017),
                (0.38161, 88.150),
                (0.40842, 88.283),
                (0.43530, 88.133),
                (0.46196, 88.667),
                (0.48883, 88.650),
                (0.51600, 88.767),
                (0.54334, 88.967),
                (0.57081, 89.417),
                (0.59878, 89.400),
                (0.62606, 89.983),
                (0.65411, 89.717),
                (0.68250, 90.117),
                (0.71087, 90.267),
                (0.73962, 91.017),
                (0.76801, 90.667),
            ],
        },
        (4, 8) => Profile {
            scale: 7.91,
            samples: &[
                (0.05195, 89.867),
                (0.11083, 85.417),
                (0.18076, 85.350),
                (0.26828, 85.883),
                (0.36470, 86.850),
                (0.46604, 87.867),
                (0.57095, 88.650),
                (0.67959, 89.517),
            ],
        },
        (4, 15) => Profile {
            scale: 4.218666666666667,
            samples: &[
                (0.02775, 89.800),
                (0.05913, 85.050),
                (0.09734, 84.817),
                (0.14475, 85.383),
                (0.19762, 86.150),
                (0.25268, 86.850),
                (0.30922, 87.317),
                (0.36608, 87.767),
                (0.42409, 88.167),
                (0.48156, 88.883),
                (0.54149, 88.900),
                (0.60211, 89.333),
                (0.66473, 89.867),
                (0.72873, 90.967),
                (0.79137, 90.817),
            ],
        },
        (4, 30) => Profile {
            scale: 2.1093333333333333,
            samples: &[
                (0.01393, 89.650),
                (0.02976, 84.867),
                (0.04925, 84.550),
                (0.07342, 85.117),
                (0.10032, 85.750),
                (0.12818, 86.383),
                (0.15675, 86.717),
                (0.18546, 87.000),
                (0.21462, 87.233),
                (0.24338, 87.817),
                (0.27269, 87.500),
                (0.30160, 87.583),
                (0.33060, 87.783),
                (0.35925, 88.183),
                (0.38902, 88.117),
                (0.41839, 88.217),
                (0.44762, 88.300),
                (0.47677, 88.150),
                (0.50611, 88.733),
                (0.53542, 88.700),
                (0.56528, 88.983),
                (0.59544, 89.233),
                (0.62572, 89.683),
                (0.65648, 89.700),
                (0.68696, 90.450),
                (0.71901, 90.133),
                (0.75018, 90.517),
                (0.78166, 90.667),
                (0.81330, 91.367),
                (0.84464, 91.283),
            ],
        },
        (5, 8) => Profile {
            scale: 7.91,
            samples: &[
                (0.04736, 90.683),
                (0.09876, 85.883),
                (0.15719, 85.883),
                (0.23062, 86.167),
                (0.31243, 86.983),
                (0.39892, 87.800),
                (0.48871, 88.583),
                (0.58119, 89.267),
            ],
        },
        (5, 15) => Profile {
            scale: 4.218666666666667,
            samples: &[
                (0.02538, 90.533),
                (0.05314, 85.567),
                (0.08524, 85.417),
                (0.12564, 85.683),
                (0.17075, 86.350),
                (0.21812, 86.983),
                (0.26648, 87.367),
                (0.31525, 87.783),
                (0.36439, 88.017),
                (0.41325, 88.667),
                (0.46379, 88.617),
                (0.51545, 88.933),
                (0.56727, 89.267),
                (0.61966, 89.983),
                (0.67285, 90.033),
            ],
        },
        (5, 30) => Profile {
            scale: 2.1093333333333333,
            samples: &[
                (0.01270, 90.450),
                (0.02667, 85.450),
                (0.04297, 85.200),
                (0.06368, 85.367),
                (0.08670, 85.967),
                (0.11058, 86.550),
                (0.13510, 86.800),
                (0.15948, 87.067),
                (0.18428, 87.217),
                (0.20866, 87.767),
                (0.23347, 87.433),
                (0.25862, 87.533),
                (0.28360, 87.683),
                (0.30859, 88.117),
                (0.33405, 87.983),
                (0.35912, 88.017),
                (0.38428, 88.133),
                (0.40940, 88.033),
                (0.43441, 88.533),
                (0.45977, 88.550),
                (0.48505, 88.633),
                (0.51047, 88.767),
                (0.53599, 89.150),
                (0.56167, 89.050),
                (0.58690, 89.567),
                (0.61303, 89.300),
                (0.63897, 89.683),
                (0.66511, 89.783),
                (0.69128, 90.383),
                (0.71739, 90.100),
            ],
        },
        (7, 8) => Profile {
            scale: 9.73875,
            samples: &[
                (0.05094, 74.450),
                (0.10691, 69.750),
                (0.17322, 69.417),
                (0.25455, 70.283),
                (0.34395, 71.600),
                (0.43842, 72.550),
                (0.53741, 73.283),
                (0.64079, 73.917),
            ],
        },
        (7, 15) => Profile {
            scale: 5.194,
            samples: &[
                (0.02720, 74.350),
                (0.05706, 69.350),
                (0.09263, 69.033),
                (0.13596, 69.817),
                (0.18333, 70.717),
                (0.23214, 71.633),
                (0.28179, 72.033),
                (0.33253, 72.417),
                (0.38398, 72.717),
                (0.43649, 72.983),
                (0.49001, 73.167),
                (0.54437, 73.550),
                (0.59908, 74.350),
                (0.65455, 74.133),
                (0.71067, 74.400),
            ],
        },
        (7, 30) => Profile {
            scale: 2.597,
            samples: &[
                (0.01362, 74.400),
                (0.02859, 69.300),
                (0.04656, 68.833),
                (0.06843, 69.667),
                (0.09206, 70.533),
                (0.11651, 71.083),
                (0.14118, 71.550),
                (0.16613, 71.733),
                (0.19140, 71.883),
                (0.21644, 72.117),
                (0.24171, 72.017),
                (0.26670, 72.367),
                (0.29145, 72.900),
                (0.31658, 72.317),
                (0.34179, 72.433),
                (0.36709, 72.550),
                (0.39256, 72.600),
                (0.41823, 72.717),
                (0.44367, 72.950),
                (0.46941, 72.800),
                (0.49550, 72.950),
                (0.52175, 72.883),
                (0.54820, 73.167),
                (0.57482, 73.300),
                (0.60159, 73.683),
                (0.62854, 73.533),
                (0.65555, 73.650),
                (0.68267, 73.783),
                (0.71015, 73.967),
                (0.73791, 74.050),
            ],
        },
        (6, 8) => Profile {
            scale: 9.73875,
            samples: &[
                (0.05444, 74.017),
                (0.11533, 69.017),
                (0.18984, 68.983),
                (0.28018, 70.183),
                (0.37824, 71.533),
                (0.48062, 72.750),
                (0.58834, 73.350),
                (0.70079, 74.100),
            ],
        },
        (6, 15) => Profile {
            scale: 5.194,
            samples: &[
                (0.02901, 73.900),
                (0.06136, 68.817),
                (0.10150, 68.567),
                (0.14964, 69.567),
                (0.20167, 70.600),
                (0.25521, 71.633),
                (0.30977, 72.067),
                (0.36518, 72.450),
                (0.42092, 72.767),
                (0.47777, 73.050),
                (0.53541, 73.250),
                (0.59429, 73.583),
                (0.65381, 74.433),
                (0.71491, 74.217),
                (0.77741, 74.683),
            ],
        },
        (6, 30) => Profile {
            scale: 2.597,
            samples: &[
                (0.01455, 73.933),
                (0.03082, 68.733),
                (0.05114, 68.417),
                (0.07562, 69.450),
                (0.10186, 70.283),
                (0.12864, 71.067),
                (0.15577, 71.400),
                (0.18286, 71.533),
                (0.21015, 71.883),
                (0.23757, 72.083),
                (0.26500, 72.150),
                (0.29244, 72.233),
                (0.31989, 72.733),
                (0.34734, 72.383),
                (0.37489, 72.450),
                (0.40251, 72.633),
                (0.43040, 72.650),
                (0.45846, 72.817),
                (0.48613, 73.017),
                (0.51426, 72.983),
                (0.54262, 73.083),
                (0.57108, 73.017),
                (0.59959, 73.317),
                (0.62855, 73.400),
                (0.65787, 73.817),
                (0.68732, 73.733),
                (0.71718, 73.867),
                (0.74703, 74.233),
                (0.77732, 74.317),
                (0.80822, 74.450),
            ],
        },
        (8, 8) => Profile {
            scale: 9.73875,
            samples: &[
                (0.04915, 74.817),
                (0.10300, 69.967),
                (0.16503, 69.817),
                (0.24113, 70.333),
                (0.32552, 71.600),
                (0.41495, 72.417),
                (0.50839, 73.133),
                (0.60578, 73.733),
            ],
        },
        (8, 15) => Profile {
            scale: 5.194,
            samples: &[
                (0.02623, 74.667),
                (0.05498, 69.667),
                (0.08813, 69.300),
                (0.12875, 69.833),
                (0.17347, 70.733),
                (0.21977, 71.533),
                (0.26714, 72.000),
                (0.31513, 72.383),
                (0.36432, 72.567),
                (0.41419, 72.783),
                (0.46474, 73.033),
                (0.51611, 73.300),
                (0.56833, 74.067),
                (0.62144, 73.850),
                (0.67505, 74.267),
            ],
        },
        (8, 30) => Profile {
            scale: 2.597,
            samples: &[
                (0.01315, 74.683),
                (0.02757, 69.617),
                (0.04424, 69.183),
                (0.06470, 69.650),
                (0.08709, 70.417),
                (0.11028, 71.017),
                (0.13384, 71.517),
                (0.15761, 71.800),
                (0.18132, 71.817),
                (0.20512, 71.917),
                (0.22902, 71.983),
                (0.25297, 72.083),
                (0.27682, 72.700),
                (0.30067, 72.300),
                (0.32455, 72.333),
                (0.34885, 72.383),
                (0.37325, 72.450),
                (0.39779, 72.567),
                (0.42220, 72.783),
                (0.44688, 72.733),
                (0.47161, 72.783),
                (0.49684, 72.700),
                (0.52193, 73.083),
                (0.54716, 73.133),
                (0.57255, 73.483),
                (0.59804, 73.267),
                (0.62382, 73.383),
                (0.65039, 73.533),
                (0.67663, 73.767),
                (0.70323, 73.817),
            ],
        },
        _ => unreachable!("validated class compound"),
    }
}
// Flying first lap (race lap 2), cold-grid launch removed. The measured curve is
// interpolated in observed maximum wear; its final slope is not extended past the cliff.
fn lap_at_wear(p: Profile, wear: f64) -> f64 {
    let pts = p.samples;
    let w = wear.max(0.0);
    if w <= pts[1].0 {
        return pts[1].1;
    }
    for pair in pts[1..].windows(2) {
        let (a, x) = pair[0];
        let (b, y) = pair[1];
        if w <= b {
            return x + (y - x) * ((w - a) / (b - a).max(1e-6)).clamp(0.0, 1.0);
        }
    }
    // Last observed local slope, nonnegative. Over-worn predictions are rejected by the planner.
    let (a, x) = pts[pts.len() - 2];
    let (b, y) = pts[pts.len() - 1];
    y + ((y - x) / (b - a).max(1e-6)).clamp(0.0, 20.0) * (w - b).max(0.0)
}
fn wear_step(p: Profile, scale: f64) -> f64 {
    p.samples.last().unwrap().0 / p.samples.len() as f64 * (scale.max(1.0) / p.scale)
}
const MAX_WEAR: f64 = 0.80;
const INF: f64 = f64::INFINITY;
fn curve_cost(
    p: Profile,
    n: u32,
    start_wear: f64,
    scale: f64,
    residual: f64,
    pref: TeamPreference,
    course: Forecast,
) -> f64 {
    let step = wear_step(p, scale) * course.wear_ratio;
    if n == 0 {
        return 0.0;
    }
    let end = start_wear + step * n as f64;
    if end >= MAX_WEAR {
        return INF;
    }
    let mut cost = 0.0;
    for l in 1..=n {
        cost += lap_at_wear(p, start_wear + step * l as f64) * course.lap_scale;
    }
    // This is not a pace bonus. Risk is an explicitly bounded uncertainty cost for
    // plans with little remaining wear reserve, stronger for cautious teams.
    let near = ((end - 0.65) / 0.15).clamp(0.0, 1.0);
    cost + residual.max(0.0) * n.min(2) as f64 + 0.55 * (1.0 - pref.wear_tolerance) * near
}
fn bit(id: u32) -> u32 {
    1u32.checked_shl(id).unwrap_or(0)
}
#[derive(Clone, Copy)]
struct Plan {
    cost: f64,
    count: u32,
    first_lap: u32,
    second_lap: Option<u32>,
    first_id: u32,
    first_refuel: f64,
}
impl Plan {
    fn impossible() -> Self {
        Self {
            cost: INF,
            count: 0,
            first_lap: 0,
            second_lap: None,
            first_id: 0,
            first_refuel: 0.0,
        }
    }
}
struct Context {
    rules: Rules,
    pref: TeamPreference,
    own: OwnReading,
    public: PublicReading,
    loss: f64,
    // Prefix costs by compound (index is id). Current stint cost uses measured own wear.
    fresh: [[f64; 31]; 9],
    current: [f64; 31],
    remaining: u32,
}
impl Context {
    fn new(
        rules: Rules,
        pref: TeamPreference,
        own: OwnReading,
        public: PublicReading,
        course: Forecast,
    ) -> Self {
        let remaining = rules
            .race_laps
            .saturating_sub(own.lap)
            .saturating_add(1)
            .min(30);
        let mut fresh = [[INF; 31]; 9];
        let mut current = [INF; 31];
        for &id in rules.ids() {
            let p = profile(id, rules.race_laps);
            for k in 0..=remaining {
                fresh[id as usize][k as usize] =
                    curve_cost(p, k, 0.0, own.wear_scale, 0.0, pref, course);
            }
        }
        if rules.ids().contains(&own.compound) {
            let p = profile(own.compound, rules.race_laps);
            let expected_loss =
                ((lap_at_wear(p, own.wear) - lap_at_wear(p, 0.0)) * course.lap_scale).max(0.0);
            // Own measured excess slowdown, beyond the wear curve, is relevant only
            // while keeping this set. Use the existing normalized pace observation once.
            let residual = (own.pace_loss_s.max(0.0) - expected_loss).clamp(0.0, 4.0)
                / own.wear_scale.max(1.0);
            for k in 0..=remaining {
                current[k as usize] =
                    curve_cost(p, k, own.wear, own.wear_scale, residual, pref, course);
            }
        }
        Self {
            rules,
            pref,
            own,
            public,
            loss: course.pit_loss_s.max(0.0),
            fresh,
            current,
            remaining,
        }
    }
    fn must_stop(&self) -> bool {
        self.rules.mandatory && self.own.stops == 0
    }
    fn still_needs_two(&self) -> bool {
        self.rules.needs_two() && self.own.used_mask.count_ones() < 2
    }
    fn permissible_first(&self, lap: u32) -> bool {
        let (Some(first), Some(last)) = (self.rules.first, self.rules.last) else {
            return false;
        };
        if lap >= self.rules.race_laps {
            return false;
        }
        if self.own.stops == 0 {
            lap >= first && lap <= last
        } else {
            self.rules.race_laps >= 10
        }
    }
    fn pit_cost(&self, offset: u32) -> f64 {
        let merge = if offset == 1 {
            self.public.expected_merge_loss_s.max(0.0)
        } else if offset == 2 {
            self.public.next_merge_loss_s.max(0.0)
        } else {
            0.0
        };
        let lane = if offset == 1 {
            self.public.visible_pit_cars as f64 * 0.32
        } else {
            0.0
        };
        // Cost from public merge/lane observations; pit loss already includes measured service/transit/cold outlap.
        self.loss + merge.min(6.0) + lane.min(2.0)
    }
    fn evaluate(&self, cuts: &[u32], ids: &[u32]) -> Plan {
        if cuts.is_empty() && (self.must_stop() || self.still_needs_two()) {
            return Plan::impossible();
        }
        let mut mask = self.own.used_mask | bit(self.own.compound);
        let mut cost = 0.0;
        let mut begin = 0u32;
        let mut fuel = self.own.fuel.map(|x| x.fuel_kg);
        let mut first_q = 0.0;
        for j in 0..=cuts.len() {
            let end = cuts.get(j).copied().unwrap_or(self.remaining);
            if end < begin || end > self.remaining {
                return Plan::impossible();
            }
            let len = end - begin;
            cost += if j == 0 {
                self.current[len as usize]
            } else {
                self.fresh[ids[j - 1] as usize][len as usize]
            };
            if !cost.is_finite() {
                return Plan::impossible();
            }
            if let (Some(b), Some(f)) = (self.own.fuel, fuel) {
                let effective_end = if j == cuts.len() {
                    b.fuel_laps_remaining.max(end as f64)
                } else {
                    end as f64
                };
                let distance = (effective_end - begin as f64).max(0.0);
                let burn = b.burn_kg_per_lap.max(0.0) * 1.05 * distance;
                if !burn.is_finite() || f + 1e-9 < burn {
                    return Plan::impossible();
                }
                // Compare varying carried fuel mass; the baseline curves already carry a nominal load,
                // and their common offset cancels among candidates of equal total distance.
                cost += b.sec_per_kg_per_lap.max(0.0) * (f - 0.5 * burn).max(0.0) * distance;
                fuel = Some((f - burn).max(0.0));
                if j < cuts.len() {
                    let next_end = if j + 1 == cuts.len() {
                        b.fuel_laps_remaining.max(self.remaining as f64)
                    } else {
                        cuts[j + 1] as f64
                    };
                    let need = b.burn_kg_per_lap.max(0.0)
                        * 1.05
                        * ((next_end - end as f64).max(0.0) + 1.0);
                    let now = fuel.unwrap();
                    let q = if b.allow_refuel {
                        (need - now).max(0.0)
                    } else {
                        0.0
                    };
                    if b.allow_refuel
                        && (q > 23.5 + 1e-9 || now + q > b.tank_kg + 1e-9 || now + q + 1e-9 < need)
                    {
                        return Plan::impossible();
                    }
                    if j == 0 {
                        first_q = q;
                    }
                    cost += q * b.refuel_rate_s_per_kg.max(0.0);
                    fuel = Some(now + q);
                }
            }
            if j < cuts.len() {
                mask |= bit(ids[j]);
                cost += self.pit_cost(end);
            }
            begin = end;
        }
        if self.rules.needs_two() && mask.count_ones() < 2 {
            return Plan::impossible();
        }
        Plan {
            cost,
            count: cuts.len() as u32,
            first_lap: cuts.first().map_or(0, |d| self.own.lap + d - 1),
            second_lap: cuts.get(1).map(|d| self.own.lap + d - 1),
            first_id: ids.first().copied().unwrap_or(self.own.compound),
            first_refuel: first_q,
        }
    }
    fn update(best: &mut Plan, p: Plan, pref: TeamPreference) {
        // Near equality only: more risk tolerant prefers soft, more conservative prefers hard.
        let bias = |id: u32| match id {
            4 | 6 => -0.25 * (2.0 * pref.aggression - 1.0),
            5 | 8 => 0.25 * (2.0 * pref.aggression - 1.0),
            _ => 0.0,
        };
        if p.cost.is_finite()
            && (p.cost + bias(p.first_id) < best.cost + bias(best.first_id) - 1e-9)
        {
            *best = p;
        }
    }
    fn search(&self, only_now: bool) -> Plan {
        let mut best = if !only_now {
            self.evaluate(&[], &[])
        } else {
            Plan::impossible()
        };
        if self.own.stops >= 3 || self.remaining < 2 {
            return best;
        }
        let max = if self.rules.race_laps < 10 {
            1
        } else {
            3u32.saturating_sub(self.own.stops)
        };
        for a in 1..self.remaining {
            if (only_now && a != 1)
                || (!only_now && a == 1)
                || !self.permissible_first(self.own.lap + a - 1)
            {
                continue;
            }
            for &x in self.rules.ids() {
                Self::update(&mut best, self.evaluate(&[a], &[x]), self.pref);
                if max < 2 {
                    continue;
                }
                for b in a + 1..self.remaining {
                    for &y in self.rules.ids() {
                        Self::update(&mut best, self.evaluate(&[a, b], &[x, y]), self.pref);
                        if max < 3 {
                            continue;
                        }
                        for c in b + 1..self.remaining {
                            for &z in self.rules.ids() {
                                Self::update(
                                    &mut best,
                                    self.evaluate(&[a, b, c], &[x, y, z]),
                                    self.pref,
                                );
                            }
                        }
                    }
                }
            }
        }
        best
    }
}
/// Diagnostic, no physical execution: best predicted total for exactly one, two and
/// three future stops from this observation. Infinity means no legal feasible plan.
pub fn projected_stop_costs(
    rules: Rules,
    pref: TeamPreference,
    own: OwnReading,
    public: PublicReading,
    course: impl Into<Forecast>,
) -> [f64; 4] {
    let ctx = Context::new(rules, pref, own, public, course.into());
    let mut best = [ctx.evaluate(&[], &[]).cost, INF, INF, INF];
    let max = if rules.race_laps < 10 {
        1
    } else {
        3u32.saturating_sub(own.stops)
    };
    for a in 1..ctx.remaining {
        if !ctx.permissible_first(own.lap + a - 1) {
            continue;
        }
        for &x in rules.ids() {
            best[1] = best[1].min(ctx.evaluate(&[a], &[x]).cost);
            if max < 2 {
                continue;
            }
            for b in a + 1..ctx.remaining {
                for &y in rules.ids() {
                    best[2] = best[2].min(ctx.evaluate(&[a, b], &[x, y]).cost);
                    if max < 3 {
                        continue;
                    }
                    for c in b + 1..ctx.remaining {
                        for &z in rules.ids() {
                            best[3] = best[3].min(ctx.evaluate(&[a, b, c], &[x, y, z]).cost);
                        }
                    }
                }
            }
        }
    }
    best
}
/// Select a start tyre using the same forecast; caller provides per-car scale/fuel where possible.
pub fn choose_start_for_car(
    rules: Rules,
    pref: TeamPreference,
    course: impl Into<Forecast>,
    wear_scale: f64,
    fuel: Option<FuelBudget>,
) -> u32 {
    let course = course.into();
    let ids = rules.ids();
    if rules.fixed_trial || ids.len() == 1 {
        return ids[0];
    }
    let mut winner = ids[0];
    let mut best = INF;
    for &id in ids {
        let own = OwnReading {
            compound: id,
            used_mask: bit(id),
            stops: 0,
            lap: 1,
            stint_laps: 0,
            wear: 0.0,
            wear_scale,
            hot: false,
            pace_loss_s: 0.0,
            fuel,
        };
        let ctx = Context::new(rules, pref, own, PublicReading::default(), course);
        let cost = ctx.search(false).cost.min(ctx.search(true).cost);
        let risk = match id {
            4 | 6 => -0.25 * (2.0 * pref.aggression - 1.0),
            5 | 8 => 0.25 * (2.0 * pref.aggression - 1.0),
            _ => 0.0,
        };
        if cost + risk < best {
            best = cost + risk;
            winner = id;
        }
    }
    winner
}
pub fn choose_start(rules: Rules, pref: TeamPreference, pit_loss_s: f64) -> u32 {
    let scale = profile(rules.ids()[0], rules.race_laps).scale;
    choose_start_for_car(rules, pref, pit_loss_s, scale, None)
}
/// A decision at the current car's call gate. No hidden rival state enters this fn.
pub fn decide(
    rules: Rules,
    pref: TeamPreference,
    own: OwnReading,
    public: PublicReading,
    course: impl Into<Forecast>,
) -> Decision {
    let ctx = Context::new(rules, pref, own, public, course.into());
    let now = ctx.search(true);
    let wait = ctx.search(false);
    let deadline = ctx.must_stop()
        && rules.last.is_some_and(|last| own.lap >= last)
        && ctx.permissible_first(own.lap);
    if rules.fixed_trial {
        let target = match (rules.first, rules.last) {
            (Some(a), Some(b)) => Some((a + b) / 2),
            _ => None,
        };
        let call = own.stops == 0 && target == Some(own.lap) && ctx.permissible_first(own.lap);
        return Decision {
            call,
            compound: rules.ids()[0],
            reason: if call {
                Reason::FixedTrial
            } else {
                Reason::Wait
            },
            now_cost: now.cost,
            wait_cost: wait.cost,
            planned_stops: call as u32,
            next_stop_lap: target,
            following_stop_lap: None,
            refuel_kg: 0.0,
        };
    }
    let call = ctx.permissible_first(own.lap)
        && (deadline || (now.cost.is_finite() && wait.cost - now.cost > pref.margin()));
    // Mandatory deadline is a legal obligation, not contingent on the model's confidence.
    let compound = if call && !now.cost.is_finite() {
        rules
            .ids()
            .iter()
            .copied()
            .find(|&id| !ctx.still_needs_two() || bit(id) & own.used_mask == 0)
            .unwrap_or(rules.ids()[0])
    } else if call {
        now.first_id
    } else {
        own.compound
    };
    let reason = if deadline {
        Reason::Deadline
    } else if call && ctx.still_needs_two() {
        Reason::RequiredCompound
    } else if call && own.stops > 0 {
        Reason::ExtraStop
    } else if call && public.next_merge_loss_s - public.expected_merge_loss_s > pref.margin() {
        Reason::CleanRejoin
    } else if call && public.front_gap_s.is_some_and(|gap| gap < 1.0) && own.pace_loss_s > 0.5 {
        Reason::EscapeTraffic
    } else if call {
        Reason::TyreBenefit
    } else if !wait.cost.is_finite() {
        Reason::NoFeasiblePlan
    } else {
        Reason::Wait
    };
    let plan = if call { now } else { wait };
    Decision {
        call,
        compound,
        reason,
        now_cost: now.cost,
        wait_cost: wait.cost,
        planned_stops: if deadline && plan.count == 0 {
            1
        } else {
            plan.count
        },
        next_stop_lap: if deadline {
            Some(own.lap)
        } else {
            (plan.count > 0).then_some(plan.first_lap)
        },
        following_stop_lap: plan.second_lap,
        refuel_kg: if call { now.first_refuel } else { 0.0 },
    }
}
/// The existing pace bias consumes this enum. It never bypasses driver safety control.
pub fn pace_mode_with_preference(
    own: OwnReading,
    public: PublicReading,
    rules: Rules,
    pref: TeamPreference,
    called_inlap: bool,
    on_outlap: bool,
    safety: bool,
) -> PaceMode {
    if safety {
        return PaceMode::Normal;
    }
    if called_inlap
        || on_outlap
        || public.front_gap_s.is_some_and(|g| g <= 1.0)
        || (own.lap.saturating_add(1) >= rules.race_laps
            && public.rear_gap_s.is_some_and(|g| g <= 1.0))
    {
        return PaceMode::Push;
    }
    if public.front_gap_s.is_some_and(|g| g >= 3.0)
        && public.rear_gap_s.is_some_and(|g| g >= 3.0)
        && (own.hot || own.wear >= 0.45 + 0.20 * pref.wear_tolerance)
    {
        PaceMode::Save
    } else {
        PaceMode::Normal
    }
}
/// Convenience with a neutral team preference; production callers should use the seeded variant.
pub fn pace_mode(
    own: OwnReading,
    public: PublicReading,
    rules: Rules,
    called_inlap: bool,
    on_outlap: bool,
    safety: bool,
) -> PaceMode {
    pace_mode_with_preference(
        own,
        public,
        rules,
        TeamPreference {
            aggression: 0.5,
            wear_tolerance: 0.5,
        },
        called_inlap,
        on_outlap,
        safety,
    )
}
#[cfg(feature = "snapshot-tools")]
mod checkpoint {
    use super::*;
    use sim_snapshot::{Decoder, Encoder, Error, Kind, State};
    sim_snapshot::state_record!(TeamPreference {1=>aggression,2=>wear_tolerance});
    sim_snapshot::state_record!(Rules {1=>class,2=>rain,3=>race_laps,4=>first,5=>last,6=>mandatory,7=>compound_threshold,8=>fixed_trial});
    sim_snapshot::state_record!(Decision {1=>call,2=>compound,3=>reason,4=>now_cost,5=>wait_cost,6=>planned_stops,7=>next_stop_lap,8=>refuel_kg,9=>following_stop_lap});
    impl State for Reason {
        const KIND: Kind = Kind::Variant;
        fn write(&self, out: &mut Encoder<'_>) -> Result<(), Error> {
            out.u16(match self {
                Self::Wait => 1,
                Self::TyreBenefit => 2,
                Self::EscapeTraffic => 3,
                Self::CleanRejoin => 4,
                Self::Deadline => 5,
                Self::RequiredCompound => 6,
                Self::ExtraStop => 7,
                Self::FixedTrial => 8,
                Self::NoFeasiblePlan => 9,
            });
            Ok(())
        }
        fn read(input: &mut Decoder<'_>) -> Result<Self, Error> {
            Ok(match input.u16()? {
                1 => Self::Wait,
                2 => Self::TyreBenefit,
                3 => Self::EscapeTraffic,
                4 => Self::CleanRejoin,
                5 => Self::Deadline,
                6 => Self::RequiredCompound,
                7 => Self::ExtraStop,
                8 => Self::FixedTrial,
                9 => Self::NoFeasiblePlan,
                tag => return Err(Error::InvalidVariant(tag)),
            })
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn rules() -> Rules {
        Rules {
            class: RaceClass::Formula,
            rain: false,
            race_laps: 15,
            first: Some(5),
            last: Some(10),
            mandatory: true,
            compound_threshold: 15,
            fixed_trial: false,
        }
    }
    fn own() -> OwnReading {
        OwnReading {
            compound: 7,
            used_mask: bit(7),
            stops: 0,
            lap: 10,
            stint_laps: 9,
            wear: 0.3,
            wear_scale: 5.194,
            hot: false,
            pace_loss_s: 0.0,
            fuel: None,
        }
    }
    fn pref() -> TeamPreference {
        TeamPreference::from_uniforms(0.5, 0.5, 0, 1)
    }
    #[test]
    fn deadline_changes_compound() {
        let d = decide(rules(), pref(), own(), PublicReading::default(), 40.0);
        assert!(d.call);
        assert_ne!(d.compound, 7);
        assert_eq!(d.reason, Reason::Deadline);
    }
    #[test]
    fn weather_and_road_keep_single() {
        for class in [RaceClass::Gt3, RaceClass::Formula, RaceClass::Road] {
            let r = Rules {
                class,
                rain: true,
                ..rules()
            };
            assert_eq!(
                choose_start(r, pref(), 40.0),
                if class == RaceClass::Road { 3 } else { 2 }
            );
        }
    }
    #[test]
    fn no_forced_extra_stop_when_loss_is_large() {
        let d = decide(
            Rules {
                race_laps: 30,
                last: Some(19),
                first: Some(11),
                ..rules()
            },
            pref(),
            OwnReading {
                lap: 17,
                stops: 1,
                used_mask: bit(6) | bit(7),
                wear: 0.05,
                wear_scale: 2.597,
                ..own()
            },
            PublicReading::default(),
            100.0,
        );
        assert!(!d.call);
    }
    #[test]
    fn pace_needs_both_gaps_for_save() {
        let o = OwnReading {
            hot: true,
            lap: 5,
            ..own()
        };
        assert_eq!(
            pace_mode(
                o,
                PublicReading {
                    front_gap_s: Some(4.0),
                    rear_gap_s: None,
                    ..PublicReading::default()
                },
                rules(),
                false,
                false,
                false
            ),
            PaceMode::Normal
        );
        assert_eq!(
            pace_mode(
                o,
                PublicReading {
                    front_gap_s: Some(4.0),
                    rear_gap_s: Some(4.0),
                    ..PublicReading::default()
                },
                rules(),
                false,
                false,
                false
            ),
            PaceMode::Save
        );
        assert_eq!(
            pace_mode(
                o,
                PublicReading {
                    front_gap_s: Some(0.5),
                    rear_gap_s: Some(4.0),
                    ..PublicReading::default()
                },
                rules(),
                false,
                false,
                false
            ),
            PaceMode::Push
        );
        assert_eq!(
            pace_mode(o, PublicReading::default(), rules(), true, false, true),
            PaceMode::Normal
        );
    }
    #[test]
    fn fixed_trial_is_medium_only_at_window_middle() {
        let r = Rules {
            fixed_trial: true,
            ..rules()
        };
        assert_eq!(choose_start(r, pref(), 40.0), 7);
        let d = decide(
            r,
            pref(),
            OwnReading { lap: 7, ..own() },
            PublicReading::default(),
            40.0,
        );
        assert!(d.call);
        assert_eq!(d.compound, 7);
    }
    #[test]
    fn refuel_limit_refuses_unreachable_optional_plan() {
        let o = OwnReading {
            lap: 12,
            stops: 1,
            wear: 0.1,
            used_mask: bit(6) | bit(7),
            fuel: Some(FuelBudget {
                fuel_kg: 0.0,
                burn_kg_per_lap: 2.0,
                fuel_laps_remaining: 19.0,
                allow_refuel: true,
                tank_kg: 110.0,
                refuel_rate_s_per_kg: 0.3,
                sec_per_kg_per_lap: 0.02,
            }),
            ..own()
        };
        let d = decide(
            Rules {
                race_laps: 30,
                first: Some(11),
                last: Some(19),
                ..rules()
            },
            pref(),
            o,
            PublicReading::default(),
            39.0,
        );
        assert!(!d.call);
        assert_eq!(d.reason, Reason::NoFeasiblePlan);
    }
    #[test]
    fn no_stop_when_window_absent() {
        let d = decide(
            Rules {
                first: None,
                last: None,
                mandatory: false,
                ..rules()
            },
            pref(),
            own(),
            PublicReading::default(),
            40.0,
        );
        assert!(!d.call);
    }
}
