from pathlib import Path
p=Path('crates/sim-driver/src/planner.rs')
s=p.read_text(encoding='utf-8')
s=s.replace('pub struct Planner {','pub struct Planner {\n    absolute_recovery_lane: bool,',1)
s=s.replace('''        self.owner=PathOwner::SideClearance;
        self.start_s0=None;''','''        self.owner=PathOwner::SideClearance;
        self.absolute_recovery_lane=true;''',1)
s=s.replace('''        if self.owner==PathOwner::SideClearance {
            if let Some(LateralPath::Lane(mut lp))=self.lateral {''','''        if self.absolute_recovery_lane {
            if let Some(LateralPath::Lane(mut lp))=self.lateral {''',1)
s=s.replace('''        if self.owner==PathOwner::SideClearance && matches!(self.lateral,Some(LateralPath::Lane(_))) {
            self.lateral=None;
            self.owner=PathOwner::Scenario;
        }''','''        if self.absolute_recovery_lane {
            self.absolute_recovery_lane=false;
            if matches!(self.lateral,Some(LateralPath::Lane(_))) {
                self.lateral=None;
                self.owner=PathOwner::Scenario;
            }
        }''',1)
s=s.replace('''                    self.lateral = if self.owner==PathOwner::SideClearance {
                        lp.merge.map''','''                    self.lateral = if self.absolute_recovery_lane {
                        lp.merge.map''',1)
s=s.replace('''                    self.owner = PathOwner::Scenario;
                } else if lp.merge.is_none() && self.owner==PathOwner::Scenario {''','''                    self.owner = PathOwner::Scenario;
                    self.absolute_recovery_lane=false;
                } else if lp.merge.is_none() && !self.absolute_recovery_lane {''',1)
p.write_text(s,encoding='utf-8',newline='\n')
