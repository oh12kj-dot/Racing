#pragma once

#include <cmath>
#include <cstdint>

// A replay presentation cue, not a combustion or vehicle-physics calculation.
namespace RaceAfterfire
{
    constexpr uint8_t BurstTicks = 8;
    struct State
    {
        uint8_t LoadTicks=0, LiftWindow=0, Remaining=0;
        uint32_t LiftCount=0;
        uint64_t LastBurst=0;
        float Strength=0.0f;

        static bool Enabled(uint32_t Car)
        {
            // Only six liveries are assigned the more expressive exhaust profile.
            return Car<24 && ((Car%8)==0 || (Car%8)==5);
        }

        // Frames record age and strength, so seeking, pausing and skipping render frames do not retrigger.
        void Step(uint32_t Car,uint64_t Tick,bool Racing,double Speed,double Rpm,double Throttle,
                  uint8_t& Age,float& Power)
        {
            Age=0;
            Power=0.f;
            if (!Enabled(Car) || !Racing || !std::isfinite(Speed) || !std::isfinite(Rpm)
                || !std::isfinite(Throttle) || Speed<24.0)
            {
                LoadTicks=LiftWindow=Remaining=0;
                return;
            }

            if (Throttle>=0.74 && Rpm>=5400.0)
            {
                if (LoadTicks<6) { ++LoadTicks; }
                if (LoadTicks==6) { LiftWindow=18; }
            }
            else
            {
                LoadTicks=0;
                if (LiftWindow && Throttle<=0.11)
                {
                    LiftWindow=0;
                    if (Rpm>=5000.0)
                    {
                        ++LiftCount;
                        if ((LiftCount%3u)==(Car/5u)%3u && (!LastBurst || Tick-LastBurst>=480))
                        {
                            LastBurst=Tick;
                            Remaining=BurstTicks;
                            Strength=Rpm>=6500.0 ? 0.98f : 0.84f;
                        }
                    }
                }
                else if (LiftWindow) { --LiftWindow; }
            }

            if (Remaining)
            {
                Age=uint8_t(BurstTicks-Remaining+1);
                Power=Strength;
                --Remaining;
            }
        }
    };

    inline bool SelfTest()
    {
        State S, NoProfile, NoRace, Low;
        uint8_t Age=0;
        float Gain=0.f;
        for (uint64_t I=1; I<=6; ++I)
        {
            S.Step(0,I,true,35,6200,.9,Age,Gain);
            if (Age || Gain) { return false; }
            NoProfile.Step(1,I,true,35,6200,.9,Age,Gain);
            NoRace.Step(0,I,false,35,6200,.9,Age,Gain);
            Low.Step(0,I,true,35,3400,.9,Age,Gain);
        }
        NoProfile.Step(1,7,true,35,6200,0,Age,Gain);
        if (Age || Gain) { return false; }
        NoRace.Step(0,7,false,35,6200,0,Age,Gain);
        if (Age || Gain) { return false; }
        Low.Step(0,7,true,35,3400,0,Age,Gain);
        if (Age || Gain) { return false; }
        // Car 0 shows every third qualified lift. Held zero cannot create new events.
        for (uint64_t I=7; I<=30; ++I)
        {
            const double T=I<22 && I%7 ? .9 : 0.0;
            S.Step(0,I,true,35,6200,T,Age,Gain);
            if (I>=21 && I<29)
            {
                if (Age!=I-20 || Gain<=0.f) { return false; }
            }
            else if (Age || Gain) { return false; }
        }
        // Further qualifying lifts during cooldown cannot start another burst.
        for (uint64_t I=31; I<=60; ++I)
        {
            S.Step(0,I,true,35,6200,I%7 ? .9 : 0.0,Age,Gain);
            if (Age || Gain) { return false; }
        }
        return true;
    }
}
