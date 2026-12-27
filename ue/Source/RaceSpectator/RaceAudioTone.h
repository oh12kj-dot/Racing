#pragma once
// The engines and exhausts of every car as numbers, and the small sums that shape a sound. Used by RaceAudio*.cpp only.
#include "CoreMinimal.h"
#include "RoadSportRoster.h"

namespace RaceTone
{
    inline float Sat(float V) { return FMath::Clamp(V,0.f,1.f); }
    inline float Ease(float A,float B,float X) { const float T=Sat((X-A)/(B-A)); return T*T*(3.f-2.f*T); }
    inline void Approach(float& V,float Target,float K) { V+=(Target-V)*K; }
    inline float Wrap(float V) { return V-FMath::FloorToFloat(V); }
    inline float DistGain(double D) { return float(1./(1.+FMath::Square(D/18.))); }
    // Pressure (amplitude), not acoustic intensity. The broadcast mix keeps spatial
    // distance, but doesn't multiply the inverse-square level by a nearby fadeout.
    inline float TrackEngineGain(float D)
    {
        return float(1./FMath::Sqrt(1.+FMath::Square(double(D)/18.)))*(1.f-Ease(220.f,640.f,D));
    }
    constexpr float TAU=2.f*PI;
    struct FProfile
    {
        int32 Pulses;
        float Weights[12], Delay[12];
        float Low, High, Damping, Level, CabinHz, Intake, Mesh, Texture, Variance, Lift;
        float BodyGain, UpperGain;
    };
    // Fictional GT3 acoustic proxies; all five use the actual 720-degree
    // firing cycle and recorded RPM. No reference audio is shipped here.
    constexpr FProfile Engine[]={
        // Crest: evenly fired cross-plane V8, with unequal side-exhaust groups.
        {8,{1.897f,.409f,.942f,.845f,1.063f,1.176f,.738f,.740f},
           {},
           235.f,1010.f,1.02f,1.17f,1030.f,.17f,.87f,.15f,.18f,.16f,1.350f,1.f},
        // Flare: rear boxer six; faster, brighter intake and narrower pulse paths.
        {6,{1.663f,.517f,1.173f,.937f,1.183f,.527f},
           {},
           528.f,1620.f,1.26f,1.16f,1480.f,.36f,1.00f,.13f,.12f,.13f,1.420f,1.f},
        // Ridge: turbo inline-six. The exhaust loses more upper harmonics, while
        // a separate front-biased compressor layer winds down on lift.
        {6,{1.690f,.532f,1.027f,1.192f,1.032f,.537f},
           {},
           185.f,820.f,.68f,1.15f,885.f,.12f,.73f,.11f,.10f,.095f,1.400f,1.f},
        // Mesa: front-engine naturally aspirated V8; different bank balance and higher exhaust band.
        {8,{1.863f,.536f,.733f,1.077f,1.016f,1.053f,.888f,.754f},
           {},
           215.f,1290.f,1.18f,1.18f,1190.f,.21f,.76f,.0f,.15f,.18f,1.350f,1.f},
        // Ion: the STO-derived V10 shares the common-pin 54/90-degree cadence.
        {10,{1.549f,1.016f,.957f,.388f,1.470f,1.091f,1.113f,.834f,.901f,.721f},
            {0.f,-.025f,0.f,-.025f,0.f,-.025f,0.f,-.025f,0.f,-.025f},
            255.f,1180.f,.88f,1.14f,1250.f,.23f,.83f,.0f,.10f,.12f,1.250f,.870f}
    };
    // Road Sport: civil intake/exhaust, not the GT3 exhaust systems.
    // Respect the real layouts (turbo inline sixes, twin-turbo V6, NA V8 and flat six),
    // without sampling/licensing real manufacturer recordings.
    constexpr FProfile RoadEngine[]={
        // Supra B58: keep the even firing cadence and favor its lower exhaust orders.
        {6,{2.180f,.442f,1.042f,.862f,1.042f,.442f},{},
          170.f,590.f,.46f,.91f,715.f,.14f,.55f,.043f,.08f,.073f,1.500f,.860f},
        // Nissan Z: retain the turbo paths and soften the in-cabin response
        // against the loaded third-gear recording.
        {6,{1.476f,.716f,.867f,1.186f,.987f,.768f},{-.008f,.007f,-.004f,.006f,-.004f,.003f},
          438.f,1080.f,.72f,.94f,710.f,.20f,.59f,.048f,.10f,.087f,1.360f,.980f},
        // Mustang GT: stronger low orders from the loaded cabin reference.
        // These are effective exhaust-path weights over the 720-degree cycle.
        {8,{2.134f,.479f,.329f,.859f,1.092f,1.708f,.839f,.550f},{-.014f,.005f,.019f,-.012f,-.016f,.010f,.016f,-.008f},
          270.f,850.f,.71f,1.02f,610.f,.16f,.57f,.046f,.12f,.084f,1.310f,.950f},
        // M2: the two turbo paths alternate on the even-firing S58. The
        // loaded cabin reference has a strong 1.5 order below the firing tone.
        {6,{1.820f,.370f,1.360f,.780f,1.330f,.340f},{0.f,0.f,0.f,0.f,0.f,0.f},
          150.f,765.f,.54f,.97f,715.f,.19f,.60f,.033f,.085f,.102f,1.260f,.900f},
        // Cayman: exhaust-path balance adds the lower 1.5 order under cabin acceleration.
        {6,{1.813f,.443f,1.063f,1.076f,1.170f,.435f},{-.011f,.006f,-.006f,.008f,-.005f,.008f},
          164.f,980.f,.65f,1.00f,1050.f,.17f,.44f,.023f,.095f,.121f,1.400f,.570f},
        // R8 5.2 FSI: retain the alternating 54/90 degree cadence and vary
        // effective exhaust strength across the cycle to reproduce the low roll.
        {10,{2.065f,1.202f,.938f,.339f,1.083f,.771f,.970f,.737f,1.027f,.868f},
            {0.f,-.025f,0.f,-.025f,0.f,-.025f,0.f,-.025f,0.f,-.025f},
            103.f,330.f,.36f,1.04f,700.f,.12f,.57f,.036f,.086f,.114f,1.280f,.420f},
        // GT-R VR38: temper the upper exhaust multiples measured
        // in the NISMO pass-bys.
        {6,{1.18f,.89f,1.07f,.85f,1.09f,.92f},{-.007f,.006f,-.005f,.007f,-.003f,.002f},
            280.f,690.f,.46f,.97f,887.f,.14f,.65f,.023f,.095f,.068f,1.f,1.f},
        // Civic FL5 K20C: bright intake outside, with less upper-order energy
        // reaching the cabin in the loaded reference.
        {4,{1.191f,.839f,1.111f,.859f},{-.002f,.004f,-.005f,.003f},
            318.f,1210.f,.79f,.88f,680.f,.26f,.52f,.045f,.078f,.090f,1.190f,1.f},
        // GR86 FA24: boxer-four. The loaded approach recording has a strong
        // fourth order near 440 Hz and a similar overall brightness.
        {4,{1.466f,.828f,.936f,.770f},{-.009f,.007f,-.004f,.006f},
            430.f,1010.f,.94f,.86f,1180.f,.30f,.51f,.043f,.086f,.105f,1.330f,1.f},
        // ZR1 LT7: favor the lower exhaust orders while retaining the flat-plane timing.
        {8,{2.029f,.715f,.860f,.661f,1.460f,1.115f,.869f,.291f},{-.002f,.001f,-.001f,.002f,-.002f,.002f,-.001f,.001f},
            224.f,630.f,.36f,1.07f,850.f,.16f,.56f,.030f,.081f,.110f,1.360f,1.f},
        // Camaro LT4: cross-plane pulses with unequal bank paths; driven blower added below.
        {8,{1.299f,.593f,.669f,1.132f,.837f,1.078f,1.223f,1.169f},{-.018f,.008f,.025f,-.009f,-.018f,.010f,.018f,-.010f},
            289.f,930.f,.98f,1.08f,944.f,.23f,.65f,.054f,.094f,.117f,1.320f,1.f},
        // DB11 AE31: twelve even firing events, with a softer closed-cabin exhaust edge.
        {12,{2.113f,1.380f,1.049f,.181f,1.231f,.747f,1.308f,.793f,1.864f,.718f,.496f,.120f},
            {},
            154.f,475.f,.43f,.96f,675.f,.085f,.47f,.023f,.067f,.070f,1.330f,.810f},
        // MC20 Nettuno: unsplit crankpins give alternating 90/150-degree
        // firing gaps. Offset every second event by -30/720 of a cycle.
        {6,{1.15f,.84f,1.06f,.89f,1.12f,.94f},{0.f,-1.f/24.f,0.f,-1.f/24.f,0.f,-1.f/24.f},
            467.f,1270.f,.87f,1.02f,1160.f,.27f,.63f,.047f,.10f,.094f,1.f,1.f},
        // 296 F163: 120-degree V6 with equal firing gaps and equal-length exhausts,
        // with a softer upper exhaust harmonic in the midrange.
        {6,{1.04f,.97f,1.02f,.97f,1.03f,.98f},{-.001f,.001f,-.001f,.002f,-.001f,0.f},
            536.f,1590.f,.77f,1.05f,1430.f,.31f,.60f,.038f,.088f,.104f,1.f,1.f},
        // 765LT M840T: flat-plane twin-turbo V8 with a stronger firing order
        // relative to its multiples in the midrange pass-by.
        {8,{1.705f,.617f,1.104f,.584f,1.686f,.640f,1.084f,.600f},{-.003f,.003f,-.002f,.003f,-.003f,.002f,-.002f,.002f},
            233.f,880.f,.46f,1.07f,1060.f,.21f,.58f,.038f,.091f,.112f,1.150f,.960f},
        // Revuelto L545: keep twelve even events with unequal exhaust paths.
        {12,{2.384f,.741f,.859f,.474f,1.517f,.745f,1.704f,.251f,1.509f,.964f,.857f,.255f},
            {},
            204.f,555.f,.51f,1.07f,835.f,.12f,.46f,.025f,.085f,.116f,1.380f,.430f},
        // Charger: big-block cross-plane V8 through short pipes; the driven blower is added below.
        {8,{1.34f,.81f,.70f,1.14f,.80f,1.21f,1.08f,.92f},{-.021f,.009f,.029f,-.012f,-.022f,.012f,.021f,-.012f},
            246.f,812.f,1.06f,1.13f,846.f,.25f,.74f,.060f,.106f,.128f,1.f,1.f}
    };
    static_assert(UE_ARRAY_COUNT(RoadEngine)==RoadSportRoster::FamilyCount);
    // AX-26: even-firing turbo V6. Reuse the six-cylinder compressor path,
    // not the GT3 rev limiter, filter response or primary cylinder weights.
    constexpr FProfile FormulaV6={6,{1.12f,.92f,1.04f,.88f,1.08f,.96f},
        {},
        604.f,1980.f,1.13f,1.10f,1850.f,.23f,1.18f,.0f,.09f,.11f,1.f,1.f};
    // Five fictional power-unit/exhaust calibrations on the same six-cylinder architecture.
    // They vary the acoustic response, never the simulated RPM or vehicle performance.
    constexpr float GtBandRpm[]={2100.f,4500.f,7300.f};
    constexpr float AxBandRpm[]={3200.f,5450.f,7700.f,9950.f,12200.f};
    inline FProfile FormulaProfile(int32 Style)
    {
        constexpr float Low[]={562.f,632.f,593.f,658.f,614.f};
        constexpr float High[]={1740.f,2040.f,1880.f,2210.f,1960.f};
        constexpr float Damping[]={1.09f,1.17f,1.04f,1.18f,1.12f};
        constexpr float Intake[]={.22f,.28f,.25f,.20f,.29f};
        constexpr float Bank[]={-.036f,.020f,-.012f,.037f,.007f};
        FProfile P=FormulaV6;
        P.Low=Low[Style]; P.High=High[Style]; P.Damping=Damping[Style]; P.Intake=Intake[Style];
        P.Weights[0]+=Bank[Style]; P.Weights[1]-=Bank[Style];
        P.Weights[3]+=Bank[Style]; P.Weights[4]-=Bank[Style];
        P.CabinHz=1670.f+.075f*High[Style]; P.Texture=.033f;
        return P;
    }
    inline FProfile ProfileFor(bool bFormula,bool bRoad,int32 Style)
    {
        return bFormula ? FormulaProfile(Style) : bRoad ? RoadEngine[Style] : Engine[Style];
    }
    struct FFamilyAcoustics
    {
        float Front, Side, Rear, Edge, BlipTime, BlipLoad, StrikeHz, StrikeDecay, Clunk, IntakeAir;
        float CabinBoostHiss, CabinIntake, LowLoadEdge, ExteriorBoostHiss;
    };
    // Relative directivity and resonances reflect the vehicle layouts:
    // side pipes (AMG and BMW), low front-engine V8 (Ford), rear flat-six
    // (Porsche), bright mid-engine V10 (Lamborghini). Not measured impulse responses.
    constexpr FFamilyAcoustics Families[]={
       {.73f,1.19f,1.01f,.90f,.154f,.69f,375.f,.049f,.080f,.77f,1.f,1.17f,0.f,1.f},
       {.50f,.84f,1.25f,1.13f,.126f,.81f,625.f,.034f,.054f,1.19f,1.f,1.17f,0.f,1.f},
       {.69f,1.09f,.91f,.73f,.104f,.56f,430.f,.040f,.054f,.78f,1.f,1.17f,0.f,1.f},
       {.67f,1.08f,1.14f,.94f,.143f,.76f,335.f,.054f,.086f,.84f,1.f,1.17f,0.f,1.f},
       {.52f,.88f,1.24f,1.23f,.127f,.84f,725.f,.032f,.055f,1.29f,1.f,1.17f,0.f,1.f}
    };
    static_assert(UE_ARRAY_COUNT(Families)==UE_ARRAY_COUNT(Engine));
    constexpr FFamilyAcoustics FormulaFamilies[]={
        {.54f,.93f,1.16f,1.02f,.093f,.59f,470.f,.031f,.038f,.95f,1.f,1.17f,0.f,1.f},
        {.63f,.98f,1.13f,1.09f,.111f,.67f,522.f,.034f,.049f,1.08f,1.f,1.17f,0.f,1.f},
        {.58f,.94f,1.20f,.95f,.103f,.64f,501.f,.038f,.041f,1.12f,1.f,1.17f,0.f,1.f},
        {.55f,1.00f,1.17f,1.12f,.086f,.56f,556.f,.029f,.045f,.91f,1.f,1.17f,0.f,1.f},
        {.61f,.92f,1.14f,1.03f,.117f,.65f,487.f,.037f,.046f,1.04f,1.f,1.17f,0.f,1.f}
    };
    static_assert(UE_ARRAY_COUNT(FormulaFamilies)==UE_ARRAY_COUNT(Engine));
    constexpr FFamilyAcoustics RoadFamilies[]={
        {.56f,.83f,1.09f,.71f,.11f,.45f,412.f,.037f,.040f,.82f,1.f,1.38f,0.f,1.f},
        {.59f,.82f,1.12f,.79f,.12f,.53f,456.f,.042f,.046f,.93f,.50f,1.17f,0.f,1.f},
        {.61f,.87f,1.17f,.82f,.14f,.57f,355.f,.052f,.059f,.86f,1.f,1.17f,0.f,1.f},
        {.57f,.87f,1.13f,.77f,.12f,.54f,442.f,.040f,.052f,.91f,.25f,1.17f,0.f,1.f},
        {.48f,.86f,1.21f,.94f,.133f,.61f,582.f,.036f,.051f,1.12f,1.f,1.17f,0.f,1.f},
        {.46f,.88f,1.24f,.72f,.102f,.62f,654.f,.035f,.047f,1.18f,1.f,1.17f,.57f,1.f},
        {.56f,.82f,1.16f,.77f,.104f,.54f,409.f,.045f,.052f,.84f,.48f,1.17f,0.f,.36f},
        {.69f,.88f,1.06f,.87f,.118f,.48f,510.f,.036f,.052f,1.05f,.40f,1.17f,0.f,1.f},
        {.65f,.83f,1.03f,.81f,.130f,.54f,449.f,.045f,.056f,1.13f,1.f,1.17f,0.f,1.f},
        {.46f,.92f,1.30f,1.09f,.091f,.66f,694.f,.029f,.046f,.99f,1.f,1.17f,0.f,1.f},
        {.70f,.91f,1.19f,.91f,.145f,.61f,347.f,.051f,.061f,1.23f,1.f,1.17f,0.f,1.f},
        {.59f,.82f,1.08f,.70f,.106f,.51f,486.f,.037f,.042f,.81f,1.f,1.45f,0.f,1.f},
        {.46f,.88f,1.26f,.92f,.092f,.61f,538.f,.033f,.052f,1.18f,1.f,1.17f,0.f,1.f},
        {.45f,.87f,1.28f,1.04f,.088f,.64f,610.f,.031f,.047f,1.21f,1.f,1.17f,0.f,1.f},
        {.44f,.88f,1.32f,1.08f,.086f,.68f,662.f,.030f,.049f,1.13f,1.f,1.17f,0.f,1.f},
        {.47f,.89f,1.27f,.78f,.090f,.66f,704.f,.030f,.046f,1.12f,1.f,1.17f,.64f,1.f},
        {.78f,1.02f,1.16f,.94f,.162f,.66f,318.f,.057f,.071f,1.36f,1.f,1.17f,0.f,1.f}
    };
    static_assert(UE_ARRAY_COUNT(RoadFamilies)==RoadSportRoster::FamilyCount);
    constexpr int32 StyleCount(bool bRoad) { return bRoad ? UE_ARRAY_COUNT(RoadEngine) : UE_ARRAY_COUNT(Engine); }
    inline const FFamilyAcoustics& FamilyFor(bool bFormula,bool bRoad,int32 Style)
    {
        return bFormula ? FormulaFamilies[Style] : bRoad ? RoadFamilies[Style] : Families[Style];
    }
    inline float Resonance(float F,float Center,float Width) { return 1.f/(1.f+FMath::Square((F-Center)/Width)); }
    constexpr float FrontRadius=34.5f, RearRadius=35.5f; // same tyres as shipped GT Proto A
}
