from pathlib import Path
p=Path('ue/Source/RaceSpectator/RaceAudio.cpp');s=p.read_text(encoding='utf-8')
a='        const float G=C==Cabin ? .87f : TrackEngineGain(Range)*Direction*(Cabin>=0?.29f:1.f);'
b='''        // Broadcast cameras retain near passes as recorded, but give the
        // approaching pack a little more weight before it reaches the camera.
        // This branch is independent of K/commentary and never touches the cabin.
        const float LiveLift=bBroadcast && Cabin<0
            ? 1.f+.43f*Ease(18.f,95.f,Range)*(1.f-.60f*Ease(325.f,620.f,Range)) : 1.f;
        const float G=C==Cabin ? .87f : TrackEngineGain(Range)*LiveLift*Direction*(Cabin>=0?.29f:1.f);'''
assert s.count(a)==1;s=s.replace(a,b)
p.write_text(s,encoding='utf-8',newline='\n')

