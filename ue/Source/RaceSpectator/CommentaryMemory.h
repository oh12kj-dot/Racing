#pragma once

// Commentary memory and topic choice (docs/commentary/design-contract.md, stage 1 and 2).
// Plain C++17 with no engine types, so tools/commentary_tests/ can build and test it with any compiler.
// Everything here is a pure function of its inputs: the same recording, seed and saved state give the same picks.

#include <cstdint>
#include <cstring>
#include <string>

namespace RaceCommentary
{
    // Weighted pick among candidates (stage 1, A). Candidates under Threshold are left out; when none is left the
    // broadcast stays quiet (-1). Otherwise a higher score is more likely, but the top one is not always taken.
    // Hash comes from SpeechHash(frame, salt, seed), so a replay from the same point picks the same topic.
    struct FCandidate { int32_t Id=0; double Score=0.; };

    inline int32_t PickWeighted(const FCandidate* Candidates,int32_t Count,uint64_t Hash,double Threshold)
    {
        double Sum=0.;
        for(int32_t I=0;I<Count;++I) if(Candidates[I].Score>=Threshold) Sum+=Candidates[I].Score;
        if(Sum<=0.) return -1;
        // 53 random bits from the hash, as a fraction of the total weight.
        const double R=double(Hash>>11)*(1./9007199254740992.)*Sum;
        double Acc=0.;
        int32_t Last=-1;
        for(int32_t I=0;I<Count;++I)
        {
            if(Candidates[I].Score<Threshold) continue;
            Acc+=Candidates[I].Score;
            Last=I;
            if(R<Acc) return I;
        }
        return Last;
    }

    // 0 right after a topic was used, rising linearly to 1 once Rest frames have passed (and 1 if never used).
    inline double Rested(int64_t Frame,int64_t LastFrame,int64_t Rest)
    {
        if(LastFrame<0 || Rest<=0) return 1.;
        const double T=double(Frame-LastFrame)/double(Rest);
        return T<=0. ? 0. : T>=1. ? 1. : T;
    }

    // Kinds of fact the broadcast remembers (stage 1, B). The key is the kind and the cars it is about.
    enum class EFact : uint8_t { PairGap=1, LeadGap=2, PairTalk=3, FastestHolder=4, Mover=5, StillToStop=6,
        CornerCompare=7, FresherTyres=8, SeriesRivals=9 };
    inline uint32_t FactKey(EFact Kind,int32_t CarA,int32_t CarB=-1)
    {
        // Pairs are unordered: the same battle is the same story whichever car is named first.
        const int32_t Lo=CarA<CarB ? CarA : CarB, Hi=CarA<CarB ? CarB : CarA;
        const int32_t A=CarB<0 ? CarA : Lo, B=CarB<0 ? -1 : Hi;
        return (uint32_t(Kind)<<16) | (uint32_t(uint8_t(A+1))<<8) | uint32_t(uint8_t(B+1));
    }

    // What was said about each fact, and when. A fact is news again only when its value has moved by MinChange, or
    // crossed one of the bands (0.5 s, 1.0 s for gaps), or after Refresh frames.
    struct FFactMemory
    {
        static constexpr int32_t Capacity=96;
        uint32_t Key[Capacity]={};
        double Value[Capacity]={};
        int64_t At[Capacity]={};
        int32_t Used=0;

        void Reset() { Used=0; }
        int32_t Find(uint32_t K) const { for(int32_t I=0;I<Used;++I) if(Key[I]==K) return I; return -1; }
        static int32_t GapBand(double Seconds) { return Seconds<.5 ? 0 : Seconds<1. ? 1 : Seconds<2. ? 2 : 3; }
        // How much this value is worth saying now: 1 for a new fact or a clear change, 0 for a repeat.
        double Novelty(uint32_t K,double V,int64_t Frame,double MinChange,int64_t Refresh,bool bBands) const
        {
            const int32_t I=Find(K);
            if(I<0) return 1.;
            const double D=V>Value[I] ? V-Value[I] : Value[I]-V;
            if(D>=MinChange) return 1.;
            if(bBands && GapBand(V)!=GapBand(Value[I])) return 1.;
            if(Refresh>0 && Frame-At[I]>=Refresh) return .6;
            return 0.;
        }
        // -1 when the value went down since it was said, +1 when it went up, 0 when unchanged or never said.
        int32_t Trend(uint32_t K,double V,double MinChange) const
        {
            const int32_t I=Find(K);
            if(I<0) return 0;
            return V<=Value[I]-MinChange ? -1 : V>=Value[I]+MinChange ? 1 : 0;
        }
        int64_t LastAt(uint32_t K) const { const int32_t I=Find(K); return I<0 ? -1 : At[I]; }
        void Note(uint32_t K,double V,int64_t Frame)
        {
            int32_t I=Find(K);
            if(I<0)
            {
                if(Used<Capacity) I=Used++;
                else
                {
                    // Full: forget the oldest fact.
                    I=0;
                    for(int32_t J=1;J<Used;++J) if(At[J]<At[I]) I=J;
                }
                Key[I]=K;
            }
            Value[I]=V; At[I]=Frame;
        }
    };

    // Lines heard in earlier races (stage 1, C): a count per cue and wording, saved once per race in the user's
    // settings as one hex digit per slot (counts stop at 15). Old counts fade: Age() halves them each new race.
    struct FHeardMemory
    {
        static constexpr int32_t MaxCues=256, Wordings=7;
        uint8_t Count[MaxCues][Wordings]={};

        void Reset() { std::memset(Count,0,sizeof(Count)); }
        uint8_t Get(int32_t Cue,int32_t Wording) const
        { return Cue>=0 && Cue<MaxCues && Wording>=0 && Wording<Wordings ? Count[Cue][Wording] : 0; }
        void Add(int32_t Cue,int32_t Wording)
        { if(Cue>=0 && Cue<MaxCues && Wording>=0 && Wording<Wordings && Count[Cue][Wording]<15) ++Count[Cue][Wording]; }
        void Age() { for(auto& Row:Count) for(auto& C:Row) C=uint8_t(C/2); }
        std::string Encode(int32_t Cues) const
        {
            static const char* Hex="0123456789abcdef";
            if(Cues>MaxCues) Cues=MaxCues;
            std::string Out;
            Out.reserve(size_t(Cues*Wordings));
            for(int32_t C=0;C<Cues;++C) for(int32_t W=0;W<Wordings;++W) Out.push_back(Hex[Count[C][W]&15]);
            return Out;
        }
        // Anything that is not a hex digit, or a string of another length, leaves the memory empty.
        bool Decode(const char* Text,int32_t Cues)
        {
            Reset();
            if(!Text || Cues<=0 || Cues>MaxCues || int32_t(std::strlen(Text))!=Cues*Wordings) return false;
            for(int32_t C=0;C<Cues;++C)
                for(int32_t W=0;W<Wordings;++W)
                {
                    const char Ch=Text[C*Wordings+W];
                    const int32_t V=Ch>='0' && Ch<='9' ? Ch-'0' : Ch>='a' && Ch<='f' ? Ch-'a'+10 : -1;
                    if(V<0) { Reset(); return false; }
                    Count[C][W]=uint8_t(V);
                }
            return true;
        }
    };

    // Storylines set up early and paid off later (stage 2, G). One story per car at most.
    enum class EStory : uint8_t { None=0, Mover=1, Grid=2 };
    struct FStoryLedger
    {
        static constexpr int32_t MaxCars=24;
        EStory Kind[MaxCars]={};
        int64_t SetupAt[MaxCars]={};
        int32_t SetupPosition[MaxCars]={};
        bool bPaid[MaxCars]={};
        void Reset() { for(int32_t C=0;C<MaxCars;++C) { Kind[C]=EStory::None; SetupAt[C]=-1; SetupPosition[C]=0; bPaid[C]=false; } }
        bool Has(int32_t Car) const { return Car>=0 && Car<MaxCars && Kind[Car]!=EStory::None; }
        int32_t Count() const { int32_t N=0; for(auto K:Kind) N+=K!=EStory::None; return N; }
        void Setup(int32_t Car,EStory K,int64_t Frame,int32_t Position)
        { if(Car>=0 && Car<MaxCars) { Kind[Car]=K; SetupAt[Car]=Frame; SetupPosition[Car]=Position; bPaid[Car]=false; } }
        // A payoff needs the setup in this race, a later frame, and a better position than at the setup.
        bool CanPay(int32_t Car,int64_t Frame,int32_t Position,int64_t MinGap) const
        {
            return Has(Car) && !bPaid[Car] && Frame-SetupAt[Car]>=MinGap && Position>0 && Position<SetupPosition[Car];
        }
        void Pay(int32_t Car) { if(Car>=0 && Car<MaxCars) bPaid[Car]=true; }
    };

    // How excited the commentary is about each pair of cars (design-contract-2.md 4): 0 calm, 1 plain, 2 hot. One step
    // at a time as the gap moves between two mentions; straight to 2 for a pass, two cars side by side or under 0.3 s.
    struct FIntensity
    {
        static constexpr int32_t MaxCars=24;
        enum EReason : int32_t { Same=0, Closer=1, Under=2, Event=3, Wider=4, Silent=5 };
        struct FStep { int32_t Tier=1, Reason=Same; bool bFloor=false; };
        int8_t Tier[MaxCars][MaxCars]={};
        double Gap[MaxCars][MaxCars]={};
        int64_t At[MaxCars][MaxCars]={};
        void Reset() { for(int32_t A=0;A<MaxCars;++A) for(int32_t B=0;B<MaxCars;++B) { Tier[A][B]=1; Gap[A][B]=-1.; At[A][B]=INT64_MIN; } }
        static bool Valid(int32_t A,int32_t B) { return A>=0 && B>=0 && A<MaxCars && B<MaxCars && A!=B; }
        // GapNow is in seconds (whole thousandths, so the trace repeats the decision), negative when unknown.
        FStep Next(int32_t A,int32_t B,double GapNow,int64_t Frame,int64_t Silence,bool bEvent,bool bClosing) const
        {
            FStep S;
            if(!Valid(A,B)) return S;
            const int32_t Lo=A<B ? A : B, Hi=A<B ? B : A;
            const bool bKnown=At[Lo][Hi]!=INT64_MIN;
            const double Old=Gap[Lo][Hi];
            constexpr double Eps=1.e-9;
            S.Tier=Tier[Lo][Hi];
            if(bEvent) { S.Tier=2; S.Reason=Event; }
            else if(GapNow>=0. && GapNow<.3-Eps) { S.Tier=2; S.Reason=Under; }
            else if(bKnown && GapNow>=0. && Old>=0. && Old-GapNow>=.1-Eps) { S.Tier=S.Tier<2 ? S.Tier+1 : 2; S.Reason=Closer; }
            else if(bKnown && GapNow>=0. && Old>=0. && GapNow-Old>=.3-Eps) { S.Tier=S.Tier>0 ? S.Tier-1 : 0; S.Reason=Wider; }
            else if(bKnown && Frame-At[Lo][Hi]>=Silence) { S.Tier=S.Tier>0 ? S.Tier-1 : 0; S.Reason=Silent; }
            if(bClosing && S.Tier<1) { S.Tier=1; S.bFloor=true; }
            return S;
        }
        void Note(int32_t A,int32_t B,int32_t NewTier,double GapNow,int64_t Frame)
        {
            if(!Valid(A,B)) return;
            const int32_t Lo=A<B ? A : B, Hi=A<B ? B : A;
            Tier[Lo][Hi]=int8_t(NewTier); Gap[Lo][Hi]=GapNow; At[Lo][Hi]=Frame;
        }
    };

    // The analyst's predictions (stage 2, J). "A move is coming": right when the chaser passes the car in front
    // before Due; wrong when Due passes with the same two cars still in the same order.
    struct FPrediction
    {
        bool bOpen=false;
        int32_t Chaser=-1, Front=-1;
        int64_t Made=-1, Due=-1;
        void Reset() { bOpen=false; Chaser=Front=-1; Made=Due=-1; }
        void Make(int32_t C,int32_t F,int64_t Frame,int64_t Window) { bOpen=true; Chaser=C; Front=F; Made=Frame; Due=Frame+Window; }
        // 1 right, -1 wrong, 0 still open (or nothing to judge).
        int32_t Judge(int64_t Frame,int32_t ChaserPosition,int32_t FrontPosition) const
        {
            if(!bOpen || ChaserPosition<=0 || FrontPosition<=0) return 0;
            if(ChaserPosition<FrontPosition) return 1;
            return Frame>=Due ? -1 : 0;
        }
    };

    // Laps until the gap is gone at the rate it came down over the last lap (stage 2, J), or -1 when the rate is too
    // small, the answer is under 2 or over 7 laps (the slots that exist), or more than the laps left.
    inline int32_t LapsToCatch(double GapNow,double GapLapAgo,int32_t LapsLeft)
    {
        const double Rate=GapLapAgo-GapNow;
        if(GapNow<=0. || Rate<.15) return -1;
        const double Laps=GapNow/Rate;
        const int32_t Whole=int32_t(Laps+.999);
        if(Whole<2 || Whole>7 || Whole>LapsLeft) return -1;
        return Whole;
    }
}
