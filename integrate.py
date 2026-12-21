from pathlib import Path
p=Path('ue/Source/RaceSpectator/RaceSpectatorGameMode.cpp')
s=p.read_bytes()
old=b'const FVector Loc = FMath::Lerp(TA.GetLocation(), TB.GetLocation(), Alpha);'
assert s.count(old)==1
s=s.replace(old,b'const FVector Loc = FMath::Lerp(TA.GetLocation(), TB.GetLocation(), Alpha)+\n            FVector(0,0,PitCrew.BodyLiftCm(C));')
old=b'FMath::Lerp(HubA, HubB, Alpha),'
assert s.count(old)==1
s=s.replace(old,b'FMath::Lerp(HubA, HubB, Alpha)+FVector(0,0,PitCrew.HubLiftCm(C)),')
p.write_bytes(s)
