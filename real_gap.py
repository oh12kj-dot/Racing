from pathlib import Path
p=Path('ue/Source/RaceSpectator/RaceSpectatorGameMode.cpp'); s=p.read_text(encoding='utf-8')
a='''    const double Gap = !bPit && Metres >= 5.0
        && static_cast<double>(Frame) / SimFrameHz >= 8.0
        ? TimeBehind(Frame, Ahead->car, *Behind) : -1.0;'''
b='''    const auto* GridAhead = !bPit && Metres >= 5.0 ? FindStatus(Recording->Get(0), Ahead->car) : nullptr;
    // Exclude TimeBehind's legacy estimate when the leading car started past this point.
    const double Gap = GridAhead && !AtOrPast(*GridAhead, *Behind)
        ? TimeBehind(Frame, Ahead->car, *Behind) : -1.0;'''
assert a in s;s=s.replace(a,b)
p.write_text(s,encoding='utf-8')
