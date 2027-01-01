// Include in GT3Cockpit.cpp, diagnostic use only. Reconstruct from observed
// gear transition; no future frame, no state accumulated over prior rendering.
// Use shared cue for physical blade and calibrated finger, not original simultaneous legacy Pull.
struct FGT3AdjustedPaddleCue { int32 Side=-1; double Pull=0.,Approach=0.; bool bSupported=true; };
FGT3AdjustedPaddleCue GT3AdjustedPaddleCue(const FSimRecording& R,int64 Frame,double Alpha,int32 Car)
{
    using RaceCrewMotion::Ease;
    FGT3AdjustedPaddleCue Cue;
    int64 Event=INDEX_NONE;
    for(int64 I=Frame;I>0&&Frame-I<20;--I)
    {
        const auto& After=R.Get(I);
        const int32 From=R.Get(I-1).Gear[Car],To=After.Gear[Car];
        if(From==To)continue;
        if(After.SimTick<After.GreenTick||From<1||To<1||From>9||To>9)
        {if(Event==INDEX_NONE)return {};continue;}
        if(Event==INDEX_NONE)
        {
            const double Age=double(Frame-I)+Alpha;
            if(Age<0.||Age>=9.30)return {};
            Event=I; Cue.Side=To>From?1:0;
            Cue.Approach=Ease(0.,1.25,Age)*(1.-Ease(7.15,9.30,Age));
            Cue.Pull=Ease(1.25,3.10,Age)*(1.-Ease(3.65,7.15,Age));
        }
        else
        {
            // Unproven overlapping gear commands: no fabricated blended cue.
            // Caller must fail closed before calibrated rendering, not render a snapped finger.
            if(double(Event-I)<9.30)Cue.bSupported=false;
            break;
        }
    }
    return Cue;
}
