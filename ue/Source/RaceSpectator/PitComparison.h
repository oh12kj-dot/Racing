#pragma once
#include "SimRecording.h"

// A featured pair is selected at actual pit entry. All inputs are published
// frames at or behind playhead; neither report timing nor commentary uses the
// worker's lookahead. Sign convention: positive means A is ahead of B.
class FPitComparison
{
public:
    enum class EStage : uint8 { Off, Entry, Rejoin, Result };
    struct FView
    {
        EStage Stage=EStage::Off;
        int32 A=INDEX_NONE,B=INDEX_NONE;
        bool bBefore=false;
        double Before=0., Rejoin=0., After=0.;
        int64 Id=0;
    };
    FView Update(const FSimRecording& Rec,int64 Now,double Length);
    void Reset();
private:
    void Step(const FSimRecording& Rec,int64 I,double L);
    struct FStory
    {
        int32 A=INDEX_NONE, B=INDEX_NONE;
        int64 Entry=-1, Rejoin=-1, Result=-1;
        bool bBefore=false,bRivalEntered=false,bRivalRejoined=false;
        double Before=0.,RejoinMetres=0.,Line=-1.;
        double CrossA=-1.,CrossB=-1.;
    } Story;
    int64 Next=6;
};
