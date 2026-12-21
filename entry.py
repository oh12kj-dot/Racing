from pathlib import Path
p=Path("build/pit-path-joint-probe-1214/crates/sim-driver/src/driver.rs")
s=p.read_text(encoding="utf-8")
anchor="        // BlueFlag yielding state machine (B2-3)."
i=s.index(anchor)
s=s[:i]+"""        // A single-file pit-in queue needs a longitudinal safety constraint,
        // not the regular traffic decision to steer around the preceding car.
        let pit_entry_queue_cap = (self.pit.brisk_service && hazard_ctx.pit_queue && retire.is_none())
            .then(|| {
                let pit = obs.track.pit_lane()?;
                let until_limit = obs.track.signed_delta_s(s_p, pit.limit_start_s);
                if !(-4.0..=120.0).contains(&until_limit)
                    || !pit.contains(s_p, perceived.t, obs.track.length())
                    || (perceived.t-pit.lane_t).abs()>2.5
                {
                    return None;
                }
                view.relative_cars(obs.track).filter_map(|lead| {
                    if !(0.0..=38.0).contains(&lead.ds) || lead.ds==0.0 && lead.id>=obs.ego_id {
                        return None;
                    }
                    let s_lead=obs.track.wrap_s(s_p+lead.ds);
                    if !pit.contains(s_lead,lead.t,obs.track.length())
                        || (lead.t-pit.lane_t).abs()>2.5
                    {
                        return None;
                    }
                    let (hl,hw)=crate::decision::projected_half_extents(
                        lead.half_length,lead.half_width,lead.yaw_rel);
                    let lateral_margin=obs.ego_half_width+hw+0.35;
                    // Exclude cars departing sideways when they are not already
                    // in our tyre tracks. They do not form this queue.
                    if (lead.t-perceived.t).abs()>
                        lateral_margin && (lead.t+0.5*lead.t_dot-perceived.t).abs()>lateral_margin
                    {
                        return None;
                    }
                    let gap=lead.ds-obs.ego_half_length-hl;
                    let follow_v=lead.s_dot.max(0.0);
                    let closing=(v_p-follow_v).max(0.0);
                    let room=(gap-1.25-0.5*follow_v-(tau+0.25)*closing).max(0.0);
                    let safe=(follow_v*follow_v+5.0*room).sqrt();
                    Some(if gap<1.25 { (follow_v-1.0).max(0.0) } else { safe })
                }).reduce(f64::min)
            }).flatten();
"""+s[i:]
s=s.replace("(T::Queue, queue_cap),","(T::Queue, queue_cap),\n            (T::Queue, pit_entry_queue_cap),",1)
s=s.replace("            queue_cap,\n        ]","            queue_cap,\n            pit_entry_queue_cap,\n        ]",1)
p.write_text(s,encoding='utf-8')
