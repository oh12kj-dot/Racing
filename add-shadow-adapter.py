from pathlib import Path
for root in (Path('.'),Path('../slow-weave-20261212')):
 q=root/'crates/sim-driver/src'
 if root!=Path('.'):
  (q/'path_reserve.rs').write_bytes((Path('crates/sim-driver/src')/'path_reserve.rs').read_bytes())
  base=(Path('crates/sim-driver/src/interaction.rs')).read_text(encoding='utf-8')
  i=base.index('    /// Read-only causal comparison:')
  j=base.index('    /// Bumper gap to ',i)
  p=q/'interaction.rs';s=p.read_text(encoding='utf-8');k=s.index('    /// Bumper gap to ')
  if 'fn reserve_shadow(' not in s:p.write_text(s[:k]+base[i:j]+s[k:],encoding='utf-8')
  p=q/'lib.rs';s=p.read_text(encoding='utf-8');i=s.index('mod interaction;')
  if 'mod path_reserve;' not in s:p.write_text(s[:i]+'#[allow(dead_code)]\nmod path_reserve;\n'+s[i:],encoding='utf-8')
 p=q/'driver.rs';s=p.read_text(encoding='utf-8')
 a='''            assess_with_fix(
                without_waived(view.relative_cars(obs.track), own_waiver)'''
 assert s.count(a)==1
 b='''            static PATH_SHADOW: std::sync::OnceLock<Option<(u32,u32,u64,u64)>>=std::sync::OnceLock::new();
            let pair_shadow=PATH_SHADOW.get_or_init(|| {
                let raw=std::env::var("RACING_PATH_SHADOW").ok()?;
                let mut v=raw.split(',');
                Some((v.next()?.parse().ok()?,v.next()?.parse().ok()?,
                    v.next()?.parse().ok()?,v.next()?.parse().ok()?))
            });
            if let Some((ego,peer,start,end))=*pair_shadow {
                if obs.ego_id+1==ego && (start..=end).contains(&obs.sim_tick) && obs.sim_tick%3==0 {
                    if let Some(c)=view.car(peer.saturating_sub(1),obs.track) {
                        let line_t=|s|obs.trajectory.t_at(s);
                        let ctx=PathCtx {track:obs.track,ego_s:perceived.s,ego_t:perceived.t,ego_speed:v_p,
                            ego_half_length:obs.ego_half_length,ego_half_width:obs.ego_half_width,
                            planned_t:&planned_t,line_t:&line_t,transition_len:&transition_len,release_predicted};
                        let (in_path,overlap)=ctx.relation(&c);
                        let pred=ctx.reserve_shadow(&c,obs.speed_profile,psi_p,
                            self.last_input.brake*a_brake,pred_ctx.model.decel(c.id),
                            a_brake,tau,view.is_complete());
                        eprintln!("PATH_SHADOW {} {} {} s={:.3} ds={:.3} old={} overlap={} assessment={:?} first={:?} reserve={:?} own_path={} peer_path=observed",
                            obs.sim_tick,ego,peer,perceived.s,c.ds,in_path,overlap,
                            pred.assessment,pred.first_risk_s,pred.smallest_reserve_m,
                            if committed_offset.is_some() {"selected"} else {"base"});
                    } else {
                        eprintln!("PATH_SHADOW {} {} {} assessment=Invalid reason=missing_peer",obs.sim_tick,ego,peer);
                    }
                }
            }
'''
 if 'static PATH_SHADOW:' not in s:p.write_text(s.replace(a,b+a),encoding='utf-8')
