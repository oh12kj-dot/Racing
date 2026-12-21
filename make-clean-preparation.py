from pathlib import Path
import subprocess
p=Path(__file__).parent
q=p.parent/'green-preparation-clean-20261212'
def read(rel): return (p/rel).read_text(encoding='utf-8')
def write(rel, value): (q/rel).write_text(value,encoding='utf-8',newline='\n')
def stock(rel):return subprocess.check_output(['git','show',f'HEAD:{rel}'],cwd=q).decode('utf-8')
dr='crates/sim-driver/src/'
s=read(dr+'driver.rs')
a=s.index('        if obs.sim_tick % 12 == 0 && (4.0..=24.0).contains(&v_p)')
b=s.index('        let speed_cap = green_prep.',a)
s=s[:a]+s[b:]
s=s.replace('crate::green_preparation::GreenPreparation::default()','crate::green_preparation::GreenPreparation::new()')
write(dr+'driver.rs',s)
s=stock(dr+'decision.rs')
needle='fn evaluate_lateral_target('
a=s.index(needle)
s=s[:a]+'''pub(crate) fn green_preparation_hazard_near(view: &TrafficView, speed: f64, ctx: &HazardContext<'_>) -> bool {
    hazard::in_hazard_zone(view, speed, ctx) || hazard::in_yellow_zone(view, ctx)
}

'''+s[a:]
write(dr+'decision.rs',s)
s=stock(dr+'lib.rs')
a=s.index('mod engagement;')+len('mod engagement;')
s=s[:a]+'\nmod green_preparation;'+s[a:]
write(dr+'lib.rs',s)
s=read(dr+'green_preparation.rs').replace('green_relative_hazard_near','green_preparation_hazard_near')
s=s.replace('impl GreenPreparation {','''impl GreenPreparation {
 pub fn new() -> Self {
  static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
  let enabled=*ENABLED.get_or_init(||std::env::var("RACING_EXPERIMENTAL_GREEN_PREP").ok().as_deref()==Some("1"));
  Self {enabled,..Self::default()}
 }
''')
s=s.replace('self.active=Some(a); self.status=(true,false,false);','''self.active=Some(a); self.status=(true,false,false);
   if std::env::var_os("RACING_PREP_TRACE").is_some() {
    eprintln!("GREEN_PREP_ADMIT {tick} {} {} {s:.2} {gap:.2} {v:.2} {:.2}",view.snapshot().ego_id(),lead.id,lead.s_dot);
   }''')
write(dr+'green_preparation.rs',s)
for rel in ['crates/sim-core/src/world.rs','crates/sim-core/tests/green_preparation_fixture.rs']:
 write(rel,read(rel))
