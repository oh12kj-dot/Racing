#pragma once

#include "AthleteKinematics.h"
#include "SimCoords.h"
#include "SimRecording.h"

// All controls and inertial cues are reconstructed in simulation time. A fast
// seek or reverse seek gets exactly the same pose as continuous normal play.
namespace RaceDriver
{
    inline RaceAnatomy::FShift Paddle(const FSimRecording& R,int64 Frame,double Alpha,int32 Car)
    {
        for(int64 I=Frame;I>0 && Frame-I<10;--I)
        {
            const auto& After=R.Get(I);
            const int32 From=R.Get(I-1).Gear[Car], To=After.Gear[Car];
            if(From!=To)
            {
                if(After.SimTick<After.GreenTick) break;
                return RaceAnatomy::Paddle(From,To,(Frame-I)+Alpha);
            }
        }
        return {};
    }

    // No clutch pedal or lever channel exists in the recording. Start the
    // reach only on a confirmed forward-gear change; never anticipate it from
    // future frames. Keep hold between adjacent shifts instead of snapping.
    struct FManual
    {
        double Grip=0., Stroke=0.;
    };
    inline FManual Manual(const FSimRecording& R,int64 Frame,double Alpha,int32 Car)
    {
        using RaceCrewMotion::Ease;
        FManual Pose;
        for(int64 I=Frame;I>0 && Frame-I<27;--I)
        {
            const auto& After=R.Get(I);
            const int32 From=R.Get(I-1).Gear[Car], To=After.Gear[Car];
            if(From==To) continue;
            if(From<1 || To<1 || From>6 || To>6 || After.SimTick<After.GreenTick) break;
            const double T=(Frame-I)+Alpha;
            const double Weight=RaceAnatomy::Selector(T);
            Pose.Grip=FMath::Max(Pose.Grip,Weight);
            Pose.Stroke+=((To&1)?1.:-1.)*Ease(8.,13.,T)*(1.-Ease(13.,18.,T));
        }
        Pose.Stroke=FMath::Clamp(Pose.Stroke,-1.,1.);
        return Pose;
    }

    inline FVector Acceleration(const FSimRecording& R,int64 Frame,int32 C)
    {
        constexpr int32 Span=5;
        if(Frame<2*Span) return FVector::ZeroVector;
        const auto Position=[&](int64 I){return SimCoords::ToUeLocation(R.Get(I).Body[C].position);};
        const auto Load=[&](int64 I){return Position(I)-2.*Position(I-Span)+Position(I-2*Span);};
        // The recorded body is in metres, UE positions are centimetres.
        const FVector P=1.08*Load(Frame)-.08*Load(FMath::Max<int64>(2*Span,Frame-5));
        return SimCoords::ToUeRotation(R.Get(Frame).Body[C].orientation).UnrotateVector(P)
            *(double(SimFrameHz*SimFrameHz)/(100.*Span*Span));
    }

    struct FLoad
    {
        FVector Shift;
        FRotator Look;
    };
    inline FLoad Helmet(const FSimRecording& R,int64 Frame,int64 Next,double Alpha,int32 Car,bool Formula)
    {
        using namespace RaceCrewMotion;
        const FVector G=FMath::Lerp(Acceleration(R,Frame,Car),Acceleration(R,Next,Car),Alpha);
        // Side bolsters and the single seater's head surround restrict free travel.
        const double Forward=Formula ? .90 : 1.48, Side=Formula ? .84 : 1.32;
        const double Fore=Restraint(-G.X*(Formula?.055:.16),-Forward,Forward);
        const double Across=Restraint(-G.Y*(Formula?.045:.15),-Side,Side);
        const double Heave=Restraint(-G.Z*.03,-.29,.29);
        const bool Advance=Next==Frame+1 && Alpha>0.;
        double Yaw[8];
        for(int32 I=0;I<(Advance?8:7);++I)
        {
            const auto& F=R.Get(FMath::Max<int64>(0,Frame+I-6));
            const FQuat Local=SimCoords::ToUeRotation(F.Body[Car].orientation).Inverse();
            double Steering=0.;
            for(int W=0;W<2;++W)
            {
                const FVector Axle=Local.RotateVector(SimCoords::ToUeRotation(F.Wheel[4*Car+W].orientation).GetRightVector());
                Steering+=.5*FMath::Atan2(-Axle.X,Axle.Y);
            }
            Yaw[I]=Restraint(Steering*118.,-17.,17.)*Ease(.7,5.,F.Status[Car].speed_mps);
        }
        const double Before=Gaze([&](int Age){return Yaw[6-Age];});
        const double After=Advance?Gaze([&](int Age){return Yaw[7-Age];}):Before;
        return {{Fore,Across,Heave},{-3.-1.82*Fore,FMath::Lerp(Before,After,Alpha),-1.80*Across}};
    }
}
