from pathlib import Path
def edit(file,pairs):
 p=Path(file);s=p.read_bytes()
 b=lambda x:x.replace('\n','\r\n').encode() if b'\r\n' in s else x.encode()
 for a,c in pairs:
  assert b(a) in s,(file,a)
  s=s.replace(b(a),b(c),1)
 p.write_bytes(s)
edit('crates/sim-race/src/state.rs',[
('''    pub fn update(&mut self, sim_tick: u64, cars: &[CarSnapshot]) {''','''    pub fn update(&mut self, sim_tick: u64, cars: &[CarSnapshot]) {'''),
('''        if cars.iter().any(|c| c.laps >= self.cfg.total_laps) {''','''        if cars.iter().any(|c| c.laps >= self.cfg.total_laps) {'''),
('''            let _ = self.try_transition(RaceState::Finished);
        }
    }
}''','''            let _ = self.try_transition(RaceState::Finished);
        }
    }

    /// Continue the ordinary progress timer after the winner takes the flag, for unfinished
    /// obstructions confirmed by the caller. Only checked obstructions can be retired;
    /// this never retires followers merely for standing in a queue or changes race state.
    pub fn retire_confirmed_post_finish_stalls(&mut self, cars: &[CarSnapshot], obstructing: &[bool]) {
        if self.state != RaceState::Finished {
            return;
        }
        let tick = self.current_sim_tick;
        for (i, car) in cars.iter().enumerate() {
            if self.retired.get(i).copied().unwrap_or(true) || car.laps >= self.cfg.total_laps {
                continue;
            }
            if (car.s - self.last_progress_s[i]).abs() >= self.cfg.retire_stall_ds {
                self.last_progress_s[i] = car.s;
                self.last_progress_tick[i] = tick;
            } else if obstructing.get(i).copied().unwrap_or(false)
                && tick.saturating_sub(self.last_progress_tick[i]) >= self.cfg.retire_stall_ticks
            {
                self.retired[i] = true;
            }
        }
    }
}''')])
edit('crates/sim-session/src/lib.rs',[
('use sim_math::Rng;','use sim_math::{Rng, Vec3};'),
('''    incident_flags: bool,
}

impl RaceSession''','''    incident_flags: bool,
    clear_post_finish_blockers: bool,
}

impl RaceSession'''),
('''            incident_flags: config.incident_flags,''','''            incident_flags: config.incident_flags,
            clear_post_finish_blockers: config.spectator_gt3 && config.incident_flags,'''),
('''        self.rc.update(tick, &snapshots);
        if self.green_tick.is_none()''','''        self.rc.update(tick, &snapshots);
        if self.clear_post_finish_blockers && self.rc.state() == RaceState::Finished {
            let blockers = self.post_finish_blockers();
            self.rc.retire_confirmed_post_finish_stalls(&snapshots, &blockers);
        }
        if self.green_tick.is_none()'''),
('''    /// Records the cars whose engagement decision has just become `pass_completed`''','''    /// A stopped, broadside, powered car with no nearby lead may be the source of an
    /// unfinished queue. Straight, brake-held or obstructed followers are not candidates.
    fn post_finish_blockers(&self) -> [bool; CARS] {
        let track = self.world.track();
        let cars = self.world.vehicles();
        let pedals = self.world.last_tick_inputs();
        std::array::from_fn(|i| {
            let (Some(car), Some(input)) = (cars.get(i), pedals.get(i)) else {
                return false;
            };
            if self.rc.is_retired(i) || self.pit.holds_call(i) || input.brake > 0.05 || input.throttle < 0.25 {
                return false;
            }
            let state = car.vehicle.state();
            if state.velocity.xz().length() > 0.6 {
                return false;
            }
            let frame = track.frame_at(car.coord.s);
            if car.coord.t <= -frame.width_right + 1.0 || car.coord.t >= frame.width_left - 1.0 {
                return false;
            }
            let Some(fwd) = (state.orientation * Vec3::X).xz().try_normalize() else { return false; };
            let Some(tangent) = frame.tangent.xz().try_normalize() else { return false; };
            // A straight or reversed car may merely be holding its place in traffic.
            if fwd.dot(tangent).abs() > 0.60 {
                return false;
            }
            !cars.iter().enumerate().any(|(j, lead)| {
                if j == i || self.pit.holds_call(j) {
                    return false;
                }
                let ds = track.signed_delta_s(car.coord.s, lead.coord.s);
                ds > 0.25 && ds <= 12.0 && (car.coord.t - lead.coord.t).abs() < 2.6
            })
        })
    }

    /// Records the cars whose engagement decision has just become `pass_completed`''')])
