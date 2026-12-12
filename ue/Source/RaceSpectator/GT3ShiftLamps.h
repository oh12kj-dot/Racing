#pragma once

namespace RaceGT3ShiftLamps
{
    // The cockpit labels a rev/shift indication, not a second digital tach.
    // These fictional calibrations lead the current driver controller's
    // 95% upshift point; they are not claimed factory ECU thresholds.
    inline constexpr double LimitFractions[]={.58,.62,.66,.70,.74,.78,.82,.85,.88,.91,.93,.94};
    inline constexpr int Count=sizeof(LimitFractions)/sizeof(LimitFractions[0]);
    inline constexpr double DriverUpshiftFraction=.95;
    static_assert(LimitFractions[Count-1]<DriverUpshiftFraction);

    constexpr int Lit(double Rpm,double Limiter)
    {
        if(!(Rpm>=0. && Limiter>0.)) return 0;
        int Result=0;
        while(Result<Count && Rpm>=Limiter*LimitFractions[Result]) ++Result;
        return Result;
    }
    static_assert(Lit(0.,9250.)==0 && Lit(9250.*.92,9250.)==10 &&
        Lit(9250.*.949,9250.)==Count && Lit(7600.*.949,7600.)==Count);
}
