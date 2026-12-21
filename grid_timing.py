from pathlib import Path
p=Path('ue/Source/RaceSpectator/RaceSpectatorGameMode.cpp')
s=p.read_text(encoding='utf-8')
a='''    UpdateBroadcastHud(M,FrameIdx,F,bFinal);
	int32 Row = 0;'''
b='''    UpdateBroadcastHud(M,FrameIdx,F,bFinal);
    const bool bTimingAvailable = F.GreenTick != TNumericLimits<uint64>::Max()
        && F.SimTick >= F.GreenTick && F.SimTick - F.GreenTick >= SimFrameHz * 3 / 2;
	int32 Row = 0;'''
assert a in s;s=s.replace(a,b)
a='''			R.Gap = I == 0 ? FString(TEXT("LEADER")) : bOut ? FString()
				: GapText(TimeBehind(FrameIdx, F.Classification[0], *S), Leader ? LapsDown(*Leader, *S) : 0);
			R.Interval = I == 0 || bOut ? FString()'''
b='''			R.Gap = !bTimingAvailable || bOut ? FString() : I == 0 ? FString(TEXT("LEADER"))
				: GapText(TimeBehind(FrameIdx, F.Classification[0], *S), Leader ? LapsDown(*Leader, *S) : 0);
			R.Interval = !bTimingAvailable || I == 0 || bOut ? FString()'''
assert a in s;s=s.replace(a,b)
p.write_text(s,encoding='utf-8')
