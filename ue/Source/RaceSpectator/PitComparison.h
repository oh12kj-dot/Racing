#pragma once
#include "RaceLineup.h"
#include "SimRecording.h"

// A featured pair is selected at actual pit entry. All inputs are published
// frames at or behind playhead; neither report timing nor commentary uses the
// worker's lookahead. Sign convention: positive means A is ahead of B.
class FPitComparison
{
public:
    enum class EStage : uint8 { Off, Entry, Rejoin, Result };
    enum class EUndercut : uint8 { None, Succeeded, Failed };
    struct FView
    {
        EStage Stage=EStage::Off;
        int32 A=INDEX_NONE,B=INDEX_NONE;
        bool bBefore=false;
        double Before=0., Rejoin=0., After=0.;
        double Apart=0.;  // laps between where the two entered the lane; about 0 when they came in together
        double Both=0.;   // metres A was ahead of B when the second of the two came back out
        int64 Id=0;
        EUndercut Undercut=EUndercut::None;
        bool bStrategy=false; // ON comparisons are measured after both cars return +2 laps
    };
    FView Update(const FSimRecording& Rec,int64 Now,double Length,TConstArrayView<SimPassEvent> Passes={},bool bPassesKnown=false);
    void Reset();
private:
    void Step(const FSimRecording& Rec,int64 I,double L);
    struct FStory
    {
        int32 A=INDEX_NONE, B=INDEX_NONE;
        int64 Entry=-1, Rejoin=-1, Result=-1, BeforeFrom=-1;
        bool bBefore=false,bRivalEntered=false,bRivalRejoined=false,bBoth=false;
        double Before=0.,RejoinMetres=0.,BothMetres=0.,EntryDist=0.,Apart=0.,Line=-1.;
        double CrossA=-1.,CrossB=-1.;
        bool bStrategy=false,bEarlierLap=false,bOriginallyTrailing=false;
        uint32 StopsA=0,StopsB=0,EntryLapA=0;
        EUndercut Outcome=EUndercut::None, VerifiedOutcome=EUndercut::None;
        bool bEvidenceChecked=false;
    } Story;
    int64 Next=6;
};
