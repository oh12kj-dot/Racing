from pathlib import Path
p=Path('mc-wheel-occlusion/ue/Source/RaceSpectator/RoadDb11Mc20Skin.h')
s=p.read_text(encoding='utf8');old='            RollEdge(Q>=0.?Front:-Rear,Die,.066,Q,U,V);'; new='''            // The rocker uses a folded lower seam. A wheel opening is a cut
            // through that seam, not a turn of the exterior skin down inside
            // the wheel. Rounding U *before* ArchLift (|U|^12) can displace
            // the near painted edge below the spokes, in front of the liner.
            const double WheelD=FMath::Abs(FMath::Abs(Q)-Axle);
            const double ArchRadius=TireR(Q>=0.)+3.75;
            const double LowerReturn=Mc?.066*Ease((WheelD-ArchRadius)/7.):.066;
            RollEdge(Q>=0.?Front:-Rear,Die,LowerReturn,Q,U,V);'''
assert s.count(old)==1;p.write_text(s.replace(old,new),encoding='utf8')
