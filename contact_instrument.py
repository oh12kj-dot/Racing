from pathlib import Path
def edit(file,pairs):
 p=Path(file);s=p.read_bytes()
 b=lambda x:x.replace('\n','\r\n').encode() if b'\r\n' in s else x.encode()
 for a,c in pairs:
  assert b(a) in s,(file,a)
  s=s.replace(b(a),b(c),1)
 p.write_bytes(s)
edit('crates/sim-core/src/contact.rs',[
('    let n = vehicles.len();','''    static SAMPLE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let sample = SAMPLE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let n = vehicles.len();'''),
('''        let force_on_j = normal * force_mag;''','''        eprintln!("CONTACT {} {} {} {:.5} {:.5} {:.5} {:.5} {:.3}", sample, i+1, j+1,
            vehicles[i].coord.s, vehicles[j].coord.s, depth, closing_speed, force_mag);
        let force_on_j = normal * force_mag;''')])
edit('crates/sim-session/src/lib.rs',[
('''        } else if self.spectator_gt3 && self.real_grid {
            world.set_tow_look(3);''','''        } else if self.spectator_gt3 && self.real_grid && std::env::var_os("RACING_TRIAL_CONTACT_STOCK").is_none() {
            world.set_tow_look(3);''')])
