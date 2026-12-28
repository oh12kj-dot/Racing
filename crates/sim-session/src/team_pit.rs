use super::{CARS, TICKS_PER_S};
use sim_core::{PitLaneDef, VehicleId, World};
use sim_race::{PitCarInput, PitControl, PitState};

/// A public timing sample plus physical pit-road visibility; no stop plan,
/// box instruction, garage state, tyre state or future calls from rivals.
#[derive(Clone, Copy)]
struct PublicTiming {
    s: f64,
    t: f64,
    speed: f64,
    lap_s: f64,
    on_pit_road: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Reason {
    CleanRejoin,
    TyreBenefit,
    EscapeTraffic,
    Wait,
    Deadline,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Decision {
    pub lap: u32,
    pub reason: Reason,
    #[cfg(test)]
    pub now_cost: f64,
    #[cfg(test)]
    pub wait_cost: f64,
}

#[derive(Clone, Copy)]
struct Outlook {
    lap: u32,
    first: u32,
    last: u32,
    hot: f64,
    wear: f64,
    pace_loss: f64,
    follow_loss: f64,
    now_traffic: f64,
    next_traffic: f64,
    visible_lane: f64,
    wet: bool,
    short_service: bool,
}

fn decide(o: Outlook) -> Decision {
    // Seconds-equivalent comparisons, not a tyre model or artificial time bonus.
    // Delaying buys a younger final stint. Earlier stops need a concrete offset
    // from tyre loss, a current train, or a better merge window.
    let tyre_benefit =
        (o.wear * 42.0).min(3.0) + (o.hot * 0.095).min(1.4) + (0.32 * o.pace_loss).min(1.4);
    let long_stint = if o.lap == o.first { 0.52 } else { 0.04 };
    // Both alternatives include a cold out-lap. Its common cost cancels.
    // The differential is having to merge/defend on those tyres in traffic.
    let now_traffic = o.now_traffic + o.visible_lane;
    let (now_cost, wait_cost, confidence_margin) = if o.short_service || o.wet {
        // Do not transfer the dry GT3 calibration to short service or low grip.
        // These cases retain the earlier, more conservative confidence
        // allowance for a cold out-lap/rejoin forecast.
        let cold_margin = if o.wet { 0.36 } else { 0.62 };
        (
            now_traffic + cold_margin + long_stint,
            o.next_traffic + tyre_benefit + o.follow_loss,
            0.28,
        )
    } else {
        let cold_traffic = 0.20;
        // At the first decision a small apparent advantage is not worth acting
        // on a full-lap extrapolation. At lap 4 delaying consumes the final
        // discretionary chance to choose a gap, so take a smaller margin.
        let confidence_margin = if o.lap == o.first { 0.42 } else { 0.20 };
        (
            (1.0 + cold_traffic) * o.now_traffic + o.visible_lane + long_stint,
            (1.0 + cold_traffic) * o.next_traffic + tyre_benefit + o.follow_loss,
            confidence_margin,
        )
    };
    let reason = if o.lap == o.last {
        Reason::Deadline
    } else if now_cost + confidence_margin >= wait_cost {
        Reason::Wait
    } else if o.follow_loss > tyre_benefit.max(o.next_traffic - now_traffic) {
        Reason::EscapeTraffic
    } else if tyre_benefit >= (o.next_traffic - now_traffic).max(0.0) {
        Reason::TyreBenefit
    } else {
        Reason::CleanRejoin
    };
    Decision {
        lap: o.lap,
        reason,
        #[cfg(test)]
        now_cost,
        #[cfg(test)]
        wait_cost,
    }
}

/// The race a stop is planned for. [`Stint::product`] leaves every number of the 8-lap race as it was.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stint {
    /// How many times faster than usual the tyres wear (contract 4b).
    pub wear_scale: [f64; CARS],
    /// 8 over the race length, where the wear is scaled: `decide` was tuned on 8 laps.
    pub lap_scale: f64,
    /// Every car's own last lap for the stop (its fuel may end before the window).
    pub last: [u32; CARS],
    /// The stop is optional: racing laps, and seconds a lap lost by a tyre with wear 1.
    pub optional: Option<(u32, f64)>,
}

impl Stint {
    pub fn product(last: u32) -> Self {
        Stint {
            wear_scale: [1.0; CARS],
            lap_scale: 1.0,
            last: [last; CARS],
            optional: None,
        }
    }
}

#[derive(Clone, Copy)]
struct OptionalStop {
    lap: u32,
    first: u32,
    laps: u32,
    k_wear: f64,
    wear: f64,
    pace_loss: f64,
    /// Time the stop costs against staying on the track [s].
    loss: f64,
    cautious: bool,
}

/// An optional stop is worth it when the pace the tyres have lost, over the laps that remain after
/// this one, is more than the stop costs.
fn worth_a_stop(o: OptionalStop) -> bool {
    let per_lap = o.pace_loss.max(o.k_wear * o.wear);
    let gain = per_lap * f64::from(o.laps.saturating_sub(o.lap));
    let margin = if o.cautious {
        0.28
    } else if o.lap == o.first {
        0.42
    } else {
        0.20
    };
    gain > o.loss + margin
}

/// Per-entrant planning state. Decisions do not read each other, and can
/// coincide when the public information and own constraints justify it.
#[cfg_attr(feature = "snapshot-tools", derive(Clone))]
pub(crate) struct TeamPit {
    def: PitLaneDef,
    first: u32,
    min_stop: f64,
    wet: bool,
    tyre_optimum: f64,
    defer_on_recovery: bool,
    stint: Stint,
    /// The cars it plans for: one class. The others are traffic.
    cars: std::ops::Range<usize>,
    pub decisions: [Option<Decision>; CARS],
}

impl TeamPit {
    pub fn new(
        def: PitLaneDef,
        first: u32,
        last: u32,
        min_stop: f64,
        wet: bool,
        tyre_optimum: f64,
        defer_on_recovery: bool,
    ) -> Self {
        Self {
            def,
            first,
            min_stop,
            wet,
            tyre_optimum,
            defer_on_recovery,
            stint: Stint::product(last),
            cars: 0..CARS,
            decisions: [None; CARS],
        }
    }

    /// Plans for a race that is not the product's 8 laps.
    pub fn set_stint(&mut self, stint: Stint) {
        self.stint = stint;
    }

    /// Plans for the cars of one class only.
    pub fn set_cars(&mut self, cars: std::ops::Range<usize>) {
        self.cars = cars;
    }

    pub fn update(
        &mut self,
        ctl: &mut PitControl,
        world: &World,
        cars: &[PitCarInput],
        cross: &[Vec<u64>],
    ) {
        let eligible = |i: usize, c: &PitCarInput| {
            !c.retired
                && self.cars.contains(&i)
                && c.services_done == 0
                && (self.first..=self.stint.last[i]).contains(&c.laps)
                && self.decisions[i].is_none_or(|d| d.lap != c.laps)
                && ctl.state(i) == PitState::Out
                && ctl.at_call_gate(c.s)
                // Avoid giving an optional call to a car that needs all local recovery feedback.
                // Reconsider later at this gate; this does not defer the final mandatory call.
                && (!self.defer_on_recovery
                    || (c.laps == self.stint.last[i] && self.stint.optional.is_none())
                    || !world.driver(VehicleId(i)).is_some_and(|d| d.rejoin_status().0))
        };
        let eligible: [bool; CARS] =
            std::array::from_fn(|i| cars.get(i).is_some_and(|c| eligible(i, c)));
        if !eligible.into_iter().any(|x| x) {
            return;
        }

        let length = world.track().length();
        let default_pace = length / if self.wet { 33.0 } else { 42.0 };
        let public: [Option<PublicTiming>; CARS] = std::array::from_fn(|i| {
            let c = cars.get(i)?;
            (!c.retired).then(|| PublicTiming {
                s: c.s,
                t: c.t,
                speed: c.speed,
                lap_s: lap_pace(&cross[i], default_pace).0,
                on_pit_road: self.def.contains(c.s, c.t, length)
                    && (c.t - self.def.lane_t).abs() <= self.def.lane_half_width + 1.0,
            })
        });
        for (i, c) in cars.iter().enumerate().filter(|(i, _)| eligible[*i]) {
            let Some(own) = public[i] else {
                continue;
            };
            let recent = lap_pace(&cross[i], default_pace).1;
            let id = VehicleId(i);
            let temp = world.dash(id).map_or(self.tyre_optimum, |d| {
                d.tyre_temp_c.into_iter().fold(f64::NEG_INFINITY, f64::max)
            });
            // Only own tyre condition is supplied by telemetry.
            let wear = world.vehicles()[i]
                .vehicle
                .state()
                .consumables
                .map_or(0.0, |r| r.tyres.iter().map(|t| t.wear).fold(0.0, f64::max));
            let projected_pit_s = (self.def.entry_start_s - c.s).rem_euclid(length)
                / own.speed.clamp(20.0, 60.0)
                + (self.def.limit_start_s - self.def.entry_start_s).rem_euclid(length) / 24.0
                + (self.def.limit_end_s - self.def.limit_start_s).rem_euclid(length)
                    / self.def.cap_mps.max(5.0)
                + (self.def.exit_end_s - self.def.limit_end_s).rem_euclid(length) / 24.0
                + self.min_stop
                + 2.25;
            if let Some((laps, k_wear)) = self.stint.optional {
                let on_track = (self.def.exit_end_s - c.s).rem_euclid(length) / length * own.lap_s;
                let stop = worth_a_stop(OptionalStop {
                    lap: c.laps,
                    first: self.first,
                    laps,
                    k_wear,
                    wear,
                    pace_loss: (recent - own.lap_s).clamp(0.0, 4.0),
                    loss: projected_pit_s - on_track,
                    cautious: self.wet || self.min_stop < 6.0,
                });
                self.decisions[i] = Some(Decision {
                    lap: c.laps,
                    reason: if stop {
                        Reason::TyreBenefit
                    } else {
                        Reason::Wait
                    },
                    #[cfg(test)]
                    now_cost: 0.0,
                    #[cfg(test)]
                    wait_cost: 0.0,
                });
                if stop {
                    ctl.call_for_team_strategy(i, c.laps, c.s);
                }
                continue;
            }
            let mut now_traffic = 0.0;
            let mut next_traffic = 0.0;
            let mut lane: f64 = 0.0;
            let mut follow_loss: f64 = 0.0;
            for (j, other) in public.iter().enumerate() {
                let Some(other) = other else {
                    continue;
                };
                if j == i {
                    continue;
                }
                if !other.on_pit_road {
                    let ds = (other.s - c.s).rem_euclid(length);
                    if (4.0..65.0).contains(&ds) && (other.t - c.t).abs() < 3.0 {
                        // Same-line pace or closing, not an invisible intent.
                        let catching = (c.speed - other.speed - 0.7).max(0.0);
                        let pace_gap = (other.lap_s - own.lap_s).max(0.0);
                        follow_loss = follow_loss.max(
                            ((catching * 0.18 + pace_gap * 0.42) * (1.0 - ds / 65.0)).min(2.2),
                        );
                    }
                } else {
                    // Specific present occupancy, not a quota for cars due this lap.
                    let arrival_to_entry =
                        (self.def.entry_start_s - c.s).rem_euclid(length) / own.speed.max(22.0);
                    let remaining_lane = (self.def.limit_end_s - other.s).rem_euclid(length);
                    if remaining_lane < self.def.road_length(length)
                        && remaining_lane / self.def.cap_mps.max(5.0) > arrival_to_entry
                    {
                        lane += 0.32;
                    }
                }
                let time_to_exit =
                    (self.def.exit_end_s - other.s).rem_euclid(length) / length * other.lap_s;
                // Visible pit users are moving slower than main-line timing.
                let delay = if other.on_pit_road { 6.0 } else { 0.0 };
                now_traffic += traffic_cost(projected_pit_s - time_to_exit - delay, other.lap_s);
                // We cannot predict rival strategies a lap ahead. Discount the
                // estimated penalty to represent that uncertainty.
                next_traffic += 0.84
                    * traffic_cost(
                        projected_pit_s + own.lap_s - time_to_exit - delay,
                        other.lap_s,
                    );
            }
            let d = decide(Outlook {
                lap: c.laps,
                first: self.first,
                last: self.stint.last[i],
                hot: (temp - self.tyre_optimum - 3.0).max(0.0),
                wear: wear / self.stint.wear_scale[i] * self.stint.lap_scale,
                pace_loss: ((recent - own.lap_s) / self.stint.wear_scale[i]).clamp(0.0, 4.0),
                follow_loss,
                now_traffic: now_traffic.min(4.5),
                next_traffic: next_traffic.min(4.5),
                visible_lane: lane.min(2.0),
                wet: self.wet,
                short_service: self.min_stop < 6.0,
            });
            self.decisions[i] = Some(d);
            if d.reason != Reason::Wait {
                ctl.call_for_team_strategy(i, c.laps, c.s);
            }
        }
    }
}

fn lap_pace(cross: &[u64], nominal: f64) -> (f64, f64) {
    let timing = cross
        .windows(2)
        .map(|w| w[1].saturating_sub(w[0]) as f64 / TICKS_PER_S)
        .filter(|t| (nominal * 0.68..nominal * 1.55).contains(t));
    let best = timing.clone().reduce(f64::min).unwrap_or(nominal);
    let recent = timing.last().unwrap_or(best);
    (best, recent)
}

fn traffic_cost(arrival_difference: f64, period: f64) -> f64 {
    let delta = (arrival_difference + period * 0.5).rem_euclid(period) - period * 0.5;
    if delta >= 0.0 {
        1.30 * (1.0 - delta / 4.2).max(0.0)
    } else {
        0.75 * (1.0 + delta / 2.6).max(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn neutral() -> Outlook {
        Outlook {
            lap: 3,
            first: 3,
            last: 5,
            hot: 0.,
            wear: 0.,
            pace_loss: 0.,
            follow_loss: 0.,
            now_traffic: 0.,
            next_traffic: 0.,
            visible_lane: 0.,
            wet: false,
            short_service: false,
        }
    }

    #[test]
    fn independent_strategy_prices_traffic_and_own_tyres() {
        let base = neutral();
        assert_eq!(decide(base).reason, Reason::Wait);
        assert_eq!(
            decide(Outlook {
                follow_loss: 1.9,
                ..base
            })
            .reason,
            Reason::EscapeTraffic
        );
        assert_eq!(
            decide(Outlook { wear: 0.05, ..base }).reason,
            Reason::TyreBenefit
        );
        assert_eq!(
            decide(Outlook {
                next_traffic: 2.2,
                ..base
            })
            .reason,
            Reason::CleanRejoin
        );
        assert_eq!(
            decide(Outlook {
                now_traffic: 4.0,
                next_traffic: 2.2,
                ..base
            })
            .reason,
            Reason::Wait
        );
        assert_eq!(
            decide(Outlook {
                lap: 5,
                now_traffic: 4.0,
                ..base
            })
            .reason,
            Reason::Deadline
        );
    }

    #[test]
    fn short_parallel_service_keeps_the_verified_formula_margin() {
        let base = Outlook {
            wear: 0.025,
            ..neutral()
        };
        let short = Outlook {
            short_service: true,
            ..base
        };
        assert_eq!(decide(base).reason, Reason::TyreBenefit);
        assert_eq!(decide(short).reason, Reason::Wait);
        let final_chance = Outlook { lap: 5, ..short };
        assert_eq!(decide(final_chance).reason, Reason::Deadline);
    }

    /// Contract, chapter 4: the formula of the optional stop on its own.
    #[test]
    fn an_optional_stop_needs_more_gain_than_loss() {
        let base = OptionalStop {
            lap: 11,
            first: 11,
            laps: 30,
            k_wear: 3.0,
            wear: 0.0,
            pace_loss: 0.0,
            loss: 30.0,
            cautious: false,
        };
        assert!(!worth_a_stop(base), "fresh tyres never pay for a stop");
        assert!(worth_a_stop(OptionalStop { wear: 0.6, ..base }));
        assert!(worth_a_stop(OptionalStop {
            pace_loss: 1.7,
            ..base
        }));
        assert!(
            !worth_a_stop(OptionalStop {
                wear: 0.6,
                lap: 20,
                ..base
            }),
            "too late"
        );
        assert!(
            !worth_a_stop(OptionalStop {
                wear: 0.6,
                laps: 15,
                ..base
            }),
            "too short"
        );
        // 19 laps left: 30.42 s is needed on the first lap of the window.
        assert!(!worth_a_stop(OptionalStop {
            pace_loss: 30.4 / 19.0,
            ..base
        }));
        assert!(worth_a_stop(OptionalStop {
            pace_loss: 30.4 / 19.0,
            cautious: true,
            ..base
        }));
    }

    #[test]
    fn public_timing_rejoin_wrap_and_rejects_invalid_laps() {
        assert!((traffic_cost(90.3, 90.) - traffic_cost(0.3, 90.)).abs() < 1e-12);
        assert!(traffic_cost(0.7, 90.) > traffic_cost(10.0, 90.));
        assert_eq!(lap_pace(&[130, 6130, 11950, 19510], 100.), (97., 126.));
    }
}

#[cfg(feature = "snapshot-tools")]
mod checkpoint_schema;
