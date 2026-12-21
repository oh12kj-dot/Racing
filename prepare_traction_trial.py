"""Opt-in field experiment; do not apply unless the warm crawl fixture warrants it."""
from pathlib import Path
p=Path('crates/sim-driver/src/rejoin.rs')
s=p.read_text(encoding='utf8')
def patch(a,b):
 global s
 assert s.count(a)==1,(a,s.count(a))
 s=s.replace(a,b)
patch('    pub throttle_cap: f64,\n    /// Crossing back','    pub throttle_cap: f64,\n    /// Applied throttle while powered crawl is active.\n    pub crawl_power: f64,\n    /// Crossing back')
patch('    crawl_ticks: u32,\n    /// Position at the start','    crawl_ticks: u32,\n    /// Consecutive slow and low-slip powered-crawl ticks.\n    crawl_still_ticks: u32,\n    /// One bounded launch aid within a recovery episode; zero when not attempted.\n    crawl_aid_ticks: u32,\n    /// Position at the start')
patch('            self.crawl_ticks = 0;\n            self.crawls = 0;', '            self.crawl_ticks = 0;\n            self.crawl_still_ticks = 0;\n            self.crawl_aid_ticks = 0;\n            self.crawls = 0;')
patch('        let mut overlap = false;\n        for c in cars {', '        let mut overlap = false;\n        let mut nearby = false;\n        for c in cars {\n            nearby |= c.ds.abs() < 25.0 && (c.t - p.t).abs() < 8.0;')
patch('                throttle_cap: 0.0,\n                blocked: false,','                throttle_cap: 0.0,\n                crawl_power: GRAVEL_CRAWL_THROTTLE,\n                blocked: false,')
patch('        Some(RejoinCommand {\n            drive,','''        // Unlike a permanent throttle increase, this only addresses an observed
        // low-slip standstill in Crawl, not a moving or spinning car. Leave all
        // normal running, track occupancy, and traffic decisions unchanged.
        static CRAWL_TRIAL: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let trial = *CRAWL_TRIAL.get_or_init(||
            std::env::var("RACING_RECOVERY_TRIAL").as_deref() == Ok("traction"));
        let mut crawl_power = GRAVEL_CRAWL_THROTTLE;
        if trial && i.track.name()=="Aoyama Ring" && drive==Drive::Crawl {
            if d_in > 0.8 && !blocked && !nearby {
                if self.crawl_aid_ticks==0 {
                    self.crawl_still_ticks=if p.speed.abs()<0.15 && i.rear_slip.abs()<0.24 {
                        self.crawl_still_ticks.saturating_add(1)
                    } else { 0 };
                    if self.crawl_still_ticks>=180 {
                        self.crawl_aid_ticks=1;
                        eprintln!("crawl aid tick={} s={:.2} t={:.2} slip={:.3}",i.tick,p.s,p.t,i.rear_slip);
                    }
                }
                if (1..=1620).contains(&self.crawl_aid_ticks) {
                    let t=(self.crawl_aid_ticks-1) as f64/60.;
                    let raise=(t*0.0667).min(0.18);
                    let suppress=(p.speed.abs()/2.2).max(i.rear_slip.abs()/0.30).clamp(0.,1.);
                    crawl_power=GRAVEL_CRAWL_THROTTLE+raise*(1.-suppress);
                    self.crawl_aid_ticks+=1;
                }
            } else {
                self.crawl_still_ticks=0;
                // Stop immediately if the space ever becomes occupied.
                if self.crawl_aid_ticks>0 { self.crawl_aid_ticks=1621; }
            }
        } else {
            self.crawl_still_ticks=0;
            if self.crawl_aid_ticks>0 { self.crawl_aid_ticks=1621; }
        }
        Some(RejoinCommand {
            drive,''')
patch('            throttle_cap: self.throttle_cap,\n            blocked,','            throttle_cap: self.throttle_cap,\n            crawl_power,\n            blocked,')
patch('            throttle_cap: 0.0,\n            blocked: false,','            throttle_cap: 0.0,\n            crawl_power: GRAVEL_CRAWL_THROTTLE,\n            blocked: false,')
p.write_text(s,encoding='utf8')
p=Path('crates/sim-driver/src/driver.rs')
s=p.read_text(encoding='utf8')
patch('input.throttle = crate::rejoin::GRAVEL_CRAWL_THROTTLE;','input.throttle = c.crawl_power;')
p.write_text(s,encoding='utf8')
