#pragma once

// Where one car gains on the next (docs/commentary/design-contract-2.md, stage 2 I): the time every car takes through
// each part of each corner and its top speed on the longest straight, read from the recorded frames as they go by.
// Plain C++17 with no engine types, so tools/commentary_tests/ can build and test it with any compiler.

#include <cmath>
#include <cstdint>
#include <vector>

namespace RaceCompare
{
    enum EPart : int32_t { Entry=1, Exit=2, Straight=3 };
    // Entry: from 150 m before the corner to its apex. Exit: from the apex to 150 m after it. Neighbours share the road
    // between them at its middle. Straight: the longest stretch between two corners.
    struct FZone { double From=0., Length=0.; int32_t Corner=0, Part=0; };
    struct FBend { double S0=0., S1=0., Apex=0.; };

    constexpr int32_t MaxZones=21, MaxField=24, Kept=3;
    constexpr double Reach=150.;

    // One trip of one car through one zone. Times in recording frames. Brake is metres into the zone where the
    // car began to brake for the corner, -1 when it did not, -2 when it was already braking as it came in.
    struct FTrip { double In=-1., Out=-1., PrevOut=-1., Top=0., Brake=-1.; bool bPit=false; };

    inline double Ahead(double From,double To,double Track)
    {
        // Every distance here is less than a lap from the line, so one step back is enough (this runs for every car,
        // zone and frame when the history is rebuilt after a seek).
        const double D=To-From;
        return D<0. ? D+Track : D>=Track ? D-Track : D;
    }

    struct FHistory
    {
        double Track=0.;
        std::vector<FZone> Zones;
        std::vector<FTrip> Trips;   // [car][zone][0 = latest]
        std::vector<FTrip> Open;    // [car][zone]
        double PitAt[MaxField]={};
        // Braking for a corner: off the throttle and on the brake, until the throttle comes back. A dab with the throttle
        // on, to hold the gap to the car in front, is not braking for the corner, however hard it is.
        struct FBraking { double Tick=-1., S=0., Speed=0.; } Braking[MaxField];

        void Build(const std::vector<FBend>& Bends,double TrackLength)
        {
            Track=TrackLength; Zones.clear();
            const int32_t N=int32_t(Bends.size());
            if(N>=2 && N*2+1<=MaxZones && Track>0.)
            {
                double Best=-1.; int32_t Long=0;
                for(int32_t I=0;I<N;++I)
                {
                    const FBend& B=Bends[size_t(I)];
                    const double Before=Ahead(Bends[size_t((I+N-1)%N)].S1,B.S0,Track), After=Ahead(B.S1,Bends[size_t((I+1)%N)].S0,Track);
                    const double Lead=std::fmin(Reach,Before*.5), Tail=std::fmin(Reach,After*.5);
                    const double From=Ahead(0.,B.S0-Lead,Track);
                    Zones.push_back({From,Ahead(From,B.Apex,Track),I+1,Entry});
                    Zones.push_back({B.Apex,Ahead(B.Apex,B.S1,Track)+Tail,I+1,Exit});
                    if(After>Best) { Best=After; Long=I; }
                }
                Zones.push_back({Bends[size_t(Long)].S1,Best,0,Straight});
            }
            Clear();
        }
        void Clear()
        {
            Trips.assign(Zones.size()*size_t(MaxField*Kept),FTrip{});
            Open.assign(Zones.size()*size_t(MaxField),FTrip{});
            for(double& P:PitAt) P=-1.;
            for(FBraking& B:Braking) B=FBraking{};
        }
        const FTrip& Trip(int32_t Car,int32_t Zone,int32_t Back) const
        { return Trips[(size_t(Car)*Zones.size()+size_t(Zone))*size_t(Kept)+size_t(Back)]; }

        // One recorded frame to the next: Tick is the later one.
        void Step(int32_t Car,double Tick,double SA,double SB,double SpeedMps,double Brake,double Throttle,bool bRacing)
        {
            if(Car<0 || Car>=MaxField || Zones.empty()) return;
            if(!bRacing) PitAt[Car]=Tick;
            double D=Ahead(SA,SB,Track);
            if(D>Track*.5) return;                        // a car rolling back
            FBraking& Press=Braking[Car];
            if(Throttle>=.05) Press.Tick=-1.;
            else if(Press.Tick<0. && Brake>.05) Press={Tick,SB,SpeedMps};
            // It counts once it has lasted half a second and taken 3 m/s off.
            const bool bBraked=Press.Tick>=0. && Tick-Press.Tick>=30. && Press.Speed-SpeedMps>=3.;
            FTrip* Mine=&Open[size_t(Car)*Zones.size()];
            if(D>30.) { for(size_t Z=0;Z<Zones.size();++Z) Mine[Z]=FTrip{}; return; }
            for(size_t Z=0;Z<Zones.size();++Z)
            {
                const FZone& Zone=Zones[Z];
                FTrip& T=Mine[Z];
                const double ToIn=Ahead(SA,Zone.From,Track);
                if(D>0. && ToIn<D)
                {
                    T=FTrip{};
                    T.In=Tick-1.+ToIn/D;
                }
                if(T.In<0.) continue;
                T.Top=std::fmax(T.Top,SpeedMps);
                if(bBraked && T.Brake==-1.) T.Brake=Press.Tick<T.In ? -2. : Ahead(Zone.From,Press.S,Track);
                const double ToOut=Ahead(SA,Zone.From+Zone.Length,Track);
                if(D>0. && ToOut<D && Tick-1.+ToOut/D>T.In)
                {
                    FTrip* Past=&Trips[(size_t(Car)*Zones.size()+Z)*size_t(Kept)];
                    T.Out=Tick-1.+ToOut/D; T.PrevOut=Past[0].Out;
                    T.bPit=PitAt[Car]>=0. && PitAt[Car]>=T.PrevOut;
                    for(int32_t K=Kept-1;K>0;--K) Past[K]=Past[K-1];
                    Past[0]=T; T=FTrip{};
                }
            }
        }
    };

    // The last two laps of two cars through one zone, latest first.
    struct FPairLaps { FTrip Front[2], Back[2]; };

    // Clean(car, from, to) says whether nothing was noted about that car between two frames.
    template<typename FClean>
    bool LastTwo(const FHistory& H,int32_t Front,int32_t Back,int32_t Zone,double Now,double FramesPerSecond,const FClean& Clean,FPairLaps& Out)
    {
        for(int32_t K=0;K<2;++K)
        {
            const FTrip& B=H.Trip(Back,Zone,K);
            if(B.Out<0. || B.PrevOut<0. || B.bPit) return false;
            // The same lap of the car in front: it left the zone last before the car behind did, within 20 s.
            int32_t J=0;
            while(J<Kept && H.Trip(Front,Zone,J).Out>B.Out) ++J;
            if(J>=Kept) return false;
            const FTrip& F=H.Trip(Front,Zone,J);
            if(F.Out<0. || F.PrevOut<0. || F.bPit || B.Out-F.Out>20.*FramesPerSecond || F.In>B.In) return false;
            if(!Clean(Back,B.PrevOut,B.Out) || !Clean(Front,F.PrevOut,F.Out)) return false;
            Out.Front[K]=F; Out.Back[K]=B;
        }
        return Now-Out.Back[0].Out<=60.*FramesPerSecond && Out.Front[1].Out==Out.Front[0].PrevOut && Out.Back[1].Out==Out.Back[0].PrevOut;
    }

    // The smaller of two values of the same sign when both reach Least, or 0.
    inline double Twice(double A,double B,double Least)
    {
        if(A*B<=0. || std::fmin(std::fabs(A),std::fabs(B))<Least) return 0.;
        return std::fabs(A)<std::fabs(B) ? A : B;
    }
    // Seconds the car behind lost (above 0) or gained (below 0) through the zone on both laps.
    inline double TimeLost(const FPairLaps& P,double FramesPerSecond)
    {
        const auto One=[&](int32_t K){ return ((P.Back[K].Out-P.Back[K].In)-(P.Front[K].Out-P.Front[K].In))/FramesPerSecond; };
        return Twice(One(0),One(1),.10);
    }
    // km/h the car behind had over (above 0) or under the car in front; only with 0.8 s between them, out of the tow.
    inline double TopSpeed(const FPairLaps& P,double FramesPerSecond)
    {
        for(int32_t K=0;K<2;++K) if((P.Back[K].In-P.Front[K].In)/FramesPerSecond<.8) return 0.;
        return Twice((P.Back[0].Top-P.Front[0].Top)*3.6,(P.Back[1].Top-P.Front[1].Top)*3.6,4.);
    }
    // Metres by which the car behind went on the brakes later (above 0) on both laps.
    inline double BrakesLater(const FPairLaps& P)
    {
        for(int32_t K=0;K<2;++K) if(P.Back[K].Brake<0. || P.Front[K].Brake<0.) return 0.;
        return Twice(P.Back[0].Brake-P.Front[0].Brake,P.Back[1].Brake-P.Front[1].Brake,5.);
    }
}
