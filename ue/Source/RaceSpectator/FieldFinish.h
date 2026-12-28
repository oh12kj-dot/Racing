#pragma once
#include "SimRecording.h"

// Mirrors the HUD's chequered flag rule: the leader completes the scheduled
// distance; each other running car is counted at its next crossing.
struct FFieldFinish
{
    static constexpr uint32 GridLineCrossings = 1;
    static constexpr uint64 ReplayTail = 4 * SimFrameHz;

    // bInEndEmpty: also over when nobody is left running before the leader's finish (a race of one car that retires).
    explicit FFieldFinish(uint32 InLaps=0,bool bInEndEmpty=false) : Target(InLaps ? InLaps+GridLineCrossings : 0), bEndEmpty(bInEndEmpty) {}

    bool Add(const FSimFrame& Frame)
    {
        if (Target==0 || Frame.CarCount==0 || Frame.CarCount>SimMaxCars) { return false; }
        if (!bChequered)
        {
            for (uint32 I=0; I<Frame.CarCount; ++I)
                bChequered |= Frame.Status[I].laps>=Target;
            if (!bChequered)
            {
                bool bRuns=!bEndEmpty;
                for (uint32 I=0; I<Frame.CarCount; ++I) { bRuns |= Frame.Status[I].run_state==SIM_RUN_RUNNING; }
                if (bRuns) { return false; }
                if (TailStart==TNumericLimits<uint64>::Max()) { TailStart=Frame.SimTick; }
                return Frame.SimTick>=TailStart+ReplayTail;
            }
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
        if (!Check.Add(F) || Unlimited.Add(F)) { return false; }
        // One car that retires on its first lap: over after the tail, and only where that was asked for.
        FSimFrame One{};
        One.CarCount=1; One.SimTick=100;
        FFieldFinish Ends(3,true), Waits(3);
        if (Ends.Add(One)) { return false; }
        One.Status[0].run_state=SIM_RUN_RETIRED; One.SimTick=200;
        if (Ends.Add(One) || Waits.Add(One)) { return false; }
        One.SimTick=200+ReplayTail;
        return Ends.Add(One) && !Waits.Add(One);
    }

private:
    uint32 Target;
    bool bEndEmpty;
    uint32 AtFlag[SimMaxCars]{};
    bool Done[SimMaxCars]{};
    bool bChequered=false;
    uint64 TailStart=TNumericLimits<uint64>::Max();
};
