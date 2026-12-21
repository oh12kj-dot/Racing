from pathlib import Path
p=Path("build/pit-path-release-1214/crates/sim-race/src/pit.rs")
s=p.read_text(encoding="utf-8")
s=s.replace("    anticipate_fast_lane: bool,","    anticipate_fast_lane: bool,\n    motion_sample: Option<(u64, Vec<PitCarInput>)>,\n    prior_motion: Option<(u64, Vec<PitCarInput>)>,",1)
s=s.replace("            anticipate_fast_lane: false,","            anticipate_fast_lane: false,\n            motion_sample: None,\n            prior_motion: None,",1)
k="        let t_s = tick.saturating_sub(green) as f64 / self.rules.ticks_per_s;"
s=s.replace(k,k+"""
        if self.anticipate_fast_lane && running {
            // Fixed sampling window filters frame jitter. Decisions use the
            // complete previous snapshot, never the car-loop iteration order.
            let interval = (0.25 * self.rules.ticks_per_s).ceil() as u64;
            if self.motion_sample.as_ref().is_none_or(|(t, _)| tick.saturating_sub(*t) >= interval) {
                self.prior_motion = self.motion_sample.replace((tick, cars.to_vec()));
            }
        }
""",1)
a=s.index("            let moving = o.speed > STOPPED_MPS || rolling_soon;")
b=s.index("\n        })",a)
s=s[:a]+"""            if !self.anticipate_fast_lane {
                return !(in_band && (o.speed > STOPPED_MPS || rolling_soon)
                    && d >= -RELEASE_BEHIND_M && d <= RELEASE_AHEAD_M);
            }
            if !o.s.is_finite() || !o.t.is_finite() || !o.speed.is_finite() {
                return false;
            }
            // Reserve a recently released box even if its driver has not yet
            // moved. Older stationary cars remain non-blocking to avoid a
            // mutual hold, except for a physical obstruction in our bay.
            if rolling_soon {
                return !(in_band && (-32.0..=22.0).contains(&d));
            }
            if o.speed <= STOPPED_MPS {
                return !(d.abs() < 5.0 && (o.t - cars[i].t).abs() < 2.4);
            }
            let trend = self.prior_motion.as_ref().and_then(|(stamp, frame)| {
                let dt = tick.saturating_sub(*stamp) as f64 / self.rules.ticks_per_s;
                let previous = frame.get(j)?;
                (dt >= 0.2 && dt <= 0.8 && previous.t.is_finite()).then(|| (o.t-previous.t)/dt)
            });
            // Cars outside the pit road other than plausible approaches must
            // not block merely because they are moving on the main circuit.
            let bias = trend.unwrap_or(0.0).clamp(-2.0, 2.0);
            if o.t < self.def.lane_t - 3.4 && !(bias > 0.45 && o.t > self.def.lane_t-5.0) {
                return true;
            }
            if o.t > self.def.box_t + self.def.bay_half_width + 1.2 {
                return true;
            }
            let speed = o.speed.max(0.0);
            // Swept envelopes over each 0.15 s interval, expanded for body
            // length/width, acceleration error and launch/steering variation.
            // Preserve a tail gap while ego accelerates after reaching the lane.
            !(0..32).any(|k| {
                let t = k as f64 * 0.15;
                let end = t + 0.15;
                let ego_lo = (0.5 * 1.65 * (t-0.35).max(0.0).powi(2)).min(t*8.5);
                let ego_hi = (0.5 * 3.1 * end*end).min(end*12.0);
                let other_lo = d + (speed*t - 0.50*t*t).max(0.0);
                let other_hi = d + speed*end + (0.55*end*end).min(7.0);
                let longitudinal = other_hi + 5.8 >= ego_lo && other_lo - 5.8 <= ego_hi;
                let lane = self.def.lane_t;
                let bay = cars[i].t;
                let toward_lane = |clock:f64,duration:f64| bay+(lane-bay)*(clock/duration).clamp(0.0,1.0);
                let ego_t1 = toward_lane(end, 1.9);
                let ego_t2 = toward_lane((t-0.35).max(0.0), 3.7);
                let predicted = o.t + bias*(t+0.075).min(1.2);
                let uncertainty = if trend.is_some() { 0.45 + 0.27*end } else { 0.7 + 0.30*end };
                let lateral = predicted+uncertainty+2.15 >= ego_t1.min(ego_t2)
                    && predicted-uncertainty-2.15 <= ego_t1.max(ego_t2);
                longitudinal && lateral
            })
""".rstrip()+s[b:]
p.write_text(s,encoding="utf-8")
