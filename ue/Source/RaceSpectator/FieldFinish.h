#pragma once
#include "SimRecording.h"

// Mirrors the HUD's chequered flag rule: the leader completes the scheduled
// distance; each other running car is counted at its next crossing.
struct FFieldFinish
{
    static constexpr uint32 GridLineCrossings = 1;
    static constexpr uint64 ReplayTail = 4 * SimFrameHz;

    explicit FFieldFinish(uint32 InLaps=0) : Target(InLaps ? InLaps+GridLineCrossings : 0) {}

    bool Add(const FSimFrame& Frame)
    {
        if (Target==0 || Frame.CarCount==0 || Frame.CarCount>SimMaxCars) { return false; }
        if (!bChequered)
        {
            for (uint32 I=0; I<Frame.CarCount; ++I)
                bChequered |= Frame.Status[I].laps>=Target;
            if (!bChequered) { return false; }
            for (uint32 I=0; I<Frame.CarCount; ++I)
            {
                const auto& Car=Frame.Status[I];
                if (Car.car>=SimMaxCars) { return false; }
                AtFlag[Car.car]=Car.laps;
                Done[Car.car]=Car.laps>=Target || Car.run_state!=SIM_RUN_RUNNING;
            }
        }
        bool bAll=true;
        for (uint32 I=0; I<Frame.CarCount; ++I)
        {
            const auto& Car=Frame.Status[I];
            if (Car.car>=SimMaxCars) { return false; }
            bool& bDone=Done[Car.car];
            bDone |= Car.run_state!=SIM_RUN_RUNNING || Car.laps>AtFlag[Car.car];
            bAll &= bDone;
        }
        if (!bAll) { return false; }
        if (TailStart==TNumericLimits<uint64>::Max()) { TailStart=Frame.SimTick; }
        return Frame.SimTick>=TailStart+ReplayTail;
    }

    static bool SelfTest()
    {
        FSimFrame F{};
        F.CarCount=3;
        for (uint32 I=0; I<F.CarCount; ++I) { F.Status[I].car=I; }
        // Running lapped car, already-retired car, and leader.
        F.Status[2].run_state=SIM_RUN_RETIRED;
        FFieldFinish Check(3);
        F.SimTick=1000; F.Status[0].laps=3; F.Status[1].laps=1;
        if (Check.Add(F)) { return false; }
        F.SimTick=1060; F.Status[0].laps=4;
        if (Check.Add(F)) { return false; }
        F.SimTick=1500;
        if (Check.Add(F)) { return false; }
        F.SimTick=1550; F.Status[1].laps=2;
        if (Check.Add(F)) { return false; }
        F.SimTick=1550+ReplayTail-1;
        if (Check.Add(F)) { return false; }
        F.SimTick++;
        FFieldFinish Unlimited;
        return Check.Add(F) && !Unlimited.Add(F);
    }

private:
    uint32 Target;
    uint32 AtFlag[SimMaxCars]{};
    bool Done[SimMaxCars]{};
    bool bChequered=false;
    uint64 TailStart=TNumericLimits<uint64>::Max();
};
