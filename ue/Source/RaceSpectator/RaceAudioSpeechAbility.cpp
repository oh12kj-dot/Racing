// A driver's strong or weak point in the commentary: at most four lines a race, each only when the record shows it
// (RaceAbilityTalk.h has the conditions). The line is the fixed sentence after the usual name callout.
#include "RaceAudio.h"
#include "RaceRoster.h"
#include "SimRecording.h"

using RaceAbilityTalk::ELine;

bool FRaceAudio::SayAbility(ELine Line,int64 Frame,int32 Car)
{
    static const ECall Cues[]={ECall::Count,ECall::CastAbilityRainStrong,ECall::CastAbilityRainWeak,ECall::CastAbilityStartStrong,
        ECall::CastAbilityStartWeak,ECall::CastAbilityPole,ECall::CastAbilityFrontThree,ECall::CastAbilityStint};
    const ECall Cue=Cues[int32(Line)];
    // Not straight after something else about the same driver (a backstory, a fact).
    if(WhoSaidAt.IsValidIndex(Car) && Frame-WhoSaidAt[Car]<45*SimFrameHz) return false;
    if(Line==ELine::None || !HasCue(Cue,BroadcastMask) || !PlayComposed(Cue,1,Frame,Car,FParts())) return false;
    RaceAbilityTalk::Take(AbilitySaid,Line,Car);
    if(WhoSaidAt.IsValidIndex(Car)) WhoSaidAt[Car]=Frame;
    if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
        VoiceTrace+=FString::Printf(TEXT("voice_ability tick=%lld car=%d line=%d total=%d\n"),Frame,Car+1,int32(Line),AbilitySaid.Lines);
    return true;
}

bool FRaceAudio::DispatchAbilityGrid(int64 Frame,const FSimFrame& Grid,int32 Shown,int64 Room)
{
    int32 Strong=-1, Weak=-1;
    if(Shown<0 || Shown>=FMath::Min(int32(Grid.CarCount),MaxCars) || !RaceRoster::Abilities(Shown,Strong,Weak)) return false;
    const int32 Position=int32(Grid.Status[Shown].position);
    ELine Line=RaceAbilityTalk::QualifyingLine(AbilitySaid,RaceRoster::Assignment().bQualified,Shown,Strong,Position);
    if(Line==ELine::None) Line=RaceAbilityTalk::RainLine(AbilitySaid,Wetness>.5f,Shown,Strong,Weak);
    // The name callout and the sentence have to end before the announcer or the start: six seconds hold both.
    return Line!=ELine::None && Room>=int64(Rate)*6 && SayAbility(Line,Frame,Shown);
}

void FRaceAudio::DispatchAbilityRace(int64 Frame,const FSimRecording& Rec,double SinceGreen)
{
    if(Speech!=ESpeech::Broadcast || AbilitySaid.Lines>=RaceAbilityTalk::MaxLines) return;
    const auto& B=Rec.Get(Frame);
    const int32 Cars=FMath::Min(int32(B.CarCount),MaxCars);
    const auto Running=[&B](int32 C){ return B.Status[C].run_state==SIM_RUN_RUNNING && B.Status[C].pit_phase==SIM_PIT_RACING; };

    // Past the first corner, while the start is still the news.
    if(!AbilitySaid.bStart && SinceGreen>=20*SimFrameHz && SinceGreen<=45*SimFrameHz)
        for(int32 C=0;C<Cars;++C)
        {
            int32 Strong=-1, Weak=-1;
            if(!Running(C) || !RaceRoster::Abilities(C,Strong,Weak)) continue;
            const ELine Line=RaceAbilityTalk::StartLine(AbilitySaid,C,Strong,Weak,int32(GridPos[C]),int32(B.Status[C].position));
            if(SayAbility(Line,Frame,C)) return;
        }

    // The long run, late in the race, for the car in the picture. The tyres are only recorded with race strategy on.
    const auto* Tyres=Rec.GetStrategyFrame(Frame);
    const int32 Car=OnAir.Car;
    int32 Strong=-1, Weak=-1;
    if(!Tyres || RacePhase!=EPhase::Closing || Car<0 || Car>=Cars || !Running(Car) || !RaceRoster::Abilities(Car,Strong,Weak)) return;
    int Laps[MaxCars], Compound[MaxCars];
    for(int32 C=0;C<Cars;++C)
    {
        Laps[C]=B.Status[C].run_state==SIM_RUN_RUNNING ? int32(Tyres->Cars[C].StintLaps) : -1;
        Compound[C]=int32(Tyres->Cars[C].Compound);
    }
    SayAbility(RaceAbilityTalk::StintLine(AbilitySaid,Car,Strong,Laps,Compound,Cars),Frame,Car);
}
