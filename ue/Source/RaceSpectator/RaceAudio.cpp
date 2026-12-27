// structure-allow: 車ごとの合成音の追加で超過。挙動を変えないため今は分けず、RaceAudio の分割で解消する（docs/ue-architecture.md）
#include "RaceAudio.h"
#include "VenueSpectatorBanks.h"
#include "RaceSpectator.h"
#include "Misc/ScopeExit.h"
#include "RoadSportRoster.h"
#include "RaceRoster.h"
#include "DriverBios.h"
#include "SimCoords.h"
#include "SimRecording.h"
#include "FieldFinish.h"
#include "Algo/BinarySearch.h"
#include "TrackMesh.h"

#include "Components/AudioComponent.h"
#include "GameFramework/Actor.h"
#include "HAL/PlatformTime.h"
#include "Misc/App.h"
#include "Misc/CommandLine.h"
#include "Misc/ConfigCacheIni.h"
#include "Misc/FileHelper.h"
#include "Misc/Parse.h"
#include "Misc/Paths.h"
#include "Serialization/MemoryWriter.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"
#include "Dom/JsonObject.h"
#include "RaceOutputWave.h"

namespace
{
    float Sat(float V) { return FMath::Clamp(V,0.f,1.f); }
    float Ease(float A,float B,float X) { const float T=Sat((X-A)/(B-A)); return T*T*(3.f-2.f*T); }
    void Approach(float& V,float Target,float K) { V+=(Target-V)*K; }
    float Wrap(float V) { return V-FMath::FloorToFloat(V); }
    float DistGain(double D) { return float(1./(1.+FMath::Square(D/18.))); }
    // Pressure (amplitude), not acoustic intensity. The broadcast mix keeps spatial
    // distance, but doesn't multiply the inverse-square level by a nearby fadeout.
    float TrackEngineGain(float D)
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
    FProfile FormulaProfile(int32 Style)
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
    FProfile ProfileFor(bool bFormula,bool bRoad,int32 Style)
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
    const FFamilyAcoustics& FamilyFor(bool bFormula,bool bRoad,int32 Style)
    {
        return bFormula ? FormulaFamilies[Style] : bRoad ? RoadFamilies[Style] : Families[Style];
    }
    float Resonance(float F,float Center,float Width) { return 1.f/(1.f+FMath::Square((F-Center)/Width)); }
    constexpr float FrontRadius=34.5f, RearRadius=35.5f; // same tyres as shipped GT Proto A
}

FIntPoint FRaceAudio::Cell(const FVector& P)
{
    return {FMath::FloorToInt32(P.X/CellCm),FMath::FloorToInt32(P.Y/CellCm)};
}

// structure-allow: 車ごとの合成音の追加で超過。挙動を変えないため今は分けず、RaceAudio の分割で解消する（docs/ue-architecture.md）
void FRaceAudio::Init(AActor* Owner,const FTrackGeometry& Track,const FString& Assets,const TArray<int32>& Styles,uint64 RaceSeed,bool bFormula,bool bRoad)
{
    bSingleSeater=bFormula;
    bRoadSport=bRoad;
    bRaceOpeningCommitted=false;
    RaceOpeningWording=ForcedOpeningWording=INDEX_NONE;
    bGridPreviewPlayed=false;
    FParse::Value(FCommandLine::Get(),TEXT("SimAppAudioCapture="),CapturePath);
    bCaptureStems=!CapturePath.IsEmpty() && FParse::Param(FCommandLine::Get(),TEXT("SimAppAudioCaptureStems")); // structure-allow: 表に行がある。RaceAudio のほかの音声オプションと同じ読み方
    // How much of the run the WAV keeps: the first 135 s, or a whole race for a listening check. The whole race leaves
    // the pauses out (the recording may still be computed for a long time before the start).
    if(FParse::Value(FCommandLine::Get(),TEXT("SimAppAudioCaptureSeconds="),CaptureSeconds))
    { CaptureSeconds=FMath::Clamp(CaptureSeconds,1,1800); bCapturePlayingOnly=true; }
    bReferenceAcoustics=!CapturePath.IsEmpty() && FParse::Param(FCommandLine::Get(),TEXT("SimAppAudioReferenceAcoustics"));
    bCaptureNoDownshift=!CapturePath.IsEmpty() && FParse::Param(FCommandLine::Get(),TEXT("SimAppAudioCaptureNoDownshift"));
    bEnabled=!FParse::Param(FCommandLine::Get(),TEXT("SimAppNoRaceAudio")) &&
        (!FParse::Param(FCommandLine::Get(),TEXT("nosound")) || !CapturePath.IsEmpty() || HasSubtitles());
    FParse::Value(FCommandLine::Get(),TEXT("SimAppVoiceCastReport="),VoiceReportPath);
    // Commentary variety (docs/commentary/design-contract.md): every part is on unless its switch turns it off.
    bTopicScore=!FParse::Param(FCommandLine::Get(),TEXT("SimAppNoTopicScore"));
    bFactMemory=!FParse::Param(FCommandLine::Get(),TEXT("SimAppNoFactMemory"));
    bHeardMemory=!FParse::Param(FCommandLine::Get(),TEXT("SimAppNoHeardMemory"));
    bStorylines=!FParse::Param(FCommandLine::Get(),TEXT("SimAppNoStorylines"));
    bPredictions=!FParse::Param(FCommandLine::Get(),TEXT("SimAppNoPredictions"));
    bRadioStrategy=!FParse::Param(FCommandLine::Get(),TEXT("SimAppNoRadioStrategy"));
    bIncidentReplay=!FParse::Param(FCommandLine::Get(),TEXT("SimAppNoIncidentReplay"));
    bAsides=!FParse::Param(FCommandLine::Get(),TEXT("SimAppNoAsides"));
    bPostRace=!FParse::Param(FCommandLine::Get(),TEXT("SimAppNoPostRace"));
    bCornerCompare=!FParse::Param(FCommandLine::Get(),TEXT("SimAppNoCornerCompare"));
    bStrategyTalk=!FParse::Param(FCommandLine::Get(),TEXT("SimAppNoStrategyTalk"));
    bIntensity=!FParse::Param(FCommandLine::Get(),TEXT("SimAppNoIntensity"));
    bGridTalk=!FParse::Param(FCommandLine::Get(),TEXT("SimAppNoGridTalk"));
    bSeriesTalk=!FParse::Param(FCommandLine::Get(),TEXT("SimAppNoSeriesTalk"));
    SeriesBefore=nullptr; SeriesNow=nullptr; bSeriesTraced=false;
    if(!Owner || !bEnabled)
    {
        if(!VoiceReportPath.IsEmpty()) LoadVoiceCast(Assets,RaceSeed);
        return;
    }
    Geometry=Track.Stations.Num()>1 ? &Track : nullptr;
    Corners=RaceCorners::Build(Track);
    std::vector<RaceCompare::FBend> Bends;
    if(bCornerCompare) for(const RaceCorners::FCorner& C:Corners) Bends.push_back({C.S0,C.S1,C.Apex});
    Variety->Compare.Build(Bends,Track.Length);
    if(Geometry)
    {
        Stands[0]=Track.ToUe(3937.,-32.,5.0); Stands[1]=Track.ToUe(4020.,-32.,5.0);
        BankCrowd.Reset();
        if(VenueSpectatorBanks::Enabled() && FMath::Abs(Track.Length-4139.087)<1. && FMath::Abs(Track.StartFinishS)<.1)
            for(const auto& SpectatorBank:VenueSpectatorBanks::Banks)
                for(double S=SpectatorBank.From+20.;S<SpectatorBank.To;S+=40.)
                    BankCrowd.Add(Track.ToUe(S,SpectatorBank.bLeft?SpectatorBank.Crest:-SpectatorBank.Crest,3.0));
        for(const auto& Strip:Track.VenueSurfaces)
        for(const auto& Quad:Strip.Quads)
        {
            if(Quad.Material>4) continue; // do not make paint lines or pit verges sound like gravel
            FPatch Patch;
            Patch.Kind=(Quad.Material<=1)?1:(Quad.Material==2?2:3);
            FBox B(ForceInit);
            for(int32 I=0;I<4;++I)
            {
                const auto& P=Quad.P[I];
                Patch.P[I]=FVector(P.X,P.Z,P.Y)*100.;
                B+=Patch.P[I];
            }
            const FIntPoint A=Cell(B.Min), Z=Cell(B.Max);
            const int32 N=Patches.Add(Patch);
            for(int32 X=A.X;X<=Z.X;++X)
                for(int32 Y=A.Y;Y<=Z.Y;++Y) Cells.FindOrAdd({X,Y}).Add(N);
        }
    }
    RefL.SetNumZeroed(ReflectionSize); RefR.SetNumZeroed(ReflectionSize);
    if(Geometry) SetupAcoustics(Track,Assets);
    LoadMono(Assets/TEXT("Audio/green.wav"),PA[0]);
    LoadMono(Assets/TEXT("Audio/finish.wav"),PA[1]);
    VenuePA.Load(Assets/TEXT("Audio/PA"),[this](const FString& File,TArray<float>& Out) { LoadMono(File,Out); });
    VenuePA.Configure(RaceSeed,0);
    bVenuePALift=!FParse::Param(FCommandLine::Get(),TEXT("SimAppNoVenuePALift"));
    bVenuePAEcho=!FParse::Param(FCommandLine::Get(),TEXT("SimAppNoVenuePAEcho"));
    ClearVenueSpeakers();
    bReplayHoldPA=!FParse::Param(FCommandLine::Get(),TEXT("SimAppNoReplayHoldPA"));
    LoadSettings();
    bReferenceCabinContacts=FParse::Param(FCommandLine::Get(),TEXT("SimAppAudioReferenceCabinContacts"));
    CabinKerbCount[0]=CabinKerbCount[1]=CabinBrakeScrubBlocks=0;
    LoadVoiceCast(Assets,RaceSeed);
    LatestSpeechFrame=-1;
    ResetRadioFactHistory();

    if(!CapturePath.IsEmpty() && FParse::Value(FCommandLine::Get(),TEXT("SimAppAudioSolo="),Solo))
        Solo=FMath::Clamp(Solo-1,0,MaxCars-1);
    for(int32 C=0;C<MaxCars;++C)
    {
        const int32 Style=Styles.IsValidIndex(C) ? Styles[C] : INDEX_NONE;
        Voice[C].Style=Style>=0 && Style<StyleCount(bRoadSport) ? Style : 0;
        if(Style>=0 && Style<StyleCount(bRoadSport))
        {
            ++StyleCounts[Style];
            if(!CapturePath.IsEmpty()) Trace+=FString::Printf(TEXT("engine car=%d style=%d\n"),C+1,Style);
        }
    }

    // Build native wave tables, not pitch-shifted footage. A two-revolution cycle lets
    // us model the firing order, unequal bank paths and subharmonic exhaust resonances.
    Sine.SetNumUninitialized(TableSize+1);
    const int32 Bands=bSingleSeater ? UE_ARRAY_COUNT(AxBandRpm) : UE_ARRAY_COUNT(GtBandRpm);
    static_assert(UE_ARRAY_COUNT(AxBandRpm)==EngineBandCapacity);
    for(int32 S=0;S<StyleCount(bRoadSport);++S)
    {
        if (!bSingleSeater && !bRoadSport) LoadMono(Assets/FString::Printf(TEXT("Audio/engine-texture-%d.wav"),S),EngineTexture[S]);
        if(bRoadSport)
        {
            // Use the average tread width in the existing vehicle spec as a
            // proxy for rolling-noise strength. Missing data uses 265 mm.
            RoadTyreWidth[S]=.265f;
            FString Text;
            TSharedPtr<FJsonObject> Spec;
            const TSharedPtr<FJsonObject> *Tyre=nullptr, *Front=nullptr, *Rear=nullptr;
            double FrontWidth=0., RearWidth=0.;
            if(FFileHelper::LoadFileToString(Text,*(Assets/FString::Printf(TEXT("vehicles/%s.spec.json"),RoadSportRoster::SpecNames[S])))
                && FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Text),Spec) && Spec.IsValid()
                && Spec->TryGetObjectField(TEXT("tyre"),Tyre) && (*Tyre)->TryGetObjectField(TEXT("front"),Front)
                && (*Tyre)->TryGetObjectField(TEXT("rear"),Rear)
                && (*Front)->TryGetNumberField(TEXT("width"),FrontWidth) && (*Rear)->TryGetNumberField(TEXT("width"),RearWidth)
                && FrontWidth>=.10 && FrontWidth<=.60 && RearWidth>=.10 && RearWidth<=.60)
                RoadTyreWidth[S]=float(.5*(FrontWidth+RearWidth));
        }
        for(int32 K=0;K<Bands;++K) { Soft[S][K].SetNumZeroed(TableSize+1); Hard[S][K].SetNumZeroed(TableSize+1); }
    }
    const float* RefRpm=bSingleSeater ? AxBandRpm : GtBandRpm;
    for(int32 S=0;S<StyleCount(bRoadSport);++S)
    {
    const FProfile Model=ProfileFor(bSingleSeater,bRoadSport,S);
    float Real[73]={}, Imag[73]={};
    for(int32 H=1;H<=72;++H)
        for(int32 J=0;J<Model.Pulses;++J)
        {
            const float T=TAU*H*(float(J)/Model.Pulses+Model.Delay[J]);
            Real[H]+=Model.Weights[J]*FMath::Cos(T)/Model.Pulses;
            Imag[H]+=Model.Weights[J]*FMath::Sin(T)/Model.Pulses;
        }
    float ExhaustGain[UE_ARRAY_COUNT(AxBandRpm)][73];
    for(int32 K=0;K<Bands;++K)
        for(int32 H=1;H<=72;++H)
        {
            const float Hz=H*RefRpm[K]/120.f;
            // Give the measured low-order exhaust body room without retiming the firing pulses.
            const float Body=FMath::Lerp(Model.BodyGain,1.f,Ease(100.f,300.f,Hz));
            const float Upper=FMath::Lerp(1.f,Model.UpperGain,Ease(470.f,1350.f,Hz));
            ExhaustGain[K][H]=Body*Upper;
        }
    for(int32 I=0;I<=TableSize;++I)
    {
        const float P=float(I)/TableSize;
        Sine[I]=FMath::Sin(TAU*P);
        for(int32 K=0;K<Bands;++K)
        for(int32 H=1;H<=72;++H)
        {
            const float Hz=H*RefRpm[K]/120.f;
            const float R=.54f+.95f*Resonance(Hz,Model.Low,Model.Low*.46f)+.65f*Resonance(Hz,Model.High,Model.High*.28f);
            float A=(Real[H]*FMath::Cos(TAU*P*H)-Imag[H]*FMath::Sin(TAU*P*H))*ExhaustGain[K][H];
            // Avoid high-band aliasing at maximum positive Doppler; high-RPM response
            // stays smooth even when the car crosses the microphone's position.
            if(bSingleSeater) A*=1.f-Ease(14300.f,18100.f,Hz);
            const float LowCut=FMath::Square(Hz)/(FMath::Square(Hz)+FMath::Square(90.f));
            Soft[S][K][I]+=A*.87f*R*LowCut/FMath::Pow(float(H),.43f)/(1.f+FMath::Square(Hz/(Model.Damping*(590.f+K*205.f))));
            Hard[S][K][I]+=A*1.07f*R*LowCut/FMath::Pow(float(H),.34f)/(1.f+FMath::Square(Hz/(Model.Damping*(1430.f+K*495.f))));
        }
    }
    }
    for(int32 I=0;I<MaxCars;++I)
    {
        auto& V=Voice[I];
        V.Phase=Wrap(I*.381966f);
        V.TexturePos=Wrap(I*.618034f)*EngineTexture[V.Style].Num();
    }
    OutputOwner=Owner;
    if(FParse::Param(FCommandLine::Get(),TEXT("SimAppSurround51"))) bSurround=true;
    if(FParse::Param(FCommandLine::Get(),TEXT("SimAppNoSurround51"))) bSurround=false;
    CreateOutput();
}

void FRaceAudio::CreateOutput()
{
    AActor* Owner=OutputOwner.Get();
    if(!Owner) return;
    if(FApp::CanEverRenderAudio() && !FParse::Param(FCommandLine::Get(),TEXT("nosound")))
    {
        auto* A=NewObject<UAudioComponent>(Owner);
        auto* W=NewObject<URaceOutputWave>(A);
        // 2 = stereo (default). 6 = 5.1 in the mixer's order FL FR FC LFE SL SR.
        W->NumChannels=OutputChannels(); W->SetSampleRate(Rate);
        W->Duration=INDEFINITELY_LOOPING_DURATION; W->bLooping=true;
        W->VirtualizationMode=EVirtualizationMode::PlayWhenSilent;
        A->bAutoActivate=false;
        A->bAllowSpatialization=false;
        A->bIsUISound=true;
        A->SetSound(W);
        Owner->AddInstanceComponent(A);
        A->RegisterComponent();
        if(FParse::Param(FCommandLine::Get(),TEXT("SimAppAudioSilentDeviceCheck")))
        {
            FApp::SetUnfocusedVolumeMultiplier(1.f);
            FApp::SetVolumeMultiplier(1.f);
            A->SetVolumeMultiplier(.008f);
        }
        Component=A; Stream=W;
    }
}

void FRaceAudio::SetupAcoustics(const FTrackGeometry& Track,const FString& Assets)
{
    AcousticWalls.Reset(); AcousticBays.Reset(); LocalWalls.Reset(); bHaveWallQuery=false;
    for(const auto& Strip:Track.VenueWalls)
    for(int32 I=1;I<Strip.Points.Num();++I)
    {
        const auto& L=Strip.Points[I-1];
        const auto& R=Strip.Points[I];
        const FVector A=FVector(L.Bottom.X,L.Bottom.Z,L.Bottom.Y)*100.;
        const FVector B=FVector(R.Bottom.X,R.Bottom.Z,R.Bottom.Y)*100.;
        if(FVector::DistSquared2D(A,B)>1.)
            AcousticWalls.Add({A,B,L.Top.Y*100.,R.Top.Y*100.});
    }
    FString PitText;
    if(!FFileHelper::LoadFileToString(PitText,*(Assets/TEXT("tracks/aoyama_ring.pit.json")))) return;
    TSharedPtr<FJsonObject> Pit;
    if(!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(PitText),Pit) || !Pit.IsValid()) return;
    double First=0.,Spacing=0.,Count=0.,Box=0.,Half=0.;
    if(!Pit->TryGetNumberField(TEXT("box_first_s"),First) || !Pit->TryGetNumberField(TEXT("box_spacing_m"),Spacing)
        || !Pit->TryGetNumberField(TEXT("box_count"),Count) || !Pit->TryGetNumberField(TEXT("box_t"),Box)
        || !Pit->TryGetNumberField(TEXT("bay_half_width"),Half)
        || !FMath::IsFinite(First) || !FMath::IsFinite(Box) || !FMath::IsFinite(Half)
        || !FMath::IsFinite(Count) || Count<1. || Count>48. || !FMath::IsFinite(Spacing) || Spacing<9. || Spacing>35.) return;
    double Front=FMath::Max(Box+Half+5.,28.), AuthoredFront=0.;
    if(Pit->TryGetNumberField(TEXT("garage_front_t"),AuthoredFront) && FMath::IsFinite(AuthoredFront) && AuthoredFront>=Box+Half)
        Front=AuthoredFront;
    for(int32 I=0;I<int32(Count);++I)
    {
        const double S=First+Spacing*I;
        const FVector Base=Track.ToUe(S,Front);
        AcousticBays.Add({Base,(Track.ToUe(S+.8,Front)-Track.ToUe(S-.8,Front)).GetSafeNormal2D(),
            (Track.ToUe(S,Front+1.)-Base).GetSafeNormal2D(),float(Spacing*49.2)});
    }
}

void FRaceAudio::RefreshAcousticWalls(const FVector& Ear)
{
    if(bHaveWallQuery && FVector::DistSquared2D(Ear,WallQueryAt)<FMath::Square(240.)) return;
    bHaveWallQuery=true; WallQueryAt=Ear; LocalWalls.Reset();
    constexpr double Limit=3900.;
    for(int32 I=0;I<AcousticWalls.Num();++I)
    {
        const auto& W=AcousticWalls[I];
        if(Ear.X<FMath::Min(W.A.X,W.B.X)-Limit || Ear.X>FMath::Max(W.A.X,W.B.X)+Limit
            || Ear.Y<FMath::Min(W.A.Y,W.B.Y)-Limit || Ear.Y>FMath::Max(W.A.Y,W.B.Y)+Limit) continue;
        LocalWalls.Add(I);
    }
}

float FRaceAudio::PitRoomWeight(const FVector& Ear) const
{
    float Weight=0.f;
    for(const auto& Bay:AcousticBays)
    {
        const FVector D=Ear-Bay.Front;
        if(FMath::Abs(D.X)>2800. || FMath::Abs(D.Y)>2800. || D.Z<-95. || D.Z>530.) continue;
        const float X=float(FMath::Abs(FVector::DotProduct(D,Bay.Along)));
        const float Y=float(FVector::DotProduct(D,Bay.Lateral));
        // Porch blending: outside on the apron reflections are already audible,
        // then strongest under the actual canopy, not over its roof.
        const float Near=1.f-Ease(Bay.HalfWidth,Bay.HalfWidth+330.f,X);
        const float Depth=Ease(-1320.f,-75.f,Y)*(1.f-Ease(1070.f,1450.f,Y));
        const float Height=1.f-Ease(322.f,505.f,float(D.Z));
        Weight=FMath::Max(Weight,Near*Depth*Height);
    }
    return Weight;
}

float FRaceAudio::BarrierWeight(const FVector& Ear,const FVector& Source) const
{
    // Steel mesh alone barely shadows audio. A concrete lower face on the
    // source/receiver line matters substantially more than the catch fence.
    if(FVector::DistSquared2D(Ear,Source)>FMath::Square(17600.)) return 0.f;
    const auto Cross=[](const FVector& A,const FVector& B){return A.X*B.Y-A.Y*B.X;};
    const FVector Ray=Source-Ear;
    float Weight=0.f;
    for(int32 Index:LocalWalls)
    {
        const auto& W=AcousticWalls[Index];
        const FVector Segment=W.B-W.A, D=W.A-Ear;
        const double Den=Cross(Ray,Segment);
        if(FMath::Abs(Den)<1.e-6) continue;
        const double U=Cross(D,Segment)/Den, V=Cross(D,Ray)/Den;
        if(U<=0. || U>=1. || V<0. || V>1.) continue;
        const double H=Ear.Z+Ray.Z*U, Top=FMath::Lerp(W.TopA,W.TopB,V);
        const double Bottom=FMath::Lerp(W.A.Z,W.B.Z,V);
        if(H<Bottom-60. || H>Top+138.) continue;
        const float Above=float(H-Top);
        Weight=FMath::Max(Weight,Above<0.f ? .92f : .16f*(1.f-Ease(6.f,138.f,Above)));
    }
    return Weight;
}

void FRaceAudio::LoadMono(const FString& File,TArray<float>& Out)
{
    TArray<uint8> Bytes;
    if(!FFileHelper::LoadFileToArray(Bytes,*File)) return;
    // A file that is there but cannot be used is reported (it was dropped without a word before).
    if(Bytes.Num()>Rate*10*2+4096)
    {
        UE_LOG(LogRaceSpectator,Warning,TEXT("SIMAPP audio skipped %s: %d bytes, longer than 10 s of 48 kHz 16-bit mono"),*File,Bytes.Num());
        return;
    }
    FWaveModInfo W;
    if(!W.ReadWaveInfo(Bytes.GetData(),Bytes.Num()) || *W.pChannels!=1 ||
        *W.pBitsPerSample!=16 || *W.pSamplesPerSec!=Rate)
    {
        UE_LOG(LogRaceSpectator,Warning,TEXT("SIMAPP audio skipped %s: not a 48 kHz 16-bit mono WAV"),*File);
        return;
    }
    const auto* Data=reinterpret_cast<const int16*>(W.SampleDataStart);
    Out.Reserve(W.SampleDataSize/2);
    for(uint32 I=0;I<W.SampleDataSize/2;++I) Out.Add(Data[I]/32768.f);
}

uint8 FRaceAudio::Ground(const FVector& Hub,double Radius,const FTrackGeometry& Track,double S) const
{
    if(const auto* Indices=Cells.Find(Cell(Hub)))
    {
        uint8 Answer=0;
        for(int32 I:*Indices)
        {
            const auto& P=Patches[I];
            // Try both indexed triangles. These points come from exactly the venue data
            // used for drawing the kerbs, paved runoff and gravel, never from brake input.
            for(const FIntVector& Ix : {FIntVector(0,1,2),FIntVector(1,3,2)})
            {
                const FVector A=P.P[Ix.X], B=P.P[Ix.Y], C=P.P[Ix.Z];
                const auto Side=[](const FVector& L,const FVector& M,const FVector& N)
                { return (M.X-L.X)*(N.Y-L.Y)-(M.Y-L.Y)*(N.X-L.X); };
                const double Area=Side(A,B,C);
                if(FMath::Abs(Area)<.01) continue;
                const double U=Side(B,C,Hub)/Area, V=Side(C,A,Hub)/Area, W=1.-U-V;
                if(FMath::Min3(U,V,W)<-.012) continue;
                const double Gap=Hub.Z-(A.Z*U+B.Z*V+C.Z*W);
                if(Gap<Radius-19. || Gap>Radius+9.) continue;
                if(!Answer || P.Kind==1) Answer=P.Kind;
            }
        }
        if(Answer) return Answer;
    }
    const auto St=Track.At(S);
    const FVector M=FVector(St.Pos.X,St.Pos.Z,St.Pos.Y)*100.;
    const FVector L=FVector(St.Lateral.X,St.Lateral.Z,St.Lateral.Y);
    const FVector N=FVector(St.Normal.X,St.Normal.Z,St.Normal.Y);
    const double T=FVector::DotProduct(Hub-M,L)*.01, Gap=FVector::DotProduct(Hub-M,N);
    const double Edge=T>=0 ? T-St.WidthLeft : -T-St.WidthRight;
    if(Edge>=0. && Edge<1.2 && Gap>Radius-14. && Gap<Radius+7.)
        for(double A : {-24.,-12.,0.,12.,24.})
            if(FMath::Abs(Track.At(S+A).Curvature)>1./300.) return 1;
    return 0;
}

float FRaceAudio::Sample(const TArray<float>& Wave,float Phase) const
{
    const float At=Phase*TableSize;
    const int32 I=FMath::Min(int32(At),TableSize-1);
    return FMath::Lerp(Wave[I],Wave[I+1],At-I);
}
float FRaceAudio::Noise()
{
    Random^=Random<<13; Random^=Random>>17; Random^=Random<<5;
    return (float(Random>>8)/8388608.f)-1.f;
}
void FRaceAudio::SetWetness(float Value)
{
    const float Setting=FMath::IsFinite(Value)?Sat(Value):0.f;
    if(Setting<=0.f && Wetness>0.f)
    {
        RainGlass=RainTargetGlass=RainTick=0.f;
        RainCountdown=0;
        for(auto& V:Voice) V.WetRoad=V.WetRoadEnvelope=0.f;
    }
    Wetness=Setting;
}
void FRaceAudio::ReplayCut(double LiveSeconds)
{
    const int64 Live=FMath::FloorToInt64(LiveSeconds*SimFrameHz+1.e-7);
    if(!ReplayVoice.bActive && !bRecapShown) InsertSince=Live;
    // Back to the live picture in the middle of the analyst's line: it names nobody, so it is said to its end.
    bCarryLine=ReplayVoice.bActive && ReplayVoice.bPlayed && Speech==ESpeech::Broadcast && Clip>=0 && ActiveVoice && !QueuedVoice;
    if(bCarryLine)
    {
        ReplayVoice.bCarried=true;
        CastFrom=Live; ClipEndFrame=Live+(ActiveVoice->PCM.Num()-ClipIndex+Rate/SimFrameHz-1)/(Rate/SimFrameHz);
    }
    ResetSpeechAtReplay(Live);
    // Discontinuity clears the speech once more, so the kept values go through it.
    const FSpeechMemory Keep=SpeechMemory();
    Discontinuity();
    RestoreSpeechMemory(Keep);
}

void FRaceAudio::Discontinuity()
{
    ++SeekCount; LastFrame=-1; bHaveListener=false;
    ResetSpeech();
    Master=0.f; Cheer=0.f; PAKind=-1; PAIndex=0;
    VenuePA.StopSpeaking();
    ClearVenueSpeakers();
    RainGlass=RainTargetGlass=RainTick=0.f; RainCountdown=0;
    RainRandom=0xe93481a5u^uint32(VoiceSeed); if(!RainRandom) RainRandom=1u;
    for(auto& V:Voice)
    {
        for(int32 S=0;S<2;++S)
            V.RoadK[S]=V.RoadS[S]=V.RoadBreak[S]=V.RoadEnvelope[S]=V.RoadTone[S]=V.ScrubEnv[S]=V.KerbEdge[S]=0.f;
        V.bContactCabin=false;
        V.WetRoad=V.WetRoadEnvelope=0.f;
        V.Pop=V.Shift=V.Amp=V.GearAmp=V.Kerb=V.Gravel=V.Slip=V.Smooth=V.Rasp=V.KerbOut=V.GravelOut=V.SlipOut=0.f;
        V.ShiftPitch=V.DownStrength=V.DownPhase=0.f; V.DownAge=1.f;
        V.Cut=V.Spool=V.Intake=V.EdgeLow=V.Texture=V.Lift=0.f; V.Rev=V.TRpm; V.Dop=V.TDop; V.PreviousLoad=V.Load=V.TLoad;
    }
    if(RefL.Num()) FMemory::Memzero(RefL.GetData(),RefL.Num()*sizeof(float));
    if(RefR.Num()) FMemory::Memzero(RefR.GetData(),RefR.Num()*sizeof(float));
    RefAt=0;
    FormulaPackL=FormulaPackR=FormulaPackTargetL=FormulaPackTargetR=0.f;
    if(auto* W=Stream.Get(); W && !bCarryLine) { W->ResetRaceAudio(); LastQueued=0; }
    HeardRoom=TargetRoom=0.f; CutFade=0; bHaveWallQuery=false;
}

void FRaceAudio::Dispatch(const FSimRecording& Rec,int64 From,int64 To,int64 Finish,int32 Cabin)
{
    for(int64 I=FMath::Max<int64>(1,From+1);I<=To;++I)
    {
        const auto& A=Rec.Get(I-1);
        const auto& B=Rec.Get(I);
        if(B.SimTick>=B.GreenTick && A.SimTick<A.GreenTick)
        {
            ++StartEvents; Cheer=.75f; PAKind=VenuePA.IsLoaded() || (Speech==ESpeech::Broadcast && HasCue(ECall::RaceGreen,BroadcastMask)) ? -1 : 0; PAIndex=0; PAClock=0.f;
        }
        if(I==Finish)
        {
            ++FinishEvents; Cheer=1.f; PAKind=VenuePA.IsLoaded() || (Speech==ESpeech::Broadcast && HasCue(ECall::RaceFinish,BroadcastMask)) ? -1 : 1; PAIndex=0; PAClock=0.f;
        }
        for(int32 C=0; C<FMath::Min(int32(B.CarCount),MaxCars);++C)
        {
            auto& V=Voice[C];
            if(B.AfterfireAge[C]==1 && B.AfterfirePower[C]>.02f && V.TAmp>.0025f)
            {
                ++PopEvents; V.Pop=1.f; V.PopSize=B.AfterfirePower[C];
                if(!CapturePath.IsEmpty())
                    Trace+=FString::Printf(TEXT("fire tick=%lld car=%d audio_s=%.3f\n"),I,C+1,Capture.Num()/2./Rate);
            }
            if(A.Gear[C]<=0 || B.Gear[C]<=0 || A.Gear[C]==B.Gear[C] || V.TAmp<.001f) continue;
            const bool bDown=B.Gear[C]<A.Gear[C], bCabin=C==Cabin;
            if(bDown && bCaptureNoDownshift) continue;
            ++StyleShifts[V.Style];
            V.Shift=1.f; V.ShiftPitch=bDown ? -1.f : 1.f;
            V.DownAge=bDown ? 0.f : 1.f;
            V.DownPhase=0.f;
            V.DownStrength=bDown ? FMath::Lerp(.66f,1.f,Ease(130.f,1900.f,float(B.EngineRpm[C]-A.EngineRpm[C]))) : 0.f;
            if(bDown) { if(bCabin) ++DownCabinEvents; else ++DownTrackEvents; }
            else { if(bCabin) ++UpCabinEvents; else ++UpTrackEvents; }
            if(bCabin) ++ShiftEvents; // keep legacy cabin-only total
            if(!CapturePath.IsEmpty())
                Trace+=FString::Printf(TEXT("shift tick=%lld car=%d audio_s=%.4f dir=%s from=%d to=%d cabin=%d dist=%.2f gain=%.5f rpm_before=%.0f rpm_after=%.0f\n"),
                    I,C+1,Capture.Num()/2./Rate,bDown?TEXT("down"):TEXT("up"),A.Gear[C],B.Gear[C],bCabin,V.TRange,V.TAmp,
                    A.EngineRpm[C],B.EngineRpm[C]);
        }
    }
}

// structure-allow: 車ごとの合成音の追加で超過。挙動を変えないため今は分けず、RaceAudio の分割で解消する（docs/ue-architecture.md）
void FRaceAudio::Update(const FSimRecording& Rec,double Time,double Dt,double Speed,bool bRunning,
    const FTransform& Listener,int32 Cabin,int64 Finish,bool bBroadcast,uint32 RaceLaps,TConstArrayView<SimPassEvent> Passes,bool bGridPreview)
{
    if(!bEnabled || Sine.IsEmpty() || !Rec.NumPublished()) return;
    bRunning=bRunning && Speed<3.99 && (!bMuted || HasSubtitles());
    if(!bRunning && bWasAudible) Discontinuity();
    bWasAudible=bRunning;
    if(GridFrame<0 && !bGridTicked) EndGridTalk();
    bGridTicked=false;
    const double Tick=Time*SimFrameHz;
    const int64 I=FMath::Clamp<int64>(FMath::FloorToInt64(Tick+1.e-7),0,Rec.NumPublished()-1);
    // Real rewinds allow the old race fact again. Under-run pauses and
    // listener changes can reset the mixer without moving the replay back.
    const bool bReplayNow=ReplayVoice.bActive || bRecapShown;
    if(!bReplayNow && I+SimFrameHz<LatestSpeechFrame)
    {
        if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
            VoiceTrace+=FString::Printf(TEXT("voice_history_reset tick=%lld latest=%lld reason=1\n"),I,LatestSpeechFrame);
        ResetRadioFactHistory();
        ResetBroadcastHistory();
        VenuePA.ResetHistory();
        LatestSpeechFrame=I;
    }
    else if(!bReplayNow) LatestSpeechFrame=FMath::Max(LatestSpeechFrame,I);
    const int64 J=FMath::Min(I+1,Rec.NumPublished()-1);
    const auto& A=Rec.Get(I); const auto& B=Rec.Get(J);
    const auto& P=Rec.Get(FMath::Max<int64>(0,I-2));
    const auto& N=Rec.Get(FMath::Min(I+2,Rec.NumPublished()-1));
    const float T=float(FMath::Clamp(Tick-I,0.,1.));
    const double DeltaSim=(N.SimTick>P.SimTick) ? (N.SimTick-P.SimTick)/60. : 1./60.;
    const FVector Eye=Listener.GetLocation(), Right=Listener.GetRotation().GetRightVector();
    FVector EyeV=FVector::ZeroVector;
    const bool bAcousticCut=!bReferenceAcoustics && bHaveListener && FVector::DistSquared(LastListener,Eye)>FMath::Square(850.);
    if(bAcousticCut && bRunning) { CutFade=Rate/7; ++CutCount; }
    if(bHaveListener && !bAcousticCut && Dt>1.e-4 && Dt<.16 && Speed>.0)
        EyeV=((Eye-LastListener)*(.01/(Dt*Speed))).GetClampedToMaxSize(110.);
    LastListener=Eye; bHaveListener=true;
    TargetRoom=!bReferenceAcoustics && Cabin<0 ? PitRoomWeight(Eye) : 0.f;
    if(!bReferenceAcoustics && Cabin<0) RefreshAcousticWalls(Eye);
    const double ToGreen=A.GreenTick==TNumericLimits<uint64>::Max()
        ? (120.0-double(A.SimTick))/SimFrameHz : double(int64(A.GreenTick)-int64(A.SimTick))/SimFrameHz;
    bool bGridRev=false,bBehindWall=false;
    TargetSceneGain=GetVolume(Cabin>=0 ? ERaceAudioBus::Cabin : ERaceAudioBus::Live);
    const ESpeech Mode=!bRunning || !FMath::IsNearlyEqual(Speed,1.) ? ESpeech::Off
        : Cabin>=0 ? (HasSubtitles() || (bRadioEnabled && GetVolume(ERaceAudioBus::Radio)>.001f) ? ESpeech::Radio : ESpeech::Off)
        : ((bBroadcast || ReplayVoice.bActive) && (HasSubtitles() || (bCommentaryEnabled && GetVolume(ERaceAudioBus::Commentary)>.001f)) ? ESpeech::Broadcast : ESpeech::Off);
    const int32 SpeechTarget=Mode==ESpeech::Radio ? Cabin : INDEX_NONE;
    if(Speech!=Mode || SpeechCar!=SpeechTarget || I<LastFrame || I-LastFrame>48)
    {
        if(Speech!=Mode || SpeechCar!=SpeechTarget)
        {
            if(!CapturePath.IsEmpty()) Trace+=FString::Printf(TEXT("speech_mode mode=%d tick=%lld car=%d\n"),int32(Mode),I,SpeechTarget+1);
            if((Clip>=0 || SpeechDuck>0.001f) && Stream.IsValid()) { Stream->ResetRaceAudio(); LastQueued=0; }
        }
        // A replay starting or ending resets the mixer but is not a rewind of the race: what the broadcast has said
        // and when it said it carries over (docs/commentary-phase456.md 4.1).
        if(Mode!=ESpeech::Broadcast) bCarryLine=false;
        if(bReplayNow!=bPrevReplay) ResetSpeechAtReplay(I); else ResetSpeech();
        Speech=Mode; SpeechCar=SpeechTarget;
        // Do not attribute earlier frames or another car's cue to the new view.
    }
    else if(Mode==ESpeech::Broadcast && ReplayVoice.bActive) DispatchReplay(Rec,I,Time);
    else if(Mode!=ESpeech::Off && LastFrame>=0) DispatchSpeech(Rec,LastFrame,I,Finish,Cabin,RaceLaps,Passes);
    // With a contextual deck the first spoken broadcast is the green flag,
    // not a second, fixed preview talking over the start of the same race.
    // A legacy bank keeps its original preview and format cues verbatim.
    if(bGridPreview && !bGridPreviewPlayed && Mode==ESpeech::Broadcast && !HasOpeningDeck(RaceOpeningCue(RaceLaps)))
        bGridPreviewPlayed=PlaySpeech(Wetness>.5f ? Situational(ECall::CastGridPreviewWet) : ECall::CastGridPreview,3,I,INDEX_NONE);
    if(I<LastFrame || I-LastFrame>48) LastFrame=-1;
    const bool bReplayEnded=bPrevReplay && !bReplayNow;
    bPrevReplay=bReplayNow; bCarryLine=false;
    double Score[MaxCars]={};
    float BestDistance=2000.f;
    float Gain[MaxCars]={}, AmpSum=0., Weighted=0.;
    int32 Used=0;
    bCaptureSoloValid=!CapturePath.IsEmpty() && Solo>=0 && Solo<int32(A.CarCount) && A.Status[Solo].run_state!=SIM_RUN_WITHDRAWN;
    for(int32 C=0;C<MaxCars;++C)
    {
        auto& V=Voice[C]; V.TAmp=0.; V.TFence=0.f;
        if(C>=int32(A.CarCount) || (Solo>=0 && C!=Solo) || A.Status[C].run_state==SIM_RUN_WITHDRAWN) continue;
        const auto Rot=SimCoords::ToUeRotation(A.Body[C].orientation);
        const FVector CA=SimCoords::ToUeLocation(A.Body[C].position), CB=SimCoords::ToUeLocation(B.Body[C].position);
        const FVector Pos=FMath::Lerp(CA,CB,T)-Rot.GetForwardVector()*120.;
        const FVector Ray=Pos-Eye, Dir=Ray.GetSafeNormal();
        const FVector Vel=(SimCoords::ToUeLocation(N.Body[C].position)-SimCoords::ToUeLocation(P.Body[C].position))*(.01/DeltaSim);
        const float Range=float(Ray.Size()*.01);
        V.TRange=Range;
        BestDistance=FMath::Min(BestDistance,Range);
        V.TSpeed=FMath::Lerp(float(A.Status[C].speed_mps),float(B.Status[C].speed_mps),T);
        V.TRpm=FMath::Clamp(FMath::Lerp(float(A.EngineRpm[C]),float(B.EngineRpm[C]),T),0.f,bSingleSeater ? 12200.f : 9600.f);
        if(!CapturePath.IsEmpty())
            CaptureRecordedRpm[C]=FMath::Lerp(float(A.EngineRpm[C]),float(B.EngineRpm[C]),T);
        V.TLoad=Sat(FMath::Lerp(float(A.Pedals[C].throttle),float(B.Pedals[C].throttle),T));
        if(!bReferenceAcoustics && bRunning && ToGreen>0. && ToGreen<=2.1 && FMath::Abs(V.TSpeed)<1.4f && Range<210.f
            && A.Status[C].run_state==SIM_RUN_RUNNING && A.Status[C].pit_phase==SIM_PIT_RACING)
        {
            // The cars are already idling. Stagger only the audible throttle
            // anticipation as the real recorded grid lights count down.
            const float Fade=Ease(.075f,.21f,float(ToGreen));
            const uint64 Key=(VoiceSeed^(0x9e3779b97f4a7c15ull*uint64(C+1)));
            const float Slot=float((Key^(Key>>27))%997ull)/997.f;
            const float Onset=1.48f-.91f*Slot;
            const float Stage=Fade*Ease(0.f,.30f,Onset-float(ToGreen));
            const float AudibleRpm=1050.f+Stage*(930.f+1100.f*(1.f-Slot));
            V.TRpm=FMath::Max(V.TRpm,AudibleRpm);
            V.TLoad=FMath::Max(V.TLoad,Stage*(.19f+.14f*Slot));
            bGridRev|=Stage>.1f;
        }
        V.TFence=!bReferenceAcoustics && Cabin<0 ? BarrierWeight(Eye,Pos) : 0.f;
        bBehindWall|=(V.TFence>.1f && Range<120.f);
        V.TGear=float(FMath::Clamp(A.Gear[C],0,bSingleSeater ? 8 : 7));
        V.TCabin=C==Cabin ? 1.f : 0.f;
        V.TPan=C==Cabin ? -.16f : FMath::Clamp(float(FVector::DotProduct(Right,Dir)),-.96f,.96f);
        // 5.1 only: how far in front of the listener. The stereo mix never reads it.
        V.TFront=C==Cabin ? .85f : Sat(.5f+.5f*float(FVector::DotProduct(Listener.GetRotation().GetForwardVector(),Dir)));
        V.TRear=Sat(.5f+.5f*float(FVector::DotProduct(-Dir,-Rot.GetForwardVector())));
        V.TDop=C==Cabin ? 1.f : FMath::Clamp(float((343.+FVector::DotProduct(EyeV,Dir))/
            (343.+FVector::DotProduct(Vel,Dir))),.76f,1.28f);
        // Separate an approaching quieter/front-obscured engine from the stronger,
        // brighter exhaust after the camera is alongside. Do not angle-gate a cabin.
        const auto& Profile=FamilyFor(bSingleSeater,bRoadSport,V.Style);
        const float RearArc=Ease(.47f,.94f,V.TRear);
        const float FrontArc=1.f-Ease(.06f,.53f,V.TRear);
        const float Direction=FMath::Lerp(FMath::Lerp(Profile.Side,Profile.Front,FrontArc),Profile.Rear,RearArc);
        // Broadcast cameras retain near passes as recorded, but give the
        // approaching pack a little more weight before it reaches the camera.
        // This branch is independent of K/commentary and never touches the cabin.
        const float LiveLift=bBroadcast && Cabin<0
            ? 1.f+(bSingleSeater?.22f:.43f)*Ease(18.f,95.f,Range)*(1.f-.60f*Ease(325.f,620.f,Range)) : 1.f;
        const float G=C==Cabin ? .87f : TrackEngineGain(Range)*LiveLift*Direction*(Cabin>=0?.29f:1.f)*(1.f-.21f*V.TFence);
        Gain[C]=V.TRpm>240.f ? G : G*.15f;
        Score[C]=Gain[C]*(C==Cabin ? 4. : 1.)*(V.Amp>.003f ? 1.10 : 1.);
        AmpSum+=Gain[C]; Weighted+=Gain[C]*V.TRpm;
    }
    bool K=false,G=false,L=false,bWetRolling=false;
    RainTargetGlass=0.f;
    if(Wetness>0.f) for(auto& V:Voice) V.WetRoad=0.f;
    bool bBrakeScrub=false;
    for (FVoice& V:Voice)
    {
        V.bContactCabin=false;
        for (int32 S=0;S<2;++S) {V.RoadK[S]=V.RoadS[S]=V.RoadBreak[S]=0.f;}
    }
    for(;Used<VoiceLimit;++Used)
    {
        int32 C=INDEX_NONE;
        for(int32 Q=0;Q<MaxCars;++Q)
            if(Score[Q]>.001 && (C==INDEX_NONE || Score[Q]>Score[C])) C=Q;
        if(C==INDEX_NONE) break;
        Score[C]=0.;
        auto& V=Voice[C];
        V.TAmp=Gain[C];
        if(bRunning) ++StyleBlocks[V.Style];
        V.TSpeed=FMath::Abs(V.TSpeed);
        float Kerb=0, Gravel=0, Slide=0;
        if(bRunning && V.TSpeed>5.f)
        {
            if(Geometry)
                for(int32 W=0;W<4;++W)
                {
                    const FVector Hub=SimCoords::ToUeLocation(A.Wheel[C*4+W].position);
                    const double Offset=bSingleSeater ? (W<2 ? 1.836 : -1.564) : (W<2 ? 1.375 : -1.375);
                    const int32 Kind=Ground(Hub,W<2 ? (bSingleSeater ? 35.25f : FrontRadius) : RearRadius,*Geometry,A.Status[C].s+Offset);
                    if(Kind==1) Kerb+=.25f; else if(Kind==2) Gravel+=.25f;
                }
            const FQuat Rot=SimCoords::ToUeRotation(A.Body[C].orientation);
            const FVector Vcm=(SimCoords::ToUeLocation(N.Body[C].position)-SimCoords::ToUeLocation(P.Body[C].position))*(.01/DeltaSim);
            const double Lateral=FMath::Abs(FVector::DotProduct(Rot.GetRightVector(),Vcm));
            Slide=Ease(1.7f,7.1f,Lateral)*Ease(7.f,19.f,V.TSpeed)*(1.f-.78f*Gravel);
            // Estimate driven-wheel overspeed / lock from wheel spin, only at the frame
            // rate where the rotation delta stays below pi, and not on loose gravel.
            if(I>0 && V.TSpeed<53.f && V.TSpeed>9.f)
            {
                const auto& Prev=Rec.Get(I-1);
                const FQuat BodyOld=SimCoords::ToUeRotation(Prev.Body[C].orientation);
                for(int32 W=2;W<4;++W)
                {
                    const FQuat Now=Rot.Inverse()*SimCoords::ToUeRotation(A.Wheel[C*4+W].orientation);
                    const FQuat Before=BodyOld.Inverse()*SimCoords::ToUeRotation(Prev.Wheel[C*4+W].orientation);
                    const FQuat Delta=Now*Before.Inverse();
                    const float WheelMps=2.f*FMath::Atan2(FMath::Abs(float(Delta.Y)),FMath::Abs(float(Delta.W)))*.355f*60.f;
                    if(WheelMps<61.f) Slide=FMath::Max(Slide,.65f*Ease(4.f,18.f,FMath::Abs(WheelMps-V.TSpeed))*(1.f-Gravel));
                }
            }
        }
        V.bContactCabin=C==Cabin && A.bWheelAudio && !bReferenceCabinContacts;
        if(V.bContactCabin && bRunning)
        {
            const float Brake=Sat(float(A.Pedals[C].brake));
            const float SpeedMask=Ease(5.f,19.f,V.TSpeed);
            for(int32 W=0;W<4;++W)
            {
                const uint16 S=A.WheelAudio[C][W];
                const uint16 Kind=S&7u;
                const float Load=float((S>>3)&63u)/63.f, Slip=float(S>>9)*(.45f/127.f);
                const int32 Side=W%2;
                if(Kind==2)
                    V.RoadK[Side]+=Load*Ease(2.f,18.f,V.TSpeed)*(W<2 ? .68f:.47f);
                if(Kind==1 || Kind==2 || Kind==5)
                {
                    const float Rub=Load*Ease(.065f,.23f,Slip)*SpeedMask;
                    V.RoadS[Side]+=Rub*(W<2 ? .55f:.32f);
                    if(W<2) V.RoadBreak[Side]+=Rub*Ease(.12f,.64f,Brake);
                }
            }
            for(int32 Side=0;Side<2;++Side)
            {
                if(V.RoadK[Side]>.13f)
                {
                    ++CabinKerbCount[Side];
                    K=true;
                }
                L|=V.RoadS[Side]>.16f;
                bBrakeScrub|=V.RoadBreak[Side]>.09f;
            }
        }
        if(Wetness>0.f && bRunning)
        {
            // Codec contact kinds 1/2/5: asphalt, kerb and pit service pavement.
            // Do not give a hung or unloaded tyre the sound of a road spray jet.
            float Contact=1.f-.85f*Gravel, SlipWet=0.f;
            if(A.bWheelAudio)
            {
                Contact=0.f;
                for(int32 W=0;W<4;++W)
                {
                    const uint16 State=A.WheelAudio[C][W], Kind=State&7u;
                    if(Kind!=1 && Kind!=2 && Kind!=5) continue;
                    const float Load=float((State>>3)&63u)/63.f;
                    Contact+=.25f*FMath::Sqrt(Load);
                    SlipWet+=.25f*Load*Ease(.025f,.20f,float(State>>9)*(.45f/127.f));
                }
            }
            V.WetRoad=Wetness*Sat(Contact+.35f*SlipWet)*Ease(2.f,56.f,V.TSpeed)*(1.f-.36f*V.TFence);
            bWetRolling|=V.WetRoad>.025f;
            if(C==Cabin)
                RainTargetGlass=Wetness*(.75f+.25f*Ease(5.f,47.f,V.TSpeed));
        }
        V.Kerb=V.bContactCabin ? 0.f : Kerb;
        V.Slip=V.bContactCabin ? 0.f : Slide;
        V.Gravel=Gravel;
        K|=Kerb>.0f; G|=Gravel>.0f; L|=Slide>.16f;
    }
    MaxVoices=FMath::Max(MaxVoices,Used);
    if(bRunning)
    {
        if(bWetRolling) ++RainRoadBlocks;
        if(RainTargetGlass>.001f) ++RainGlassBlocks;
        if(TargetRoom>.14f) ++PitRoomBlocks;
        if(bBehindWall) ++FenceBlocks;
        if(bGridRev) ++GridRevBlocks;
        if(bBrakeScrub) ++CabinBrakeScrubBlocks;
        if(!CapturePath.IsEmpty() && Cabin>=0 && I/12!=LastFrame/12 && Voice[Cabin].bContactCabin)
        {
            const auto& V=Voice[Cabin];
            Trace+=FString::Printf(TEXT("cabin_contact tick=%lld style=%d kL=%.3f kR=%.3f scrubL=%.3f scrubR=%.3f brakeL=%.3f brakeR=%.3f\n"),
                I,V.Style,V.RoadK[0],V.RoadK[1],V.RoadS[0],V.RoadS[1],V.RoadBreak[0],V.RoadBreak[1]);
        }
    }
    DistantT=Sat((AmpSum-.40f)*.12f)*.018f + .014f*TrackEngineGain(BestDistance);
    if(Cabin>=0) DistantT*=.22f;
    if(Solo>=0) DistantT=0.f;
    bFormulaExterior=bSingleSeater && Cabin<0;
    FormulaPackTargetL=FormulaPackTargetR=0.f;
    if(bFormulaExterior && Solo<0)
    {
        // Cars outside the direct voice budget still belong to the field. A continuous,
        // stereo, diffuse bed complements (does not duplicate) the six direct voices.
        float EnergyL=0.f, EnergyR=0.f, RpmEnergy=0.f, Energy=0.f;
        int32 High=0, HighMask=0;
        for(int32 C=0;C<MaxCars;++C)
        {
            const auto& V=Voice[C];
            if(V.TAmp>.001f && V.TRpm>7750.f) { ++High; HighMask|=1<<V.Style; }
            if(Gain[C]<=.001f || V.TRpm<240.f) continue;
            const float Direct=Sat(FMath::Max(V.Amp,V.TAmp*.76f)/Gain[C]);
            const float R=FMath::Square(Gain[C])*Ease(12.f,80.f,V.TRange)
                *(1.f-.91f*Direct)*(.30f+.70f*V.TLoad);
            EnergyL+=R*(.5f-.32f*V.TPan);
            EnergyR+=R*(.5f+.32f*V.TPan);
            RpmEnergy+=R*V.TRpm*V.TDop;
            Energy+=R;
        }
        FormulaPackTargetL=.073f*FMath::Sqrt(EnergyL);
        FormulaPackTargetR=.073f*FMath::Sqrt(EnergyR);
        if(Energy>.00001f) FormulaPackRpmTarget=RpmEnergy/Energy;
        DistantT*=.65f;
        if(bRunning && !CapturePath.IsEmpty() && I/30!=LastFrame/30)
            Trace+=FString::Printf(TEXT("ax_mix tick=%lld high=%d high_profiles=%d pack_l=%.4f pack_r=%.4f rpm=%.0f\n"),
                I,High,HighMask,FormulaPackTargetL,FormulaPackTargetR,FormulaPackRpmTarget);
    }
    DistantRPM=AmpSum>.002f ? Weighted/AmpSum : 2300.f;
    CrowdT=0.f; CrowdPan=PAPan=0.f;
    AimVenueSpeakers(Eye,Right);
    if(Geometry)
    {
        for(const auto& S:Stands)
        {
            const FVector Dir=S-Eye;
            const float D=Dir.Size()*.01f;
            const float C=.045f*DistGain(D*.64)*(1.f-Ease(70.f,180.f,D))*(Cabin>=0?.20f:1.f);
            if(C>CrowdT)
            {
                CrowdT=C;
                PAPan=CrowdPan=float(FVector::DotProduct(Dir.GetSafeNormal(),Right));
            }
        }
        // The banks hold fewer people, spread along the corner: a little quieter than a stand.
        for(const auto& S:BankCrowd)
        {
            const FVector Dir=S-Eye;
            const float D=Dir.Size()*.01f;
            const float C=.030f*DistGain(D*.64)*(1.f-Ease(60.f,150.f,D))*(Cabin>=0?.20f:1.f);
            if(C>CrowdT)
            {
                CrowdT=C;
                CrowdPan=float(FVector::DotProduct(Dir.GetSafeNormal(),Right));
            }
        }
    }
    if(bRunning && !CapturePath.IsEmpty() && I/30!=LastFrame/30)
        Trace+=FString::Printf(TEXT("mix tick=%lld audio_s=%.4f closest=%.2f voices=%d cabin=%d\n"),
            I,Capture.Num()/2./Rate,BestDistance,Used,Cabin+1);
    if(bRunning && !CapturePath.IsEmpty() && I/30!=LastFrame/30)
        Trace+=FString::Printf(TEXT("acoustic tick=%lld room=%.3f barrier=%d cut=%d grid_rev=%d\n"),I,TargetRoom,bBehindWall,bAcousticCut,bGridRev);
    VenuePA.Configure(VoiceSeed,RaceLaps);
    bVenuePAOneX=bRunning && FMath::IsNearlyEqual(Speed,1.) && !bReplayNow; bVenuePACabin=Cabin>=0;
    if(bRunning && !bMuted && LastFrame>=0 && !ReplayVoice.bActive) Dispatch(Rec,LastFrame,I,Finish,Cabin);
    // The venue PA only speaks at 1x and only about the newest second of frames, so a catch-up never backfills
    // old announcements; it waits while a commentary line covers the frame.
    if(bRunning && LastFrame>=0 && !bReplayNow)
        for(int64 F=FMath::Max<int64>(1,LastFrame+1);F<=I;++F)
            VenuePA.Dispatch(F,Rec.Get(F-1),Rec.Get(F),Finish,bVenuePAOneX && I-F<=SimFrameHz,CommentaryCovers(F));
    {
        FString PATrace=VenuePA.TakeTrace();
        if(!PATrace.IsEmpty() && (!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())) VoiceTrace+=PATrace;
    }
    LastFrame=bRunning ? I : -1;
    // The leader finished during a replay (which the finish ends): the next frame starts at the line, not after it.
    if(bRunning && bReplayEnded && Finish>InsertSince && I>=Finish && I-Finish<=SimFrameHz/2) LastFrame=Finish-1;
    auto* W=Stream.Get();
    if(W && bDidPlay) DeviceSamples+=FMath::Max(0,LastQueued-W->GetAvailableAudioByteCount())/OutputFrameBytes();
    int32 Frames=0;
    if(!CapturePath.IsEmpty())
    {
        FracSamples+=FMath::Clamp(Dt,0.,.10)*Rate;
        Frames=int32(FracSamples); FracSamples-=Frames;
        if(W && bDidPlay && W->GetAvailableAudioByteCount()>Rate*OutputFrameBytes()/3) { W->ResetRaceAudio(); LastQueued=0; }
    }
    else if(W)
        Frames=FMath::Clamp(TargetFrames-W->GetAvailableAudioByteCount()/OutputFrameBytes(),0,TargetFrames);
    else if(HasSubtitles())
        Frames=FMath::RoundToInt(FMath::Clamp(Dt,0.,.1)*Rate);
    if(Frames)
    {
        const int32 CaptureFrames=!CapturePath.IsEmpty() && (bRunning || !bCapturePlayingOnly)
            ? FMath::Clamp(Rate*CaptureSeconds-Capture.Num()/2,0,Frames) : 0;
        if(CaptureFrames>0)
        {
            const double Start=FPlatformTime::Seconds();
            Generate<true>(Frames,bRunning,CaptureFrames);
            CaptureTimings.Add({Capture.Num()/2,Frames,(FPlatformTime::Seconds()-Start)*1000.});
        }
        else
            Generate<false>(Frames,bRunning);
        if(W)
        {
            const TArray<int16>& Out=bSurround ? Surround : Block;
            LastQueued=W->GetAvailableAudioByteCount()+Out.Num()*2;
            W->QueueRaceAudio(reinterpret_cast<const uint8*>(Out.GetData()),Out.Num()*2);
            SurroundBlocks+=bSurround;
            if(auto* AC=Component.Get(); AC && (!bDidPlay || !AC->IsPlaying()))
            {
                AC->Play(); bDidPlay=true;
            }
        }
        if(CaptureFrames>0) Capture.Append(Block.GetData(),2*CaptureFrames);
        ++Blocks;
        if(bRunning && !bMuted)
        {
            AudibleSamples+=Frames;
            if(Cabin>=0) ++CabinBlocks; else ++TrackBlocks;
            if(K) ++KerbBlocks; if(G) ++GravelBlocks; if(L) ++SlipBlocks;
        }
        else
        {
            PausedSamples+=Frames;
            if(Speed>=3.99) ++HighSpeedBlocks; else ++PausedBlocks;
        }
    }
}

void FRaceAudio::ClearVenueSpeakers()
{
    PALine.Reset(); PALine.SetNumZeroed(PALineSize);
    PACombs.Reset(); PACombs.SetNumZeroed(PACombSize*PACombCount);
    FMemory::Memzero(PACombLow);
    PALineAt=PATail=0; PAOpen=0.f;
}

void FRaceAudio::AimVenueSpeakers(const FVector& Eye,const FVector& Right)
{
    // Loudspeakers stand along the grandstands and the spectator banks. The nearest one sets the time and the level;
    // the next three, at least 60 m apart so that they are heard as separate places, follow by their extra distance.
    struct FNear { FVector P; float D; };
    TArray<FNear,TInlineAllocator<64>> All;
    if(Geometry)
    {
        for(const FVector& S:Stands) All.Add({S,float(FVector::Dist(S,Eye)*.01)});
        for(const FVector& S:BankCrowd) All.Add({S,float(FVector::Dist(S,Eye)*.01)});
        All.Sort([](const FNear& A,const FNear& B){ return A.D<B.D; });
    }
    TArray<FNear,TInlineAllocator<PASpeakerCount>> Use;
    for(const FNear& N:All)
    {
        if(Use.Num()==(bVenuePAEcho ? PASpeakerCount : 1)) break;
        if(!Use.ContainsByPredicate([&N](const FNear& U){ return FVector::DistSquared(U.P,N.P)<FMath::Square(6000.); })) Use.Add(N);
    }
    for(int32 K=0;K<PASpeakerCount;++K)
    {
        FPASpeaker& S=PASpeakers[K];
        S.WantGain=K==0 && Use.IsEmpty() ? 1.f : 0.f;
        if(!Use.IsValidIndex(K)) continue;
        const float First=FMath::Max(Use[0].D,40.f), Far=FMath::Max(Use[K].D,40.f);
        S.WantDelay=FMath::Clamp(FMath::RoundToInt((Use[K].D-Use[0].D)/343.f*Rate),0,int32(.60f*Rate));
        S.WantGain=K==0 ? 1.f : .62f*FMath::Pow(First/Far,.6f);
        // Even the near one is never hard to one side: its sound also comes back from the ground and the stands.
        const float Pan=.7f*float(FVector::DotProduct((Use[K].P-Eye).GetSafeNormal(),Right));
        S.WantX=FMath::Sqrt(.5f*(1.f-Pan)); S.WantY=FMath::Sqrt(.5f*(1.f+Pan));
    }
}

void FRaceAudio::CaptureEngineTap(int32 Sample,int32 Car)
{
    const FVoice& V=Voice[Car];
    CaptureTaps.Add({Sample,Car+1,V.Style,int32(V.TGear),int32(V.TCabin),V.Rev,V.TRpm,
        CaptureRecordedRpm[Car],V.TLoad,V.TSpeed,V.TRange,V.Dop,V.TDop,V.TRear});
}

// structure-allow: 車ごとの合成音の追加で超過。挙動を変えないため今は分けず、RaceAudio の分割で解消する（docs/ue-architecture.md）
template<bool bCapture>
void FRaceAudio::Generate(int32 Frames,bool bRunning,int32 CaptureFrames)
{
    Block.SetNumUninitialized(Frames*2);
    if(bSurround) Surround.SetNumUninitialized(Frames*6);
    const int32 CaptureStart=bCapture ? Capture.Num()/2 : 0;
    if constexpr(bCapture)
    {
        if(bCaptureStems)
        {
            CaptureEngine.AddZeroed(2*CaptureFrames);
            CaptureRoad.AddZeroed(2*CaptureFrames);
            CaptureOther.AddZeroed(2*CaptureFrames);
        }
    }
    if(!bRunning || bMuted)
    {
        if(bRunning) AdvanceSilentSpeech(Frames);
        FMemory::Memzero(Block.GetData(),Block.Num()*sizeof(int16));
        if(bSurround) FMemory::Memzero(Surround.GetData(),Surround.Num()*sizeof(int16));
        if constexpr(bCapture)
        {
            constexpr int32 Interval=Rate/100;
            if(bCaptureSoloValid)
                for(int32 I=(Interval-CaptureStart%Interval)%Interval;I<CaptureFrames;I+=Interval)
                    CaptureEngineTap(CaptureStart+I,Solo);
        }
        return;
    }
    // 5.1 sends (unused in stereo). Lfe low-pass: two one-pole stages at 120 Hz.
    const float LfeCut=1.f-FMath::Exp(-TAU*120.f/Rate);
    struct FMixVoice { int32 Car; float Filt, X, Y, Blend, TextureCut, Direct, Room, ExhaustEdge, Rolling, ExteriorAir; int32 Band; };
    const int32 LastIndex=bSingleSeater ? UE_ARRAY_COUNT(AxBandRpm)-1 : UE_ARRAY_COUNT(GtBandRpm)-1;
    TArray<FMixVoice,TInlineAllocator<MaxCars>> Active;
    for(int32 C=0;C<MaxCars;++C)
    {
        auto& V=Voice[C];
        if(V.Amp<.00009f && V.TAmp<.00009f) continue;
        const auto P=ProfileFor(bSingleSeater,bRoadSport,V.Style);
        const auto& Family=FamilyFor(bSingleSeater,bRoadSport,V.Style);
        const float Rear=Ease(.10f,.87f,V.TRear);
        const float Near=1.f/(1.f+FMath::Square(V.TRange/26.f));
        const float Cut=V.TCabin>.5f ? P.CabinHz : FMath::Lerp(770.f,9900.f,Near)*FMath::Lerp(.72f,1.12f,Rear)*FMath::Lerp(1.f,.38f,V.Fence);
        const float TexCut=V.TCabin>.5f ? P.CabinHz*1.12f : FMath::Lerp(980.f,6700.f,Near);
        const float Br=bSingleSeater ? FMath::Clamp((V.TRpm-AxBandRpm[0])/2250.f,0.f,float(LastIndex))
            : FMath::Clamp((V.TRpm-2100.f)/2600.f,0.f,2.f);
        const int32 Band=FMath::Min(LastIndex-1,int32(Br));
        const float ExhaustEdge=Family.LowLoadEdge>0.f ?
            FMath::Lerp(Family.LowLoadEdge,Family.Edge,Sat(.65f*V.Load+.55f*Ease(3600.f,7200.f,V.Rev))) :
            Family.Edge;
        const float Rolling=bRoadSport ?
            .020f*(RoadTyreWidth[V.Style]/.265f)*Ease(5.f,54.f,V.TSpeed)*(1.f-.70f*Sat(V.Kerb+V.Gravel)) : 0.f;
        const float ExteriorAir=bRoadSport ?
            .015f*Ease(21.f,73.f,V.TSpeed)*(1.f-Ease(.13f,.50f,FMath::Abs(V.TRear-.5f))) : 0.f;
        Active.Add({C,1.f-FMath::Exp(-TAU*Cut/Rate),
            FMath::Sqrt(.5f*(1.f-V.TPan)),FMath::Sqrt(.5f*(1.f+V.TPan)),Br-Band,
            1.f-FMath::Exp(-TAU*TexCut/Rate),FMath::Lerp(1.10f,.67f,Rear),
            V.TCabin>.5f ? .075f : FMath::Lerp(.18f,.35f,Sat(1.f-V.TAmp)),ExhaustEdge,Rolling,ExteriorAir,Band});
    }
    FProfile Profiles[RoadSportRoster::FamilyCount];
    for(int32 S=0;S<StyleCount(bRoadSport);++S) Profiles[S]=ProfileFor(bSingleSeater,bRoadSport,S);
    const float Balance=1.f/(1.f+.125f*FMath::Max(0,Active.Num()-2));
    const float Px=FMath::Sqrt(.5f*(1.f-FMath::Clamp(PAPan,-1.f,1.f)));
    const float Py=FMath::Sqrt(.5f*(1.f+FMath::Clamp(PAPan,-1.f,1.f)));
    // Venue PA on its own: loudest near the stands and banks, still faintly heard elsewhere outside the cabin.
    const float VenuePAFarGain=.65f*FMath::Max(bVenuePACabin ? 0.f : .05f,FMath::Min(.29f,CrowdT*6.4f));
    // Level in the speech band, measured on the desktop build: the commentary is at .087 at 100 % and .15 at 200 %.
    constexpr float ClipBandLevel=.058f, PAMinBed=.22f, PAUnderSpeech=.42f, PARing=.075f;
    static constexpr int32 PACombLength[PACombCount]={2389,2749,3041,3413,2467,2801,3109,3547};
    float PACombBack[PACombCount];
    for(int32 K=0;K<PACombCount;++K) PACombBack[K]=FMath::Pow(10.f,-3.f*PACombLength[K]/(1.4f*Rate));
    const float CastVolume=bCommentaryEnabled ? GetVolume(ERaceAudioBus::Commentary) : 1.f;
    const float PALevel=.062f*FMath::Pow(FMath::Clamp(CastVolume,.7f,2.f),.8f), PAFullGain=PALevel/ClipBandLevel*UE_SQRT_2;
    const float SpeechLowCut=1.f-FMath::Exp(-TAU*400.f/Rate), SpeechHighCut=1.f-FMath::Exp(-TAU*3500.f/Rate);
    for(int32 I=0;I<Frames;++I)
    {
        const bool bStem=bCapture && bCaptureStems && I<CaptureFrames;
        const bool bTap=bCapture && I<CaptureFrames && (CaptureStart+I)%(Rate/100)==0;
        float PARearL=0.f, PARearR=0.f;
        const float NL=Noise(), NR=Noise();
        Approach(WindL,NL,.030f); Approach(WindR,NR,.033f);
        Approach(MidL,NL,.095f); Approach(MidR,NR,.11f);
        Approach(Crowd,CrowdT,.00035f); Approach(Distant,DistantT,.00045f);
        Approach(HeardRoom,TargetRoom,.00019f);
        const bool bBlendView=CutFade>0;
        if(bBlendView) --CutFade;
        Approach(Master,1.f,.0014f);
        Cheer*=.999978f;
        PACarrier=Wrap(PACarrier+FMath::Clamp(DistantRPM/30.f,60.f,260.f)/Rate);
        const float Bed=Distant*(.11f*Sample(Sine,PACarrier)+.89f*(WindL+WindR));
        const float Ch=Crowd*(1.f+1.85f*Cheer);
        CrowdPhase=Wrap(CrowdPhase+(147.f+20.f*MidR+9.f*Sample(Sine,Wrap(PACarrier*.37f)))/Rate);
        const float Voices=(.48f*Sample(Sine,CrowdPhase)+.32f*Sample(Sine,Wrap(2.f*CrowdPhase+.18f*WindL))
            +.20f*Sample(Sine,Wrap(5.f*CrowdPhase+.29f*WindR)))*(.20f+2.f*FMath::Abs(MidR));
        float L=Bed+Ch*(WindL+1.7f*MidR+.18f*Voices)*(.73f-.20f*CrowdPan);
        float R=Bed+Ch*(WindR+1.7f*MidL+.18f*Voices)*(.73f+.20f*CrowdPan);
        const float BeforePackL=L, BeforePackR=R;
        if(bSingleSeater)
        {
            Approach(FormulaPackL,FormulaPackTargetL,.00023f);
            Approach(FormulaPackR,FormulaPackTargetR,.00023f);
            Approach(FormulaPackRpm,FormulaPackRpmTarget,.00018f);
            FormulaPackPhase=Wrap(FormulaPackPhase+FMath::Clamp(FormulaPackRpm/38.f,70.f,330.f)/Rate);
            const float Texture=.17f*Sample(Sine,FormulaPackPhase)+.10f*Sample(Sine,Wrap(FormulaPackPhase*2.f+.14f*WindR));
            L+=FormulaPackL*(Texture+.78f*WindL+.35f*MidR);
            R+=FormulaPackR*(Texture+.78f*WindR+.35f*MidL);
        }
        float StemEngineL=bStem ? Bed+(L-BeforePackL) : 0.f, StemEngineR=bStem ? Bed+(R-BeforePackR) : 0.f;
        float StemRoadL=0.f, StemRoadR=0.f;
        // 5.1: ambience is copied to the surrounds; cars behind move there; speech moves to the centre.
        const float AmbL=L, AmbR=R;
        float MoveL=0.f, MoveR=0.f, RearL=0.f, RearR=0.f, SpeechC=0.f;
        if(PAKind>=0)
        {
            PAClock+=1.f/Rate;
            float Sig=0.f;
            if(PAClock<.18f) Sig=.15f*Sample(Sine,Wrap(PAClock*(PAKind?615.f:784.f)))*Sat((.18f-PAClock)*11.f);
            else if(PA[PAKind].IsValidIndex(PAIndex)) Sig=PA[PAKind][PAIndex++]*.65f;
            else PAKind=-1;
            Sig*=FMath::Min(.29f,CrowdT*6.4f);
            L+=Sig*Px; R+=Sig*Py;
        }
        // Venue loudspeakers. The sample is taken here and mixed below, where the level of everything else is known.
        const bool bVenuePAOn=VenuePA.Speaking() && (!VenuePA.Waiting() || Clip<0 || bVenuePACabin);
        const float VenuePASample=bVenuePAOn ? VenuePA.Next(float(Rate)) : 0.f;
        if(bVenuePAOn && !bVenuePALift)
        {
            const float Sig=VenuePASample*VenuePAFarGain;
            L+=Sig*Px; R+=Sig*Py;
        }
        if(Wetness>0.f)
        {
            Approach(RainGlass,RainTargetGlass,.00036f);
            if(RainGlass>.001f)
            {
                // Irregular independent, short water impacts and glass hiss.
                // Uses a private random sequence; dry PCM follows the same noise path.
                if(--RainCountdown<=0)
                {
                    RainRandom^=RainRandom<<13; RainRandom^=RainRandom>>17; RainRandom^=RainRandom<<5;
                    RainCountdown=FMath::Max(55,int32((160.f+float(RainRandom&1023u))/FMath::Max(.25f,RainGlass)));
                    RainTickPan=float((RainRandom>>12)&255u)/255.f;
                    RainTick=.34f+.66f*float((RainRandom>>20)&255u)/255.f;
                }
                RainTick*=.9922f;
                const float Tap=RainGlass*RainTick*(.025f*(NL-MidL)+.020f*MidL);
                const float DL=Tap*(1.02f-.53f*RainTickPan)+RainGlass*(.014f*MidL+.012f*WindL);
                const float DR=Tap*(.49f+.53f*RainTickPan)+RainGlass*(.014f*MidR+.012f*WindR);
                RainGlassPeak=FMath::Max(RainGlassPeak,FMath::Max(FMath::Abs(DL),FMath::Abs(DR)));
                L+=DL; R+=DR;
            }
        }
        float ReturnL=0.f,ReturnR=0.f;
        for(const auto& M:Active)
        {
            auto& V=Voice[M.Car];
            Approach(V.Amp,V.TAmp,bBlendView?.00032f:.00115f);
            Approach(V.PanL,M.X,bBlendView?.00039f:.0014f); Approach(V.PanR,M.Y,bBlendView?.00039f:.0014f);
            Approach(V.Fence,V.TFence,.0011f);
            const auto& P=Profiles[V.Style];
            const float Nz=(M.Car%2==0 ? NL:NR);
            Approach(V.Noise,Nz,.094f);
            Approach(V.Drift,Nz,.00082f);
            Approach(V.Rev,V.TRpm,V.Shift>.08f?.0090f:.0035f);
            Approach(V.Dop,V.TDop,.0019f);
            if(bTap && Solo<0) CaptureEngineTap(CaptureStart+I,M.Car);
            Approach(V.Load,V.TLoad,V.TLoad<V.Load?.0028f:.0014f);
            Approach(V.PreviousLoad,V.Load,.00019f);
            Approach(V.Lift,Sat((V.PreviousLoad-V.Load)*2.55f),.0019f);
            Approach(V.TCabinMix,V.TCabin,.0011f);
            Approach(V.Spool,(bSingleSeater || (bRoadSport ? RoadSportRoster::IsTurbo(V.Style) : V.Style==2)) ? V.Load*Ease(2100.f,5600.f,V.Rev) : 0.f,
                V.Load>V.Spool?.00021f:.00010f);
            const float Old=V.Phase;
            V.Phase=Wrap(V.Phase+V.Rev*V.Dop*(1.f+.115f*V.Drift)/(120.f*Rate));
            if(V.Phase<Old) V.Pulse=1.f+P.Variance*4.5f*V.Noise;
            Approach(V.LastCycle,V.Pulse,.025f);
            V.GearPhase=Wrap(V.GearPhase+P.Mesh*(205.f+V.TSpeed*(13.f+1.55f*V.TGear))*V.Dop/Rate);
            const auto& S=Soft[V.Style]; const auto& H=Hard[V.Style];
            const float SoftMix=FMath::Lerp(Sample(S[M.Band],V.Phase),Sample(S[M.Band+1],V.Phase),M.Blend);
            const float HardMix=FMath::Lerp(Sample(H[M.Band],V.Phase),Sample(H[M.Band+1],V.Phase),M.Blend);
            const float Cycle=Wrap(V.Phase*P.Pulses);
            const float Gate=.39f+.61f*FMath::Square(FMath::Max(0.f,Sample(Sine,Wrap(Cycle+.16f))));
            // Blip the engine layers, not a sample or a backfire. Pitch still follows
            // the recorded post-shift RPM, while the synthesized load comes and goes.
            const auto& Family=FamilyFor(bSingleSeater,bRoadSport,V.Style);
            const float Blip=Ease(0.f,.020f,V.DownAge)*(1.f-Ease(.036f,Family.BlipTime,V.DownAge))*V.DownStrength;
            // 900 hp on narrow tyres is driven at small throttle openings, yet a big blown V8
            // on short pipes is loud there too: open its sound earlier than the pedal.
            const float PedalLoad=bRoadSport && V.Style==RoadSportRoster::Charger ?
                (.20f+.80f*FMath::Sqrt(Sat(V.Load)))*Ease(500.f,1700.f,V.Rev) : V.Load;
            const float SoundLoad=PedalLoad+(1.f-PedalLoad)*Family.BlipLoad*Blip;
            const float WorkingLoad=FMath::Max(SoundLoad,.31f*Ease(1600.f,7500.f,V.Rev));
            const float Drive=FMath::Lerp(SoftMix,HardMix,WorkingLoad)*(.15f+.89f*WorkingLoad)*V.LastCycle;
            Approach(V.Smooth,Drive,M.Filt);
            Approach(V.Rasp,V.Smooth,M.Filt);
            Approach(V.EdgeLow,V.Smooth,.098f);
            const float Exterior=V.Smooth+(V.Smooth-V.EdgeLow)*(.52f+.59f*WorkingLoad)*M.ExhaustEdge;
            const float Exhaust=FMath::Lerp(Exterior,.83f*V.Rasp+.17f*V.Smooth,V.TCabinMix);
            const auto& W=EngineTexture[V.Style];
            float Text=Nz;
            if(W.Num()>2)
            {
                const int32 At=int32(V.TexturePos);
                Text=FMath::Lerp(W[At],W[(At+1==W.Num()) ? 0 : At+1],V.TexturePos-At);
                V.TexturePos+=FMath::Clamp((.72f+V.Rev/26300.f)*V.Dop,.56f,1.38f);
                if(V.TexturePos>=W.Num()) V.TexturePos-=W.Num();
            }
            Approach(V.Texture,Text,M.TextureCut);
            const float Grit=V.Texture*P.Texture*(.26f+.74f*WorkingLoad)*Gate*FMath::Lerp(2.35f,1.25f,V.TCabinMix);
            const float Overrun=P.Lift*V.Lift*(.30f*V.Noise+.70f*V.Texture)*Gate*(.35f+.65f*Ease(2100.f,5600.f,V.Rev));
            Approach(V.Intake,(HardMix-SoftMix)*P.Intake*(.10f+.90f*SoundLoad),.39f);
            const float BoostHiss=.027f*FMath::Lerp(Family.ExteriorBoostHiss,Family.CabinBoostHiss,V.TCabinMix)*(Text-V.Texture);
            const float Turbo=V.Spool*(BoostHiss+.018f*Sample(Sine,Wrap(V.GearPhase*2.f)))+
                .055f*V.Spool*V.Lift*Family.ExteriorBoostHiss*(Text-V.Texture);
            float Blower=0.f;
            if(bRoadSport && V.Style==RoadSportRoster::Camaro)
            {
                // LT4 R1740: four lobes at about 3.125 times crank speed.
                // The pulse table's phase wraps after two crank revolutions.
                const float Rotor=Wrap(V.Phase*25.f);
                const float PitchLevel=.023f*WorkingLoad*Ease(1900.f,5700.f,V.Rev)*FMath::Lerp(FMath::Lerp(.55f,1.25f,V.Front),.86f,V.TCabinMix);
                Blower=PitchLevel*(.79f*Sample(Sine,Rotor)+.21f*Sample(Sine,Wrap(Rotor*2.f)));
            }
            else if(bRoadSport && V.Style==RoadSportRoster::Charger)
            {
                // Weiand-type 6-71 proxy: two lobes at an assumed 1:1 drive.
                // V.Phase runs through one cycle per two crank revolutions.
                const float Lobe=Wrap(V.Phase*4.f);
                const float PitchLevel=.026f*(.35f+.65f*WorkingLoad)*Ease(1200.f,4600.f,V.Rev)*FMath::Lerp(FMath::Lerp(.60f,1.30f,V.Front),1.f,V.TCabinMix);
                Blower=PitchLevel*(.70f*Sample(Sine,Lobe)+.30f*Sample(Sine,Wrap(Lobe*2.f)));
            }
            const float Motor=P.Level*(Exhaust+Grit+Overrun+V.Intake*FMath::Lerp(M.Direct,Family.CabinIntake,V.TCabinMix)*Family.IntakeAir+Turbo+Blower);
            Approach(V.GearAmp,V.TCabinMix*.023f*P.Mesh*Ease(5.f,21.f,V.TSpeed)*(.41f+.59f*V.Load),.0009f);
            V.KerbPhase=Wrap(V.KerbPhase+(16.f+1.45f*V.TSpeed)/Rate);
            Approach(V.KerbOut,V.Kerb,.0013f);
            Approach(V.GravelOut,V.Gravel,.0011f);
            Approach(V.SlipOut,V.Slip,.0010f);
            const float Kerb=V.KerbOut*(.065f*Sample(Sine,V.KerbPhase)+.025f*V.Noise)*Ease(3.f,28.f,V.TSpeed);
            const float Gravel=V.GravelOut*(.10f*Nz*Nz*Nz+.07f*V.Noise)*Ease(3.f,30.f,V.TSpeed);
            const float Tyre=V.SlipOut*(.037f*(Nz-V.Noise)+.022f*Sample(Sine,Wrap(V.GearPhase*5.f)))*Ease(5.f,22.f,V.TSpeed);
            const float Wind=V.TCabin*(.028f*WindL+.023f*MidR)*Ease(7.f,66.f,V.TSpeed);
            const float Gear=V.GearAmp*(.75f*Sample(Sine,V.GearPhase)+.25f*Sample(Sine,Wrap(2.f*V.GearPhase)));
            const float Pop=V.Pop*(.26f*V.Noise+.22f*Nz+.28f*Sample(Sine,Wrap(V.Pop*5.4f)))*V.PopSize*
                (V.TCabin>.5f?.54f:1.f);
            float Click=0.f;
            if(V.ShiftPitch>0.f)
                Click=V.Shift*(.061f*(Text-V.Texture)+.026f*Sample(Sine,Wrap(V.Shift*9.f)))*
                    FMath::Lerp(.29f,1.f,V.TCabinMix);
            if(V.DownAge<.065f)
            {
                const float Strike=Ease(0.f,.003f,V.DownAge)*(1.f-Ease(.008f,Family.StrikeDecay,V.DownAge));
                V.DownPhase=Wrap(V.DownPhase+Family.StrikeHz*V.Dop/Rate);
                Click=Strike*(.078f*(Nz-V.Noise)+Family.Clunk*Sample(Sine,V.DownPhase))*
                    FMath::Lerp(.17f,1.f,V.TCabinMix);
            }
            V.DownAge=FMath::Min(1.f,V.DownAge+1.f/Rate);
            Approach(V.Cut,V.ShiftPitch>0.f ? .79f*Ease(.11f,.7f,V.Shift) : 0.f,.022f);
            V.Pop*=.99930f; V.Shift*=V.ShiftPitch>0.f?.99877f:.99957f;
            float Dry=Motor*(1.f-V.Cut)+Gear+Kerb+Gravel+Tyre+Wind+Click+Pop;
            float RoadDry=bStem ? Kerb+Gravel+Tyre+Wind : 0.f;
            if(bRoadSport)
            {
                const float Roll=M.Rolling*(.64f*V.Noise+(.44f-.20f*V.TCabinMix)*(Nz-V.Noise));
                const float Air=M.ExteriorAir*(1.f-V.TCabinMix)*(.56f*(Nz-V.Noise)+.44f*(WindL+WindR));
                const float Road=Roll+Air;
                Dry+=Road;
                if(bStem) RoadDry+=Road;
            }
            if(bFormulaExterior)
            {
                // Smooth, speed-linked aero/tyre noise. Side-on turbulence is brief;
                // the rear instead carries exhaust and stays audible after the pass.
                const float Side=1.f-Ease(.14f,.51f,FMath::Abs(V.TRear-.5f));
                const float Flow=Ease(19.f,76.f,V.TSpeed)*(.28f+.72f*Side);
                Dry+=Flow*(.066f*(Nz-V.Noise)+.046f*V.Noise+.039f*(WindL+WindR));
                if(bStem) RoadDry+=Flow*(.066f*(Nz-V.Noise)+.046f*V.Noise+.039f*(WindL+WindR));
            }
            if(V.TCabinMix>.001f)
            {
                // Close onboard cues: engine stays present on coast, while
                // gearbox, tyre and airflow stay audible through the shell.
                // A slow release avoids modulating individual firing pulses.
                const float Cabin=V.TCabinMix;
                Dry+=Cabin*(.30f*Gear+.21f*Wind+.14f*(Kerb+Gravel+Tyre)+.18f*Click);
                const float Magnitude=FMath::Abs(Dry*V.Amp*Balance);
                Approach(V.CabinEnvelope,Magnitude,Magnitude>V.CabinEnvelope ? .0026f : .00022f);
                const float Makeup=FMath::Lerp(1.82f,1.19f,Ease(.10f,.42f,V.CabinEnvelope));
                Dry*=FMath::Lerp(1.f,Makeup,Cabin);
                if(bStem) RoadDry=(RoadDry+Cabin*(.21f*Wind+.14f*(Kerb+Gravel+Tyre)))*FMath::Lerp(1.f,Makeup,Cabin);
            }
            else { V.CabinEnvelope=0.f; }
            if(Wetness>0.f)
            {
                Approach(V.WetRoadEnvelope,V.WetRoad,.00056f);
                const float Air=.026f*(Nz-V.Noise)+.073f*V.Noise+.028f*(MidL+MidR);
                const float Spray=V.WetRoadEnvelope*Air*FMath::Lerp(1.11f,.72f,V.TCabinMix);
                RainRoadPeak=FMath::Max(RainRoadPeak,FMath::Abs(Spray*V.Amp*Balance));
                Dry+=Spray;
                if(bStem) RoadDry+=Spray;
            }
            const float Sig=Dry*V.Amp*Balance;
            L+=Sig*V.PanL; R+=Sig*V.PanR;
            if(bStem)
            {
                const float RoadSig=RoadDry*V.Amp*Balance;
                StemRoadL+=RoadSig*V.PanL; StemRoadR+=RoadSig*V.PanR;
                StemEngineL+=(Sig-RoadSig)*V.PanL; StemEngineR+=(Sig-RoadSig)*V.PanR;
            }
            if(bSurround)
            {
                Approach(V.Front,V.TFront,bBlendView?.00039f:.0014f);
                const float Af=FMath::Sqrt(V.Front), Ar=FMath::Sqrt(1.f-V.Front);
                MoveL+=Sig*V.PanL*(1.f-Af); MoveR+=Sig*V.PanR*(1.f-Af);
                RearL+=Sig*V.PanL*Ar; RearR+=Sig*V.PanR*Ar;
            }
            if(V.TCabinMix>.001f)
            {
                // Real contact is biased to its side; shell transmission adds a
                // quieter opposite-side tap rather than panning the whole engine.
                for (int32 Side=0;Side<2;++Side)
                {
                    const float Contact=V.RoadK[Side], Before=V.RoadEnvelope[Side];
                    Approach(V.RoadEnvelope[Side],Contact,Contact>Before?.0028f:.0010f);
                    V.KerbEdge[Side]=FMath::Clamp(FMath::Max(V.KerbEdge[Side]*.9984f,2.2f*(Contact-Before)),0.f,1.f);
                    V.RoadTone[Side]=Wrap(V.RoadTone[Side]+(12.f+2.08f*V.TSpeed+(Side ? 4.f:0.f))/Rate);
                    const float Ripple=FMath::Square(Sample(Sine,V.RoadTone[Side]));
                    const float Rub=V.RoadS[Side]/(1.f+V.RoadS[Side])+.37f*V.RoadBreak[Side];
                    Approach(V.ScrubEnv[Side],Rub,Rub>V.ScrubEnv[Side]?.0013f:.00065f);
                    const float KerbSide=V.RoadEnvelope[Side]*(.136f*Sample(Sine,Wrap(V.RoadTone[Side]*2.f))+
                        (.045f+.065f*Ripple)*V.Noise)+V.KerbEdge[Side]*(.070f*V.Noise+.062f*Sample(Sine,V.RoadTone[Side]));
                    const float TyreSide=V.ScrubEnv[Side]*(.151f*(Nz-V.Noise)+.074f*V.Noise);
                    static constexpr float Texture[]={.96f,1.10f,.88f,1.03f,1.02f,1.03f,.95f,.99f,1.05f,1.08f,1.07f,.92f,1.04f,1.05f,1.06f,1.05f,.90f};
                    static_assert(UE_ARRAY_COUNT(Texture)==RoadSportRoster::FamilyCount);
                    const float SideSignal=(KerbSide+TyreSide)*V.Amp*V.TCabinMix*Texture[V.Style];
                    L+=SideSignal*(Side==0 ? .86f:.32f);
                    R+=SideSignal*(Side==1 ? .86f:.32f);
                    if(bStem)
                    {
                        StemRoadL+=SideSignal*(Side==0 ? .86f:.32f);
                        StemRoadR+=SideSignal*(Side==1 ? .86f:.32f);
                    }
                }
            }
            ReturnL+=Sig*M.Room*V.PanL; ReturnR+=Sig*M.Room*V.PanR;
        }
        if(bTap && bCaptureSoloValid) CaptureEngineTap(CaptureStart+I,Solo);
        // A quiet first return keeps the car from sounding like a dry mono
        // oscillator attached to the camera; unequal stereo taps, no infinite tail.
        // (Same sums as before, held in named values so 5.1 can reuse them; the stereo result is identical.)
        const float FirstL=.37f*RefR[(RefAt+ReflectionSize-869)%ReflectionSize]+.19f*RefL[(RefAt+ReflectionSize-1519)%ReflectionSize];
        const float FirstR=.37f*RefL[(RefAt+ReflectionSize-1049)%ReflectionSize]+.19f*RefR[(RefAt+ReflectionSize-1661)%ReflectionSize];
        L+=FirstL;
        R+=FirstR;
        // Early pit reflections are feed-forward and quiet, not feedback
        // reverb. Old reflections carry through a cut while new ones fade in.
        const float RoomL=HeardRoom*(.53f*RefL[(RefAt+ReflectionSize-574)%ReflectionSize]
            +.36f*RefR[(RefAt+ReflectionSize-2309)%ReflectionSize]
            +.21f*RefL[(RefAt+ReflectionSize-3921)%ReflectionSize]);
        const float RoomR=HeardRoom*(.50f*RefR[(RefAt+ReflectionSize-619)%ReflectionSize]
            +.34f*RefL[(RefAt+ReflectionSize-2117)%ReflectionSize]
            +.22f*RefR[(RefAt+ReflectionSize-4003)%ReflectionSize]);
        L+=RoomL;
        R+=RoomR;
        RefL[RefAt]=ReturnL; RefR[RefAt]=ReturnR; RefAt=(RefAt+1)%ReflectionSize;
        // Radio retains its level/headroom; only the louder cabin bed ducks
        // more deeply. Exterior commentary keeps its original duck curve.
        Approach(SceneGain,TargetSceneGain,.0022f);
        const float SpeechGain=Speech==ESpeech::Radio ? (bRadioEnabled ? GetVolume(ERaceAudioBus::Radio) : 0.f)
            : (bCommentaryEnabled ? GetVolume(ERaceAudioBus::Commentary) : 0.f);
        const bool bAudibleVoice=Clip>=0 && SpeechGain>.001f;
        const float Duck=Speech==ESpeech::Radio ? .53f : .22f;
        constexpr float CastGain=.72f;
        float TargetDuck=bAudibleVoice ? Duck : 0.f;
        float DuckRate=bAudibleVoice ? .003f : .00065f;
        if(Speech==ESpeech::Broadcast)
        {
            // Keep the track untouched between lines, but keep the presenter in
            // front of the field when twenty cars are near a single camera.
            const float MixPower=.5f*(L*L+R*R);
            Approach(BroadcastBedPower,MixPower,MixPower>BroadcastBedPower ? .0017f : .00065f);
            if(bAudibleVoice)
            {
                const float Desired=.66f*CastGain*ClipGain*ActiveVoice->RMS;
                TargetDuck=FMath::Clamp(1.f-Desired/FMath::Max(.012f,FMath::Sqrt(BroadcastBedPower)),.10f,.89f);
            }
            DuckRate=TargetDuck>SpeechDuck ? .0025f : .00024f;
        }
        Approach(SpeechDuck,TargetDuck,DuckRate);
        L*=1.f-SpeechDuck; R*=1.f-SpeechDuck;
        if(bVenuePALift)
        {
            // An announcement is as loud as the commentary the viewer has set, less about 3 dB (2026-12-25: a level
            // only relative to the engines was far below it, and lost). The rest of the sound gives way while it
            // lasts, at most 13 dB. A commentary or radio line comes first: the PA then goes on under the speaker.
            Approach(PABandLow,.5f*(L+R),SpeechLowCut);
            Approach(PABandHigh,.5f*(L+R)-PABandLow,SpeechHighCut);
            Approach(PABandPower,PABandHigh*PABandHigh,.00005f);
            const bool bHeard=bVenuePAOn && !bVenuePACabin;
            const bool bLift=bHeard && !bAudibleVoice && !TailVoice && FadeIndex>=FadeOut.Num();
            const float BedTarget=bLift ? FMath::Clamp(PALevel/FMath::Max(1.e-4f,FMath::Sqrt(PABandPower)),PAMinBed,1.f) : 1.f;
            Approach(PABed,BedTarget,BedTarget<PABed ? .0005f : .00008f);
            Approach(PAGain,bHeard && !bLift ? PAUnderSpeech*PAFullGain : PAFullGain,.0005f);
            L*=PABed; R*=PABed;
            Approach(PAOpen,bVenuePACabin ? 0.f : 1.f,.002f);
            if(bHeard) PATail=3*Rate;
            if(PATail>0)
            {
                --PATail;
                PALine[PALineAt]=bHeard ? VenuePASample*PAGain : 0.f;
                float X=0.f, Y=0.f;
                for(FPASpeaker& S:PASpeakers)
                {
                    // Another loudspeaker, or the same one from another place: out, move, in again (about 20 ms).
                    const bool bMove=FMath::Abs(S.WantDelay-S.Delay)>Rate/100;
                    if(bMove && S.Gain<.01f) S.Delay=S.WantDelay;
                    Approach(S.Gain,bMove ? 0.f : S.WantGain,.004f);
                    Approach(S.X,S.WantX,.001f); Approach(S.Y,S.WantY,.001f);
                    const float Tap=PALine[(PALineAt-S.Delay)&(PALineSize-1)]*S.Gain;
                    X+=Tap*S.X; Y+=Tap*S.Y;
                }
                if(bVenuePAEcho)
                {
                    // The ringing: damped combs, a different set for each side, fading by 60 dB in about 1.4 s.
                    float Wet[2]={};
                    for(int32 K=0;K<PACombCount;++K)
                    {
                        float& Cell=PACombs[K*PACombSize+(PALineAt&(PACombSize-1))];
                        const float Back=PACombs[K*PACombSize+((PALineAt-PACombLength[K])&(PACombSize-1))];
                        Approach(PACombLow[K],Back,.42f);
                        Cell=.5f*(X+Y)+PACombLow[K]*PACombBack[K];
                        Wet[K/4]+=Back;
                    }
                    X+=PARing*Wet[0]; Y+=PARing*Wet[1];
                    PARearL=.6f*PAOpen*PARing*Wet[0]; PARearR=.6f*PAOpen*PARing*Wet[1];
                }
                PALineAt=(PALineAt+1)&(PALineSize-1);
                L+=PAOpen*X; R+=PAOpen*Y;
            }
        }
        // Keep duck detection calibrated to the stock bed, then apply user level.
        L*=SceneGain; R*=SceneGain;
        if(TailVoice)
        {
            const auto& Tail=TailVoice->PCM;
            const float Sig=Tail[SquelchTailIndex++]*(.50f/32767.f)*(bRadioEnabled ? GetVolume(ERaceAudioBus::Radio) : 0.f);
            L+=Sig; R+=Sig; SpeechC+=Sig; if(bRadioEnabled && GetVolume(ERaceAudioBus::Radio)>.001f) ++RadioSamples;
            if(SquelchTailIndex>=Tail.Num()) TailVoice=nullptr;
        }
        else if(Clip>=0)
        {
            const float Sig=ActiveVoice->PCM[ClipIndex++]*(1.f/32767.f)*(Speech==ESpeech::Radio ? .50f : CastGain*ClipGain)*SpeechGain;
            L+=Sig; R+=Sig; SpeechC+=Sig;
            if(bAudibleVoice) { if(Speech==ESpeech::Radio) ++RadioSamples; else ++CommentarySamples; }
            if(ClipIndex>=ActiveVoice->PCM.Num()) { Clip=INDEX_NONE; ActiveVoice=nullptr; ClipPriority=0; StartQueued(); }
        }
        if(FadeIndex<FadeOut.Num())
        {
            const float Ramp=1.f-float(FadeIndex)/float(FadeOut.Num());
            const float Sig=FadeOut[FadeIndex++]*(1.f/32767.f)*FadeBase*SpeechGain*Ramp;
            L+=Sig; R+=Sig; SpeechC+=Sig;
        }
        const auto PCM=[&](float S)
        {
            const float D=S*.86f*Master;
            const float A=FMath::Abs(D);
            // Keep the existing knee start and slope. The lower ceiling leaves
            // margin for reconstructed peaks between PCM samples.
            constexpr float KneeStart=.72f, Headroom=.055f, KneeSlope=.265f*3.15f;
            const float SoftKnee=A<KneeStart ? A : KneeStart+Headroom*(1.f-FMath::Exp(-KneeSlope/Headroom*(A-KneeStart)));
            const int32 V=FMath::RoundToInt(32767.f*(D<0.f?-SoftKnee:SoftKnee));
            MaxSample=FMath::Max(MaxSample,FMath::Abs(V)); return int16(V);
        };
        Block[2*I]=PCM(L);
        Block[2*I+1]=PCM(R);
        if(bStem)
        {
            const float BedGain=(1.f-SpeechDuck)*PABed*SceneGain;
            const auto WriteStem=[&](int32 Side,float Full,float EngineSignal,float RoadSignal)
            {
                const int32 BlockIndex=2*I+Side, StemIndex=2*CaptureStart+BlockIndex;
                // Apply the actual mix's output gain to both stems, including the shared soft knee.
                const float Linear=.86f*Master;
                const float Level=FMath::Abs(Full*Linear)<.72f ? Linear : float(Block[BlockIndex])/(32767.f*Full);
                const float Scale=32767.f*BedGain*Level;
                const auto Quantize=[](float Value) { return int16(FMath::RoundToInt(FMath::Clamp(Value,-32768.f,32767.f))); };
                CaptureEngine[StemIndex]=Quantize(EngineSignal*Scale);
                CaptureRoad[StemIndex]=Quantize(RoadSignal*Scale);
                CaptureOther[StemIndex]=Quantize(float(Block[BlockIndex])-CaptureEngine[StemIndex]-CaptureRoad[StemIndex]);
            };
            WriteStem(0,L,StemEngineL,StemRoadL);
            WriteStem(1,R,StemEngineR,StemRoadR);
        }
        if(bSurround)
        {
            // Same gains as the stereo bed above: duck, then the user's scene level.
            const float BedGain=(1.f-SpeechDuck)*PABed*SceneGain;
            const float SL=BedGain*(RearL+.55f*AmbL+.60f*(FirstL+RoomL))+SceneGain*PARearL;
            const float SR=BedGain*(RearR+.55f*AmbR+.60f*(FirstR+RoomR))+SceneGain*PARearR;
            const float FL=L-BedGain*(MoveL+.30f*(FirstL+RoomL))-SpeechC;
            const float FR=R-BedGain*(MoveR+.30f*(FirstR+RoomR))-SpeechC;
            const float Centre=1.25f*SpeechC;
            Approach(LfeA,.5f*(FL+FR+SL+SR),LfeCut);
            Approach(LfeB,LfeA,LfeCut);
            int16* Out=&Surround[6*I];
            Out[0]=PCM(FL); Out[1]=PCM(FR); Out[2]=PCM(Centre); Out[3]=PCM(.55f*LfeB); Out[4]=PCM(SL); Out[5]=PCM(SR);
        }
    }
}

namespace
{
    // In cue enum/asset filename order. Roles that speak (bit 0 presenter or engineer, bit 1 analyst or
    // driver; never request an alternative for a voice that does not speak in that cue), whether the cue
    // is team radio, and the plain cue a situational one (December 2026, idea 3) falls back to.
    struct FCueInfo { uint8 Roles; bool bRadio; int16 Fallback; };
    constexpr FCueInfo CueTable[]={
        {3,true,-1},{1,true,-1},{1,true,-1},{3,true,-1},{1,false,-1},{1,false,-1},{1,false,-1},              // 0-6
        {1,true,-1},{1,true,-1},{1,true,-1},{1,true,-1},{1,true,-1},{1,true,-1},{1,true,-1},{1,true,-1},     // 7-14
        {3,false,-1},{3,false,-1},{2,false,-1},{3,false,-1},{3,false,-1},{2,false,-1},{3,false,-1},
        {2,false,-1},{3,false,-1},{3,false,-1},{2,false,-1},                                                 // 15-25
        {1,true,-1},{2,false,-1},{2,false,-1},{1,false,-1},{2,false,-1},                                     // 26-30
        {3,true,14},{1,true,14},{1,true,14},{1,true,14},{3,false,19},{3,false,23},
        {1,false,6},{3,true,3},{1,true,7},{1,false,4},{1,false,29},{2,false,30},                             // 31-42
        {3,false,-1},{1,true,-1},{1,true,-1},{1,true,-1},{1,true,-1},{1,true,-1},
        {1,true,-1},{1,true,-1},{1,true,-1},{1,true,-1},{1,true,-1},{1,true,-1},                             // 43-54
        {1,true,-1},{1,true,-1},{1,true,-1},{2,false,30},                                                    // 55-58
        {3,false,-1},{3,false,-1},{3,false,-1},{3,false,-1},                                                 // 59-62
        {3,false,-1},{3,false,-1},{3,false,-1},{3,false,-1},                                                 // 63-66
        {1,true,56},{1,true,56},{1,true,57},{1,true,57},{1,true,-1},                                         // 67-71
        {1,true,-1},{1,true,-1},{1,true,-1},{1,true,-1},{1,true,-1},                                         // 72-76
        {1,true,-1},{1,true,-1},{1,true,-1},{1,true,-1},{1,true,-1},                                         // 77-81
        {3,false,-1},{3,false,-1},{3,false,-1},{1,false,-1},{3,false,-1},{1,false,-1},{1,false,-1},          // 82-88
        {1,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},          // 89-95
        {1,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},{2,false,-1},{1,false,-1},{2,false,-1},{2,false,-1}, // 96-103
        {1,false,5},{3,false,35},{1,false,37},{3,false,36},                                                  // 104-107
        {1,false,-1},                                                                                        // 108
        // Common gaps (docs/commentary-common-gaps.md): contact, yellow, analyst after radio, asked-and-answered
        // exchanges, lap and stop times, background.
        {3,false,-1},{1,false,-1},{2,false,-1},{2,false,-1},{2,false,-1},{2,false,-1},                       // 109-114
        {3,false,-1},{3,false,-1},{3,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},{1,false,-1}, // 115-122
        {1,false,-1},                                                                                        // 123 CastBio
        // 124-145 (docs/commentary-phase456.md)
        {1,false,-1},{2,false,-1},{2,false,-1},{2,false,-1},                                                 // 124-127
        {2,false,-1},{2,false,-1},{2,false,-1},{2,false,-1},{2,false,-1},                                    // 128-132
        {1,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},                                                 // 133-136
        {2,false,-1},{2,false,-1},{2,false,-1},                                                              // 137-139
        {2,false,-1},{2,false,-1},{2,false,-1},{2,false,-1},{2,false,-1},{2,false,-1},                       // 140-145
        // 146-160 (docs/commentary/design-contract.md). The pit reporter shares the analyst's bit.
        {2,false,-1},{2,false,-1},{2,false,-1},{1,false,-1},{1,false,-1},                                    // 146-150
        {2,false,-1},{2,false,-1},{2,false,-1},{2,false,-1},{1,false,-1},{2,false,-1},                       // 151-156
        {2,false,-1},{1,false,-1},{1,false,136},{3,true,56},                                                 // 157-160
        // 161-168 (docs/commentary/design-contract-2.md): the analyst over a replay.
        {2,false,-1},{2,false,-1},{2,false,-1},{2,false,-1},{2,false,-1},{2,false,-1},{2,false,-1},{2,false,-1},
        // 169-179: corner comparison, then strategy (the analyst on the stops, the presenter on tyres and pace).
        {1,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},
        {2,false,-1},{2,false,-1},{2,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},
        // 180-189: calm and hot battle lines, then the time before the race.
        {1,false,108},{1,false,108},{2,false,20},{2,false,20},
        {1,false,-1},{1,false,-1},{2,false,-1},{2,false,-1},{1,false,-1},{1,false,-1},
        // 190-201: the series.
        {1,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},{2,false,-1},{2,false,-1},
        {2,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},{1,false,-1},
    };

    uint64 SpeechHash(int64 Frame,int32 Salt,uint64 Seed)
    {
        uint64 X=uint64(Frame)*0x9e3779b97f4a7c15ull ^ (uint64(Salt+1)<<32) ^ Seed;
        X=(X^(X>>30))*0xbf58476d1ce4e5b9ull;
        X=(X^(X>>27))*0x94d049bb133111ebull;
        return X^(X>>31);
    }

    // Idea 6: slot of a spoken number. P1-P24 (FRaceAudio::CastPositionSlot), then 0.2-2.9 s in tenths, then 3-9 whole seconds.
    int32 GapSlot(double Seconds)
    {
        if(!FMath::IsFinite(Seconds) || Seconds<.15 || Seconds>=9.5) return INDEX_NONE;
        const int32 Tenths=FMath::RoundToInt(Seconds*10.);
        if(Tenths<30) return 24+FMath::Clamp(Tenths,2,29)-2;
        return 52+FMath::Clamp(FMath::RoundToInt(Seconds),3,9)-3;
    }
    // The value a gap slot actually says, so a trend is judged on what the driver heard.
    double SlotSeconds(int32 Slot) { return Slot<52 ? (Slot-24+2)/10. : double(Slot-52+3); }
    const TCHAR* NumberName(int32 Slot,TCHAR* Buffer,int32 Size)
    {
        if(Slot<24) FCString::Snprintf(Buffer,Size,TEXT("p%d"),Slot+1);
        else if(Slot<52) FCString::Snprintf(Buffer,Size,TEXT("g%d"),Slot-24+2);
        else FCString::Snprintf(Buffer,Size,TEXT("s%d"),Slot-52+3);
        return Buffer;
    }

    // Match the simulator compounds' t_opt_c: road summer no longer borrows the default racing temperature.
    double TyreWindow(uint32 Compound) { return Compound==3 ? 58. : Compound==2 ? 72. : Compound==1 ? 90. : 85.; }
}

uint8 FRaceAudio::RolesFor(int32 Cue)
{
    static_assert(UE_ARRAY_COUNT(CueTable)==CallCount);
    return CueTable[Cue].Roles;
}

bool FRaceAudio::IsRadioCue(int32 Cue) { return CueTable[Cue].bRadio; }
int32 FRaceAudio::CueFallback(int32 Cue) { return CueTable[Cue].Fallback; }

bool FRaceAudio::CombinesLines(int32 Cue)
{
    // Idea 5: presenter-and-analyst pairs whose takes all share one line order, so a lead from one take
    // can meet the reply from another. Keep in step with COMBINE in render_race_speech.py.
    switch(static_cast<ECall>(Cue))
    {
    case ECall::CastPitEntry: case ECall::CastPass: case ECall::CastPackBattle: case ECall::CastFinalLap:
    case ECall::CastLeadPit: case ECall::CastPassFront: case ECall::CastFinalLapClose: case ECall::CastFastestLap:
        return true;
    default:
        return false;
    }
}

int32 FRaceAudio::CrewFor(int32 Cue) const
{
    if(IsRadioCue(Cue) && Speech==ESpeech::Broadcast && InsertCar>=0 && InsertCar<MaxCars) return RadioCrew[InsertCar];
    return IsRadioCue(Cue) && Speech==ESpeech::Radio && SpeechCar>=0 && SpeechCar<MaxCars ? RadioCrew[SpeechCar] : 0;
}

int64 FRaceAudio::FillSpacing() const { return int64(RacePhase==EPhase::Closing ? 16 : RacePhase==EPhase::Early ? 28 : 24)*SimFrameHz; }
int64 FRaceAudio::HotSpacing() const { return int64(RacePhase==EPhase::Closing ? 12 : 20)*SimFrameHz; }

// Nation codes of cast slots 170-185: DriverBios::NationOrder (the order of NATIONS in render_race_speech.py).

int32 FRaceAudio::CastNationSlot(int32 Car)
{
    const RaceRoster::FEntry* E=RaceRoster::Find(Car);
    if(!E || !E->Nation) return INDEX_NONE;
    for(int32 N=0;N<int32(UE_ARRAY_COUNT(DriverBios::NationOrder));++N)
        if(FCString::Strcmp(E->Nation->Code,DriverBios::NationOrder[N])==0) return CastFirstNation+N;
    return INDEX_NONE;
}

bool FRaceAudio::CastLapTimeSlots(double Seconds,int32& Minute,int32& Second,int32& Tenth)
{
    // "One thirty-two point four." for 1:32.4; read in tenths, as the timing screen rounds.
    Minute=Second=Tenth=INDEX_NONE;
    if(!FMath::IsFinite(Seconds) || Seconds<60. || Seconds>=239.95) return false;
    const int32 Tenths=FMath::RoundToInt(Seconds*10.);
    Minute=CastFirstLapMinute+Tenths/600-1;
    Second=CastFirstLapSecond+(Tenths%600)/10;
    Tenth=CastFirstLapTenth+Tenths%10;
    return Tenths/600>=1 && Tenths/600<=3;
}

FString FRaceAudio::CastSlotName(int32 Slot)
{
    // File names mirror cast_pieces() in render_race_speech.py.
    if(Slot<24) return FString::Printf(TEXT("p%d"),Slot+1);
    if(Slot<53) return FString::Printf(TEXT("t%d"),Slot-23);
    if(Slot<60) return FString::Printf(TEXT("s%d"),Slot-50);
    if(Slot<66) return FString::Printf(TEXT("l%d"),Slot-58);
    if(Slot<CastFirstLapMinute) return FString::Printf(TEXT("s%d"),Slot-56);
    if(Slot<CastFirstLapSecond) return FString::Printf(TEXT("lm%d"),Slot-CastFirstLapMinute+1);
    if(Slot<CastFirstLapTenth) return FString::Printf(TEXT("ls%02d"),Slot-CastFirstLapSecond);
    if(Slot<CastFirstNation) return FString::Printf(TEXT("lt%d"),Slot-CastFirstLapTenth);
    if(Slot<CastFirstTeam) return FString(TEXT("n"))+FString(DriverBios::NationOrder[Slot-CastFirstNation]).ToLower();
    if(Slot<CastFirstTurnIn) return FString::Printf(TEXT("k%d"),Slot-CastFirstTeam+1);
    if(Slot<CastFirstTurnOut) return FString::Printf(TEXT("ti%d"),Slot-CastFirstTurnIn+1);
    if(Slot<CastSideInside) return FString::Printf(TEXT("to%d"),Slot-CastFirstTurnOut+1);
    if(Slot>=CastFirstCatchLaps) return FString::Printf(TEXT("lc%d"),Slot-CastFirstCatchLaps+2);
    return Slot==CastSideInside ? FString(TEXT("sin")) : Slot==CastSideOutside ? FString(TEXT("sout")) : FString(TEXT("sst"));
}

const FRaceAudio::FCastClip& FRaceAudio::BankClip(int32 Crew,int32 Cue,int32 K,uint8 Mask) const
{
    static const FCastClip None;
    const int32 At=BankAt(Crew,Cue,K,Mask);
    return Bank.IsValidIndex(At) ? Bank[At] : None;
}

uint8 FRaceAudio::RequestedMask(int32 Cue,ESpeech Mode,int32 Car) const
{
    const uint8 Cast=Mode==ESpeech::Broadcast ? BroadcastMask :
        Mode==ESpeech::Radio && Car>=0 && Car<MaxCars ? RadioMask[Car] : 0;
    return Cast & RolesFor(Cue);
}

uint8 FRaceAudio::ResolvedMask(int32 Cue,uint8 Requested) const
{
    return Requested && !BankClip(0,Cue,0,Requested).PCM.IsEmpty() ? Requested : 0;
}

bool FRaceAudio::HasCue(ECall Kind,uint8 Mask) const
{
    const int32 Cue=static_cast<int32>(Kind);
    return !BankClip(0,Cue,0,ResolvedMask(Cue,Mask & RolesFor(Cue))).PCM.IsEmpty();
}

FRaceAudio::ECall FRaceAudio::Situational(ECall Wanted) const
{
    int32 Cue=static_cast<int32>(Wanted);
    // A hot cue falls back to its situational cue, which may itself fall back to the plain one.
    while(BankClip(0,Cue,0,0).PCM.IsEmpty() && CueFallback(Cue)>=0) Cue=CueFallback(Cue);
    return static_cast<ECall>(Cue);
}

void FRaceAudio::LoadVoiceCast(const FString& Assets,uint64 RaceSeed)
{
    // Independent streams: the announcer draw cannot affect the engineer
    // permutation, the sim RNG or exhaust, and seeking does not draw again.
    const auto Draw=[](uint64& State)
    {
        uint64 X=(State+=0x9e3779b97f4a7c15ull);
        X=(X^(X>>30))*0xbf58476d1ce4e5b9ull;
        X=(X^(X>>27))*0x94d049bb133111ebull;
        return X^(X>>31);
    };
    VoiceSeed=RaceSeed;
    ResetBroadcastHistory();
    VoiceTrace.Reset();
    LoadHeardMemory();
    uint64 Presenter=RaceSeed^0x589965cc75374cc3ull;
    uint64 Analyst=RaceSeed^0x1d8e4e27c47d124full;
    uint64 Engineer=RaceSeed^0xeb44accab455d165ull;
    BroadcastMask=uint8(((Draw(Presenter)&3)==0?1:0) | ((Draw(Analyst)&3)==0?2:0));
    int32 Perm[MaxCars];
    for(int32 I=0;I<MaxCars;++I) {Perm[I]=I; RadioMask[I]=0; RadioCrew[I]=uint8(RaceRoster::RadioCrewOf(I));}
    static_assert(RaceRoster::RadioCrews==CrewSets);
    // Fictional roster metadata for numbered entrant slots (1-based car numbers 3, 8, 13, 19, 23,
    // kept in RaceRoster::DriverVoiceFemale); no driver names or visual attributes are inspected.
    for(int32 I=0;I<MaxCars;++I) if(RaceRoster::DriverVoiceFemale(I)) RadioMask[I]|=2;
    constexpr int32 WomenEngineers=4;
    for(int32 I=0;I<WomenEngineers;++I)
    {
        const int32 Pick=I+int32(Draw(Engineer)%uint64(MaxCars-I));
        Swap(Perm[Pick],Perm[I]);
        RadioMask[Perm[I]]|=1;
    }
    LoadExtraSpeech(Assets);
    LoadSubtitleTimings(Assets);
}

void FRaceAudio::LoadExtraSpeech(const FString& Assets)
{
    const auto Load=[this](const FString& File,FCastClip& V,bool bOptional)
    {
        V.PCM.Reset(); V.Lines.Reset(); V.RMS=0.f;
        if(bOptional && !FPaths::FileExists(File)) return;
        TArray<float> Float;
        LoadMono(File,Float);
        // 16-bit is what the bank holds on disk; keeping it halves the memory of the larger bank.
        V.PCM.SetNumUninitialized(Float.Num());
        double Sum=0.;
        for(int32 I=0;I<Float.Num();++I)
        {
            V.PCM[I]=int16(FMath::Clamp(FMath::RoundToInt(Float[I]*32767.f),-32767,32767));
            Sum+=double(Float[I])*Float[I];
        }
        V.RMS=float(FMath::Sqrt(Sum/FMath::Max(1,Float.Num())));
    };
    Bank.Reset(); Bank.SetNum(CrewSets*CallCount*(1+MaxWordings)*4);
    CalloutNumbers.Reset(); CalloutNumbers.SetNum(MaxCars*2);
    CalloutSurnames.Reset(); CalloutSurnames.SetNum(RaceRoster::PoolCount*2);
    Replies.Reset(); Replies.SetNum(CrewSets*CallCount*MaxReplies*2);
    Numbers.Reset(); Numbers.SetNum(CrewSets*NumberSlots*2);
    CastSlots.Reset(); CastSlots.SetNum(CastSlotCount*2);
    bool NeededRadio[CrewSets][4]={};
    for(int32 Car=0;Car<MaxCars;++Car) NeededRadio[RadioCrew[Car]][RadioMask[Car]]=true;
    int32 Base=0, Loaded=0, Crews=0, Called=0, Replied=0, Counted=0;
    for(int32 C=0;C<CallCount;++C)
    {
        const bool bRadio=IsRadioCue(C);
        for(int32 Crew=0;Crew<(bRadio ? CrewSets : 1);++Crew)
            for(int32 K=0;K<=MaxWordings;++K)
                for(uint8 Mask=0;Mask<4;++Mask)
                {
                    // Only what this race can request: the masks of that crew's cars, or the broadcast cast.
                    const uint8 Roles=RolesFor(C);
                    bool bNeeded=Mask==0;
                    if(!bNeeded && !(Mask & ~Roles))
                    {
                        if(!bRadio) bNeeded=(BroadcastMask & Roles)==Mask;
                        else for(uint8 Full=0;Full<4;++Full) bNeeded|=NeededRadio[Crew][Full] && (Full & Roles)==Mask;
                    }
                    if(!bNeeded) continue;
                    FString Relative=FString::Printf(TEXT("Audio/voice-%d"),C);
                    if(K) Relative+=FString::Printf(TEXT("-v%d"),K);
                    if(Crew) Relative+=FString::Printf(TEXT("-c%d"),Crew);
                    if(Mask) Relative+=FString::Printf(TEXT("-m%d"),Mask);
                    Relative+=TEXT(".wav");
                    FCastClip& V=Bank[BankAt(Crew,C,K,Mask)];
                    // Cues 0-29 at crew 0 are the original bank and always present; everything else is optional.
                    Load(Assets/Relative,V,C>=static_cast<int32>(ECall::CastQuiet) || K || Crew);
                    if(V.PCM.IsEmpty()) continue;
                    if(!K && !Crew) ++Base; else if(!Crew) ++Loaded; else ++Crews;
                }
    }
    const int32 PresenterFemale=(BroadcastMask&1)!=0 ? 1 : 0;
    for(int32 Car=0;Car<MaxCars;++Car)
    {
        FCastClip& V=CalloutNumbers[CalloutNumberAt(Car,PresenterFemale)];
        Load(Assets/FString::Printf(TEXT("Audio/calloutnum-%d%s.wav"),Car+1,PresenterFemale ? TEXT("-f") : TEXT("")),V,true);
        Called+=!V.PCM.IsEmpty();
    }
    for(int32 Pool=0;Pool<RaceRoster::PoolCount;++Pool)
    {
        FCastClip& V=CalloutSurnames[CalloutSurnameAt(Pool,PresenterFemale)];
        Load(Assets/FString::Printf(TEXT("Audio/calloutsur-%d%s.wav"),Pool+1,PresenterFemale ? TEXT("-f") : TEXT("")),V,true);
        Called+=!V.PCM.IsEmpty();
    }
    for(int32 Slot=0;Slot<CastSlotCount;++Slot)
    {
        const FString Name=CastSlotName(Slot);
        FCastClip& V=CastSlots[Slot*2+PresenterFemale];
        Load(Assets/FString::Printf(TEXT("Audio/castnum-%s%s.wav"),*Name,PresenterFemale ? TEXT("-f") : TEXT("")),V,true);
        Called+=!V.PCM.IsEmpty();
    }
    // Driver backstories (docs/driver-backstories.md): this race's 24 drivers in the presenter's voice, and the analyst's
    // notes those stories need. All optional; a part longer than 5.4 s (presenter) or 4.4 s (analyst) is dropped.
    BioPresenter.Reset(); BioPresenter.SetNum(MaxCars);
    BioNote.Reset(); BioNote.SetNum(DriverBios::Kinds*DriverBios::Options*2);
    BioKindOf.Init(int8(INDEX_NONE),MaxCars); BioOptionOf.Init(int8(INDEX_NONE),MaxCars);
    bBioReady=false;
    int32 BioParts=0, BioNotes=0, BioLong=0;
    {
        static const bool bBiosOk=DriverBios::SelfTest();
        ensureMsgf(bBiosOk,TEXT("DriverBios self-test failed: driver backstories are off"));
        if(bBiosOk && RaceRoster::Enabled())
        {
            const int32 AnalystFemale=(BroadcastMask&2)!=0 ? 1 : 0;
            bool bNeed[DriverBios::Kinds][DriverBios::Options]={};
            for(int32 Car=0;Car<MaxCars;++Car)
            {
                const int32 Pool=RaceRoster::PoolIndexOf(Car);
                const int32 Kind=Pool>=0 ? DriverBios::Kind(VoiceSeed,Pool) : INDEX_NONE;
                const int32 Option=Pool>=0 ? DriverBios::Option(Pool,Kind) : INDEX_NONE;
                if(Option==INDEX_NONE) continue;
                FCastClip& V=BioPresenter[Car];
                Load(Assets/FString::Printf(TEXT("Audio/bio-%d-%d%s.wav"),Pool+1,Kind,PresenterFemale ? TEXT("-f") : TEXT("")),V,true);
                if(V.PCM.Num()>Rate*54/10) { V.PCM.Reset(); V.Lines.Reset(); ++BioLong; }
                if(V.PCM.IsEmpty()) continue;
                BioKindOf[Car]=int8(Kind); BioOptionOf[Car]=int8(Option); bNeed[Kind][Option]=true; ++BioParts;
            }
            for(int32 Kind=0;Kind<DriverBios::Kinds;++Kind)
                for(int32 Option=0;Option<DriverBios::Options;++Option)
                    for(int32 W=1;W<=2;++W)
                    {
                        if(!bNeed[Kind][Option]) continue;
                        FCastClip& V=BioNote[BioNoteAt(Kind,Option,W)];
                        Load(Assets/FString::Printf(TEXT("Audio/bioa-%d-%d-%d%s.wav"),Kind,Option,W,AnalystFemale ? TEXT("-f") : TEXT("")),V,true);
                        if(V.PCM.Num()>Rate*44/10) { V.PCM.Reset(); V.Lines.Reset(); ++BioLong; }
                        BioNotes+=!V.PCM.IsEmpty();
                    }
            bBioReady=BioParts>0 && BioNotes>0;
        }
    }
    // Driver replies (idea 9) need the driver's voice, numbers (idea 6) the engineer's: load what this race's cars use.
    bool DriverFemale[CrewSets][2]={}, EngineerFemale[CrewSets][2]={};
    for(int32 Car=0;Car<MaxCars;++Car)
    {
        DriverFemale[RadioCrew[Car]][(RadioMask[Car]&2)!=0]=true;
        EngineerFemale[RadioCrew[Car]][(RadioMask[Car]&1)!=0]=true;
    }
    for(int32 Crew=0;Crew<CrewSets;++Crew)
    {
        const FString CrewTag=Crew ? FString::Printf(TEXT("-c%d"),Crew) : FString();
        for(int32 C=0;C<CallCount;++C)
        {
            if(!IsRadioCue(C) || RolesFor(C)!=1) continue;
            for(int32 K=0;K<MaxReplies;++K)
                for(int32 Female=0;Female<2;++Female)
                {
                    if(!DriverFemale[Crew][Female]) continue;
                    FCastClip& V=Replies[ReplyAt(Crew,C,K,Female)];
                    Load(Assets/FString::Printf(TEXT("Audio/reply-%d-%d%s%s.wav"),C,K+1,*CrewTag,Female ? TEXT("-f") : TEXT("")),V,true);
                    Replied+=!V.PCM.IsEmpty();
                }
        }
        for(int32 Slot=0;Slot<NumberSlots;++Slot)
            for(int32 Female=0;Female<2;++Female)
            {
                if(!EngineerFemale[Crew][Female]) continue;
                TCHAR Name[8];
                FCastClip& V=Numbers[NumberAt(Crew,Slot,Female)];
                Load(Assets/FString::Printf(TEXT("Audio/num-%s%s%s.wav"),NumberName(Slot,Name,int32(UE_ARRAY_COUNT(Name))),*CrewTag,
                    Female ? TEXT("-f") : TEXT("")),V,true);
                Counted+=!V.PCM.IsEmpty();
            }
    }
    int64 Bytes=0;
    for(const TArray<FCastClip>* Set:{&Bank,&CalloutNumbers,&CalloutSurnames,&Replies,&Numbers,&CastSlots,&BioPresenter,&BioNote})
        for(const FCastClip& V:*Set) Bytes+=V.PCM.Num()*int64(sizeof(int16));
    for(const RaceCorners::FCorner& C:Corners)
        VoiceTrace+=FString::Printf(TEXT("voice_corner id=%d s0=%.1f s1=%.1f apex=%.1f dir=%d turn_deg=%.1f min_r=%.0f kind=%d\n"),
            C.Id,C.S0,C.S1,C.Apex,C.Dir,C.TurnDeg,C.MinR,int32(C.Kind));
    VoiceTrace+=FString::Printf(TEXT("voice_extra base=%d wordings=%d crew_clips=%d callouts=%d replies=%d numbers=%d bio=%d/%d bio_long=%d bytes=%lld\n"),
        Base,Loaded,Crews,Called,Replied,Counted,BioParts,BioNotes,BioLong,Bytes);
}

bool FRaceAudio::NamesCar(ECall Kind)
{
    switch(Kind)
    {
    case ECall::LeadChange: case ECall::CastPitEntry: case ECall::CastPass: case ECall::CastLeadPressure:
    case ECall::CastPackBattle: case ECall::CastLeadClear: case ECall::CastFinalLap: case ECall::CastLeadPit:
    case ECall::CastClosing: case ECall::CastPitCompareRejoin: case ECall::CastPitCompareResult:
    case ECall::CastPassFront: case ECall::CastFinalLapClose: case ECall::CastFastestLap: case ECall::CastLaunchGain:
    case ECall::CastSpin: case ECall::CastMoment: case ECall::CastOffTrack: case ECall::CastOffTrackMinor:
    case ECall::CastSlowCar: case ECall::CastRetiredGravel: case ECall::CastRetired: case ECall::CastBackUnderway:
    case ECall::CastDownTo: case ECall::CastUpInto: case ECall::CastLeadingBy: case ECall::CastGapChasing:
    case ECall::CastBigMover: case ECall::CastFastestRecap: case ECall::CastWinner: case ECall::LeadChangeHot:
    case ECall::CastPassFrontHot: case ECall::CastFinalLapHot: case ECall::CastOnAirBattle:
    case ECall::CastContact: case ECall::CastAskBattle: case ECall::CastAskLate: case ECall::CastRecapTime: case ECall::CastStopTime: case ECall::CastFromNation: case ECall::CastTeam:
    case ECall::CastStartedFrom: case ECall::CastBio: case ECall::CastPassWhere: case ECall::CastRecallPass:
    case ECall::CastGapDown: case ECall::CastGapUp:
    case ECall::CastStoryPayoff: case ECall::CastProjectCatch: case ECall::CastStillToStop: case ECall::CastGapDownHot:
    case ECall::CastCornerGain: case ECall::CastCornerLose: case ECall::CastStraightBehind: case ECall::CastStraightAhead:
    case ECall::CastBrakeLater: case ECall::CastUndercut: case ECall::CastOvercut: case ECall::CastPitSame:
    case ECall::CastFresherTyres: case ECall::CastPacePush: case ECall::CastPaceSave:
    case ECall::CastBattleCalm: case ECall::CastBattleHot: case ECall::CastPressureCalm: case ECall::CastPressureHot:
    case ECall::CastGridBio:
    case ECall::CastSeriesRivals: case ECall::CastSeriesTraded: case ECall::CastSeriesProvisional:
        return true;
    default:
        return false;
    }
}

bool FRaceAudio::IsUrgentClass(ECall Kind)
{
    return Kind==ECall::CastSpin || Kind==ECall::CastMoment || Kind==ECall::CastOffTrack ||
        Kind==ECall::CastSlowCar || Kind==ECall::CastRetired || Kind==ECall::CastRetiredGravel ||
        Kind==ECall::CastContact || Kind==ECall::CastYellow;
}

int32 FRaceAudio::CastGapSlot(double Seconds)
{
    if(!FMath::IsFinite(Seconds) || Seconds<.05 || Seconds>=9.5) return INDEX_NONE;
    const int32 Tenths=FMath::RoundToInt(Seconds*10.);
    if(Tenths<30) return 24+FMath::Max(Tenths,1)-1;
    return 53+FMath::Clamp(FMath::RoundToInt(Seconds),3,9)-3;
}

bool FRaceAudio::CalloutClips(int32 Car,const FCastClip*& Number,const FCastClip*& Surname) const
{
    if(!RaceRoster::Find(Car)) return false;
    const int32 Female=(BroadcastMask&1)!=0 ? 1 : 0;
    const int32 Pool=RaceRoster::PoolIndexOf(Car);
    if(!CalloutNumbers.IsValidIndex(CalloutNumberAt(Car,Female)) || Pool<0 ||
        !CalloutSurnames.IsValidIndex(CalloutSurnameAt(Pool,Female))) return false;
    Number=&CalloutNumbers[CalloutNumberAt(Car,Female)];
    Surname=&CalloutSurnames[CalloutSurnameAt(Pool,Female)];
    return !Number->PCM.IsEmpty() && !Surname->PCM.IsEmpty();
}

bool FRaceAudio::PlayComposed(ECall Kind,int32 Priority,int64 Frame,int32 Car,const FParts& Parts,int32 RepeatSec)
{
    PendingParts=Parts;
    const bool bPlayed=PlaySpeech(Kind,Priority,Frame,Car,RepeatSec);
    PendingParts={};
    return bPlayed;
}

bool FRaceAudio::HasRestedSentence(int32 Crew,int32 Cue,uint8 Mask,int64 Frame) const
{
    for(int32 K=0;K<=MaxWordings;++K)
        if(!BankClip(Crew,Cue,K,Mask).PCM.IsEmpty() && SentenceRested(Cue,K,Frame)) return true;
    return false;
}

const FRaceAudio::FCastClip& FRaceAudio::PickWording(int32 Crew,int32 Cue,uint8 Mask,int64 Frame,int32& Wording)
{
    // A moment picks from the takes that are loaded by a hash of the frame, so a replay from the same
    // point says the same thing. Idea 2: never the take this cue used last time, when there is another.
    int32 Index[1+MaxWordings];
    int32 N=0;
    for(int32 K=0;K<=MaxWordings;++K)
        if(!BankClip(Crew,Cue,K,Mask).PCM.IsEmpty()) Index[N++]=K;
    if(!N) { Wording=0; return BankClip(Crew,Cue,0,Mask); }
    const uint64 X=SpeechHash(Frame,Cue,VoiceSeed);
    if(Speech==ESpeech::Broadcast)
    {
        // Readings at a different speed can have identical wording. Prefer an unheard
        // line over another take of the same recent sentence, then rotate through takes.
        bool bFresh=false;
        for(int32 I=0;I<N;++I)
        {
            const auto& Lines=BankClip(Crew,Cue,Index[I],Mask).Lines;
            bFresh |= Lines.Num()>0 && !RecentBroadcastLines.Contains(Lines[0].English);
        }
        // A line that has to be said (a pass, a contact) also takes a sentence not said for five minutes when there is
        // one, and otherwise the one said longest ago.
        bool bAnyRested=false;
        int64 Oldest=TNumericLimits<int64>::Max();
        if(bTopicScore)
            for(int32 I=0;I<N;++I)
            {
                bAnyRested|=SentenceRested(Cue,Index[I],Frame);
                Oldest=FMath::Min(Oldest,Variety->WordingAt[Cue][Index[I]]);
            }
        int32 Best[1+MaxWordings], Count=0;
        uint32 Least=MAX_uint32;
        for(int32 I=0;I<N;++I)
        {
            const int32 K=Index[I];
            const auto& Lines=BankClip(Crew,Cue,K,Mask).Lines;
            if(bTopicScore ? (bAnyRested ? !SentenceRested(Cue,K,Frame) : Variety->WordingAt[Cue][K]!=Oldest) : bFresh && (Lines.IsEmpty() || RecentBroadcastLines.Contains(Lines[0].English))) continue;
            // Least used in this race first; among those, the one heard least in earlier races (stage 1 C).
            const uint32 Used=uint32(BroadcastTakeUse[Cue][K])*16u+(bHeardMemory ? uint32(HeardBefore.Get(Cue,K)) : 0u);
            if(Used<Least) { Least=Used; Count=0; }
            if(Used==Least) Best[Count++]=K;
        }
        if(Count)
        {
            Wording=Best[X%uint64(Count)];
            auto& Used=BroadcastTakeUse[Cue][Wording];
            if(Used<MAX_uint16) ++Used;
            return BankClip(Crew,Cue,Wording,Mask);
        }
    }
    if(bTopicScore)
    {
        // Radio: a wording not used for five minutes when there is one, otherwise the one used longest ago.
        int64 Oldest=TNumericLimits<int64>::Max();
        bool bAnyRested=false;
        for(int32 I=0;I<N;++I)
        {
            bAnyRested|=SentenceRested(Cue,Index[I],Frame);
            Oldest=FMath::Min(Oldest,Variety->WordingAt[Cue][Index[I]]);
        }
        int32 Kept=0;
        for(int32 I=0;I<N;++I)
            if(bAnyRested ? SentenceRested(Cue,Index[I],Frame) : Variety->WordingAt[Cue][Index[I]]==Oldest) Index[Kept++]=Index[I];
        N=Kept;
    }
    int32 Pick=int32(X%uint64(N));
    if(N>1 && Index[Pick]==LastWording[Cue]) Pick=(Pick+1+int32((X>>20)%uint64(N-1)))%N;
    Wording=Index[Pick];
    LastWording[Cue]=int8(Wording);
    return BankClip(Crew,Cue,Wording,Mask);
}

const FRaceAudio::FCastClip* FRaceAudio::Compose(TConstArrayView<FPiece> Pieces,int32 FirstCaption,const FSubtitleLine* Lead)
{
    // Three buffers: the one playing and the one whose squelch tail is fading are never overwritten.
    FCastClip* Out=nullptr;
    constexpr int32 Buffers=int32(UE_ARRAY_COUNT(Composed));
    for(int32 Tries=0;Tries<Buffers && !Out;++Tries)
    {
        ComposedAt=(ComposedAt+1)%Buffers;
        if(&Composed[ComposedAt]!=ActiveVoice && &Composed[ComposedAt]!=TailVoice && &Composed[ComposedAt]!=QueuedVoice) Out=&Composed[ComposedAt];
    }
    check(Out);
    Out->PCM.Reset(); Out->Lines.Reset();
    bool bCaptions=true;
    TArray<FSubtitleLine> Lines;
    double Sum=0.;
    for(int32 P=0;P<Pieces.Num();++P)
    {
        const FPiece& Piece=Pieces[P];
        const int32 Offset=Out->PCM.Num();
        const int32 Start=FMath::Clamp(Piece.Start,0,Piece.Source->PCM.Num());
        const int32 End=FMath::Clamp(Piece.End,Start,Piece.Source->PCM.Num());
        Out->PCM.Append(Piece.Source->PCM.GetData()+Start,End-Start);
        for(int32 I=Start;I<End;++I) Sum+=FMath::Square(Piece.Source->PCM[I]/32767.);
        if(Piece.GapAfter>0) Out->PCM.AddZeroed(Piece.GapAfter);
        if(P==FirstCaption && Lead)
        {
            FSubtitleLine Name=*Lead;
            Name.Start=Offset; Name.End=Out->PCM.Num();
            Lines.Add(MoveTemp(Name));
            continue;
        }
        if(Piece.Source->Lines.IsEmpty()) { bCaptions=false; continue; }
        for(FSubtitleLine Line:Piece.Source->Lines)
        {
            if(Line.End<=Start || Line.Start>=End) continue;
            Line.Start=Offset+FMath::Max(Line.Start,Start)-Start;
            Line.End=Offset+FMath::Min(Line.End,End)-Start;
            Lines.Add(MoveTemp(Line));
        }
    }
    if(bCaptions) Out->Lines=MoveTemp(Lines);
    Out->RMS=float(FMath::Sqrt(Sum/FMath::Max(1,Out->PCM.Num())));
    return Out;
}

void FRaceAudio::LoadSubtitleTimings(const FString& Assets)
{
    FString Json;
    if(!FFileHelper::LoadFileToString(Json,*(Assets/TEXT("Audio/speech-manifest.json")))) return;
    TArray<TSharedPtr<FJsonValue>> Entries;
    if(!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Json),Entries)) return;
    for(const auto& Entry:Entries)
    {
        const TSharedPtr<FJsonObject>* Object=nullptr;
        if(!Entry || !Entry->TryGetObject(Object) || !Object || !Object->IsValid()) continue;
        int32 Cue=-1, Mask=0, Frames=0, SampleRate=0, Wording=0, CalloutNumber=0, CalloutSurname=0, Crew=0, Reply=0, Slot=-1;
        int32 BioPool=0, BioNoteKind=0, BioNoteOption=0, BioNoteWording=0;
        bool bFemale=false;
        const TArray<TSharedPtr<FJsonValue>>* Lines=nullptr;
        (*Object)->TryGetBoolField(TEXT("female"),bFemale);
        (*Object)->TryGetNumberField(TEXT("crew"),Crew);
        if(Crew<0 || Crew>=CrewSets) continue;
        FCastClip* Choice=nullptr;
        if((*Object)->TryGetNumberField(TEXT("callout_number"),CalloutNumber))
        {
            // Spoken car-number piece of the callout ("Car fourteen,"): no cue, one line.
            // (Banks rendered before the per-race name draw carry a single "callout" entry
            // per car instead; those no longer match any clip and are skipped.)
            if(CalloutNumber<1 || CalloutNumber>MaxCars) continue;
            Choice=&CalloutNumbers[CalloutNumberAt(CalloutNumber-1,bFemale ? 1 : 0)];
        }
        else if((*Object)->TryGetNumberField(TEXT("callout_surname"),CalloutSurname))
        {
            // Spoken surname piece of the callout (pool index from RaceRoster): one line.
            if(CalloutSurname<1 || CalloutSurname>RaceRoster::PoolCount) continue;
            Choice=&CalloutSurnames[CalloutSurnameAt(CalloutSurname-1,bFemale ? 1 : 0)];
        }
        else if((*Object)->TryGetNumberField(TEXT("cast_slot"),Slot))
        {
            if(Slot<0 || Slot>=CastSlotCount) continue;
            Choice=&CastSlots[Slot*2+(bFemale ? 1 : 0)];
        }
        else if((*Object)->TryGetNumberField(TEXT("bio_pool"),BioPool))
        {
            // A driver's story (presenter), held per car for this race: only the presenter's own gender is loaded.
            int32 BioKind=-1;
            if(!(*Object)->TryGetNumberField(TEXT("bio_kind"),BioKind) || BioPool<1 || BioPool>RaceRoster::PoolCount ||
                (bFemale ? 1 : 0)!=((BroadcastMask&1)!=0 ? 1 : 0)) continue;
            for(int32 Car=0;Car<MaxCars && !Choice;++Car)
                if(RaceRoster::PoolIndexOf(Car)==BioPool-1 && BioKindOf.IsValidIndex(Car) && BioKindOf[Car]==BioKind) Choice=&BioPresenter[Car];
            if(!Choice) continue;
        }
        else if((*Object)->TryGetNumberField(TEXT("bio_note_kind"),BioNoteKind))
        {
            // The analyst's note on a story (shared by every driver with that option).
            if(!(*Object)->TryGetNumberField(TEXT("bio_note_option"),BioNoteOption) ||
                !(*Object)->TryGetNumberField(TEXT("bio_note_wording"),BioNoteWording) ||
                BioNoteKind<0 || BioNoteKind>=DriverBios::Kinds || BioNoteOption<0 || BioNoteOption>=DriverBios::Options ||
                BioNoteWording<1 || BioNoteWording>2 || (bFemale ? 1 : 0)!=((BroadcastMask&2)!=0 ? 1 : 0)) continue;
            Choice=&BioNote[BioNoteAt(BioNoteKind,BioNoteOption,BioNoteWording)];
        }
        else if((*Object)->TryGetNumberField(TEXT("slot"),Slot))
        {
            // Number piece (idea 6).
            if(Slot<0 || Slot>=NumberSlots) continue;
            Choice=&Numbers[NumberAt(Crew,Slot,bFemale ? 1 : 0)];
        }
        else if(!(*Object)->TryGetNumberField(TEXT("cue"),Cue) || Cue<0 || Cue>=CallCount) continue;
        else if((*Object)->TryGetNumberField(TEXT("reply"),Reply))
        {
            // Driver reply (idea 9).
            if(Reply<1 || Reply>MaxReplies) continue;
            Choice=&Replies[ReplyAt(Crew,Cue,Reply-1,bFemale ? 1 : 0)];
        }
        else
        {
            (*Object)->TryGetNumberField(TEXT("variant"),Wording);
            if(!(*Object)->TryGetNumberField(TEXT("mask"),Mask) || Mask<0 || Mask>=4 || Wording<0 || Wording>MaxWordings) continue;
            Choice=&Bank[BankAt(Crew,Cue,Wording,uint8(Mask))];
        }
        if(!(*Object)->TryGetNumberField(TEXT("frames"),Frames) || Frames<=0 ||
            !(*Object)->TryGetNumberField(TEXT("rate"),SampleRate) || SampleRate!=Rate ||
            !(*Object)->TryGetArrayField(TEXT("lines"),Lines)) continue;
        if(Frames!=Choice->PCM.Num()) continue; // a different take must never receive mismatched timing
        TArray<FSubtitleLine> Validated;
        int32 Previous=0;
        for(const auto& Line:*Lines)
        {
            const TSharedPtr<FJsonObject>* O=nullptr;
            FSubtitleLine Caption;
            if(!Line || !Line->TryGetObject(O) || !O || !O->IsValid() || !(*O)->TryGetNumberField(TEXT("start"),Caption.Start) ||
                !(*O)->TryGetNumberField(TEXT("end"),Caption.End) || Caption.Start<Previous ||
                Caption.End<=Caption.Start || Caption.End>Frames || !(*O)->TryGetStringField(TEXT("text"),Caption.English) ||
                !(*O)->TryGetStringField(TEXT("ja"),Caption.Japanese) || Caption.English.IsEmpty() || Caption.Japanese.IsEmpty()) break;
            Previous=Caption.End;
            Validated.Add(MoveTemp(Caption));
        }
        if(Validated.Num()==Lines->Num()) Choice->Lines=MoveTemp(Validated);
    }
}

FRaceSubtitleText FRaceAudio::CurrentSubtitle() const
{
    if(!HasSubtitles()) return {};
    if(!ActiveVoice || Clip<0)
    {
        // The commentary has the caption line; the venue PA uses it only while no commentary clip is playing, and
        // not from inside a car, where the loudspeakers are not heard.
        FString En,Ja;
        if(bVenuePACabin || !VenuePA.Subtitle(En,Ja)) return {};
        return {bEnglishSubtitles && !En.IsEmpty() ? TEXT("[PA] ")+En : FString(),
            bJapaneseSubtitles && !Ja.IsEmpty() ? TEXT("\u3010\u5834\u5185\u3011")+Ja : FString()};
    }
    // The mixer cursor runs ahead of what's audible by the queued audio.
    auto* Audio=Stream.Get();
    const int32 At=FMath::Max(0, ClipIndex-(Audio ? Audio->GetAvailableAudioByteCount()/OutputFrameBytes() : 0));
    for(int32 I=0;I<ActiveVoice->Lines.Num();++I)
    {
        const auto& Line=ActiveVoice->Lines[I];
        if(At>=Line.Start && At<Line.End)
        {
            // Car tag (immersion ideas 6 and 7) when no callout was spoken: "#14 Nakamura | ..." / "14号車 ナカムラ｜...".
            const bool bTag=!SpeechTagEn.IsEmpty() && (bTagEveryLine || I<TagLines);
            const FString En=bTag ? SpeechTagEn+TEXT("  |  ")+Line.English : Line.English;
            const FString Ja=bTag ? SpeechTagJa+TEXT("｜")+Line.Japanese : Line.Japanese;
            return {bEnglishSubtitles ? En : FString(), bJapaneseSubtitles ? Ja : FString()};
        }
    }
    return {};
}

void FRaceAudio::AdvanceSilentSpeech(int32 Frames)
{
    // Muted with captions on: the venue PA keeps its pace too.
    if(VenuePA.Speaking() && (!VenuePA.Waiting() || Clip<0 || bVenuePACabin))
        for(int32 I=0;I<Frames && VenuePA.Speaking();++I) VenuePA.Next(float(Rate));
    if(TailVoice)
    {
        const int32 TailFrames=FMath::Min(Frames,TailVoice->PCM.Num()-SquelchTailIndex);
        SquelchTailIndex+=TailFrames;
        if(SquelchTailIndex>=TailVoice->PCM.Num()) TailVoice=nullptr;
        Frames-=TailFrames;
    }
    if(ActiveVoice)
    {
        ClipIndex+=Frames;
        if(ClipIndex>=ActiveVoice->PCM.Num()) { Clip=INDEX_NONE; ActiveVoice=nullptr; ClipPriority=0; StartQueued(); }
    }
}

FString FRaceAudio::VoiceCastReport() const
{
    FString Out=FString::Printf(TEXT("voice_seed=%llu\nbroadcast_mask=%d\nbroadcast_presenter_female=%d\nbroadcast_analyst_female=%d\n"),
        VoiceSeed,BroadcastMask,(BroadcastMask&1)!=0,(BroadcastMask&2)!=0);
    int32 Engineers=0,Drivers=0;
    for(int32 Car=0;Car<MaxCars;++Car)
    {
        const uint8 Mask=RadioMask[Car];
        Engineers+=(Mask&1)!=0; Drivers+=(Mask&2)!=0;
        Out+=FString::Printf(TEXT("voice_roster car=%d engineer_female=%d driver_female=%d both_mask=%d crew=%d\n"),
            Car+1,(Mask&1)!=0,(Mask&2)!=0,Mask,RadioCrew[Car]);
    }
    Out+=FString::Printf(TEXT("voice_women_engineers=%d\nvoice_women_drivers=%d\n"),Engineers,Drivers);
    return Out;
}

void FRaceAudio::StartQueued()
{
    if(!QueuedVoice) return;
    Clip=QueuedClip; ActiveVoice=QueuedVoice; ClipPriority=QueuedPriority; ClipIndex=0; QueuedVoice=nullptr;
}

void FRaceAudio::ResetSpeech()
{
    FadeOut.Reset(); FadeIndex=0;
    Clip=INDEX_NONE; ClipIndex=0; ClipPriority=0; SpeechDuck=0.f; BroadcastBedPower=0.f;
    ActiveVoice=nullptr; TailVoice=nullptr; SquelchTailIndex=0; ClipGain=1.f; PendingParts={};
    StableLeader=CandidateLeader=Hazard=AnnouncedHazard=INDEX_NONE;
    LeaderSince=HazardSince=0; LastCall=-3600;
    for(auto& N:LastKind) N=-600*SimFrameHz;
    Alongside=Clearing=ClosingOn=INDEX_NONE;
    AlongsideSince=ClearanceSince=ClosingSince=0;
    TrackedLeader=TrackedSecond=INDEX_NONE; TrackedGap=PreviousTrackedGap=0.; GapSince=0;
    bCalledAlongside=bRadioFinished=false;
    for(int32 C=0;C<CallCount;++C) LastWording[C]=LastReply[C]=LastLead[C]=-1;
    bHistoryKnown=false; HistoryTo=-1;
    bTyresIn=bTyresCold=bMentionedTwoToGo=bMentionedLastLap=bMentionedStart=false;
    PaceShown=PaceCandidate=MAX_uint32; PaceSince=0; StintSince=-1;
    HeardPosition=CandidatePosition=0; PositionSince=0;
    PendingLapFact={};
    LastFillerAt=LastReplyAt=CabinCrossAt=-3600; HotSince=-1;
    bMentionedThreeToGo=bMentionedHalfway=bTyresGood=false; EncourageCount=0;
    PendingNumber=INDEX_NONE;
    DropPendingPass(-1,TEXT("reset"));
    ClipEndedAt=LastPassClassAt=-3600; bClipSeen=false;
    PendingIncident={};
    ClipEndFrame=CastFrom=CastPrevEnd=-1; QueuedVoice=nullptr;
    Wants.Reset(); Asks.Reset(); Lock={}; Speaking={}; bLastOffAir=false; PitCar=INDEX_NONE; PitAt=ThirdTick=0;
    for(int32 C=0;C<MaxCars;++C) { IncidentSpokenAt[C]=BackAt[C]=-36000; SpokenPosition[C]=0; }
    bFinishHeard=false; WrapStage=0;   // what the broadcast said, and when, is kept by ResetBroadcastHistory
    WrapWinner=WrapSecond=WrapThird=INDEX_NONE; FinishTick=SecondTick=0;
    // Common gaps (docs/commentary-common-gaps.md).
    InsertCar=INDEX_NONE; RacePhase=EPhase::Early; PendingRadio={}; LastInsertAt=-36000;
    FMemory::Memzero(InsertPace); FMemory::Memzero(InsertLapsSaid);
    PendingContact=PendingYellow=PendingStop={}; StopSeconds=0.;
    for(auto& T:StationarySince) T=-1;
}

FRaceAudio::FSpeechMemory FRaceAudio::SpeechMemory() const
{
    FSpeechMemory M;
    FMemory::Memcpy(M.Kind,LastKind,sizeof(M.Kind));
    FMemory::Memcpy(M.Spoken,IncidentSpokenAt,sizeof(M.Spoken)); FMemory::Memcpy(M.Back,BackAt,sizeof(M.Back));
    FMemory::Memcpy(M.Position,SpokenPosition,sizeof(M.Position)); FMemory::Memcpy(M.LapsSaid,InsertLapsSaid,sizeof(M.LapsSaid));
    M.Call=LastCall; M.Pass=LastPassClassAt; M.Ended=ClipEndedAt; M.Insert=LastInsertAt;
    M.bFinish=bFinishHeard; M.Stage=WrapStage; M.Winner=WrapWinner; M.Second=WrapSecond; M.Third=WrapThird;
    M.FinishAt=FinishTick; M.SecondAt=SecondTick; M.ThirdAt=ThirdTick;
    M.Clip=Clip; M.ClipIndex=ClipIndex; M.ClipPriority=ClipPriority; M.Voice=ActiveVoice; M.ClipGain=ClipGain;
    M.Duck=SpeechDuck; M.Bed=BroadcastBedPower; M.Master=Master; M.From=CastFrom; M.End=ClipEndFrame;
    return M;
}

void FRaceAudio::RestoreSpeechMemory(const FSpeechMemory& M)
{
    FMemory::Memcpy(LastKind,M.Kind,sizeof(M.Kind));
    FMemory::Memcpy(IncidentSpokenAt,M.Spoken,sizeof(M.Spoken)); FMemory::Memcpy(BackAt,M.Back,sizeof(M.Back));
    FMemory::Memcpy(SpokenPosition,M.Position,sizeof(M.Position)); FMemory::Memcpy(InsertLapsSaid,M.LapsSaid,sizeof(M.LapsSaid));
    LastCall=M.Call; LastPassClassAt=M.Pass; ClipEndedAt=M.Ended; LastInsertAt=M.Insert;
    bFinishHeard=M.bFinish; WrapStage=M.Stage; WrapWinner=M.Winner; WrapSecond=M.Second; WrapThird=M.Third;
    FinishTick=M.FinishAt; SecondTick=M.SecondAt; ThirdTick=M.ThirdAt;
    if(!bCarryLine || !M.Voice) return;
    Clip=M.Clip; ClipIndex=M.ClipIndex; ClipPriority=M.ClipPriority; ActiveVoice=M.Voice; ClipGain=M.ClipGain;
    SpeechDuck=M.Duck; BroadcastBedPower=M.Bed; Master=M.Master; CastFrom=M.From; ClipEndFrame=M.End;
}

bool FRaceAudio::HoldsReplay(int64 Frame) const
{
    if(bReplayHoldPA && VenuePA.HoldsReplay(Frame)) return true;
    if(Speech!=ESpeech::Broadcast) return false;
    if(PendingPass.bValid) return true;
    // A third of a second lets the queued sound run out; after a stall the mixer may still be behind the clock.
    return ClipEndFrame>=0 && (Frame<ClipEndFrame+SimFrameHz/3 || (Clip>=0 && Frame<ClipEndFrame+2*SimFrameHz));
}

void FRaceAudio::ResetSpeechAtReplay(int64 Live)
{
    FSpeechMemory Keep=SpeechMemory();
    // A line cut here ends here. A replay line ran on the clock of its older pictures, so it counts as ending now.
    if(Speech==ESpeech::Broadcast)
    {
        if(ReplayVoice.bActive) { if(ReplayVoice.bPlayed) Keep.Ended=Live; }
        else if(ClipEndFrame>=0) Keep.Ended=FMath::Max(Keep.Ended,FMath::Min(ClipEndFrame,Live));
    }
    ResetSpeech();
    RestoreSpeechMemory(Keep);
}

bool FRaceAudio::RadioCalm(int64 Frame) const
{
    // A clearance that could not be said within its three-second window is stale, not pending.
    if(Alongside!=INDEX_NONE || Hazard!=INDEX_NONE ||
        (Clearing!=INDEX_NONE && Frame-ClearanceSince<3*SimFrameHz)) return false;
    for(const ECall Safety:{ECall::StoppedAhead,ECall::RadioAlongside,ECall::RadioClear})
        if(Frame-LastKind[static_cast<int32>(Safety)]<6*SimFrameHz) return false;
    return true;
}

int32 FRaceAudio::ReplyChance(int32 Cue)
{
    // Percent of calls the driver answers. Never on safety, traffic, pit-procedure or number calls.
    switch(static_cast<ECall>(Cue))
    {
    case ECall::RadioTyresIn: return 25;
    case ECall::RadioClosing: case ECall::RadioTyresCold: case ECall::RadioTwoToGo: case ECall::RadioThreeToGo:
    case ECall::RadioLapImproved: case ECall::RadioLapConsistent: case ECall::RadioBehindLostTime: return 30;
    case ECall::RadioLost: case ECall::RadioPersonalBest: case ECall::RadioTyresGood:
    case ECall::RadioAheadQuicker: case ECall::RadioBehindQuicker: return 35;
    case ECall::RadioPassed: case ECall::RadioLastLap: case ECall::RadioGoodStart: case ECall::RadioBadStart:
    case ECall::RadioTyresHot: case ECall::RadioQuickerThanAhead: case ECall::RadioEncourage: return 40;
    case ECall::RadioPush: case ECall::RadioSave: return 45;
    case ECall::RadioFastestLap: return 50;
    case ECall::RadioFlag: case ECall::RadioFlagPodium: case ECall::RadioFlagGained: case ECall::RadioFlagLost: return 60;
    default: return 0;
    }
}

FRaceAudioOnAir FRaceAudio::ShotAt(int64 Frame) const
{
    if(Frame<0 || Ring.IsEmpty()) return {};
    const FRaceAudioOnAir& S=Ring[Frame%Ring.Num()];
    return S.Frame==Frame ? S : FRaceAudioOnAir();
}

bool FRaceAudio::Settled(int64 Frame,int32 Car) const
{
    if(Car==INDEX_NONE) return true;
    // On air for the last 0.4 s, and not cut away from in frames the director has already stepped.
    for(int64 F=Frame-SettleFrames+1;F<=FMath::Max(Frame,NewestShot);++F)
        if(!ShotAt(F).Shows(Car)) return false;
    return true;
}

void FRaceAudio::Want(EWant Source,int32 Car,int32 Car2,int32 Score,bool bUrgent,int64 Frame,int32 Hold,int64 Deadline)
{
    if(Car==INDEX_NONE) return;
    FWant* W=Wants.FindByPredicate([&](const FWant& X){ return X.Source==Source && X.Car==Car && X.Car2==Car2 && Frame<=X.Expiry+SimFrameHz; });
    // Deadline<0 (battle facts): 13 s from when first wanted, one director shot and the request delay.
    // Still true 20 s after that lapsed, the fact is asked about afresh.
    if(W && Deadline<0 && Frame>=W->Deadline+20*SimFrameHz) { W->First=Frame; W->Deadline=Frame+13*SimFrameHz; }
    if(!W)
    {
        W=&Wants.AddDefaulted_GetRef();
        *W={Source,Car,Car2,Score,bUrgent,Frame,Frame,Deadline>=0 ? Deadline : Frame+13*SimFrameHz};
    }
    W->Expiry=Frame+Hold;
}

void FRaceAudio::ResolveRequest(int64 Frame)
{
    Wants.RemoveAll([Frame](const FWant& W){ return Frame>W.Expiry+SimFrameHz; });
    const FWant* Top=nullptr;
    for(const FWant& W:Wants)
        if(Frame<=W.Expiry && Frame<=W.Deadline && (!Top || W.Score>Top->Score || (W.Score==Top->Score && W.First<Top->First))) Top=&W;
    FAsk* Open=Asks.Num() && Asks.Last().End==MAX_int64 ? &Asks.Last() : nullptr;
    // A posted request stays while it is still wanted, so the director holds the car until it is said.
    const bool bSameCars=Open && Top && Open->Call.Car==Top->Car && Open->Call.Car2==Top->Car2;
    if(bSameCars && Open->Call.Score==double(Top->Score) && Open->Call.bUrgent==Top->bUrgent) return;
    // Same cars with another weight: same id, so the director keeps the one story.
    const int32 KeptId=bSameCars ? Open->Call.Id : 0;
    if(Open)
    {
        Open->End=Frame;
        if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty()) VoiceTrace+=FString::Printf(TEXT("voice_request_end tick=%lld id=%d\n"),Frame,Open->Call.Id);
    }
    const FRaceAudioOnAir Now=ShotAt(Frame);
    if(Top && (KeptId || !(Now.Shows(Top->Car) && (Top->Car2==INDEX_NONE || Now.Shows(Top->Car2)))))
    {
        const int32 Id=KeptId ? KeptId : ++NextAsk;
        Asks.Add({Frame,MAX_int64,{Top->Car,Top->Car2,INDEX_NONE,double(Top->Score),Top->bUrgent,Id}});
        if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
            VoiceTrace+=FString::Printf(TEXT("voice_request tick=%lld car=%d car2=%d score=%d id=%d\n"),Frame,Top->Car+1,Top->Car2+1,Top->Score,Id);
    }
    while(Asks.Num() && Asks[0].End!=MAX_int64 && Frame-Asks[0].End>2*SimFrameHz) Asks.RemoveAt(0);
}

void FRaceAudio::DirectorAsks(int64 Frame,FDirectorCall& Request,FDirectorLock& OutLock) const
{
    if(Speech!=ESpeech::Broadcast) return;
    // Delayed both ways, so it does not matter whether audio or director ran first within a tick.
    for(int32 N=Asks.Num()-1;N>=0;--N)
        if(Frame>=Asks[N].Post+AskDelay && (Asks[N].End==MAX_int64 || Frame<Asks[N].End+AskDelay)) { Request=Asks[N].Call; break; }
    // After a stall the mixer runs behind the recording clock: hold on while the line is still audible.
    const bool bAudible=Clip>=0 && !QueuedVoice && Speaking.Start==Lock.Start && Frame<Lock.Start+8*SimFrameHz;
    if(Lock.Car!=INDEX_NONE && Frame>Lock.Start && (Frame<Lock.Until || bAudible))
        OutLock={Lock.Car,Lock.Car2,INDEX_NONE,double(FMath::Max(Lock.Until,Frame+1))/SimFrameHz};
}

void FRaceAudio::TraceShot(int64 Frame,int32 Car,int32 Car2,int32 ObjectId,int32 Kind,const FString& Story)
{
    VoiceTrace+=FString::Printf(TEXT("voice_shot tick=%lld car=%d car2=%d object=%d kind=%d story=%s\n"),Frame,Car+1,Car2+1,ObjectId+1,Kind,*Story.Replace(TEXT(" "),TEXT("_")));
}

void FRaceAudio::TraceHitch(int64 Frame,int32 Span)
{
    VoiceTrace+=FString::Printf(TEXT("dir_hitch tick=%lld span=%d\n"),Frame,Span);
}

void FRaceAudio::DropPendingPass(int64 Frame,const TCHAR* Why)
{
    if(!PendingPass.bValid) return;
    if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
        VoiceTrace+=FString::Printf(TEXT("voice_defer_drop reason=%s tick=%lld car=%d opponent=%d age_s=%.2f\n"),
            Why,Frame,PendingPass.Car+1,PendingPass.Opp+1,Frame>=0 ? double(Frame-PendingPass.EventFrame)/SimFrameHz : -1.);
    PendingPass.bValid=false;
}

void FRaceAudio::ResetRadioFactHistory()
{
    for(auto& Seat:HeardRadioGaps)
        for(auto& Gap:Seat) Gap={};
    for(auto& Seat:RadioGaps)
        for(auto& Gap:Seat) Gap={};
    for(auto& Stories:RadioStories) Stories.Reset();
}

void FRaceAudio::ResetBroadcastHistory()
{
    BroadcastStories.Reset();
    bQuietAnalysis=bMentionedFormat=bMentionedPitWindow=bMentionedFinal=bLaunchNews=false;
    LaunchNewsCar=INDEX_NONE; LaunchNewsPosition=0; LaunchNewsSince=0;
    PendingFastest=INDEX_NONE; PendingFastestAt=-1;
    LastMinorAt=LastRecapAt=LastLeadingByAt=-36000; LapsSaid=0; QuietFills=0; bBigMoverSaid=false;
    for(auto& T:BroadcastLastName) T=-600*SimFrameHz;
    bLastCallNamed=false; CallsSaid=CallsNamed=0;
    for(auto& T:BroadcastLastFull) T=-600*SimFrameHz;
    ContactSaid.Reset(); YellowSaid=BackgroundSaid=0; BackgroundCount=AskBattleCount=0;
    BioSaid=0; BioCount=0; LastBioAt=LastWhoAt=-36000; BioNoteUsed=0; bLastWhoBio=false; WhoSaidAt.Init(-36000,MaxCars);
    bAskLateSaid=bAskTyresSaid=false; LastAskBattleAt=-36000;
    FMemory::Memzero(BroadcastTakeUse);
    RecentBroadcastLines.Reset();
    LastIncidentAt=LastHotAt=LastFillAt=-3600;
    RecentReplay.Reset(); ReplayBackAt=-1;
    PassNotes.Reset(); bTallySaid=false; bYieldable=false; FMemory::Memzero(ReplayUsed); EvidenceCar=EvidenceOpp=INDEX_NONE; EvidenceCache={};
    LastOnAirBattleAt=-36000; OnAirBattleSaid.Reset();   // the pacing of battle lines survives a replay (it is not a rewind)
    for(auto& T:TopicAt) T=-36000;
    for(auto& T:CornerKindAt) T=-36000;
    FMemory::Memzero(TopicUses); FMemory::Memzero(CornerUses);
    // Commentary variety: facts, stories and predictions belong to one speech session, like the rest of this history.
    for(auto& T:CandidateAt) T=-36000;
    for(auto& Row:Variety->WordingAt) for(auto& T:Row) T=-36000;
    bFreshOnly=false;
    LastScoredAt=-36000; HushFrames=0;
    Facts.Reset(); StoryLedger.Reset(); Prediction.Reset(); Variety->Intensity.Reset();
    bSeriesLeadSaid=false; SeriesPairs=0; SeriesLeads=INDEX_NONE; SeriesSeen=-1;
    PredictionCount=AsideCount=0; PredictionSaid=0; PredictionSaidUntil=-1; bDriverOfDaySaid=false;
    CompareCount=0; PaceNews={};
}

FRaceAudio::ECall FRaceAudio::RaceOpeningCue(uint32 Laps) const
{
    if(Laps!=5 && Laps!=8) return ECall::Count;
    // Road 8 has no dedicated recording: use the dry/wet grid preview and green call,
    // followed by the existing accurate eight-lap/one-stop format cue. Never play Road 5.
    if(bRoadSport) return Laps==5 ? ECall::CastOpenRoad5 : ECall::Count;
    if(bSingleSeater)
        return Wetness>.5f ? ECall::Count : Laps==5 ? ECall::CastOpenFormula5 : ECall::CastOpenFormula8;
    if(Wetness>.5f) return Laps==5 ? ECall::CastOpenGT3Wet5 : ECall::CastOpenGT3Wet8;
    return Laps==5 ? ECall::CastOpenGT3Dry5 : ECall::CastOpenGT3Dry8;
}

bool FRaceAudio::HasOpeningDeck(ECall Kind) const
{
    if(Kind==ECall::Count) return false;
    const int32 Cue=int32(Kind);
    const uint8 Mask=ResolvedMask(Cue,RequestedMask(Cue,ESpeech::Broadcast,INDEX_NONE));
    const auto& A=BankClip(0,Cue,0,Mask);
    const auto& B=BankClip(0,Cue,1,Mask);
    return !A.PCM.IsEmpty() && !B.PCM.IsEmpty() && !A.Lines.IsEmpty() && !B.Lines.IsEmpty() &&
        A.Lines[0].English!=B.Lines[0].English;
}

bool FRaceAudio::PlayRaceOpening(ECall Kind,int64 Frame)
{
    if(!HasOpeningDeck(Kind)) return false;
    static const TCHAR* Section=TEXT("RaceSpectator.SpeechOpenings");
    const FString Key=FString::Printf(TEXT("Deck%d"),int32(Kind));
    if(RaceOpeningWording==INDEX_NONE)
    {
        int32 Previous=INDEX_NONE;
        if(GConfig) GConfig->GetInt(Section,*Key,Previous,GGameUserSettingsIni);
        RaceOpeningWording=(Previous==0 || Previous==1) ? 1-Previous :
            int32(SpeechHash(0,int32(Kind),VoiceSeed)&1);
    }
    ForcedOpeningWording=RaceOpeningWording;
    const bool bPlayed=PlaySpeech(Kind,4,Frame,INDEX_NONE);
    ForcedOpeningWording=INDEX_NONE;
    if(!bPlayed) return false;
    bMentionedFormat=true;
    if(!bRaceOpeningCommitted)
    {
        bRaceOpeningCommitted=true;
        if(GConfig)
        {
            GConfig->SetInt(Section,*Key,RaceOpeningWording,GGameUserSettingsIni);
            GConfig->Flush(false,GGameUserSettingsIni);
        }
    }
    return true;
}

bool FRaceAudio::IsPairCue(ECall Kind)
{
    switch(Kind)
    {
    case ECall::CastPass: case ECall::CastPassFront: case ECall::CastPassFrontHot: case ECall::CastLeadPressure:
    case ECall::CastPackBattle: case ECall::CastClosing: case ECall::CastGapChasing:
    case ECall::CastFinalLapClose: case ECall::CastFinalLapHot: case ECall::CastOnAirBattle:
    case ECall::CastContact: case ECall::CastAskBattle: case ECall::CastGapDown: case ECall::CastGapUp:
    case ECall::CastProjectCatch: case ECall::CastGapDownHot:
    case ECall::CastCornerGain: case ECall::CastCornerLose: case ECall::CastStraightBehind: case ECall::CastStraightAhead:
    case ECall::CastBrakeLater: case ECall::CastFresherTyres:
    case ECall::CastBattleCalm: case ECall::CastBattleHot: case ECall::CastPressureCalm: case ECall::CastPressureHot:
    case ECall::CastSeriesRivals: case ECall::CastSeriesTraded: return true;
    default: return false;
    }
}

void FRaceAudio::RequiredCars(ECall Kind,int32 Car,int32 Car2,int32 TailCar,bool bSlotOnly,int32& R1,int32& R2)
{
    R1=R2=INDEX_NONE;
    // The flag lines are about the leader, who arrives as Car2.
    if(Kind==ECall::RaceFinish || Kind==ECall::RaceFinishClose || Kind==ECall::RaceFinishHot) { R1=Car2; return; }
    if(TailCar!=INDEX_NONE) { R1=TailCar; return; }
    if(bSlotOnly || Car==INDEX_NONE || !NamesCar(Kind)) return;
    R1=Car;
    if(IsPairCue(Kind)) R2=Car2;
}

bool FRaceAudio::SpeakingSubject(FSpeakingSubject& Out) const
{
    if(Speech!=ESpeech::Broadcast || Clip<0 || !ActiveVoice || Speaking.Car==INDEX_NONE) return false;
    Out=Speaking;
    return true;
}

void FRaceAudio::TraceVisibility(int64 Frame,double Dt,const FSpeakingSubject& S,bool bSeen,bool bSeen2,int32 ShotCar,int32 ShotCar2,int32 ShotKind)
{
    VoiceTrace+=FString::Printf(TEXT("voice_vis tick=%lld dt=%.5f cue=%d start=%lld r1=%d r2=%d vis1=%d vis2=%d shot_car=%d shot_car2=%d kind=%d\n"),
        Frame,Dt,S.Cue,S.Start,S.Car+1,S.Car2+1,bSeen,bSeen2,ShotCar+1,ShotCar2+1,ShotKind);
}

bool FRaceAudio::PlaySpeech(ECall Kind,int32 Priority,int64 Frame,int32 Car,int32 RepeatSec,int32 Car2)
{
    const bool bCast=Speech==ESpeech::Broadcast;
    const int32 Next=static_cast<int32>(Kind);
    const bool bPassClass=bCast && IsPassClass(Kind);
    const bool bUrgent=bCast && IsUrgentClass(Kind);
    // The liveliness calls never cut a clip off; the hot replacements keep the rules of the call they replace.
    const bool bNoCut=bPassClass || (bCast && Kind>=ECall::CastSpin && Kind<ECall::LeadChangeHot) ||
        (bCast && Kind>=ECall::CastContact) || (bCast && IsRadioCue(Next));
    // Pass-class broadcast calls (pass, lead change) use a shorter cooldown but never cut a clip off.
    // A topic fill gives way to a pass, an incident or a contact (never to another fill).
    const bool bMayCut=bCast && bYieldable && !PendingParts.bYield &&
        (bPassClass || bUrgent || (Kind>=ECall::CastSpin && Kind<ECall::LeadChangeHot) || Kind==ECall::CastContact);
    // A topic fill is exempt from the 9 s cooldown (docs/commentary-phase456.md 3.1), and the call that cuts one does not wait either.
    const bool bSkipCooldown=bCast && (PendingParts.bYield || (bMayCut && Busy(Frame)));
    const int32 Cooldown=Speech==ESpeech::Broadcast ? (bPassClass || bUrgent ? 4 : 9) : 6;
    // Common gaps item 4: team radio heard in the broadcast, in that car's own radio crew and voices.
    const bool bInsert=bCast && IsRadioCue(Next) && InsertCar>=0 && InsertCar<MaxCars;
    const int32 CastCar=Speech==ESpeech::Radio?SpeechCar:bInsert?InsertCar:INDEX_NONE;
    const uint8 Requested=RequestedMask(Next,bInsert ? ESpeech::Radio : Speech,CastCar);
    // Idea 7: the cabin car's own radio crew, or the original pair where an older bank has no crew takes.
    int32 Crew=CrewFor(Next);
    if(BankClip(Crew,Next,0,0).PCM.IsEmpty()) Crew=0;
    const uint8 Loaded=Requested && !BankClip(Crew,Next,0,Requested).PCM.IsEmpty() ? Requested : 0;
    const auto& Choice=BankClip(Crew,Next,0,Loaded);
    // DIAGNOSTIC (speech-drop log): why a call that the dispatcher asked for was not spoken. Logging only.
    // reason: 1 no clip, 2 busy, 3 cooldown, 4 repeat guard, 5 held for a waiting pass, 6 <0.8 s after a clip, 7 pass-class spacing, 8 car not on air, 9 no sentence rested
    const FCastClip* Slot=nullptr;
    const FCastClip* TailNumber=nullptr;
    const FCastClip* TailSurname=nullptr;
    bool bMissingPart=false;
    auto CastPiece=[this,&bMissingPart](int32 S)->const FCastClip*
    {
        if(S==INDEX_NONE) return nullptr;
        const int32 At=S*2+((BroadcastMask&1)!=0 ? 1 : 0);
        const FCastClip* Found=CastSlots.IsValidIndex(At) && !CastSlots[At].PCM.IsEmpty() ? &CastSlots[At] : nullptr;
        bMissingPart|=!Found;
        return Found;
    };
    Slot=CastPiece(PendingParts.Slot);
    const FCastClip* Slot2=CastPiece(PendingParts.Slot2);
    const FCastClip* Slot3=CastPiece(PendingParts.Slot3);
    if(PendingParts.TailCar!=INDEX_NONE) bMissingPart|=!CalloutClips(PendingParts.TailCar,TailNumber,TailSurname);
    // A driver's story: the car's own part and the analyst's note must both be there.
    const FCastClip* BioLine=nullptr;
    const FCastClip* BioNoteClip=nullptr;
    if(PendingParts.BioWording>0)
    {
        const bool bCar=Car>=0 && BioKindOf.IsValidIndex(Car) && BioKindOf[Car]>=0 && BioOptionOf[Car]>=0;
        const int32 At=bCar ? BioNoteAt(BioKindOf[Car],BioOptionOf[Car],PendingParts.BioWording) : INDEX_NONE;
        BioLine=bCar && BioPresenter.IsValidIndex(Car) && !BioPresenter[Car].PCM.IsEmpty() ? &BioPresenter[Car] : nullptr;
        BioNoteClip=BioNote.IsValidIndex(At) && !BioNote[At].PCM.IsEmpty() ? &BioNote[At] : nullptr;
        bMissingPart|=!BioLine || !BioNoteClip;
    }
    else if(PendingParts.bGridBio)
    {
        BioLine=BioPresenter.IsValidIndex(Car) && !BioPresenter[Car].PCM.IsEmpty() ? &BioPresenter[Car] : nullptr;
        bMissingPart|=!BioLine;
    }
    // Screen match: a line about a car waits until the director has held that car for 0.4 s.
    // The flag call is on the finish shot and is never delayed.
    int32 R1=INDEX_NONE, R2=INDEX_NONE;
    if(bCast) RequiredCars(Kind,Car,PendingParts.Car2!=INDEX_NONE ? PendingParts.Car2 : Car2,PendingParts.TailCar,PendingParts.bSlotOnly,R1,R2);
    if(bInsert) R1=InsertCar;
    const bool bFlag=Kind==ECall::RaceFinish || Kind==ECall::RaceFinishClose || Kind==ECall::RaceFinishHot;
    // Before the race the grid camera, not the director, holds the car.
    bLastOffAir=R1!=INDEX_NONE && !bFlag && !(Frame<0 ? R1==GridCar && R2==INDEX_NONE : Settled(Frame,R1) && Settled(Frame,R2));
    const int32 Drop=Choice.PCM.IsEmpty() || bMissingPart ? 1
        : (bNoCut ? (Busy(Frame) && !bMayCut) : (Busy(Frame) && Priority<=ClipPriority)) ? 2
        : (bCast && Priority<=1 && !PendingParts.bYield && PendingPass.bValid) ? 5
        : (Priority<=2 && !bSkipCooldown && Frame-LastCall<Cooldown*SimFrameHz) ? 3
        : ((bPassClass || bUrgent) && Frame-ClipEndedAt<SimFrameHz*4/5) ? 6
        : (bPassClass && Frame-LastPassClassAt<6*SimFrameHz) ? 7
        : Frame-LastKind[Next]<RepeatSec*SimFrameHz ? 4
        : bLastOffAir ? 8
        : (bCast && bFreshOnly && !PendingParts.bSlotOnly && !HasRestedSentence(Crew,Next,Loaded,Frame)) ? 9 : 0;
    LastDropReason=Drop;
    if(Drop)
    {
        if((!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty()) && Frame-DropLogAt[Next]>=SimFrameHz/2)
        {
            DropLogAt[Next]=Frame;
            VoiceTrace+=FString::Printf(TEXT("voice_drop mode=%d kind=%d tick=%lld car=%d priority=%d reason=%d busy_kind=%d busy_priority=%d since_last_call_s=%.2f since_same_kind_s=%.2f\n"),
                int32(Speech),Next,Frame,Car+1,Priority,Drop,Clip,ClipPriority,
                double(Frame-LastCall)/SimFrameHz,double(Frame-LastKind[Next])/SimFrameHz);
        }
        return false;
    }
    // Idea 6: a number cue ("Gap to the car ahead.") only ever plays with its number piece.
    const bool bOpen=Kind==ECall::RadioNumPosition || Kind==ECall::RadioNumGapAhead || Kind==ECall::RadioNumGapBehind ||
        (Kind>=ECall::RadioNumGapAheadDown && Kind<=ECall::RadioNumGapBehindUp) || Kind==ECall::RadioAskGapAhead;
    const FCastClip* Number=nullptr;
    if(bOpen)
    {
        const int32 Female=CastCar>=0 && (RadioMask[CastCar]&1)!=0 ? 1 : 0;
        Number=PendingNumber>=0 && Numbers.IsValidIndex(NumberAt(Crew,PendingNumber,Female)) ? &Numbers[NumberAt(Crew,PendingNumber,Female)] : nullptr;
        if(!Number || Number->PCM.IsEmpty()) return false;
    }
    if(Speech==ESpeech::Radio && ActiveVoice && !TailVoice)
    {
        TailVoice=ActiveVoice;
        // Voice assets close with 62-80 ms of squelch. Preserve the final
        // 55 ms on preemption, never a fragment of the outgoing speech.
        constexpr int32 SquelchTailFrames=Rate*55/1000;
        SquelchTailIndex=FMath::Max(ClipIndex,TailVoice->PCM.Num()-SquelchTailFrames);
    }
    int32 Wording=0, Joined=-1, Reply=0;
    const FCastClip& Picked=ForcedOpeningWording==INDEX_NONE ?
        PickWording(Crew,Next,Loaded,Frame,Wording) : BankClip(Crew,Next,Wording=ForcedOpeningWording,Loaded);
    const uint64 Hash=SpeechHash(Frame,Next+101,VoiceSeed);
    TArray<FPiece,TInlineAllocator<8>> Pieces;
    bool bCallout=false;
    int32 Named=0; // common gaps item 6: 1 surname only, 2 "Car seven, Smith."
    SpeechTagEn.Reset(); SpeechTagJa.Reset(); bTagEveryLine=false; TagLines=1;
    if(Speech==ESpeech::Broadcast && NamesCar(Kind) && RaceRoster::Find(Car) && !PendingParts.bSlotOnly)
    {
        // "Car fourteen, Smith." before the cue, in the presenter's voice for this race. The
        // number and surname are separate clips (names rotate per race), each carrying its own
        // caption line, so the composed callout needs no lead caption.
        const int32 Female=(BroadcastMask&1)!=0 ? 1 : 0;
        const int32 Pool=RaceRoster::PoolIndexOf(Car);
        const FCastClip* CallNum=CalloutNumbers.IsValidIndex(CalloutNumberAt(Car,Female)) ? &CalloutNumbers[CalloutNumberAt(Car,Female)] : nullptr;
        const FCastClip* CallSur=Pool>=0 && CalloutSurnames.IsValidIndex(CalloutSurnameAt(Pool,Female)) ? &CalloutSurnames[CalloutSurnameAt(Pool,Female)] : nullptr;
        // Lines that describe the pair on screen do not open with a name right after a line that did.
        const bool bPairLine=PendingParts.bNameInTurn || (bTopicScore && (Kind==ECall::CastPackBattle ||
            Kind==ECall::CastLeadPressure || Kind==ECall::CastPressureCalm || Kind==ECall::CastPressureHot ||
            Kind==ECall::CastClosing || Kind==ECall::CastLeadClear));
        // Named events alone can carry a race over half; then the lines that work without a name give way.
        const bool bManyNames=CallsSaid>=8 && CallsNamed*100>=CallsSaid*45;
        if(!PendingParts.bNoCallout && !(bPairLine && bTopicScore && (bLastCallNamed || bManyNames)) && CallNum && CallSur && !CallNum->PCM.IsEmpty() && !CallSur->PCM.IsEmpty() &&
            Frame-BroadcastLastName[Car]>=(PendingParts.bForceCallout ? (IsUrgentClass(Kind) || !bTopicScore ? 25 : 45) : 75)*SimFrameHz)
        {
            // Broadcasters say the name, not "Car seven": the surname alone, never the number (it stays in the
            // caption tag of the lines that carry no callout). A forced callout still waits 25 s after the last name.
            Named=1;
            Pieces.Add({CallSur,0,CallSur->PCM.Num(),Rate*14/100});
            bCallout=true;
            BroadcastLastName[Car]=Frame;
        }
        else { SpeechTagEn=RaceRoster::SubtitleEn(Car); SpeechTagJa=RaceRoster::SubtitleJa(Car); }
    }
    else if(bInsert && RaceRoster::Find(InsertCar))
    {
        // The radio lines carry the car's radio tag; the analyst's word after them carries none.
        SpeechTagEn=RaceRoster::SubtitleEn(InsertCar)+TEXT(" radio");
        SpeechTagJa=RaceRoster::SubtitleJa(InsertCar)+TEXT(" 無線");
        TagLines=FMath::Max(1,Picked.Lines.Num());
    }
    else if(Speech==ESpeech::Radio && RaceRoster::Find(Car))
    {
        // Team radio carries the car and driver on every line (immersion idea 6).
        SpeechTagEn=RaceRoster::SubtitleEn(Car)+TEXT(" radio");
        SpeechTagJa=RaceRoster::SubtitleJa(Car)+TEXT(" 無線");
        bTagEveryLine=true;
    }
    // Idea 5: the presenter's line from one take, the analyst's reply from another, some of the time.
    const FCastClip* Other=nullptr;
    if(Speech==ESpeech::Broadcast && !bInsert && CombinesLines(Next) && Picked.Lines.Num()==2 && (Hash&3)!=0)
    {
        int32 Takes[1+MaxWordings], N=0;
        for(int32 K=0;K<=MaxWordings;++K)
        {
            const FCastClip& T=BankClip(Crew,Next,K,Loaded);
            if(K!=Wording && K!=LastLead[Next] && T.Lines.Num()==2) Takes[N++]=K;
        }
        if(N)
        {
            Joined=Takes[int32((Hash>>8)%uint64(N))];
            Other=&BankClip(Crew,Next,Joined,Loaded);
            LastLead[Next]=int8(Joined);
        }
    }
    if(Other)
    {
        const int32 Pause=FMath::Clamp(Other->Lines[1].Start-Other->Lines[0].End,Rate/10,Rate*6/10);
        Pieces.Add({&Picked,0,Picked.Lines[0].End,Pause});
        Pieces.Add({Other,Other->Lines[1].Start,Other->PCM.Num(),0});
    }
    else if(BioLine && BioNoteClip)
    {
        // [lead-in] [the driver's story] [the analyst's note]; the lead-in goes when the whole would pass 10 s.
        const int32 LeadGap=Rate*12/100, NoteGap=Rate*35/100;
        const int32 Whole=Picked.PCM.Num()+LeadGap+BioLine->PCM.Num()+NoteGap+BioNoteClip->PCM.Num();
        bLastBioLead=Whole<=Rate*10;
        if(bLastBioLead) Pieces.Add({&Picked,0,Picked.PCM.Num(),LeadGap});
        Pieces.Add({BioLine,0,BioLine->PCM.Num(),NoteGap});
        Pieces.Add({BioNoteClip,0,BioNoteClip->PCM.Num(),0});
    }
    else if(BioLine)
    {
        if(PendingParts.bGridLead) Pieces.Add({&Picked,0,Picked.PCM.Num(),Rate*12/100});
        Pieces.Add({BioLine,0,BioLine->PCM.Num(),0});
    }
    else if(PendingParts.bSlotOnly && Slot) Pieces.Add({Slot,0,Slot->PCM.Num(),0});
    else Pieces.Add({&Picked,0,Picked.PCM.Num(),0});
    if(Slot && !PendingParts.bSlotOnly)
    {
        Pieces.Last().GapAfter=Rate*8/100;
        Pieces.Add({Slot,0,Slot->PCM.Num(),0});
    }
    for(const FCastClip* Extra:{Slot2,Slot3})
        if(Extra)
        {
            // A lap time is three pieces: "One" "thirty-two" "point four."
            Pieces.Last().GapAfter=Rate*4/100;
            Pieces.Add({Extra,0,Extra->PCM.Num(),0});
        }
    if(TailNumber && TailSurname)
    {
        Pieces.Last().GapAfter=Rate*10/100;
        if(Frame-BroadcastLastFull[PendingParts.TailCar]>=240*SimFrameHz)
        {
            Pieces.Add({TailNumber,0,TailNumber->PCM.Num(),Rate*10/100});
            BroadcastLastFull[PendingParts.TailCar]=Frame;
        }
        Pieces.Add({TailSurname,0,TailSurname->PCM.Num(),0});
        BroadcastLastName[PendingParts.TailCar]=Frame;
    }
    int32 FollowWording=-1;
    if(PendingParts.Follow!=ECall::Count)
    {
        // The analyst says what the radio means (or, after a pass, why it happened), 0.45 s after it, in the broadcast voices.
        const int32 F=static_cast<int32>(PendingParts.Follow);
        const uint8 M=RequestedMask(F,ESpeech::Broadcast,INDEX_NONE);
        if(!BankClip(0,F,0,M).PCM.IsEmpty())
        {
            const FCastClip& Said=PickWording(0,F,M,Frame,FollowWording);
            Pieces.Last().GapAfter=Rate*45/100;
            Pieces.Add({&Said,0,Said.PCM.Num(),0});
            LastKind[F]=Frame;
            Variety->WordingAt[F][FollowWording]=Frame;
        }
    }
    if(Number)
    {
        Pieces.Last().GapAfter=Rate*12/100;
        Pieces.Add({Number,0,Number->PCM.Num(),0});
    }
    // The longer the driver has been silent, the likelier the answer (never on the calls whose chance is 0).
    else if(Speech==ESpeech::Radio && CastCar>=0 &&
        int32(Hash%100)<ReplyChance(Next)*(bTopicScore && Frame-LastReplyAt>=75*SimFrameHz ? 5 : 2)/2 &&
        Frame-LastReplyAt>=20*SimFrameHz && RadioCalm(Frame))
    {
        // The driver acknowledges some calls (never safety or number calls, and never while traffic is close).
        const int32 Female=(RadioMask[CastCar]&2)!=0 ? 1 : 0;
        int32 Options[MaxReplies], N=0;
        for(int32 K=0;K<MaxReplies;++K)
            if(Replies.IsValidIndex(ReplyAt(Crew,Next,K,Female)) && !Replies[ReplyAt(Crew,Next,K,Female)].PCM.IsEmpty()) Options[N++]=K;
        if(N)
        {
            int32 Pick=int32((Hash>>12)%uint64(N));
            if(N>1 && Options[Pick]==LastReply[Next]) Pick=(Pick+1)%N;
            LastReply[Next]=int8(Options[Pick]);
            Reply=Options[Pick]+1;
            LastReplyAt=Frame;
            const FCastClip& Answer=Replies[ReplyAt(Crew,Next,Options[Pick],Female)];
            Pieces.Last().GapAfter=Rate*22/100;
            Pieces.Add({&Answer,0,Answer.PCM.Num(),0});
        }
    }
    const FCastClip* Play=Pieces.Num()==1 && Pieces[0].Source==&Picked ? &Picked : Compose(Pieces,0,nullptr);
    if((Slot || TailNumber) && Play!=&Picked)
    {
        // A sentence built from parts reads as one caption.
        FCastClip& Built=Composed[ComposedAt];
        if(Built.Lines.Num()>1)
        {
            FSubtitleLine Whole=Built.Lines[0];
            for(int32 N=1;N<Built.Lines.Num();++N)
            {
                Whole.End=Built.Lines[N].End;
                Whole.English+=TEXT(" ")+Built.Lines[N].English;
                Whole.Japanese+=Built.Lines[N].Japanese;
            }
            Built.Lines.Reset(); Built.Lines.Add(MoveTemp(Whole));
        }
    }
    ClipGain=bCast && IsHot(Kind) ? 1.12f : 1.f;
    if(bCast && IsHot(Kind)) LastHotAt=Frame;
    // The previous line has ended on the recording's clock but not yet in the mixer: follow it, do not cut it.
    if(bCast && Clip>=0 && Frame>=ClipEndFrame) { QueuedVoice=Play; QueuedClip=Next; QueuedPriority=Priority; }
    else
    {
        // A call that replaces a clip still playing: let the old one die away over ~80 ms instead of a hard cut.
        if(Clip>=0 && bYieldable && (!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty()))
            VoiceTrace+=FString::Printf(TEXT("voice_yield tick=%lld cut_cue=%d by_cue=%d cut_after_s=%.2f\n"),Frame,Clip,Next,double(Frame-LastCall)/SimFrameHz);
        FadeIndex=0; FadeOut.Reset();
        if(Clip>=0 && ActiveVoice && ClipIndex<ActiveVoice->PCM.Num())
        {
            const int32 N=FMath::Min(Rate/12,ActiveVoice->PCM.Num()-ClipIndex);
            FadeOut.Append(ActiveVoice->PCM.GetData()+ClipIndex,N);
            FadeBase=Speech==ESpeech::Radio ? .50f : .72f*ClipGain;
        }
        Clip=Next; ActiveVoice=Play; ClipIndex=0; ClipPriority=Priority; QueuedVoice=nullptr;
    }
    if(bCast) { CastPrevEnd=ClipEndFrame; CastFrom=Frame; ClipEndFrame=Frame+(Play->PCM.Num()+Rate/SimFrameHz-1)/(Rate/SimFrameHz); ClipPriority=Priority; }
    LastCall=LastKind[Next]=Frame;
    bYieldable=PendingParts.bYield;
    if(bCast) { bLastCallNamed=bCallout || Named!=0; ++CallsSaid; CallsNamed+=bLastCallNamed; }
    if(BioLine) BroadcastLastName[Car]=Frame;   // the story names the driver: no callout for a while
    Speaking=FSpeakingSubject();
    if(bCast)
    {
        Speaking={Next,R1,R2,INDEX_NONE,Frame};
        // The director keeps these cars for the sentence and 0.3 s after it, at most 8 s.
        Lock={Frame,Frame+FMath::Min<int64>(Play->PCM.Num()/(Rate/SimFrameHz)+18,8*SimFrameHz),R1,R2};
        if(R1!=INDEX_NONE) Wants.RemoveAll([R1](const FWant& W){ return W.Car==R1; });
    }
    if(bPassClass) LastPassClassAt=Frame;
    if(bCast)
    {
        if(!Picked.Lines.IsEmpty())
        {
            if(RecentBroadcastLines.Num()==6) RecentBroadcastLines.RemoveAt(0);
            RecentBroadcastLines.Add(Picked.Lines[0].English);
        }
        HeardThisRace.Add(Next,Wording);
    }
    if(!PendingParts.bSlotOnly)
    {
        Variety->WordingAt[Next][Wording]=Frame;
        // Another reading of the same sentence counts as said too.
        if(!Picked.Lines.IsEmpty())
            for(int32 K=0;K<=MaxWordings;++K)
            {
                const auto& Lines=BankClip(Crew,Next,K,Loaded).Lines;
                if(!Lines.IsEmpty() && Lines[0].English==Picked.Lines[0].English) Variety->WordingAt[Next][K]=Frame;
            }
    }
    if(!CapturePath.IsEmpty())
        Trace+=FString::Printf(TEXT("speech kind=%d tick=%lld car=%d audio_s=%.4f wording=%d callout=%d crew=%d joined=%d reply=%d number=%d\n"),
            Next,Frame,Car+1,Capture.Num()/2./Rate,Wording,bCallout,Crew,Joined,Reply,Number ? PendingNumber : -1);
    if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
        VoiceTrace+=FString::Printf(TEXT("voice_cast cue=%d mode=%d tick=%lld car=%d requested=%d loaded=%d samples=%d rms=%.6f wording=%d callout=%d crew=%d joined=%d reply=%d air_car=%d air_car2=%d air_story=%s slot=%d tail=%d phase=%d slot2=%d slot3=%d named=%d insert=%d follow=%d follow_wording=%d yield=%d topic=%d replay=%d scored=%d\n"),
            Next,static_cast<int32>(Speech),Frame,Car+1,Requested,Loaded,Play->PCM.Num(),Play->RMS,Wording,bCallout,Crew,Joined,Reply,
            OnAir.Car+1,OnAir.Car2+1,OnAir.Story.IsEmpty() ? TEXT("-") : *OnAir.Story.Replace(TEXT(" "),TEXT("_")),
            PendingParts.Slot,PendingParts.TailCar+1,static_cast<int32>(RacePhase),PendingParts.Slot2,PendingParts.Slot3,Named,
            bInsert ? InsertCar+1 : 0,FollowWording>=0 ? static_cast<int32>(PendingParts.Follow) : -1,FollowWording,PendingParts.bYield,PendingParts.Topic,ReplayVoice.bActive,bTopicScore);
    return true;
}

bool FRaceAudio::PlayBattle(TMap<int32,FBattleStory>& Stories,EBattleBeat Beat,ECall Cue,
    int64 Frame,int32 Car,int32 Opp,double Gap,int32 Priority)
{
    if(Car<0 || Opp<0 || Car==Opp || !FMath::IsFinite(Gap)) return false;
    auto& Story=Stories.FindOrAdd(StoryKey(Car,Opp));
    const int64 Stable=Beat==EBattleBeat::Alongside ? SimFrameHz/3 : SimFrameHz;
    // Calls are sampled every 15 frames in broadcast; jumping a sample window
    // or changing beat resets confirmation, rather than treating silence as proof.
    if(Story.Beat!=Beat || Frame-Story.Observed>SimFrameHz/2)
    { Story.Beat=Beat; Story.Since=Frame; }
    Story.Observed=Frame;
    if(Frame-Story.Since<Stable) return false;
    if(Story.Heard!=EBattleBeat::None)
    {
        // A pass and its immediate re-description are one fact. A nearby
        // closing and pressure call are likewise the same chase unless the
        // spatial gap materially changes, not just because its timer expired.
        const auto Chase=[](EBattleBeat B){ return B==EBattleBeat::Closing || B==EBattleBeat::Pressure; };
        const bool bSameChase=Chase(Story.Heard) && Chase(Beat);
        const bool bAfterPass=Story.Heard==EBattleBeat::Passed && Frame-Story.HeardAt<8*SimFrameHz;
        if(bAfterPass && Priority<=2) return false;
        if(Beat==Story.Heard || bSameChase)
        {
            if(Beat==EBattleBeat::Alongside || Beat==EBattleBeat::Clear ||
                Story.HeardGap-Gap<FMath::Max(18.,Story.HeardGap*.45)) return false;
        }
        if(Priority<=2 && Frame-Story.HeardAt<4*SimFrameHz) return false;
    }
    if(!PlaySpeech(Cue,Priority,Frame,Car,0,Opp))
    {
        // Sampled every quarter second; the request lapses as soon as the fact stops being true.
        if(Speech==ESpeech::Broadcast && bLastOffAir) Want(EWant::Battle,Car,IsPairCue(Cue) ? Opp : INDEX_NONE,58,false,Frame,15,-1);
        return false;
    }
    Story.Heard=Beat; Story.HeardGap=Gap; Story.HeardAt=Frame;
    if(Speech==ESpeech::Broadcast)
    {
        const bool bCarAhead=Beat==EBattleBeat::Clear;   // the other beats name the chaser first
        NoteIntensity(Frame,bCarAhead ? Car : Opp,bCarAhead ? Opp : Car,Beat==EBattleBeat::Alongside,Cue);
    }
    if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
        VoiceTrace+=FString::Printf(TEXT("voice_story mode=%d tick=%lld car=%d opponent=%d beat=%d gap_m=%.2f\n"),
            int32(Speech),Frame,Car+1,Opp+1,int32(Beat),Gap);
    return true;
}

void FRaceAudio::RememberPass(TMap<int32,FBattleStory>& Stories,int64 Frame,int32 Car,int32 Opp)
{
    auto& Story=Stories.FindOrAdd(StoryKey(Car,Opp));
    Story.Heard=EBattleBeat::Passed; Story.HeardAt=Frame; Story.HeardGap=0.;
    Story.Beat=EBattleBeat::None;
}

bool FRaceAudio::PlayNumber(ECall Prefix,int32 Slot,int64 Frame,int32 Car,int32 RepeatSec)
{
    if(Slot<0 || Slot>=NumberSlots) return false;
    PendingNumber=Slot;
    const bool bPlayed=PlaySpeech(Prefix,1,Frame,Car,RepeatSec);
    PendingNumber=INDEX_NONE;
    return bPlayed;
}

bool FRaceAudio::CuePitComparison(const FPitComparison::FView& V,int64 Frame)
{
    if(Speech!=ESpeech::Broadcast || Frame<0 || Busy(Frame)) { return false; }
    const bool bResult=V.Stage==FPitComparison::EStage::Result;
    // Strategy: what the two stops did to the order. The order when the second car came back out must be the one timed
    // at the line, so a pass on the road in between is never credited to the stops.
    // Two cars in on the same lap are not a strategy: there the order changes with the work in the box.
    if(bResult && bStrategyTalk && V.bBefore && V.Apart>.5 && V.Before!=0. && V.After*V.Both>0.)
    {
        const bool bAWas=V.Before>0., bAIs=V.After>0.;
        const ECall Cue=bAWas==bAIs ? ECall::CastPitSame : bAIs ? ECall::CastUndercut : ECall::CastOvercut;
        const int32 Car=Cue==ECall::CastOvercut ? V.B : V.A, Other=Car==V.A ? V.B : V.A;
        if(HasCue(Cue,BroadcastMask) && PlaySpeech(Cue,2,Frame,Car,28,Other))
        {
            if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
                VoiceTrace+=FString::Printf(TEXT("voice_strategy tick=%lld kind=1 cue=%d car=%d a=%d b=%d before=%.3f both_m=%.2f after=%.3f apart=%.3f\n"),
                    Frame,int32(Cue),Car+1,V.A+1,V.B+1,V.Before,V.Both,V.After,V.Apart);
            return true;
        }
    }
    return PlaySpeech(bResult ? ECall::CastPitCompareResult : ECall::CastPitCompareRejoin,2,Frame,V.A,28);
}

FRaceAudio::FCompareFact FRaceAudio::FindCompare(int32 Kind,int32 Front,int32 Back,int64 Frame) const
{
    // The clearest thing the last two laps say about these two cars that has not been said in this race.
    FCompareFact Best;
    const auto& H=Variety->Compare;
    const auto Clean=[this](int32 Car,double From,double To)
    {
        for(int32 N=Algo::LowerBoundBy(Notes,FMath::FloorToInt64(From),&FRaceIncidentNote::Frame);N<Notes.Num() && double(Notes[N].Frame)<=To;++N)
            if(Notes[N].Car==Car || Notes[N].Car2==Car || Notes[N].Kind==FRaceIncidentNote::Yellow) return false;
        return true;
    };
    for(int32 Z=0;Z<int32(H.Zones.size());++Z)
    {
        const auto& Zone=H.Zones[Z];
        if(Kind==1 ? Zone.Part==RaceCompare::Straight : Kind==2 ? Zone.Part!=RaceCompare::Straight : Zone.Part!=RaceCompare::Entry) continue;
        FCompareFact F;
        if(!RaceCompare::LastTwo(H,Front,Back,Z,double(Frame),SimFrameHz,Clean,F.Laps)) continue;
        F.Value=Kind==1 ? RaceCompare::TimeLost(F.Laps,SimFrameHz) : Kind==2 ? RaceCompare::TopSpeed(F.Laps,SimFrameHz) : RaceCompare::BrakesLater(F.Laps);
        if(F.Value==0. || (Kind==3 && F.Value<0.)) continue;   // only the car behind braking later is a line
        F.bValid=true; F.Kind=Kind; F.Zone=Z; F.Sign=F.Value>0. ? 1 : -1;
        if(Facts.LastAt(CompareKey(Zone,Kind,F.Sign))>=0) continue;
        if(!Best.bValid || FMath::Abs(F.Value)>FMath::Abs(Best.Value)) Best=F;
    }
    return Best;
}

FRaceAudio::FLapNews FRaceAudio::TrackFrame(const FSimFrame& A,const FSimFrame& B,int64 Frame)
{
    FLapNews News;
    const int32 Cars=FMath::Min3(int32(A.CarCount),int32(B.CarCount),MaxCars);
    // The order on the grid, read on the frame before the start (ideas 3 and 4 compare results with it).
    if(A.SimTick<A.GreenTick && B.SimTick>=B.GreenTick)
        for(int32 C=0;C<Cars;++C) GridPos[C]=int8(FMath::Clamp<uint32>(A.Status[C].position,0u,100u));
    const uint32 Grid=FFieldFinish::GridLineCrossings;
    for(int32 C=0;C<Cars;++C)
    {
        const auto& S=B.Status[C];
        if(B.SimTick>=B.GreenTick)
            Variety->Compare.Step(C,double(Frame),A.Status[C].s,S.s,S.speed_mps,B.Pedals[C].brake,B.Pedals[C].throttle,
                S.run_state==SIM_RUN_RUNNING && S.pit_phase==SIM_PIT_RACING);
        if(S.position==1 && S.run_state==SIM_RUN_RUNNING && B.SimTick>=B.GreenTick &&
            B.SimTick-B.GreenTick>=uint64(10*SimFrameHz)) LedMask|=1u<<C;
        if(S.laps<=A.Status[C].laps || S.laps<=Grid) continue; // exclude the grid-to-line crossing
        LineCross[C][2]=LineCross[C][1]; LineCross[C][1]=LineCross[C][0]; LineCross[C][0]={uint32(S.laps),uint64(B.SimTick)};
        const double L=S.last_lap_s;
        if(!FMath::IsFinite(L) || L<10.) continue;
        PrevLap[C]=LastLap[C]; LastLap[C]=L;
        if(PersonalBest[C]<=0. || L<PersonalBest[C]-.005)
        {
            if(PersonalBest[C]>0.) News.Best|=1u<<C;
            PersonalBest[C]=L;
        }
        if(FastestLap<=0. || L<FastestLap-.005)
        {
            News.Fastest=C;
            FastestLap=L; FastestCar=C;
        }
    }
    return News;
}

void FRaceAudio::ScanHistory(const FSimRecording& Rec,int64 To)
{
    if(!bHistoryKnown || HistoryTo>To)
    {
        // Rebuilt from the start of the recording after every seek, so a call never depends on where viewing began.
        FMemory::Memzero(GridPos); FMemory::Memzero(PersonalBest);
        FMemory::Memzero(LastLap); FMemory::Memzero(PrevLap);
        for(auto& Car:LineCross) for(auto& C:Car) C={};
        Variety->Compare.Clear();
        LedMask=0;
        FastestLap=0.; FastestCar=INDEX_NONE; HistoryTo=0; bHistoryKnown=true;
    }
    for(int64 I=HistoryTo+1;I<=To;++I) TrackFrame(Rec.Get(I-1),Rec.Get(I),I);
    HistoryTo=FMath::Max(HistoryTo,To);
}

bool FRaceAudio::HasCastSlots() const
{
    const int32 Female=(BroadcastMask&1)!=0 ? 1 : 0;
    return CastSlots.IsValidIndex(Female) && !CastSlots[Female].PCM.IsEmpty();
}

double FRaceAudio::GapFact(int32 Ahead,int32 Behind,uint64 Now) const
{
    if(Ahead<0 || Behind<0 || Ahead>=MaxCars || Behind>=MaxCars || Ahead==Behind) return -1.;
    const FLineCross& Last=LineCross[Behind][0];
    // Stale after thirty seconds: the order or the gap may have moved on.
    if(!Last.Laps || Now<Last.Tick || Now-Last.Tick>uint64(30*SimFrameHz)) return -1.;
    for(const FLineCross& C:LineCross[Ahead])
        if(C.Laps==Last.Laps) return C.Tick<=Last.Tick ? double(Last.Tick-C.Tick)/SimFrameHz : -1.;
    return -1.;
}

FRaceAudio::ECall FRaceAudio::HotOr(ECall Hot,ECall Plain,bool bHot,int64 Frame) const
{
    // Never over a playing clip: then the plain cue is used, with the rules it always had.
    if(bHot && !Busy(Frame) && Frame-LastHotAt>=HotSpacing())
    {
        const ECall Cue=Situational(Hot);
        if(!BankClip(0,int32(Cue),0,0).PCM.IsEmpty()) return Cue;
    }
    return Situational(Plain);
}

double FRaceAudio::TimeGap(int32 Front,int32 Back,int64 Frame) const
{
    if(!Recording || !Geometry || Geometry->Length<=0. || Front<0 || Back<0 || Front>=MaxCars || Back>=MaxCars || Frame<0 || Frame>=Recording->NumPublished()) return -1.;
    const double S=Recording->Get(Frame).Status[Back].s;
    double Later=Geometry->Delta(S,Recording->Get(Frame).Status[Front].s);
    if(Later<=0.) return 0.;
    for(int64 F=Frame-1;F>=FMath::Max<int64>(0,Frame-10*SimFrameHz);--F)
    {
        const double D=Geometry->Delta(S,Recording->Get(F).Status[Front].s);
        if(D<=0.) return FMath::RoundToDouble((double(Frame-F)+D/FMath::Max(1.e-9,Later-D))/SimFrameHz*1000.)/1000.;
        Later=D;
    }
    return -1.;
}

int32 FRaceAudio::IntensityTier(int64 Frame,int32 Front,int32 Back) const
{
    // An older bank has no calm and hot versions: every line stays the plain one.
    if(!bIntensity || !HasCue(ECall::CastBattleCalm,BroadcastMask) || !HasCue(ECall::CastBattleHot,BroadcastMask)) return 1;
    return Variety->Intensity.Next(Front,Back,TimeGap(Front,Back,Frame),Frame,90*SimFrameHz,false,RacePhase==EPhase::Closing).Tier;
}

FRaceAudio::ECall FRaceAudio::ByIntensity(ECall Calm,ECall Plain,ECall Hot,int64 Frame,int32 Front,int32 Back) const
{
    const int32 Tier=IntensityTier(Frame,Front,Back);
    if(Tier==2 && HasCue(Hot,BroadcastMask)) return HotOr(Hot,Plain,true,Frame);
    return Tier==0 && HasCue(Calm,BroadcastMask) ? Calm : Plain;
}

void FRaceAudio::NoteIntensity(int64 Frame,int32 Front,int32 Back,bool bEvent,ECall Cue)
{
    if(!bIntensity || !RaceCommentary::FIntensity::Valid(Front,Back)) return;
    const double Gap=TimeGap(Front,Back,Frame);
    const bool bClosing=RacePhase==EPhase::Closing;
    const auto Step=Variety->Intensity.Next(Front,Back,Gap,Frame,90*SimFrameHz,bEvent,bClosing);
    Variety->Intensity.Note(Front,Back,Step.Tier,Gap,Frame);
    if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
    {
        const int32 Said=IsHot(Cue) ? 2 : Cue==ECall::CastBattleCalm || Cue==ECall::CastPressureCalm ? 0 : 1;
        VoiceTrace+=FString::Printf(TEXT("voice_intensity tick=%lld front=%d back=%d tier=%d reason=%d floor=%d said=%d gap=%.3f event=%d closing=%d cue=%d\n"),
            Frame,Front+1,Back+1,Step.Tier,Step.Reason,Step.bFloor ? 1 : 0,Said,Gap,bEvent ? 1 : 0,bClosing ? 1 : 0,Cue==ECall::Count ? -1 : int32(Cue));
    }
}

void FRaceAudio::EndGridTalk()
{
    // The grid pictures are over. A line still sounding means they were skipped: it stops, and the opening call follows.
    if(Speech==ESpeech::Broadcast && Clip>=0 && GridFrame<ClipEndFrame)
    {
        FadeIndex=0; FadeOut.Reset();
        if(ActiveVoice && ClipIndex<ActiveVoice->PCM.Num())
        {
            FadeOut.Append(ActiveVoice->PCM.GetData()+ClipIndex,FMath::Min(Rate/12,ActiveVoice->PCM.Num()-ClipIndex));
            FadeBase=.72f*ClipGain;
        }
        Clip=INDEX_NONE; ActiveVoice=nullptr; QueuedVoice=nullptr; ClipIndex=0; ClipPriority=0;
        if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
            VoiceTrace+=FString::Printf(TEXT("voice_grid_cut tick=%lld until=%lld\n"),GridFrame,ClipEndFrame);
    }
    if(ClipEndFrame<0 || GridFrame<ClipEndFrame) ClipEndFrame=-1;
    GridFrame=0; GridCar=INDEX_NONE;
}

void FRaceAudio::DispatchGridTalk(int64 Frame,int64 ShowFrames,const FSimFrame& Grid,uint32 RaceLaps,int32 Shown,double ShownSince,double ShownLeft)
{
    // docs/commentary/design-contract-2.md 5. The announcer speaks 3 s and 13 s into the show (FRaceVenuePA::DispatchGrid);
    // a line goes after each, and ends before the next voice: 0.2 s before the announcer, 1.5 s before the race.
    if(!bGridTalk || Speech!=ESpeech::Broadcast || !HasCastSlots() || Frame>=0) return;
    if(ClipEndFrame==-1) ClipEndFrame=-36000;   // "nothing said yet" is a time before the show
    const int64 At=Frame+ShowFrames, SecondCall=13*SimFrameHz;
    const int32 Part=At<SecondCall ? 0 : 1;
    if((GridTold&(1<<Part)) || At<(Part==0 ? 6*SimFrameHz : 17*SimFrameHz-6) || Busy(Frame) || Frame<VenuePA.SpeakingUntil()+SimFrameHz/2) return;
    const int64 Until=Part==0 ? SecondCall-ShowFrames-SimFrameHz/5 : -SimFrameHz*3/2;
    const int32 PerFrame=Rate/SimFrameHz;
    const int64 Room=(Until-Frame)*PerFrame;   // in samples
    if(Room<Rate) { GridTold|=uint8(1<<Part); return; }
    GridCar=ShownSince>=.4 ? Shown : INDEX_NONE;

    const auto Longest=[this](ECall Kind)
    {
        const int32 Cue=int32(Kind);
        const uint8 Mask=RequestedMask(Cue,ESpeech::Broadcast,INDEX_NONE);
        const uint8 Loaded=Mask && !BankClip(0,Cue,0,Mask).PCM.IsEmpty() ? Mask : 0;
        int32 N=0;
        for(int32 K=0;K<=MaxWordings;++K) N=FMath::Max(N,BankClip(0,Cue,K,Loaded).PCM.Num());
        return N;
    };
    const auto SlotLength=[this](int32 S)
    {
        const int32 I=S*2+((BroadcastMask&1)!=0 ? 1 : 0);
        return CastSlots.IsValidIndex(I) ? CastSlots[I].PCM.Num() : 0;
    };
    // Heard in the race before this one (older races have faded out of the saved counts).
    const auto HeardLast=[this](std::initializer_list<ECall> Cues)
    {
        if(!bHeardMemory) return false;
        for(const ECall C:Cues) for(int32 K=0;K<=MaxWordings;++K) if(HeardBefore.Get(int32(C),K)) return true;
        return false;
    };
    const ECall Weather=Wetness>.5f ? ECall::CastGridWet : ECall::CastGridDry;
    const ECall Format=RaceLaps==5 ? ECall::CastGridFormat5 : RaceLaps==8 ? ECall::CastGridFormat8 : ECall::Count;
    // Two cars next to each other in the first eight, from the hash.
    const int32 Place=1+int32(SpeechHash(0,733,VoiceSeed)%7);
    int32 First=INDEX_NONE, Next=INDEX_NONE;
    for(int32 C=0;C<FMath::Min(int32(Grid.CarCount),MaxCars);++C)
    {
        if(Grid.Status[C].run_state!=SIM_RUN_RUNNING) continue;
        if(int32(Grid.Status[C].position)==Place) First=C; else if(int32(Grid.Status[C].position)==Place+1) Next=C;
    }
    const int32 SlotA=CastPositionSlot(uint32(Place)), SlotB=CastPositionSlot(uint32(Place+1));
    // The story opens with the driver's name, which must be heard while the car is in the picture.
    const int32 Lead=Longest(ECall::CastGridBio)+Rate*12/100;
    const int32 Story=BioPresenter.IsValidIndex(GridCar) ? BioPresenter[GridCar].PCM.Num() : 0;
    const bool bLead=Story>0 && Lead+Story<=Room && double(Lead)/Rate+1.<=ShownLeft;

    using namespace RaceCommentary;
    FCandidate Cands[GridTopicCount];
    bool bHeard[GridTopicCount]={};
    int32 N=0;
    const auto Offer=[&](int32 Topic,double Score,int64 Length,bool bLast)
    {
        if(Length<=0 || Length>Room || (GridTopics&(1<<Topic))) return;
        bHeard[Topic]=bLast;
        Cands[N++]={Topic,bLast ? Score*.4 : Score};
    };
    if(HasCue(Weather,BroadcastMask)) Offer(GridWeather,Wetness>.5f ? 1.2 : .8,Longest(Weather),HeardLast({ECall::CastGridDry,ECall::CastGridWet}));
    if(Format!=ECall::Count && HasCue(Format,BroadcastMask)) Offer(GridFormat,.8,Longest(Format),HeardLast({ECall::CastGridFormat5,ECall::CastGridFormat8}));
    if(First!=INDEX_NONE && Next!=INDEX_NONE && HasCue(ECall::CastGridPair,BroadcastMask) && SlotLength(SlotA) && SlotLength(SlotB))
        Offer(GridPair,1.,int64(Longest(ECall::CastGridPair))+SlotLength(SlotA)+SlotLength(SlotB)+Rate*12/100,HeardLast({ECall::CastGridPair}));
    if(Part==1 && GridCar!=INDEX_NONE && HasCue(ECall::CastGridBio,BroadcastMask) && ShownLeft>=1.)
        Offer(GridBio,1.4,Story,HeardLast({ECall::CastGridBio}));
    // The series: which race it is, or where the leader of the standings starts, or how close the top two are.
    ECall Series=ECall::Count;
    int32 SeriesCar=INDEX_NONE, SeriesSlot=INDEX_NONE;
    if(bSeriesTalk && SeriesBefore)
    {
        const auto& S=*SeriesBefore;
        const int32 Top=S.Leader();
        ECall Options[3]; int32 Count=0;
        if(S.Races==0) Options[Count++]=ECall::CastSeriesOpen;
        else
        {
            if(S.Races==RaceSeries::Length-1) Options[Count++]=ECall::CastSeriesFinale;
            const int32 Start=Top>=0 && Top<int32(Grid.CarCount) ? int32(Grid.Status[Top].position) : 0;
            if(Start>0) Options[Count++]=Start==1 ? ECall::CastSeriesPole : ECall::CastSeriesGrid;
            int32 Second=INDEX_NONE;
            for(int32 C=0;C<MaxCars;++C) if(S.Standing(C)==2) Second=C;
            if(Second!=INDEX_NONE && S.Points(Top)-S.Points(Second)<RaceSeries::PointsFor(1,false)) Options[Count++]=ECall::CastSeriesTight;
        }
        if(Count) Series=Options[SpeechHash(0,751,VoiceSeed)%uint64(Count)];
        if(Series==ECall::CastSeriesPole || Series==ECall::CastSeriesGrid) SeriesCar=Top;
        if(Series==ECall::CastSeriesGrid) SeriesSlot=CastPositionSlot(Grid.Status[Top].position);
        if(Series!=ECall::Count && HasCue(Series,BroadcastMask) && (SeriesSlot==INDEX_NONE || SlotLength(SeriesSlot)))
            Offer(GridSeries,2.,int64(Longest(Series))+(SeriesSlot==INDEX_NONE ? 0 : SlotLength(SeriesSlot)+Rate*8/100),false);
    }
    // The first line is never about what the last race opened with, so the same two topics do not come twice running.
    if(Part==0)
    {
        int32 Kept=0;
        for(int32 I=0;I<N;++I) if(!bHeard[Cands[I].Id]) Cands[Kept++]=Cands[I];
        if(Kept) N=Kept;
    }
    while(N>0)
    {
        const int32 I=PickWeighted(Cands,N,SpeechHash(-1-Part,739+N,VoiceSeed),0.);
        const int32 Topic=Cands[I].Id;
        Cands[I]=Cands[--N];
        FParts Parts; Parts.bNoCallout=true;
        ECall Cue=Topic==GridWeather ? Weather : Topic==GridFormat ? Format : Topic==GridPair ? ECall::CastGridPair : Topic==GridSeries ? Series : ECall::CastGridBio;
        if(Topic==GridSeries) Parts.Slot=SeriesSlot;
        if(Topic==GridPair) { Parts.Slot=SlotA; Parts.Slot2=SlotB; }
        if(Topic==GridBio) { Parts.bGridBio=true; Parts.bGridLead=bLead; }
        if(!PlayComposed(Cue,1,Frame,Topic==GridBio ? GridCar : INDEX_NONE,Parts)) continue;
        GridTold|=uint8(1<<Part); GridTopics|=uint8(1<<Topic);
        const bool bTrace=!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty();
        if(bTrace)
            VoiceTrace+=FString::Printf(TEXT("voice_grid tick=%lld part=%d topic=%d cue=%d end=%lld until=%lld pa_until=%lld shown=%d shown_left=%.2f lead=%d first=%d next=%d place=%d heard=%d\n"),
                Frame,Part+1,Topic,int32(Cue),ClipEndFrame,Until,VenuePA.SpeakingUntil(),Shown+1,ShownLeft,Topic==GridBio && bLead ? 1 : 0,
                Topic==GridPair ? First+1 : 0,Topic==GridPair ? Next+1 : 0,Topic==GridPair ? Place : 0,bHeard[Topic] ? 1 : 0);
        if(Topic==GridSeries) { const RaceSeries::FRace Order=SeriesOrder(Grid); TraceSeries(Frame,Cue,SeriesCar,INDEX_NONE,&Order); }
        if(Topic==GridBio) { BioSaid|=1u<<GridCar; if(WhoSaidAt.IsValidIndex(GridCar)) WhoSaidAt[GridCar]=Frame; }
        if(Topic==GridPair && bStorylines)
            for(const int32 C:{First,Next})
            {
                // The cars picked out here are paid off like the big mover: two places up or a top three, later on.
                const int32 Pos=int32(Grid.Status[C].position);
                StoryLedger.Setup(C,EStory::Grid,Frame,Pos);
                if(bTrace) VoiceTrace+=FString::Printf(TEXT("voice_storyline tick=%lld car=%d kind=2 step=1 position=%d grid=%d\n"),Frame,C+1,Pos,Pos);
            }
        return;
    }
}

void FRaceAudio::TraceFact(int64 Frame,ECall Cue,int32 Car,int32 Slot,double Value)
{
    if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
        VoiceTrace+=FString::Printf(TEXT("voice_compose tick=%lld cue=%d car=%d slot=%d value=%.3f\n"),Frame,int32(Cue),Car+1,Slot,Value);
}

FRaceAudio::FPassEvidence FRaceAudio::GatherPassEvidence(int32 Car,int32 Opp,int64 Frame) const
{
    // docs/commentary-phase456.md 2.2 and 2.3: everything is read back from the recording.
    FPassEvidence E;
    if(!Recording || !Geometry || Corners.IsEmpty() || Frame<1 || Frame>=Recording->NumPublished()) return E;
    const double L=Geometry->Length;
    const auto St=[&](int64 F,int32 C)->const SimCarStatus&{ return Recording->Get(F).Status[C]; };
    const auto Ahead=[&](int64 F)
    {
        const auto& C=St(F,Car); const auto& O=St(F,Opp);
        if(C.laps!=O.laps) return C.laps>O.laps;
        return Geometry->Delta(O.s,C.s)>0.;
    };
    const int64 Floor=FMath::Max<int64>(0,Frame-12*SimFrameHz);
    int64 Swap=-1;
    for(int64 F=Frame;F>=Floor;--F) if(!Ahead(F)) { Swap=F+1; break; }
    if(Swap<0 || Swap>Frame) return E;
    E.bValid=true; E.SwapTick=Swap; E.SwapS=St(Swap,Car).s;
    const int64 Back=FMath::Max<int64>(0,Swap-12*SimFrameHz);   // the brake and exit evidence reaches back from the swap, not from the call
    // Zone of the swap: entry [s0-150, apex], exit (apex, s1+150]; the nearer apex wins an overlap.
    const double Ss=E.SwapS; int32 Best=INDEX_NONE; double BestD=1.e9;
    for(int32 K=0;K<Corners.Num();++K)
    {
        const auto& C=Corners[K];
        const double Da=Geometry->Delta(C.Apex,Ss);          // + after the apex
        const double Ds0=Geometry->Delta(C.S0-RaceCorners::ApproachM,Ss);
        const double De=Geometry->Delta(C.S1+RaceCorners::ExitM,Ss);
        const bool bEntry=Da<=0. && Ds0>=0., bExit=Da>0. && De<=0.;
        if((bEntry || bExit) && FMath::Abs(Da)<BestD) { BestD=FMath::Abs(Da); Best=K; E.Part=bEntry ? 1 : 2; }
    }
    if(Best!=INDEX_NONE)
    {
        const auto& C=Corners[Best]; E.Corner=C.Id;
        const double D=(St(Swap,Car).t-St(Swap,Opp).t)*C.Dir;
        E.SideM=D; E.Side=D>=.8 ? 1 : (D<=-.8 ? 2 : 0);
    }
    // The corner before the swap point, for the exit and tow evidence.
    int32 Prev=INDEX_NONE; double PrevD=1.e9;
    for(int32 K=0;K<Corners.Num();++K)
    {
        const double D=Geometry->Delta(Corners[K].S1,Ss);
        if(D>=0. && D<PrevD) { PrevD=D; Prev=K; }
    }
    const auto CrossFrame=[&](int32 C,double S)->int64
    {
        for(int64 F=Swap;F>=Back;--F) if(Geometry->Delta(S,St(F,C).s)<0.) return F+1;
        return -1;
    };
    if(Prev!=INDEX_NONE && PrevD<=450.)
    {
        const int64 FC=CrossFrame(Car,Corners[Prev].S1), FO=CrossFrame(Opp,Corners[Prev].S1);
        if(FC>=0 && FO>=0 && FC<=Recording->NumPublished()-1)
        {
            E.ExitDv=St(FC,Car).speed_mps-St(FO,Opp).speed_mps;
            E.TowGap=double(FC-FO)/SimFrameHz;
        }
    }
    if(Best!=INDEX_NONE && E.Part==1)
    {
        const auto& C=Corners[Best];
        const auto FirstBrake=[&](int32 Who)->double
        {
            double At=-1.;
            for(int64 F=Swap;F>=Back;--F)
            {
                const double Ds=Geometry->Delta(C.S0-300.,St(F,Who).s);
                if(Ds<0.) break;
                if(Geometry->Delta(C.Apex,St(F,Who).s)>0.) continue;
                if(Recording->Get(F).Pedals[Who].brake>=.3) At=St(F,Who).s;
            }
            return At;
        };
        E.BrakeC=FirstBrake(Car); E.BrakeO=FirstBrake(Opp);
    }
    E.bThrottle=true;
    for(int64 F=FMath::Max<int64>(0,Swap-2*SimFrameHz);F<Swap;++F)
        if(Recording->Get(F).Pedals[Car].throttle<.95 || Recording->Get(F).Pedals[Opp].throttle<.95) { E.bThrottle=false; break; }
    const int64 Before=FMath::Max<int64>(0,Swap-SimFrameHz);
    E.bInline=FMath::Abs(St(Before,Car).t-St(Before,Opp).t)<1.2;
    if(Best!=INDEX_NONE && E.Part==1 && E.BrakeC>=0. && E.BrakeO>=0. && Geometry->Delta(E.BrakeO,E.BrakeC)>=8.) E.Why=1;   // the passing car braked 8 m or more further on
    else if(((Best!=INDEX_NONE && E.Part==2) || (Best==INDEX_NONE && Prev!=INDEX_NONE && PrevD<=400.)) && E.ExitDv>=1.5) E.Why=2;
    else if(Best==INDEX_NONE && E.TowGap>=0. && E.TowGap<=.6 && E.ExitDv<1.5 && E.ExitDv>-999. && E.bThrottle && E.bInline) E.Why=3;
    return E;
}

bool FRaceAudio::PlayPass(int32 Car,int32 Opp,int64 Frame,const FSimFrame& B,double GapSeconds)
{
    // docs/commentary-phase456.md 2.2-2.4: where the pass happened, on which side and, when the recording backs it, why.
    // The evidence is gathered at the first attempt: a pass that waits for its car to show must not lose its swap to the look-back.
    if(!(EvidenceCar==Car && EvidenceOpp==Opp && EvidenceCache.bValid && Frame-EvidenceFrame<=40*SimFrameHz))
    {
        EvidenceCache=GatherPassEvidence(Car,Opp,Frame); EvidenceCar=Car; EvidenceOpp=Opp; EvidenceFrame=Frame;
    }
    const FPassEvidence E=EvidenceCache;
    if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
        VoiceTrace+=FString::Printf(TEXT("voice_where tick=%lld car=%d opp=%d valid=%d swap_tick=%lld swap_s=%.1f corner=%d part=%d side=%d d_m=%.2f brake_c=%.1f brake_o=%.1f exit_dv=%.2f tow_gap=%.2f thr_ok=%d inline=%d why=%d\n"),
            Frame,Car+1,Opp+1,E.bValid,E.SwapTick,E.SwapS,E.Corner,E.Part,E.Side,E.SideM,E.BrakeC,E.BrakeO,E.ExitDv,E.TowGap,E.bThrottle,E.bInline,E.Why);
    if(E.bValid && E.Part!=0 && E.Corner>0 && !PassNotes.ContainsByPredicate([&](const FPassNote& N){ return N.Car==Car && N.Tick==E.SwapTick; }))
        PassNotes.Add({Car,E.Corner,E.Part,E.SwapTick});
    const ECall WhyCues[4]={ECall::Count,ECall::CastWhyBrake,ECall::CastWhyExit,ECall::CastWhyTow};
    const auto WhyFollow=[&]()->ECall{ return E.Why>0 && HasCue(WhyCues[E.Why],BroadcastMask) ? WhyCues[E.Why] : ECall::Count; };
    const uint32 Position=B.Status[Car].position;
    const ECall Front=HotOr(ECall::CastPassFrontHot,ECall::CastPassFront,GapSeconds<(RacePhase==EPhase::Closing ? .9 : .6),Frame);
    if(Position<=3 && !(Front==ECall::CastPassFront && E.bValid))
    {
        // The hot line keeps its shout; the plain front-running line gives way to the one that says where.
        FParts Hot; Hot.Follow=WhyFollow(); Hot.Car2=Opp;
        return PlayComposed(Front,2,Frame,Car,Hot);
    }
    if(E.bValid && RaceRoster::Find(Car) && HasCue(ECall::CastPassWhere,BroadcastMask))
    {
        FParts Parts; Parts.bForceCallout=true; Parts.Follow=WhyFollow();
        int32 Place=INDEX_NONE;
        if(E.Part==0) Place=CastDownStraight;
        else if(E.Corner>=1 && E.Corner<=10) Place=(E.Part==1 ? CastFirstTurnIn : CastFirstTurnOut)+E.Corner-1;
        const int32 Side=E.Part!=0 ? (E.Side==1 ? CastSideInside : E.Side==2 ? CastSideOutside : INDEX_NONE) : INDEX_NONE;
        if(Place!=INDEX_NONE || Side!=INDEX_NONE)
        {
            if(Side!=INDEX_NONE) { Parts.Slot=Side; Parts.Slot2=Place; }
            else Parts.Slot=Place;
            if(PlayComposed(ECall::CastPassWhere,2,Frame,Car,Parts)) return true;
            if(LastDropReason!=1) return false;
        }
    }
    // Composed form for the upper midfield: "Smith. Up into P5."
    if(Position<=10 && RaceRoster::Find(Car) && Frame-BroadcastLastName[Car]>=75*SimFrameHz &&
        (SpeechHash(Frame,Car+211,VoiceSeed)&1)==0 && HasCue(ECall::CastUpInto,BroadcastMask))
    {
        FParts Parts; Parts.Slot=CastPositionSlot(Position); Parts.Follow=WhyFollow();
        if(PlayComposed(ECall::CastUpInto,2,Frame,Car,Parts)) { TraceFact(Frame,ECall::CastUpInto,Car,Parts.Slot,Position); return true; }
        if(LastDropReason!=1) return false;
    }
    FParts Parts; Parts.Follow=WhyFollow();
    return PlayComposed(ECall::CastPass,2,Frame,Car,Parts);
}

void FRaceAudio::TakeIncidentNotes(int64 Frame,const FSimFrame& B)
{
    for(int32 N=Algo::LowerBoundBy(Notes,Frame,&FRaceIncidentNote::Frame);N<Notes.Num() && Notes[N].Frame==Frame;++N)
    {
        const FRaceIncidentNote& Note=Notes[N];
        const int32 Car=Note.Car;
        if(Car<0 || Car>=MaxCars || Car>=int32(B.CarCount)) continue;
        const uint32 Position=B.Status[Car].position;
        if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
            VoiceTrace+=FString::Printf(TEXT("voice_note tick=%lld car=%d kind=%d minor=%d dnf=%d air=%d position=%u car2=%d\n"),
                Frame,Car+1,int32(Note.Kind),Note.bMinor,int32(Note.Dnf),OnAir.Shows(Car),Position,Note.Car2+1);
        if(Note.Kind==FRaceIncidentNote::End)
        {
            if(PendingIncident.Car==Car && PendingIncident.Kind==FRaceIncidentNote::Slow) PendingIncident.bValid=false;
            if(Frame-IncidentSpokenAt[Car]<=20*SimFrameHz) BackAt[Car]=Frame;
            continue;
        }
        if(Note.Kind==FRaceIncidentNote::Turned)
        {
            if(PendingIncident.bValid && PendingIncident.Car==Car && PendingIncident.Kind==FRaceIncidentNote::Spin &&
                Frame-PendingIncident.Frame<=SimFrameHz*3/2) PendingIncident.bTurned=true;
            continue;
        }
        // Common gaps item 3: these two have calls of their own and never replace the incident above.
        if(Note.Kind==FRaceIncidentNote::Contact)
        {
            if(Note.Car2>=0 && Note.Car2<MaxCars && Note.Car2<int32(B.CarCount) && Note.Car2!=Car)
                PendingContact={true,Car,Note.Car2,Frame};
            continue;
        }
        if(Note.Kind==FRaceIncidentNote::Yellow)
        {
            if(!(YellowSaid&(1u<<Car))) PendingYellow={true,Car,INDEX_NONE,Frame};
            continue;
        }
        BackAt[Car]=-36000; // in trouble again
        // Retirement, then spin, big excursion, crawling, small excursion; the front five first within each.
        const int32 Base=Note.Kind==FRaceIncidentNote::Retired ? 5 : Note.Kind==FRaceIncidentNote::Spin ? 4
            : Note.Kind==FRaceIncidentNote::Off && !Note.bMinor ? 3 : Note.Kind==FRaceIncidentNote::Slow ? 2 : 1;
        const int32 Rank=Base*2+(Position>0 && Position<=5);
        if(PendingIncident.bValid && Rank<PendingIncident.Rank) continue;
        PendingIncident={true,Note.bMinor,false,Car,Rank,Note.Kind,Note.Dnf,Frame};
    }
}

void FRaceAudio::DispatchIncidents(int64 Frame,const FSimFrame& B)
{
    // "And they're going again", once the reported car is really back up to speed.
    for(int32 Car=0;Car<FMath::Min(int32(B.CarCount),MaxCars);++Car)
    {
        if(BackAt[Car]<0) continue;
        const auto& S=B.Status[Car];
        if(Frame-BackAt[Car]>8*SimFrameHz || S.run_state!=SIM_RUN_RUNNING) { BackAt[Car]=-36000; continue; }
        if(Frame-IncidentSpokenAt[Car]<4*SimFrameHz || !OnAir.Shows(Car) || S.pit_phase!=SIM_PIT_RACING ||
            S.speed_mps<15. || Busy(Frame)) continue;
        FParts Parts; Parts.bForceCallout=true;
        const bool bDown=S.position>=uint32(SpokenPosition[Car])+2 && CastPositionSlot(S.position)!=INDEX_NONE;
        const ECall Cue=bDown ? ECall::CastDownTo : ECall::CastBackUnderway;
        if(bDown) Parts.Slot=CastPositionSlot(S.position);
        if(PlayComposed(Cue,2,Frame,Car,Parts))
        {
            if(bDown) TraceFact(Frame,Cue,Car,Parts.Slot,S.position);
            BackAt[Car]=-36000; LastIncidentAt=Frame;
        }
        else if(LastDropReason==1) BackAt[Car]=-36000;
    }
    // Common gaps item 3: "And they've touched!" with both cars on screen, a second after the touch so that a
    // spin it causes is called instead; and the yellow flag once for each stopped car. Neither holds up the
    // incident calls: they wait 12 s after one but do not make the next one wait.
    if(PendingContact.bValid)
    {
        auto& C=PendingContact;
        const int32 Key=FMath::Min(C.Car,C.Car2)*MaxCars+FMath::Max(C.Car,C.Car2);
        const int64* Said=ContactSaid.Find(Key);
        const bool bCovered=PendingIncident.bValid && (PendingIncident.Car==C.Car || PendingIncident.Car==C.Car2);
        if(Frame-C.Frame>4*SimFrameHz || bCovered || (Said && Frame-*Said<90*SimFrameHz)) C.bValid=false;
        else if(Frame-C.Frame>=SimFrameHz && OnAir.Shows(C.Car) && OnAir.Shows(C.Car2) && !Busy(Frame) &&
            Frame-LastIncidentAt>=12*SimFrameHz && Frame-IncidentSpokenAt[C.Car]>=45*SimFrameHz &&
            Frame-IncidentSpokenAt[C.Car2]>=45*SimFrameHz)
        {
            FParts Parts; Parts.bForceCallout=true; Parts.Car2=C.Car2;
            if(PlayComposed(ECall::CastContact,2,Frame,C.Car,Parts)) { ContactSaid.Add(Key,Frame); C.bValid=false; }
            else if(LastDropReason==1) C.bValid=false;
        }
    }
    if(PendingYellow.bValid)
    {
        auto& Y=PendingYellow;
        if(Frame-Y.Frame>20*SimFrameHz || (YellowSaid&(1u<<Y.Car))) Y.bValid=false;
        else if(!PendingIncident.bValid && !PendingContact.bValid && !Busy(Frame) && Frame-ClipEndedAt>=SimFrameHz &&
            Frame-LastIncidentAt>=12*SimFrameHz)
        {
            if(PlaySpeech(ECall::CastYellow,2,Frame,Y.Car)) { YellowSaid|=1u<<Y.Car; Y.bValid=false; }
            else if(LastDropReason==1) Y.bValid=false;
        }
    }
    auto& P=PendingIncident;
    if(!P.bValid) return;
    const auto& S=B.Status[P.Car];
    const bool bRetired=P.Kind==FRaceIncidentNote::Retired, bSpin=P.Kind==FRaceIncidentNote::Spin;
    const bool bMinor=P.Kind==FRaceIncidentNote::Off && P.bMinor;
    const int64 Age=Frame-P.Frame;
    const int64 Window=int64(bRetired ? 15 : P.Kind==FRaceIncidentNote::Slow ? 8 : bMinor ? 3 : 5)*SimFrameHz;
    if(Age>Window || (!bRetired && S.run_state!=SIM_RUN_RUNNING)) { P.bValid=false; return; }
    if(bSpin && !P.bTurned && Age<SimFrameHz*3/2) return; // wait to see whether the car comes right round
    if(!OnAir.Shows(P.Car)) return;
    if(P.Kind==FRaceIncidentNote::Slow && S.pit_phase!=SIM_PIT_RACING) { P.bValid=false; return; }
    if(Frame-LastIncidentAt<12*SimFrameHz || (!bRetired && Frame-IncidentSpokenAt[P.Car]<45*SimFrameHz)) return;
    if(bMinor && (OnAir.Car!=P.Car || Busy(Frame) || Frame-ClipEndedAt<6*SimFrameHz || Frame-LastMinorAt<90*SimFrameHz ||
        Frame-LastPassClassAt<20*SimFrameHz)) return;
    // A front-running pass already waiting goes first.
    if(PendingPass.bValid && B.Status[PendingPass.Car].position<=3) return;
    const ECall Cue=bRetired ? (P.Dnf==SIM_DNF_BEACHED ? ECall::CastRetiredGravel : ECall::CastRetired)
        : bSpin ? (P.bTurned ? ECall::CastSpin : ECall::CastMoment)
        : P.Kind==FRaceIncidentNote::Slow ? ECall::CastSlowCar
        : bMinor ? ECall::CastOffTrackMinor : ECall::CastOffTrack;
    FParts Parts; Parts.bForceCallout=true;
    if(PlayComposed(Cue,2,Frame,P.Car,Parts))
    {
        LastIncidentAt=Frame;
        if(bMinor) LastMinorAt=Frame;
        IncidentSpokenAt[P.Car]=bRetired ? -36000 : Frame;
        SpokenPosition[P.Car]=uint8(FMath::Min<uint32>(S.position,100u));
        BackAt[P.Car]=-36000;
        P.bValid=false;
    }
    else if(LastDropReason==1) P.bValid=false;
}

void FRaceAudio::DispatchQuiet(int64 Frame,const FSimFrame& B,int32 Lead,int32 Second,uint32 LapNow,uint32 RaceLaps,bool bWet)
{
    // voice_silence: what held the fills back while nothing was playing.
    const auto EndSilence=[&]()
    {
        if(SilenceFrom>=0 && Frame-SilenceFrom>6*SimFrameHz && (!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty()))
            VoiceTrace+=FString::Printf(TEXT("voice_silence start=%lld end=%lld pass=%d incident=%d pit=%d urgent=%d young=%d no_topic=%d hush=%lld\n"),
                SilenceFrom,Frame,SilenceBy[0],SilenceBy[1],SilenceBy[2],SilenceBy[3],SilenceBy[4],SilenceBy[5],HushFrames);
        SilenceFrom=-1; FMemory::Memzero(SilenceBy); HushFrames=0;
    };
    if(bPredictions) JudgePrediction(Frame,B);
    TrackSeries(Frame,B);
    if(Busy(Frame)) { EndSilence(); return; }
    if(Lead==INDEX_NONE) return;
    if(SilenceFrom<0) SilenceFrom=Frame;
    const bool bUrgent=Wants.ContainsByPredicate([Frame](const FWant& W){ return W.bUrgent && Frame<=W.Expiry && Frame<=W.Deadline; });
    const int64 SinceGreen=int64(B.SimTick-B.GreenTick);
    // Phase 5: the topic inventory may speak 2.5 s (2 s in the closing laps) after the last clip, from 20 s after green; the older fills
    // keep their own spacing and start at 30 s. A line that is waiting for its car to come on screen holds back the older fills, but
    // after 3 s it no longer silences the broadcast: the topics that name nobody may speak (and give way when the line is ready).
    const int64 TopicGap=int64((RacePhase==EPhase::Closing ? 2.0 : 2.5)*SimFrameHz);
    const bool bYoung=SinceGreen<20*SimFrameHz || Frame-ClipEndedAt<TopicGap;
    int64 HeldSince=TNumericLimits<int64>::Max();
    if(PendingPass.bValid) HeldSince=FMath::Min(HeldSince,PendingPass.EventFrame);
    if(PendingIncident.bValid) HeldSince=FMath::Min(HeldSince,PendingIncident.Frame);
    if(PendingFastest!=INDEX_NONE) HeldSince=FMath::Min(HeldSince,PendingFastestAt);
    if(PitCar!=INDEX_NONE) HeldSince=FMath::Min(HeldSince,PitAt);
    const bool bHeld=HeldSince!=TNumericLimits<int64>::Max();
    if(bUrgent || bYoung || bHeld)
    {
        ++SilenceBy[bUrgent ? 3 : bYoung ? 4 : PendingPass.bValid ? 0 : PendingIncident.bValid ? 1 : 2];
        if(!bUrgent && !bYoung && Frame-HeldSince>=3*SimFrameHz)
        {
            if(bTopicScore) DispatchScored(Frame,B,Lead,Second,LapNow,RaceLaps,bWet,true);
            else DispatchTopics(Frame,B,Lead,LapNow,true);
        }
        return;
    }
    // Commentary variety stage 1 A: the topics are scored and drawn (docs/commentary/design-contract.md). The fixed order
    // below stays for -SimAppNoTopicScore.
    if(bTopicScore) { if(!DispatchScored(Frame,B,Lead,Second,LapNow,RaceLaps,bWet,false)) ++SilenceBy[5]; return; }
    if(SinceGreen<30*SimFrameHz || Frame-LastFillAt<FillSpacing()) { if(!DispatchTopics(Frame,B,Lead,LapNow)) ++SilenceBy[5]; return; }
    const int32 Cars=FMath::Min(int32(B.CarCount),MaxCars);
    const auto Racing=[&B](int32 C){ return B.Status[C].run_state==SIM_RUN_RUNNING && B.Status[C].pit_phase==SIM_PIT_RACING; };
    const auto Say=[&](ECall Cue,int32 Car,int32 Slot,double Value,int32 Car2=INDEX_NONE)
    {
        FParts Parts; Parts.Slot=Slot; Parts.bForceCallout=true; Parts.Car2=Car2;
        if(!PlayComposed(Cue,1,Frame,Car,Parts)) return false;
        LastFillAt=Frame;
        if(Slot!=INDEX_NONE) TraceFact(Frame,Cue,Car,Slot,Value);
        return true;
    };
    const int32 ToGo=int32(RaceLaps)-int32(LapNow)+1;
    // 1. The battle on screen: within a second, the presenter asks and the analyst answers (item 5), up to
    // three times a race; otherwise the gap.
    if(OnAir.Car>=0 && OnAir.Car<Cars && OnAir.Car2>=0 && OnAir.Car2<Cars && Racing(OnAir.Car) && Racing(OnAir.Car2))
    {
        int32 Front=OnAir.Car, Back=OnAir.Car2;
        if(B.Status[Front].position>B.Status[Back].position) Swap(Front,Back);
        const double G=B.Status[Back].position==B.Status[Front].position+1 ? GapFact(Front,Back,B.SimTick) : -1.;
        if(G>0. && G<1. && AskBattleCount<3 && Frame-LastAskBattleAt>=90*SimFrameHz &&
            Say(ECall::CastAskBattle,Back,INDEX_NONE,G,Front)) { ++AskBattleCount; LastAskBattleAt=Frame; return; }
        const int32 Slot=CastGapSlot(G);
        if(Slot!=INDEX_NONE && Say(ECall::CastGapChasing,Back,Slot,G,Front)) return;
    }
    // Item 5: late in the race with a clear leader, "Is it over?" and the analyst's answer, once.
    if(!bAskLateSaid && ToGo>=1 && ToGo<=2 && Second!=INDEX_NONE && OnAir.Shows(Lead) && Racing(Lead) && Racing(Second) &&
        GapFact(Lead,Second,B.SimTick)>=2. && Say(ECall::CastAskLate,Lead,INDEX_NONE,0.)) { bAskLateSaid=true; return; }
    // 2. The lead.
    if(Second!=INDEX_NONE && OnAir.Shows(Lead) && Racing(Lead) && Racing(Second) && Frame-LastLeadingByAt>=90*SimFrameHz)
    {
        const double G=GapFact(Lead,Second,B.SimTick);
        const int32 Slot=CastGapSlot(G);
        if(Slot!=INDEX_NONE && Say(ECall::CastLeadingBy,Lead,Slot,G)) { LastLeadingByAt=Frame; return; }
    }
    // 3. Laps to go: the slot is the whole line.
    if(CastLapsSlot(ToGo)!=INDEX_NONE && LapsSaid!=ToGo && Geometry && B.Status[Lead].s<Geometry->Length*.4)
    {
        FParts Parts; Parts.Slot=CastLapsSlot(ToGo); Parts.bSlotOnly=true;
        if(PlayComposed(ECall::CastLeadingBy,1,Frame,INDEX_NONE,Parts))
        { LapsSaid=ToGo; LastFillAt=Frame; TraceFact(Frame,ECall::CastLeadingBy,INDEX_NONE,Parts.Slot,ToGo); return; }
    }
    // 4. Who holds the fastest lap, with the time when it can be read out (item 7).
    if(FastestCar>=0 && FastestCar<Cars && OnAir.Shows(FastestCar) && Racing(FastestCar) && Frame-LastRecapAt>=120*SimFrameHz &&
        Frame-LastKind[int32(ECall::CastFastestLap)]>=60*SimFrameHz)
    {
        FParts Parts; Parts.bForceCallout=true;
        if(CastLapTimeSlots(FastestLap,Parts.Slot,Parts.Slot2,Parts.Slot3) && HasCue(ECall::CastRecapTime,BroadcastMask) &&
            PlayComposed(ECall::CastRecapTime,1,Frame,FastestCar,Parts))
        {
            LastFillAt=LastRecapAt=Frame;
            TraceFact(Frame,ECall::CastRecapTime,FastestCar,Parts.Slot,FastestLap);
            return;
        }
        if(Say(ECall::CastFastestRecap,FastestCar,INDEX_NONE,0.)) { LastRecapAt=Frame; return; }
    }
    // 5. The biggest mover, when they are on screen.
    if(!bBigMoverSaid && SinceGreen>=90*SimFrameHz)
    {
        int32 Best=INDEX_NONE, Gain=2;
        for(int32 C=0;C<Cars;++C)
        {
            const int32 G=int32(GridPos[C])-int32(B.Status[C].position);
            if(B.Status[C].run_state==SIM_RUN_RUNNING && B.Status[C].position>0 && G>Gain) { Best=C; Gain=G; }
        }
        if(Best!=INDEX_NONE && Racing(Best) && OnAir.Shows(Best) &&
            Say(ECall::CastBigMover,Best,CastPositionSlot(B.Status[Best].position),B.Status[Best].position))
        { bBigMoverSaid=true; return; }
    }
    // The driver's story and the background facts take turns.
    if(SinceGreen>=60*SimFrameHz &&
        (bLastWhoBio ? (DispatchBackground(Frame,B) || DispatchBio(Frame,B,RaceLaps)) : (DispatchBio(Frame,B,RaceLaps) || DispatchBackground(Frame,B)))) return;
    // Item 5: the presenter asks about the tyres and the analyst answers, once, from the third lap in the dry.
    if(!bAskTyresSaid && !bWet && LapNow>=3 && PlaySpeech(ECall::CastAskTyres,1,Frame,INDEX_NONE))
    { bAskTyresSaid=true; LastFillAt=Frame; return; }
    // 6. A word from the analyst, twice at most.
    if(QuietFills<2)
    {
        const ECall Quiet=bWet ? Situational(ECall::CastQuietWet) : RaceLaps>1 && LapNow*2>RaceLaps
            ? Situational(ECall::CastQuietLate) : ECall::CastQuiet;
        if(PlaySpeech(Quiet,1,Frame,INDEX_NONE)) { ++QuietFills; LastFillAt=Frame; return; }
    }
    if(!DispatchTopics(Frame,B,Lead,LapNow)) ++SilenceBy[5];
}

void FRaceAudio::SetReplay(const FBroadcastReplay::FClip* Shown,double LiveSeconds,bool bRecap,int32 Broke)
{
    const bool bOn=Shown && !bRecap;
    bRecapShown=Shown && bRecap;
    if(!bOn)
    {
        if(ReplayVoice.bActive && (!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty()))
            VoiceTrace+=FString::Printf(TEXT("voice_replay_end live=%.2f start=%.2f cue=%d played=%d frames=%d last_picture=%.2f v0=%.2f last_drop=%d recap=%d carried=%d broke=%d\n"),
                LiveSeconds,ReplayVoice.Start,ReplayVoice.Cue,ReplayVoice.bPlayed,ReplayVoice.Frames,ReplayVoice.LastPicture,ReplayVoice.V0,ReplayVoice.LastDrop,bRecap,ReplayVoice.bCarried,Broke);
        if(ReplayVoice.bActive && bIncidentReplay && !bRecap && ReplayVoice.LastPicture>=ReplayVoice.End-.1)
            ReplayBackAt=FMath::FloorToInt64(LiveSeconds*SimFrameHz+1.e-7);
        ReplayVoice.bActive=false;
        return;
    }
    if(!ReplayVoice.bActive || FMath::Abs(ReplayVoice.Start-Shown->Start)>1.e-6 || ReplayVoice.Car!=Shown->Pass.Car || ReplayVoice.Opp!=Shown->Pass.Opp)
    {
        ReplayVoice={};
        ReplayVoice.bActive=true; ReplayVoice.Start=Shown->Start; ReplayVoice.End=Shown->End; ReplayVoice.SwapT=Shown->Pass.SwapT;
        ReplayVoice.Car=Shown->Pass.Car; ReplayVoice.Opp=Shown->Pass.Opp; ReplayVoice.Kind=Shown->Kind;
    }
    ReplayVoice.Live=LiveSeconds;
}

int32 FRaceAudio::IncidentReplayCue(int64 Live,int32& Skip) const
{
    // What the clip shows, from the notes inside it; a note after its end only takes a claim away.
    const auto& R=ReplayVoice;
    const int64 At=FMath::RoundToInt64(R.SwapT*SimFrameHz), End=FMath::FloorToInt64(R.End*SimFrameHz);
    bool bOut=false, bLater=false, bOn=false;
    for(int32 N=Algo::LowerBoundBy(Notes,At,&FRaceIncidentNote::Frame);N<Notes.Num() && Notes[N].Frame<=Live;++N)
    {
        const auto& Note=Notes[N];
        if(Note.Car!=R.Car && (R.Opp<0 || Note.Car!=R.Opp)) continue;
        const bool bTrouble=Note.Kind==FRaceIncidentNote::Spin || Note.Kind==FRaceIncidentNote::Slow || Note.Kind==FRaceIncidentNote::Retired ||
            (Note.Kind==FRaceIncidentNote::Off && !Note.bMinor);
        if(Note.Frame>End) { bLater|=bTrouble; continue; }
        bOut|=bTrouble;
        if(Note.Kind==FRaceIncidentNote::End) bOn=true; else if(bTrouble) bOn=false;
    }
    if(bOn && Recording && End<Recording->NumPublished())
        bOn=Recording->Get(End).Status[R.Car].speed_mps>5.;
    Skip=-1;
    if(R.Kind==FReplayIncident::Contact)
    {
        if(bOut) return int32(ECall::CastReplayContactOut);
        if(bLater) Skip=2;   // "both carry on" is not the whole story
        return int32(ECall::CastReplayContact);
    }
    if(R.Kind==FReplayIncident::Off) return int32(bOn ? ECall::CastReplayOffOn : ECall::CastReplayOff);
    return int32(bOn ? ECall::CastReplaySpinOn : ECall::CastReplaySpin);
}

void FRaceAudio::DispatchReplay(const FSimRecording& Rec,int64 I,double PictureSeconds)
{
    auto& R=ReplayVoice;
    Recording=&Rec;
    ++R.Frames; R.LastPicture=PictureSeconds;
    if(!R.bDecided)
    {
        R.bDecided=true;
        const int32 Car=R.Car, Opp=R.Opp;
        const bool bIncident=R.Kind!=FReplayIncident::Pass;
        FPassEvidence E;
        if(!bIncident && Car>=0 && Opp>=0 && Car<MaxCars && Opp<MaxCars && Geometry && !Corners.IsEmpty())
            E=GatherPassEvidence(Car,Opp,FMath::Clamp<int64>(int64((R.SwapT+.5)*SimFrameHz),0,Rec.NumPublished()-1));
        ECall Cue=E.Why==1 ? ECall::CastReplayBrake : E.Why==2 ? ECall::CastReplayExit : E.Why==3 ? ECall::CastReplayTow
            : (E.Part!=0 && E.Side==1) ? ECall::CastReplayInside : (E.Part!=0 && E.Side==2) ? ECall::CastReplayOutside : ECall::CastReplayPlain;
        int32 Skip=-1;
        if(bIncident) Cue=ECall(IncidentReplayCue(FMath::FloorToInt64(R.Live*SimFrameHz),Skip));
        const uint8 M=RequestedMask(int32(Cue),ESpeech::Broadcast,INDEX_NONE);
        // The first wording that fits between the swap and the end of the clip; then the plain line; else nothing.
        const auto Fit=[&](ECall C,int32& K,double& V0,bool bFresh)
        {
            const uint8 Mask=RequestedMask(int32(C),ESpeech::Broadcast,INDEX_NONE);
            const int32 First=int32(SpeechHash(int64(R.SwapT*SimFrameHz),int32(C)+7,VoiceSeed)%uint64(1+MaxWordings));
            const int32 Index=int32(C)-int32(ECall::CastReplayBrake);
            const bool bTracked=Index>=0 && Index<6;
            for(int32 N=0;N<=MaxWordings;++N)
            {
                const int32 W=(First+N)%(1+MaxWordings);
                const auto& Said=BankClip(0,int32(C),W,Mask);
                if(Said.PCM.IsEmpty() || W==Skip) continue;
                if(bIncident && bFresh && RecentReplay.Contains(int32(C)*16+W)) continue;
                if(bFresh && bTracked && (ReplayUsed[Index]&(1u<<W))) continue;   // a wording is used once per race while another fits
                const double D=double(Said.PCM.Num())/Rate;
                const double Hi=R.End-.2-D, Lo=R.Start+.4;
                if(Hi<Lo) continue;
                K=W; V0=FMath::Clamp(bIncident ? R.SwapT+.3 : R.SwapT+.8-D,Lo,Hi);   // an incident is seen first, then described
                return true;
            }
            return false;
        };
        int32 K=-1; double V0=0.;
        int32 Outcome=3;
        if(!BankClip(0,int32(Cue),0,M).PCM.IsEmpty())
        {
            if(Fit(Cue,K,V0,true) || Fit(Cue,K,V0,false)) Outcome=0;
            else if(!bIncident && Cue!=ECall::CastReplayPlain && (Fit(ECall::CastReplayPlain,K,V0,true) || Fit(ECall::CastReplayPlain,K,V0,false))) { Cue=ECall::CastReplayPlain; Outcome=0; }
            else Outcome=1;
        }
        R.Cue=int32(Cue); R.Wording=K; R.V0=V0; R.Outcome=Outcome;
        // About half of the replays open with a word, when it ends before the line begins.
        const uint64 IntroHash=SpeechHash(int64(R.SwapT*SimFrameHz),613,VoiceSeed);
        if(bIncidentReplay && Outcome==0 && (IntroHash&1))
        {
            const uint8 Mask=RequestedMask(int32(ECall::CastReplayIntro),ESpeech::Broadcast,INDEX_NONE);
            for(int32 N=0;N<4 && R.Intro<0;++N)
            {
                const int32 W=int32((IntroHash>>8)+N)&3;
                const auto& Said=BankClip(0,int32(ECall::CastReplayIntro),W,Mask);
                if(!Said.PCM.IsEmpty() && !RecentReplay.Contains(int32(ECall::CastReplayIntro)*16+W) &&
                    R.Start+.2+double(Said.PCM.Num())/Rate+.35<=V0) R.Intro=W;
            }
        }
        if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
            VoiceTrace+=FString::Printf(TEXT("voice_replay live=%.2f start=%.2f end=%.2f swap=%.2f car=%d opp=%d valid=%d why=%d side=%d cue=%d wording=%d v0=%.2f outcome=%d kind=%d intro=%d\n"),
                R.Live,R.Start,R.End,R.SwapT,Car+1,Opp+1,E.bValid,E.Why,E.Side,R.Cue,K,V0,Outcome,int32(R.Kind),R.Intro);
    }
    const auto Used=[this](int32 C,int32 W) { RecentReplay.Add(C*16+W); if(RecentReplay.Num()>8) RecentReplay.RemoveAt(0); };
    if(R.Intro>=0 && !R.bIntroSaid && PictureSeconds>=R.Start+.2)
    {
        R.bIntroSaid=true;
        ForcedOpeningWording=R.Intro;
        FParts Word; Word.bNoCallout=true;
        if(PlayComposed(ECall::CastReplayIntro,3,I,INDEX_NONE,Word)) Used(int32(ECall::CastReplayIntro),R.Intro);
        ForcedOpeningWording=INDEX_NONE;
    }
    if(R.Outcome!=0 || R.bPlayed || PictureSeconds<R.V0) return;
    ForcedOpeningWording=R.Wording;
    FParts Parts; Parts.bNoCallout=true;
    const bool bSpoke=PlayComposed(ECall(R.Cue),3,I,INDEX_NONE,Parts);
    ForcedOpeningWording=INDEX_NONE;
    if(bSpoke) { R.bPlayed=true; Used(R.Cue,R.Wording); const int32 Index=R.Cue-int32(ECall::CastReplayBrake); if(Index>=0 && Index<6 && R.Wording>=0) ReplayUsed[Index]|=uint8(1u<<R.Wording); } else { R.LastDrop=LastDropReason; if(LastDropReason!=2) R.Outcome=1; }
}

int32 FRaceAudio::CornerOfS(double S,int32& Part) const
{
    // Entry [s0-150, apex], exit (apex, s1+150]; the nearer apex wins an overlap (the same zones as the pass evidence).
    int32 Best=0; double BestD=1.e9; Part=0;
    for(const auto& C:Corners)
    {
        const double Da=Geometry->Delta(C.Apex,S);
        const double Ds0=Geometry->Delta(C.S0-RaceCorners::ApproachM,S);
        const double De=Geometry->Delta(C.S1+RaceCorners::ExitM,S);
        const bool bEntry=Da<=0. && Ds0>=0., bExit=Da>0. && De<=0.;
        if((bEntry || bExit) && FMath::Abs(Da)<BestD) { BestD=FMath::Abs(Da); Best=C.Id; Part=bEntry ? 1 : 2; }
    }
    return Best;
}

bool FRaceAudio::DispatchTopics(int64 Frame,const FSimFrame& B,int32 Lead,uint32 LapNow,bool bNoNameOnly)
{
    if(!Geometry || Corners.IsEmpty()) return false;
    const int32 Cars=FMath::Min(int32(B.CarCount),MaxCars);
    const auto Racing=[&B](int32 C){ return B.Status[C].run_state==SIM_RUN_RUNNING && B.Status[C].pit_phase==SIM_PIT_RACING; };
    // Once every wording has been heard (3 for gap and recall, 7 for the talk) a topic comes back only after a long rest, so a long race never runs dry.
    const auto Ready=[&](int32 T){ const bool bAll=TopicUses[T]>=(T>=TopicCraft ? 7 : 3); return Frame-TopicAt[T]>=(bAll ? 300 : 90)*SimFrameHz; };
    const auto Go=[&](ECall Cue,int32 Topic,int32 Car,FParts Parts,int32 Corner,double Value)->bool
    {
        Parts.bYield=true; Parts.Topic=Topic;
        if(!HasCue(Cue,BroadcastMask) || !PlayComposed(Cue,1,Frame,Car,Parts)) return false;
        TopicAt[Topic]=Frame; ++TopicUses[Topic];
        if(Cue==ECall::CastGapDown || Cue==ECall::CastGapUp) TraceFact(Frame,Cue,Car,Parts.Slot,Value);
        if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
            VoiceTrace+=FString::Printf(TEXT("voice_topic tick=%lld topic=%d corner=%d air_car=%d air_s=%.1f value=%.2f\n"),
                Frame,Topic,Corner,OnAir.Car+1,OnAir.Car>=0 && OnAir.Car<Cars ? B.Status[OnAir.Car].s : -1.,Value);
        return true;
    };
    // 1. The pair on screen closing or opening: the gap at the last line crossing against the one before it.
    if(!bNoNameOnly && OnAir.Car>=0 && OnAir.Car<Cars && OnAir.Car2>=0 && OnAir.Car2<Cars && Racing(OnAir.Car) && Racing(OnAir.Car2))
    {
        int32 Front=OnAir.Car, Back=OnAir.Car2;
        if(B.Status[Front].position>B.Status[Back].position) Swap(Front,Back);
        if(B.Status[Back].position==B.Status[Front].position+1)
        {
            const double G=GapFact(Front,Back,B.SimTick);
            double Then=-1.;
            const FLineCross& Older=LineCross[Back][1];
            if(Older.Laps)
                for(const FLineCross& C:LineCross[Front])
                    if(C.Laps==Older.Laps) { Then=C.Tick<=Older.Tick ? double(Older.Tick-C.Tick)/SimFrameHz : -1.; break; }
            if(G>0. && Then>0.)
            {
                const double Change=Then-G;
                const int32 Slot=CastGapSlot(G);
                FParts Parts; Parts.Slot=Slot; Parts.bForceCallout=true; Parts.Car2=Front;
                if(Slot!=INDEX_NONE && Change>=.3 && G<2. && Ready(TopicGapDown) && Go(ECall::CastGapDown,TopicGapDown,Back,Parts,0,G)) return true;
                if(Slot!=INDEX_NONE && Change<=-.3 && G<3. && Ready(TopicGapUp) && Go(ECall::CastGapUp,TopicGapUp,Back,Parts,0,G)) return true;
            }
        }
    }
    // 2. Remember the pass made here earlier.
    if(!bNoNameOnly && OnAir.Car>=0 && OnAir.Car<Cars && Racing(OnAir.Car) && Ready(TopicRecall))
    {
        int32 Part=0; const int32 Corner=CornerOfS(B.Status[OnAir.Car].s,Part);
        if(Corner>0 && Part==1 && PassNotes.ContainsByPredicate([&](const FPassNote& N){ return N.Car==OnAir.Car && N.Corner==Corner && Frame-N.Tick>=60*SimFrameHz; }))
        {
            FParts Parts; Parts.bForceCallout=true;
            if(Go(ECall::CastRecallPass,TopicRecall,OnAir.Car,Parts,Corner,0.)) return true;
        }
    }
    // 3. Where the passes have come, once from the third lap.
    if(!bTallySaid && LapNow>=3)
    {
        int32 Count[RaceCorners::MaxCorners+1]={};
        for(const auto& N:PassNotes) if(N.Corner>=1 && N.Corner<=RaceCorners::MaxCorners) ++Count[N.Corner];
        int32 Top=0, TopCount=0, Ties=0;
        for(int32 K=1;K<=RaceCorners::MaxCorners;++K)
        { if(Count[K]>TopCount) { Top=K; TopCount=Count[K]; Ties=1; } else if(Count[K]==TopCount && TopCount>0) ++Ties; }
        if(Top>0 && TopCount>=2 && Ties==1)
        {
            FParts Parts; Parts.Slot=CastFirstTurnIn+Top-1; Parts.bNoCallout=true;
            if(Go(ECall::CastPassTally,TopicTally,INDEX_NONE,Parts,Top,TopCount)) { bTallySaid=true; return true; }
        }
    }
    // 4. The corner the main car is in, by kind of corner.
    if(OnAir.Car>=0 && OnAir.Car<Cars && Racing(OnAir.Car))
    {
        const double S=B.Status[OnAir.Car].s;
        int32 Part=0; const int32 Corner=CornerOfS(S,Part);
        int32 Kind=-1;
        if(Corner>0) Kind=Corner<=Corners.Num() ? int32(Corners[Corner-1].Kind==RaceCorners::EKind::Hairpin ? 0 : Corners[Corner-1].Kind==RaceCorners::EKind::Esses ? 1 :
            Corners[Corner-1].Kind==RaceCorners::EKind::Fast ? 2 : 3) : -1;
        else if(S>Corners.Last().S1+RaceCorners::ExitM) Kind=4;
        if(Kind>=0 && Frame-CornerKindAt[Kind]>=(CornerUses[Kind]>=4 ? 240 : 90)*SimFrameHz)
        {
            static const ECall Cues[5]={ECall::CastCornerHairpin,ECall::CastCornerEsses,ECall::CastCornerFast,ECall::CastCornerMedium,ECall::CastCornerStraight};
            FParts Parts; Parts.bNoCallout=true;
            if(Go(Cues[Kind],TopicCorner,INDEX_NONE,Parts,Corner,Kind)) { CornerKindAt[Kind]=Frame; ++CornerUses[Kind]; CornerKindSaid|=1u<<Kind; return true; }
        }
    }
    // 5. General talk, rotating; nothing about a particular car or the present state.
    static const ECall Talk[3]={ECall::CastTalkCraft,ECall::CastTalkTyres,ECall::CastTalkTrack};
    for(int32 K=0;K<3;++K)
    {
        const int32 T=TopicCraft+(K+int32(TopicUses[TopicCraft]+TopicUses[TopicTyres]+TopicUses[TopicTrack]))%3;
        if(T==TopicTrack && !bAoyama()) continue;
        if(!Ready(T)) continue;
        FParts Parts; Parts.bNoCallout=true;
        if(Go(Talk[T-TopicCraft],T,INDEX_NONE,Parts,0,0.)) return true;
    }
    return false;
}

// ---- Commentary variety (docs/commentary/design-contract.md) ------------------------------------------------------

void FRaceAudio::LoadHeardMemory()
{
    // Stage 1 C: the lines heard in earlier races. One hex digit per cue and wording, under a key that names the cue
    // count, so a bank with other cues starts afresh instead of reading the wrong rows.
    HeardBefore.Reset(); HeardThisRace.Reset(); bHeardSaved=false;
    if(!bHeardMemory || !GConfig) return;
    if(FParse::Param(FCommandLine::Get(),TEXT("SimAppResetHeardMemory")))
    {
        GConfig->RemoveKey(TEXT("RaceSpectator.SpeechHeard"),*FString::Printf(TEXT("Heard%d"),CallCount),GGameUserSettingsIni);
        return;
    }
    FString Text;
    if(GConfig->GetString(TEXT("RaceSpectator.SpeechHeard"),*FString::Printf(TEXT("Heard%d"),CallCount),Text,GGameUserSettingsIni))
        HeardBefore.Decode(TCHAR_TO_ANSI(*Text),CallCount);
}

void FRaceAudio::SaveHeardMemory()
{
    // Once per race, after the flag. Older races count half as much each time a new race is saved.
    if(bHeardSaved || !bHeardMemory || !GConfig) return;
    bHeardSaved=true;
    RaceCommentary::FHeardMemory Out=HeardBefore;
    Out.Age();
    for(int32 C=0;C<CallCount && C<RaceCommentary::FHeardMemory::MaxCues;++C)
        for(int32 W=0;W<RaceCommentary::FHeardMemory::Wordings;++W)
            for(int32 K=0;K<HeardThisRace.Get(C,W);++K) Out.Add(C,W);
    const std::string Text=Out.Encode(CallCount);
    GConfig->SetString(TEXT("RaceSpectator.SpeechHeard"),*FString::Printf(TEXT("Heard%d"),CallCount),ANSI_TO_TCHAR(Text.c_str()),GGameUserSettingsIni);
    GConfig->Flush(false,GGameUserSettingsIni);
    if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
    {
        int32 Lines=0;
        for(int32 C=0;C<CallCount && C<RaceCommentary::FHeardMemory::MaxCues;++C)
            for(int32 W=0;W<RaceCommentary::FHeardMemory::Wordings;++W) Lines+=HeardThisRace.Get(C,W);
        VoiceTrace+=FString::Printf(TEXT("voice_heard_saved lines=%d\n"),Lines);
    }
}

void FRaceAudio::SetSeries(const RaceSeries::FStore* Before,const RaceSeries::FRace* Now,bool bTopTen)
{
    SeriesBefore=Before; SeriesNow=Now; bSeriesTopTen=bTopTen;
    if(!Before || bSeriesTraced || (VoiceReportPath.IsEmpty() && CapturePath.IsEmpty())) return;
    bSeriesTraced=true;
    VoiceTrace+=FString::Printf(TEXT("voice_series_state races=%d length=%d\n"),Before->Races,RaceSeries::Length);
    for(int32 I=0;I<Before->Races;++I)
        for(int32 C=0;C<MaxCars;++C)
            VoiceTrace+=FString::Printf(TEXT("voice_series_past race=%d car=%d position=%d dnf=%d\n"),I+1,C+1,Before->Race[I].Position[C],Before->Race[I].bDnf[C] ? 1 : 0);
    for(int32 A=0;A<MaxCars;++A)
        for(int32 B=A+1;B<MaxCars;++B)
            if(Before->Contacts[A][B] || Before->Passes[A][B] || Before->Passes[B][A])
                VoiceTrace+=FString::Printf(TEXT("voice_series_pair a=%d b=%d passes_ab=%d passes_ba=%d contacts=%d\n"),
                    A+1,B+1,Before->Passes[A][B],Before->Passes[B][A],Before->Contacts[A][B]);
}

int32 FRaceAudio::SeriesLeaderWith(const RaceSeries::FStore& Before,const RaceSeries::FRace& Now)
{
    const TUniquePtr<RaceSeries::FStore> After=MakeUnique<RaceSeries::FStore>(Before);
    After->AddRace(Now);
    return After->Leader();
}

RaceSeries::FRace FRaceAudio::SeriesOrder(const FSimFrame& B)
{
    RaceSeries::FRace Out;
    for(int32 C=0;C<FMath::Min(int32(B.CarCount),MaxCars);++C)
    { Out.Position[C]=int32(B.Status[C].position); Out.bDnf[C]=B.Status[C].dnf_reason!=SIM_DNF_NONE; }
    return Out;
}

void FRaceAudio::TrackSeries(int64 Frame,const FSimFrame& B)
{
    // Twice a second: who would lead the standings if the race ended in the order of this frame, and since when.
    if(!bSeriesTalk || !SeriesBefore || SeriesBefore->Races==0 || Frame%(SimFrameHz/2)!=0) return;
    const int32 Now=SeriesLeaderWith(*SeriesBefore,SeriesOrder(B));
    if(Now!=SeriesLeads || SeriesSeen<0 || Frame-SeriesSeen>SimFrameHz || Frame<SeriesSeen) { SeriesLeads=Now; SeriesLeadsSince=Frame; }
    SeriesSeen=Frame;
}

void FRaceAudio::TraceSeries(int64 Frame,ECall Cue,int32 Car,int32 Car2,const RaceSeries::FRace* Order)
{
    if(VoiceReportPath.IsEmpty() && CapturePath.IsEmpty()) return;
    VoiceTrace+=FString::Printf(TEXT("voice_series tick=%lld cue=%d car=%d car2=%d\n"),Frame,int32(Cue),Car+1,Car2+1);
    if(Order)
        for(int32 C=0;C<MaxCars;++C)
            VoiceTrace+=FString::Printf(TEXT("voice_series_order tick=%lld car=%d position=%d dnf=%d\n"),Frame,C+1,Order->Position[C],Order->bDnf[C] ? 1 : 0);
}

void FRaceAudio::JudgePrediction(int64 Frame,const FSimFrame& B)
{
    // Stage 2 J: settle the analyst's open prediction from the recording, then offer the line that says so for 20 s.
    if(PredictionSaid!=0 && Frame>PredictionSaidUntil) PredictionSaid=0;
    if(!Prediction.bOpen) return;
    const int32 Cars=FMath::Min(int32(B.CarCount),MaxCars);
    const int32 C=Prediction.Chaser, F=Prediction.Front;
    if(C<0 || C>=Cars || F<0 || F>=Cars) { Prediction.Reset(); return; }
    const auto& X=B.Status[C]; const auto& Y=B.Status[F];
    const bool bRunning=X.run_state==SIM_RUN_RUNNING && Y.run_state==SIM_RUN_RUNNING && X.pit_phase==SIM_PIT_RACING && Y.pit_phase==SIM_PIT_RACING;
    if(!bRunning) { Prediction.Reset(); return; }   // a stop or a retirement ends it unsaid: neither right nor wrong
    const int32 Result=Prediction.Judge(Frame,int32(X.position),int32(Y.position));
    if(Result==0) return;
    // "Wrong" only when the two are still next to each other in the same order; otherwise nothing is said.
    const bool bStillThere=Result<0 && Y.position+1==X.position;
    if(Result>0 || bStillThere) { PredictionSaid=Result; PredictionSaidUntil=Frame+20*SimFrameHz; }
    if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
        VoiceTrace+=FString::Printf(TEXT("voice_predict tick=%lld chaser=%d front=%d made=%lld due=%lld result=%d chaser_pos=%u front_pos=%u\n"),
            Frame,C+1,F+1,Prediction.Made,Prediction.Due,Result,X.position,Y.position);
    Prediction.Reset();
}

bool FRaceAudio::DispatchScored(int64 Frame,const FSimFrame& B,int32 Lead,int32 Second,uint32 LapNow,uint32 RaceLaps,bool bWet,bool bNoNameOnly)
{
    // Stage 1 A: every topic that may be said now is a candidate with a score (how much the story matters, how new the
    // fact is, the race phase, how long since that kind of topic was heard). The pick is drawn by weight from a hash
    // of the frame and seed, so it is not always the top one, and nothing is said when no candidate reaches the bar.
    using namespace RaceCommentary;
    const int32 Cars=FMath::Min(int32(B.CarCount),MaxCars);
    const auto Racing=[&B](int32 C){ return B.Status[C].run_state==SIM_RUN_RUNNING && B.Status[C].pit_phase==SIM_PIT_RACING; };
    const int64 SinceGreen=int64(B.SimTick-B.GreenTick);
    const int32 ToGo=int32(RaceLaps)-int32(LapNow)+1;
    const bool bClosing=RacePhase==EPhase::Closing, bEarly=RacePhase==EPhase::Early;
    // A breath after the last line whose length depends on when that line ended: 2.5-6.5 s (2.0-4.0 s late on).
    const uint64 BreathHash=SpeechHash(ClipEndedAt,991,VoiceSeed);
    const double BreathS=bClosing ? 2.+double(BreathHash%41)*.05 : 2.5+double(BreathHash%41)*.1;
    if(Frame-ClipEndedAt<int64(BreathS*SimFrameHz)) return false;

    // The pair on screen, when they are next to each other in the order.
    int32 Front=INDEX_NONE, Back=INDEX_NONE;
    double G=-1., Then=-1.;
    if(OnAir.Car>=0 && OnAir.Car<Cars && OnAir.Car2>=0 && OnAir.Car2<Cars && Racing(OnAir.Car) && Racing(OnAir.Car2))
    {
        Front=OnAir.Car; Back=OnAir.Car2;
        if(B.Status[Front].position>B.Status[Back].position) Swap(Front,Back);
        if(B.Status[Back].position==B.Status[Front].position+1)
        {
            G=GapFact(Front,Back,B.SimTick);
            const FLineCross& Older=LineCross[Back][1];
            if(Older.Laps)
                for(const FLineCross& X:LineCross[Front])
                    if(X.Laps==Older.Laps) { Then=X.Tick<=Older.Tick ? double(Older.Tick-X.Tick)/SimFrameHz : -1.; break; }
        }
        else Front=Back=INDEX_NONE;
    }
    const bool bPair=Front!=INDEX_NONE && G>0.;

    // Stage 1 D: the two cars on screen a few tenths apart into a braking zone: let the cars and the crowd carry it.
    if(Front!=INDEX_NONE && Geometry && Geometry->Length>0.)
    {
        double D=B.Status[Front].s-B.Status[Back].s;
        if(D<0.) D+=Geometry->Length;
        const double Seconds=D/FMath::Max(1.,double(B.Status[Back].speed_mps));
        int32 Part=0, PartAhead=0;
        CornerOfS(B.Status[Back].s,Part);
        CornerOfS(FMath::Fmod(B.Status[Back].s+100.,Geometry->Length),PartAhead);
        if(Seconds<.35 && (Part==1 || PartAhead==1)) { ++HushFrames; return false; }
    }

    const uint32 PairGapKey=bPair ? FactKey(EFact::PairGap,Front,Back) : 0u, PairTalkKey=Front!=INDEX_NONE ? FactKey(EFact::PairTalk,Front,Back) : 0u;
    const auto Nov=[&](uint32 Key,double Value,double MinChange,int32 RefreshS,bool bBands)
    { return bFactMemory ? Facts.Novelty(Key,Value,Frame,MinChange,int64(RefreshS)*SimFrameHz,bBands) : 1.; };
    // The same two cars are not talked about again within 60 s, whichever line it would be (a hard rule, not a weight).
    const double PairRest=Front!=INDEX_NONE && bFactMemory && Facts.LastAt(PairTalkKey)>=0 && Frame-Facts.LastAt(PairTalkKey)<60*SimFrameHz ? 0. : 1.;
    ECall SaidCue=ECall::Count;   // the last line of a pair that went out, for the trace of its intensity
    const auto NotePair=[&](double Gap)
    {
        if(!bPair) return;
        Facts.Note(PairTalkKey,0.,Frame);
        NoteIntensity(Frame,Front,Back,false,SaidCue);
        if(Gap>0.) Facts.Note(PairGapKey,Gap,Frame);
    };
    // The longer the quiet, the lower the bar: after 20 s even a general word may come.
    const double QuietBonus=FMath::Clamp(double(Frame-ClipEndedAt)/(20.*SimFrameHz),0.,1.)*.35;
    constexpr double Threshold=.45;
    // From 14 s of quiet, whatever may still be said gets there by 22 s, even a kind of topic heard not long ago.
    const double LongQuiet=FMath::Clamp((double(Frame-ClipEndedAt)/SimFrameHz-14.)/8.,0.,1.)*Threshold;
    const auto PhaseMul=[&](int32 Id)->double
    {
        switch(Id)
        {
        case CandWho: return bEarly ? .7 : bClosing ? .4 : 1.2;
        case CandStoryPayoff: case CandProject: case CandLapsToGo: case CandAskLate: return bClosing ? 1.3 : 1.;
        case CandGapChasing: case CandGapTrend: case CandPredict: case CandBattle: return bClosing ? 1.2 : 1.;
        case CandTalk: case CandAside: case CandCorner: case CandQuiet: return bClosing ? .4 : 1.;
        default: return 1.;
        }
    };
    FCandidate Cands[CandCount];
    int32 N=0;
    const auto Offer=[&](int32 Id,double Base,double Novelty,int32 RestS)
    {
        if(Base<=0. || Novelty<=0.) return;
        const double Rest=Rested(Frame,CandidateAt[Id],int64(RestS)*SimFrameHz);
        Cands[N++]={Id,(Base*PhaseMul(Id)*Novelty+QuietBonus)*Rest+LongQuiet};
    };
    const auto Ready=[&](int32 T){ const bool bAll=TopicUses[T]>=(T>=TopicCraft ? 7 : 3); return Frame-TopicAt[T]>=(bAll ? 300 : 90)*SimFrameHz; };
    // The fills that a waiting pass cannot cut short wait for it; only the yieldable topics speak while it is held.
    const bool bLegacyOk=SinceGreen>=30*SimFrameHz && !bNoNameOnly;

    // Pair topics.
    int32 TrendTopic=TopicNone;
    if(bPair && Then>0.)
    {
        const double Change=Then-G;
        if(Change>=.3 && G<2. && Ready(TopicGapDown)) TrendTopic=TopicGapDown;
        else if(Change<=-.3 && G<3. && Ready(TopicGapUp)) TrendTopic=TopicGapUp;
    }
    const int32 CatchLaps=bPair && Then>0. ? LapsToCatch(G,Then,ToGo) : -1;
    if(!bNoNameOnly && bPair && bLegacyOk)
    {
        if(G<1. && AskBattleCount<3 && Frame-LastAskBattleAt>=90*SimFrameHz) Offer(CandAskBattle,.9,PairRest,90);
        if(CastGapSlot(G)!=INDEX_NONE) Offer(CandGapChasing,.7,Nov(PairGapKey,G,.3,180,true)*PairRest,30);
        if(bPredictions && CatchLaps>0) Offer(CandProject,.9,Nov(PairGapKey,G,.3,180,true)*PairRest,120);
        if(bPredictions && !bEarly && G<.6 && !Prediction.bOpen && PredictionCount<2) Offer(CandPredict,.8,PairRest,120);
    }
    // The battle the director is showing, in words without a number. It used to have a timer of its own. It follows six
    // seconds of quiet, when the general topics can reach the bar too, so it is one of several and not the only one.
    if(!bNoNameOnly && Frame-ClipEndedAt>=6*SimFrameHz && Frame-LastOnAirBattleAt>=25*SimFrameHz && Front!=INDEX_NONE && (OnAir.Story.StartsWith(TEXT("battle:")) || OnAir.Story.StartsWith(TEXT("pack:"))) &&
        B.Status[Front].laps==B.Status[Back].laps && Geometry && Geometry->Length>0. && Settled(Frame,Front) && Settled(Frame,Back))
    {
        double D=B.Status[Front].s-B.Status[Back].s;
        if(D<0.) D+=Geometry->Length;
        if(D/FMath::Max(1.,double(B.Status[Back].speed_mps))<=1.5) Offer(CandBattle,.75,PairRest,90);
    }
    if(!bNoNameOnly && bPair && TrendTopic!=TopicNone && CastGapSlot(G)!=INDEX_NONE) Offer(CandGapTrend,.85,PairRest,45);
    if(bPredictions && !bNoNameOnly && PredictionSaid!=0 && Frame<=PredictionSaidUntil)
    {
        const bool bRight=PredictionSaid>0;
        // Said about the pair on screen: the cars must still be there for the viewer to follow it.
        if(OnAir.Car!=INDEX_NONE) Offer(CandPredictSaid,bRight ? 1.5 : .9,1.,0);
    }
    // The lead, laps to go, the fastest lap, the biggest mover and its payoff.
    if(!bNoNameOnly && bLegacyOk && !bAskLateSaid && ToGo>=1 && ToGo<=2 && Second!=INDEX_NONE && OnAir.Shows(Lead) && Racing(Lead) && Racing(Second) &&
        GapFact(Lead,Second,B.SimTick)>=2.) Offer(CandAskLate,1.3,1.,0);
    double LeadGap=-1.;
    if(Second!=INDEX_NONE && Racing(Lead) && Racing(Second)) LeadGap=GapFact(Lead,Second,B.SimTick);
    if(!bNoNameOnly && bLegacyOk && LeadGap>0. && OnAir.Shows(Lead) && Frame-LastLeadingByAt>=90*SimFrameHz && CastGapSlot(LeadGap)!=INDEX_NONE)
        Offer(CandLeadingBy,.7,Nov(FactKey(EFact::LeadGap,Lead),LeadGap,.5,240,true),90);
    if(bLegacyOk && CastLapsSlot(ToGo)!=INDEX_NONE && LapsSaid!=ToGo && Geometry && B.Status[Lead].s<Geometry->Length*.4)
        Offer(CandLapsToGo,1.,1.,0);
    if(!bNoNameOnly && bLegacyOk && FastestCar>=0 && FastestCar<Cars && OnAir.Shows(FastestCar) && Racing(FastestCar) &&
        Frame-LastRecapAt>=120*SimFrameHz && Frame-LastKind[int32(ECall::CastFastestLap)]>=60*SimFrameHz) Offer(CandRecap,.5,1.,120);
    int32 Mover=INDEX_NONE;
    if(!bBigMoverSaid && SinceGreen>=90*SimFrameHz)
    {
        int32 Gain=2;
        for(int32 C=0;C<Cars;++C)
        {
            const int32 Gn=int32(GridPos[C])-int32(B.Status[C].position);
            if(B.Status[C].run_state==SIM_RUN_RUNNING && B.Status[C].position>0 && Gn>Gain) { Mover=C; Gain=Gn; }
        }
        if(Mover!=INDEX_NONE && !(Racing(Mover) && OnAir.Shows(Mover))) Mover=INDEX_NONE;
    }
    if(!bNoNameOnly && Mover!=INDEX_NONE) Offer(CandBigMover,1.,1.,0);
    int32 Payoff=INDEX_NONE;
    if(bStorylines && !bNoNameOnly)
        for(int32 C=0;C<Cars && Payoff==INDEX_NONE;++C)
        {
            const int32 Pos=int32(B.Status[C].position);
            if(StoryLedger.CanPay(C,Frame,Pos,120*SimFrameHz) && (Pos<=3 || Pos<=StoryLedger.SetupPosition[C]-2) && Racing(C) && OnAir.Shows(C) &&
                CastPositionSlot(uint32(Pos))!=INDEX_NONE) Payoff=C;
        }
    if(Payoff!=INDEX_NONE) Offer(CandStoryPayoff,1.3,1.,0);
    // Strategy (stage 2 H): a car on screen that has not stopped yet, once others have, in the formats with a stop.
    int32 Unstopped=INDEX_NONE;
    if(!bNoNameOnly && bLegacyOk && RaceLaps>=8 && LapNow>=3 && OnAir.Car>=0 && OnAir.Car<Cars && Racing(OnAir.Car) &&
        B.Status[OnAir.Car].stops==0 && B.Status[OnAir.Car].position<=10 && Facts.LastAt(FactKey(EFact::StillToStop,OnAir.Car))<0)
    {
        bool bOthers=false;
        for(int32 C=0;C<Cars;++C) bOthers|=B.Status[C].stops>0;
        if(bOthers) Unstopped=OnAir.Car;
    }
    if(Unstopped!=INDEX_NONE) Offer(CandStillToStop,.6,1.,60);
    // Where one of the two cars on screen gains on the other, two laps running (design-contract-2.md 2), four times a
    // race at most. These and the strategy lines are offered only when the bank has them, so an older bank draws the
    // same topics as before.
    FCompareFact Compare[3];
    if(bCornerCompare && !bNoNameOnly && bPair && bLegacyOk && CompareCount<4 && PairRest>0.)
    {
        if(HasCue(ECall::CastCornerGain,BroadcastMask) && HasCue(ECall::CastCornerLose,BroadcastMask)) Compare[0]=FindCompare(1,Front,Back,Frame);
        if(HasCue(ECall::CastStraightBehind,BroadcastMask) && HasCue(ECall::CastStraightAhead,BroadcastMask)) Compare[1]=FindCompare(2,Front,Back,Frame);
        if(HasCue(ECall::CastBrakeLater,BroadcastMask)) Compare[2]=FindCompare(3,Front,Back,Frame);
        for(int32 K=0;K<3;++K) if(Compare[K].bValid) Offer(CandCompareCorner+K,.8,PairRest,120);
    }
    // Strategy (design-contract-2.md 3), in the formats with a stop: the fresher tyres of the pair on screen, and a
    // change of pace of the car on screen unless its radio call is on the way.
    const bool bStrategy=bStrategyTalk && !bNoNameOnly && bLegacyOk && RaceLaps>=8;
    int32 Fresher=INDEX_NONE;
    if(bStrategy && Front!=INDEX_NONE && Facts.LastAt(FactKey(EFact::FresherTyres,Front,Back))<0 && HasCue(ECall::CastFresherTyres,BroadcastMask))
    {
        const int32 Diff=int32(B.Status[Front].stint_laps)-int32(B.Status[Back].stint_laps);
        if(FMath::Abs(Diff)>=3) Fresher=Diff>0 ? Back : Front;
    }
    if(Fresher!=INDEX_NONE) Offer(CandFresher,.6,PairRest,60);
    const ECall PaceCue=PaceNews.Mode==SIM_PACE_PUSH ? ECall::CastPacePush : ECall::CastPaceSave;
    if(PaceNews.Car!=INDEX_NONE && (PaceNews.Car>=Cars || Frame-PaceNews.Frame>20*SimFrameHz || B.Status[PaceNews.Car].pace_mode!=PaceNews.Mode)) PaceNews={};
    if(bStrategy && PaceNews.Car!=INDEX_NONE && PaceNews.Car==OnAir.Car && Racing(PaceNews.Car) && PendingRadio.Car!=PaceNews.Car && HasCue(PaceCue,BroadcastMask))
        Offer(CandPace,.65,1.,60);
    // The series: the pair on screen has met in an earlier race; the car on screen would lead the standings as they run.
    const bool bSeries=bSeriesTalk && SeriesBefore && SeriesBefore->Races>0 && !bNoNameOnly && bLegacyOk;
    ECall SeriesPair=ECall::Count;
    // No gap is said, so the two only have to be together now; the measured gap is known for a third of a lap at a time.
    bool bTogether=bPair && G<=1.5;
    if(!bTogether && bSeries && Front!=INDEX_NONE && Geometry && Geometry->Length>0. && B.Status[Front].laps==B.Status[Back].laps)
    {
        double D=B.Status[Front].s-B.Status[Back].s;
        if(D<0.) D+=Geometry->Length;
        bTogether=D/FMath::Max(1.,double(B.Status[Back].speed_mps))<=1.5;
    }
    // Only in a shot that holds both cars: after a pass the camera stays with one of them.
    bTogether=bTogether && (OnAir.Story.StartsWith(TEXT("battle:")) || OnAir.Story.StartsWith(TEXT("pack:")));
    if(bSeries && bTogether && SeriesPairs<2 && Facts.LastAt(FactKey(EFact::SeriesRivals,Front,Back))<0)
        SeriesPair=SeriesBefore->Contacts[Front][Back]>0 ? ECall::CastSeriesRivals :
            SeriesBefore->Passes[Front][Back]>0 && SeriesBefore->Passes[Back][Front]>0 ? ECall::CastSeriesTraded : ECall::Count;
    if(SeriesPair!=ECall::Count && HasCue(SeriesPair,BroadcastMask)) Offer(CandSeriesPair,1.1,PairRest,90);
    if(bSeries && !bSeriesLeadSaid && LapNow*2>RaceLaps && SeriesLeads!=INDEX_NONE && SeriesLeads!=SeriesBefore->Leader() && SeriesLeads==OnAir.Car &&
        Frame-SeriesLeadsSince>=10*SimFrameHz && Racing(SeriesLeads) && HasCue(ECall::CastSeriesProvisional,BroadcastMask))
        Offer(CandSeriesLead,1.3,1.,0);
    // Who the drivers are, the tyres, a general word.
    if(!bNoNameOnly && SinceGreen>=60*SimFrameHz) Offer(CandWho,.6,1.,45);
    if(bLegacyOk && !bAskTyresSaid && !bWet && LapNow>=3) Offer(CandAskTyres,.6,1.,0);
    if(bLegacyOk && QuietFills<2) Offer(CandQuiet,.25,1.,120);
    // Topic fills of docs/commentary-phase456.md section 3, now drawn with the rest.
    int32 RecallCorner=0;
    if(!bNoNameOnly && Corners.Num() && OnAir.Car>=0 && OnAir.Car<Cars && Racing(OnAir.Car) && Ready(TopicRecall))
    {
        int32 Part=0; const int32 Corner=CornerOfS(B.Status[OnAir.Car].s,Part);
        if(Corner>0 && Part==1 && PassNotes.ContainsByPredicate([&](const FPassNote& P){ return P.Car==OnAir.Car && P.Corner==Corner && Frame-P.Tick>=60*SimFrameHz; }))
            RecallCorner=Corner;
    }
    if(RecallCorner) Offer(CandRecall,.6,1.,90);
    int32 TallyTop=0, TallyCount=0;
    if(!bTallySaid && LapNow>=3 && Corners.Num())
    {
        int32 Count[RaceCorners::MaxCorners+1]={};
        for(const auto& P:PassNotes) if(P.Corner>=1 && P.Corner<=RaceCorners::MaxCorners) ++Count[P.Corner];
        int32 Ties=0;
        for(int32 K=1;K<=RaceCorners::MaxCorners;++K)
        { if(Count[K]>TallyCount) { TallyTop=K; TallyCount=Count[K]; Ties=1; } else if(Count[K]==TallyCount && TallyCount>0) ++Ties; }
        if(!(TallyTop>0 && TallyCount>=2 && Ties==1)) TallyTop=0;
    }
    if(TallyTop) Offer(CandTally,.7,1.,0);
    int32 CornerKind=-1, CornerId=0;
    if(Corners.Num() && OnAir.Car>=0 && OnAir.Car<Cars && Racing(OnAir.Car))
    {
        const double S=B.Status[OnAir.Car].s;
        int32 Part=0; CornerId=CornerOfS(S,Part);
        if(CornerId>0 && CornerId<=Corners.Num())
        {
            const auto Kind=Corners[CornerId-1].Kind;
            CornerKind=Kind==RaceCorners::EKind::Hairpin ? 0 : Kind==RaceCorners::EKind::Esses ? 1 : Kind==RaceCorners::EKind::Fast ? 2 : 3;
        }
        else if(CornerId<=0 && S>Corners.Last().S1+RaceCorners::ExitM) CornerKind=4;
        if(CornerKind>=0 && Frame-CornerKindAt[CornerKind]<(CornerUses[CornerKind]>=4 ? 240 : 90)*SimFrameHz) CornerKind=-1;
    }
    if(CornerKind>=0 && Ready(TopicCorner)) Offer(CandCorner,.45,1.,60);
    // General talk: the kind heard least so far, ties broken by the hash (never a fixed rotation).
    int32 TalkTopic=TopicNone;
    {
        const uint64 H=SpeechHash(Frame,557,VoiceSeed);
        int32 Best=1000;
        for(int32 K=0;K<3;++K)
        {
            const int32 T=TopicCraft+int32((uint64(K)+H)%3);
            if((T==TopicTrack && !bAoyama()) || !Ready(T)) continue;
            if(TopicUses[T]<Best) { Best=TopicUses[T]; TalkTopic=T; }
        }
    }
    if(TalkTopic!=TopicNone) Offer(CandTalk,.36,1.,90);
    if(bAsides && AsideCount<3 && !bClosing && Frame-LastIncidentAt>=60*SimFrameHz && Frame-LastPassClassAt>=20*SimFrameHz &&
        Frame-LastKind[int32(ECall::CastContact)]>=60*SimFrameHz && Frame-LastKind[int32(ECall::CastYellow)]>=60*SimFrameHz)
        Offer(CandAside,.3,1.,150);

    // Draw. A refused call (no clip in an older bank, a car off screen) takes that candidate out and draws again.
    const auto Topic=[&](ECall Cue,int32 T,int32 Car,FParts Parts,int32 Corner,double Value)->bool
    {
        Parts.bYield=true; Parts.Topic=T;
        if(!HasCue(Cue,BroadcastMask) || !PlayComposed(Cue,1,Frame,Car,Parts)) return false;
        TopicAt[T]=Frame; ++TopicUses[T];
        if(Cue==ECall::CastGapDown || Cue==ECall::CastGapUp || Cue==ECall::CastGapDownHot) TraceFact(Frame,Cue,Car,Parts.Slot,Value);
        if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
            VoiceTrace+=FString::Printf(TEXT("voice_topic tick=%lld topic=%d corner=%d air_car=%d air_s=%.1f value=%.2f\n"),
                Frame,T,Corner,OnAir.Car+1,OnAir.Car>=0 && OnAir.Car<Cars ? B.Status[OnAir.Car].s : -1.,Value);
        return true;
    };
    const auto Say=[&](ECall Cue,int32 Car,int32 Slot,double Value,int32 Car2=INDEX_NONE,ECall Follow=ECall::Count)
    {
        FParts Parts; Parts.Slot=Slot; Parts.bForceCallout=true; Parts.Car2=Car2; Parts.Follow=Follow;
        Parts.bNameInTurn=Car2!=INDEX_NONE;   // the pair on screen: no name right after a line that opened with one
        if(!PlayComposed(Cue,1,Frame,Car,Parts)) return false;
        LastFillAt=Frame;
        if(Slot!=INDEX_NONE) TraceFact(Frame,Cue,Car,Slot,Value);
        return true;
    };
    // The analyst's answer to a gap, by which way it moved since it was last said (stage 2 F).
    const auto TrendFollow=[&](uint32 Key,double Value)->ECall
    {
        if(!bFactMemory || Facts.LastAt(Key)<0 || (SpeechHash(Frame,613,VoiceSeed)&1)) return ECall::Count;
        const int32 T=Facts.Trend(Key,Value,.3);
        const ECall F=T<0 ? ECall::CastGapTrendCloser : T>0 ? ECall::CastGapTrendWider : ECall::CastGapTrendSteady;
        return HasCue(F,BroadcastMask) ? F : ECall::Count;
    };
    const auto Try=[&](int32 Id)->bool
    {
        switch(Id)
        {
        case CandAskBattle:
            if(!Say(ECall::CastAskBattle,Back,INDEX_NONE,G,Front)) return false;
            ++AskBattleCount; LastAskBattleAt=Frame; NotePair(G); return true;
        case CandGapChasing:
        {
            const ECall F=TrendFollow(PairGapKey,G);
            if(!Say(ECall::CastGapChasing,Back,CastGapSlot(G),G,Front,F)) return false;
            NotePair(G); return true;
        }
        case CandBattle:
        {
            FParts Parts; Parts.bForceCallout=true; Parts.bNameInTurn=true; Parts.Car2=Front;
            const ECall Cue=ByIntensity(ECall::CastBattleCalm,ECall::CastOnAirBattle,ECall::CastBattleHot,Frame,Front,Back);
            if(!PlayComposed(Cue,1,Frame,Back,Parts)) return false;
            NoteIntensity(Frame,Front,Back,false,Cue);
            LastFillAt=LastOnAirBattleAt=Frame; Facts.Note(FactKey(EFact::PairTalk,Front,Back),0.,Frame);
            if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
            {
                double D=B.Status[Front].s-B.Status[Back].s;
                if(D<0. && Geometry) D+=Geometry->Length;
                VoiceTrace+=FString::Printf(TEXT("voice_story mode=2 tick=%lld car=%d opponent=%d beat=6 gap_m=%.2f\n"),Frame,Back+1,Front+1,D);
            }
            return true;
        }
        case CandGapTrend:
        {
            FParts Parts; Parts.Slot=CastGapSlot(G); Parts.bForceCallout=true; Parts.bNameInTurn=true; Parts.Car2=Front;
            ECall Cue=TrendTopic==TopicGapDown ? ECall::CastGapDown : ECall::CastGapUp;
            if(Cue==ECall::CastGapDown && ((bClosing && G<.6) || IntensityTier(Frame,Front,Back)==2)) Cue=HotOr(ECall::CastGapDownHot,ECall::CastGapDown,true,Frame);
            if(!Topic(Cue,TrendTopic,Back,Parts,0,G)) return false;
            SaidCue=Cue; NotePair(G); return true;
        }
        case CandProject:
        {
            FParts Parts; Parts.Slot=CastCatchLapsSlot(CatchLaps); Parts.bForceCallout=true; Parts.Car2=Front;
            if(!HasCue(ECall::CastProjectCatch,BroadcastMask) || !PlayComposed(ECall::CastProjectCatch,1,Frame,Back,Parts)) return false;
            LastFillAt=Frame; TraceFact(Frame,ECall::CastProjectCatch,Back,Parts.Slot,CatchLaps);
            if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
                VoiceTrace+=FString::Printf(TEXT("voice_project tick=%lld car=%d front=%d gap=%.3f gap_lap_ago=%.3f laps=%d to_go=%d\n"),
                    Frame,Back+1,Front+1,G,Then,CatchLaps,ToGo);
            NotePair(G); return true;
        }
        case CandPredict:
            if(!HasCue(ECall::CastPredictMove,BroadcastMask) || !PlaySpeech(ECall::CastPredictMove,1,Frame,INDEX_NONE)) return false;
            Prediction.Make(Back,Front,Frame,75*SimFrameHz); ++PredictionCount; NotePair(-1.);
            if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
                VoiceTrace+=FString::Printf(TEXT("voice_predict tick=%lld chaser=%d front=%d made=%lld due=%lld result=2 chaser_pos=%u front_pos=%u\n"),
                    Frame,Back+1,Front+1,Frame,Prediction.Due,B.Status[Back].position,B.Status[Front].position);
            return true;
        case CandPredictSaid:
        {
            const ECall Cue=PredictionSaid>0 ? ECall::CastPredictRight : ECall::CastPredictWrong;
            if(!HasCue(Cue,BroadcastMask) || !PlaySpeech(Cue,1,Frame,INDEX_NONE)) return false;
            PredictionSaid=0; return true;
        }
        case CandAskLate:
            if(!Say(ECall::CastAskLate,Lead,INDEX_NONE,0.)) return false;
            bAskLateSaid=true; return true;
        case CandLeadingBy:
        {
            const uint32 Key=FactKey(EFact::LeadGap,Lead);
            if(!Say(ECall::CastLeadingBy,Lead,CastGapSlot(LeadGap),LeadGap,INDEX_NONE,TrendFollow(Key,LeadGap))) return false;
            LastLeadingByAt=Frame; Facts.Note(Key,LeadGap,Frame); return true;
        }
        case CandLapsToGo:
        {
            FParts Parts; Parts.Slot=CastLapsSlot(ToGo); Parts.bSlotOnly=true;
            if(!PlayComposed(ECall::CastLeadingBy,1,Frame,INDEX_NONE,Parts)) return false;
            LapsSaid=ToGo; LastFillAt=Frame; TraceFact(Frame,ECall::CastLeadingBy,INDEX_NONE,Parts.Slot,ToGo); return true;
        }
        case CandRecap:
        {
            FParts Parts; Parts.bForceCallout=true;
            if(CastLapTimeSlots(FastestLap,Parts.Slot,Parts.Slot2,Parts.Slot3) && HasCue(ECall::CastRecapTime,BroadcastMask) &&
                PlayComposed(ECall::CastRecapTime,1,Frame,FastestCar,Parts))
            { LastFillAt=LastRecapAt=Frame; TraceFact(Frame,ECall::CastRecapTime,FastestCar,Parts.Slot,FastestLap); return true; }
            if(!Say(ECall::CastFastestRecap,FastestCar,INDEX_NONE,0.)) return false;
            LastRecapAt=Frame; return true;
        }
        case CandBigMover:
        {
            const uint32 Pos=B.Status[Mover].position;
            if(!Say(ECall::CastBigMover,Mover,CastPositionSlot(Pos),Pos)) return false;
            bBigMoverSaid=true;
            // Stage 2 G: the big mover is a storyline set up now and paid off if the climb goes on.
            if(bStorylines) StoryLedger.Setup(Mover,EStory::Mover,Frame,int32(Pos));
            if(bStorylines && (!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty()))
                VoiceTrace+=FString::Printf(TEXT("voice_storyline tick=%lld car=%d kind=1 step=1 position=%u grid=%d\n"),Frame,Mover+1,Pos,int32(GridPos[Mover]));
            return true;
        }
        case CandStoryPayoff:
        {
            const uint32 Pos=B.Status[Payoff].position;
            FParts Parts; Parts.Slot=CastPositionSlot(Pos); Parts.bForceCallout=true;
            if(!HasCue(ECall::CastStoryPayoff,BroadcastMask) || !PlayComposed(ECall::CastStoryPayoff,1,Frame,Payoff,Parts)) return false;
            StoryLedger.Pay(Payoff); LastFillAt=Frame; TraceFact(Frame,ECall::CastStoryPayoff,Payoff,Parts.Slot,Pos);
            if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
                VoiceTrace+=FString::Printf(TEXT("voice_storyline tick=%lld car=%d kind=1 step=2 position=%u setup_position=%d setup_tick=%lld\n"),
                    Frame,Payoff+1,Pos,StoryLedger.SetupPosition[Payoff],StoryLedger.SetupAt[Payoff]);
            return true;
        }
        case CandStillToStop:
            if(!HasCue(ECall::CastStillToStop,BroadcastMask) || !Say(ECall::CastStillToStop,Unstopped,INDEX_NONE,0.)) return false;
            Facts.Note(FactKey(EFact::StillToStop,Unstopped),0.,Frame);
            if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
                VoiceTrace+=FString::Printf(TEXT("voice_strategy tick=%lld car=%d stops=%u lap=%u\n"),Frame,Unstopped+1,B.Status[Unstopped].stops,LapNow);
            return true;
        case CandCompareCorner: case CandCompareStraight: case CandCompareBrake:
        {
            const FCompareFact& F=Compare[Id-CandCompareCorner];
            const auto& Z=Variety->Compare.Zones[F.Zone];
            const ECall Cue=F.Kind==1 ? (F.Sign<0 ? ECall::CastCornerGain : ECall::CastCornerLose) :
                F.Kind==2 ? (F.Sign>0 ? ECall::CastStraightBehind : ECall::CastStraightAhead) : ECall::CastBrakeLater;
            const bool bFrontSaid=Cue==ECall::CastStraightAhead;
            FParts Parts; Parts.bForceCallout=true; Parts.bNameInTurn=true; Parts.Car2=bFrontSaid ? Back : Front;
            if(F.Kind!=2) Parts.Slot=(Z.Part==RaceCompare::Entry ? CastFirstTurnIn : CastFirstTurnOut)+Z.Corner-1;
            if(!PlayComposed(Cue,1,Frame,bFrontSaid ? Front : Back,Parts)) return false;
            ++CompareCount; LastFillAt=Frame; NotePair(-1.);
            Facts.Note(CompareKey(Z,F.Kind,F.Sign),F.Value,Frame);
            if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
            {
                VoiceTrace+=FString::Printf(TEXT("voice_corner_compare tick=%lld kind=%d cue=%d corner=%d part=%d front=%d back=%d value=%.3f"),
                    Frame,F.Kind,int32(Cue),Z.Corner,Z.Part,Front+1,Back+1,F.Value);
                for(int32 K=0;K<2;++K)
                {
                    const auto& X=F.Laps.Front[K]; const auto& Y=F.Laps.Back[K];
                    VoiceTrace+=FString::Printf(TEXT(" fin%d=%.3f fout%d=%.3f ftop%d=%.3f fbrake%d=%.2f bin%d=%.3f bout%d=%.3f btop%d=%.3f bbrake%d=%.2f"),
                        K,X.In,K,X.Out,K,X.Top,K,X.Brake,K,Y.In,K,Y.Out,K,Y.Top,K,Y.Brake);
                }
                VoiceTrace+=TEXT("\n");
            }
            return true;
        }
        case CandFresher:
        {
            const int32 Older=Fresher==Front ? Back : Front;
            FParts Parts; Parts.bForceCallout=true; Parts.Car2=Older;
            if(!PlayComposed(ECall::CastFresherTyres,1,Frame,Fresher,Parts)) return false;
            LastFillAt=Frame; Facts.Note(FactKey(EFact::PairTalk,Front,Back),0.,Frame); Facts.Note(FactKey(EFact::FresherTyres,Front,Back),0.,Frame);
            if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
                VoiceTrace+=FString::Printf(TEXT("voice_strategy tick=%lld kind=2 cue=%d car=%d other=%d stint=%u other_stint=%u\n"),
                    Frame,int32(ECall::CastFresherTyres),Fresher+1,Older+1,B.Status[Fresher].stint_laps,B.Status[Older].stint_laps);
            return true;
        }
        case CandPace:
        {
            if(!Say(PaceCue,PaceNews.Car,INDEX_NONE,0.)) return false;
            if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
                VoiceTrace+=FString::Printf(TEXT("voice_strategy tick=%lld kind=3 cue=%d car=%d mode=%u changed=%lld now_mode=%u push=%d\n"),
                    Frame,int32(PaceCue),PaceNews.Car+1,PaceNews.Mode,PaceNews.Frame,B.Status[PaceNews.Car].pace_mode,PaceCue==ECall::CastPacePush);
            PaceNews={}; return true;
        }
        case CandWho:
            return bLastWhoBio ? (DispatchBackground(Frame,B) || DispatchBio(Frame,B,RaceLaps)) : (DispatchBio(Frame,B,RaceLaps) || DispatchBackground(Frame,B));
        case CandAskTyres:
            if(!PlaySpeech(ECall::CastAskTyres,1,Frame,INDEX_NONE)) return false;
            bAskTyresSaid=true; LastFillAt=Frame; return true;
        case CandSeriesPair:
        {
            FParts Parts; Parts.bNoCallout=true; Parts.Car2=Front;
            if(!PlayComposed(SeriesPair,1,Frame,Back,Parts)) return false;
            ++SeriesPairs; LastFillAt=Frame;
            Facts.Note(FactKey(EFact::PairTalk,Front,Back),0.,Frame); Facts.Note(FactKey(EFact::SeriesRivals,Front,Back),0.,Frame);
            TraceSeries(Frame,SeriesPair,Back,Front,nullptr);
            return true;
        }
        case CandSeriesLead:
        {
            FParts Parts; Parts.bForceCallout=true; Parts.bNameInTurn=true;
            const RaceSeries::FRace Order=SeriesOrder(B);
            if(SeriesLeaderWith(*SeriesBefore,Order)!=SeriesLeads || !PlayComposed(ECall::CastSeriesProvisional,1,Frame,SeriesLeads,Parts)) return false;
            bSeriesLeadSaid=true; LastFillAt=Frame;
            TraceSeries(Frame,ECall::CastSeriesProvisional,SeriesLeads,INDEX_NONE,&Order);
            return true;
        }
        case CandQuiet:
        {
            const ECall Quiet=bWet ? Situational(ECall::CastQuietWet) : RaceLaps>1 && LapNow*2>RaceLaps ? Situational(ECall::CastQuietLate) : ECall::CastQuiet;
            if(!PlaySpeech(Quiet,1,Frame,INDEX_NONE)) return false;
            ++QuietFills; LastFillAt=Frame; return true;
        }
        case CandRecall:
        {
            FParts Parts; Parts.bForceCallout=true;
            return Topic(ECall::CastRecallPass,TopicRecall,OnAir.Car,Parts,RecallCorner,0.);
        }
        case CandTally:
        {
            FParts Parts; Parts.Slot=CastFirstTurnIn+TallyTop-1; Parts.bNoCallout=true;
            if(!Topic(ECall::CastPassTally,TopicTally,INDEX_NONE,Parts,TallyTop,TallyCount)) return false;
            bTallySaid=true; return true;
        }
        case CandCorner:
        {
            static const ECall Cues[5]={ECall::CastCornerHairpin,ECall::CastCornerEsses,ECall::CastCornerFast,ECall::CastCornerMedium,ECall::CastCornerStraight};
            FParts Parts; Parts.bNoCallout=true;
            if(!Topic(Cues[CornerKind],TopicCorner,INDEX_NONE,Parts,CornerId,CornerKind)) return false;
            CornerKindAt[CornerKind]=Frame; ++CornerUses[CornerKind]; CornerKindSaid|=1u<<CornerKind; return true;
        }
        case CandTalk:
        {
            static const ECall Talk[3]={ECall::CastTalkCraft,ECall::CastTalkTyres,ECall::CastTalkTrack};
            FParts Parts; Parts.bNoCallout=true;
            return Topic(Talk[TalkTopic-TopicCraft],TalkTopic,INDEX_NONE,Parts,0,0.);
        }
        case CandAside:
        {
            FParts Parts; Parts.bNoCallout=true; Parts.bYield=true;
            if(!HasCue(ECall::CastAside,BroadcastMask) || !PlayComposed(ECall::CastAside,1,Frame,INDEX_NONE,Parts)) return false;
            ++AsideCount; return true;
        }
        default: return false;
        }
    };
    for(int32 Attempt=0;Attempt<4;++Attempt)
    {
        const int32 Pick=PickWeighted(Cands,N,SpeechHash(Frame,733+Attempt,VoiceSeed),Threshold);
        if(Pick<0) return false;
        const int32 Id=Cands[Pick].Id;
        const double Score=Cands[Pick].Score;
        TGuardValue<bool> Fresh(bFreshOnly,true);
        if(Try(Id))
        {
            CandidateAt[Id]=Frame; LastScoredAt=Frame;
            if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
            {
                double Best=0.; int32 Over=0;
                for(int32 I=0;I<N;++I) { Best=FMath::Max(Best,Cands[I].Score); Over+=Cands[I].Score>=Threshold; }
                VoiceTrace+=FString::Printf(TEXT("voice_topic_score tick=%lld picked=%d score=%.3f best=%.3f offered=%d over=%d quiet_bonus=%.3f no_name=%d\n"),
                    Frame,Id,Score,Best,N,Over,QuietBonus,bNoNameOnly);
            }
            return true;
        }
        Cands[Pick].Score=0.;
    }
    return false;
}

void FRaceAudio::TakeRadioInserts(int64 Frame,const FSimFrame& A,const FSimFrame& B,uint32 BestMask,uint32 RaceLaps)
{
    // Common gaps item 4: team radio of the car on screen, heard in the broadcast when it matters to that car:
    // a change to push or save, two laps to go and the last lap at the line, and a personal best lap.
    const int32 Cars=FMath::Min3(int32(A.CarCount),int32(B.CarCount),MaxCars);
    const uint32 Grid=FFieldFinish::GridLineCrossings;
    const int64 SinceGreen=int64(B.SimTick-B.GreenTick);
    uint32 LeadLaps=0;
    for(int32 C=0;C<Cars;++C) LeadLaps=FMath::Max(LeadLaps,uint32(B.Status[C].laps));
    for(int32 C=0;C<Cars;++C)
    {
        const auto& S=B.Status[C];
        const uint32 Pace=S.pace_mode+1;
        const bool bPaceChanged=InsertPace[C]!=0 && InsertPace[C]!=Pace;
        InsertPace[C]=Pace;
        // Stage 2 L: the team's call to come in, on air for the car on screen, with the pit reporter's word after it.
        if(bRadioStrategy && C==OnAir.Car && S.run_state==SIM_RUN_RUNNING && SinceGreen>=20*SimFrameHz &&
            A.Status[C].pit_phase==SIM_PIT_RACING && S.pit_phase==SIM_PIT_BOXING && HasCue(ECall::CastRadioBox,BroadcastMask))
        { PendingRadio={ECall::Box,ECall::CastRadioBox,C,Frame}; continue; }
        if(C!=OnAir.Car || S.run_state!=SIM_RUN_RUNNING || S.pit_phase!=SIM_PIT_RACING || SinceGreen<20*SimFrameHz) continue;
        if(bPaceChanged && (S.pace_mode==SIM_PACE_PUSH || S.pace_mode==SIM_PACE_SAVE)) PaceNews={C,S.pace_mode,Frame};
        const auto Hold=[&](ECall Radio,ECall Follow){ PendingRadio={Radio,Follow,C,Frame}; };
        if(bPaceChanged && S.pace_mode==SIM_PACE_PUSH) Hold(ECall::RadioPush,ECall::CastRadioPush);
        else if(bPaceChanged && S.pace_mode==SIM_PACE_SAVE) Hold(ECall::RadioSave,ECall::CastRadioSave);
        if(S.laps<=A.Status[C].laps || S.laps<=Grid) continue;
        const int32 ToGo=int32(RaceLaps)-int32(S.laps-Grid+1)+1;
        const uint8 Bit=ToGo==2 ? 1 : ToGo==1 ? 2 : 0;
        if(Bit && uint32(S.laps)>=LeadLaps && (RaceLaps>=4 || ToGo==1) && !(InsertLapsSaid[C]&Bit))
        {
            InsertLapsSaid[C]|=Bit;
            Hold(ToGo==2 ? ECall::RadioTwoToGo : ECall::RadioLastLap,ECall::CastRadioLaps);
        }
        else if((BestMask&(1u<<C)) && FastestCar!=C) Hold(ECall::RadioPersonalBest,ECall::CastRadioBest);
    }
}

void FRaceAudio::DispatchRadioInsert(int64 Frame,const FSimFrame& B)
{
    auto& P=PendingRadio;
    if(P.Car==INDEX_NONE) return;
    const bool bPaceGone=(P.Radio==ECall::RadioPush && B.Status[P.Car].pace_mode!=SIM_PACE_PUSH) ||
        (P.Radio==ECall::RadioSave && B.Status[P.Car].pace_mode!=SIM_PACE_SAVE);
    if(Frame-P.Frame>8*SimFrameHz || P.Car>=int32(B.CarCount) || B.Status[P.Car].run_state!=SIM_RUN_RUNNING || bPaceGone ||
        Frame-LastInsertAt<60*SimFrameHz) { P={}; return; }
    if(!OnAir.Shows(P.Car) || Busy(Frame) || Frame-ClipEndedAt<6*SimFrameHz || PendingPass.bValid || PendingIncident.bValid ||
        PendingContact.bValid || PendingYellow.bValid || PendingFastest!=INDEX_NONE || PitCar!=INDEX_NONE ||
        Wants.ContainsByPredicate([Frame](const FWant& W){ return W.bUrgent && Frame<=W.Expiry && Frame<=W.Deadline; })) return;
    InsertCar=P.Car;
    FParts Parts; Parts.Follow=P.Follow;
    const bool bPlayed=PlayComposed(P.Radio,2,Frame,P.Car,Parts);
    InsertCar=INDEX_NONE;
    if(bPlayed)
    {
        LastInsertAt=Frame;
        // The change of pace was heard on the radio: it is not told again.
        if(PaceNews.Car==P.Car && (P.Radio==ECall::RadioPush || P.Radio==ECall::RadioSave)) PaceNews={};
        if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
            VoiceTrace+=FString::Printf(TEXT("voice_insert tick=%lld car=%d radio=%d follow=%d held_s=%.2f\n"),
                Frame,P.Car+1,static_cast<int32>(P.Radio),static_cast<int32>(P.Follow),double(Frame-P.Frame)/SimFrameHz);
        P={};
    }
    else if(LastDropReason==1) P={};
}

void FRaceAudio::DispatchStopTime(int64 Frame,const FSimFrame& A,const FSimFrame& B)
{
    // Common gaps item 7: "The stop took eight seconds." as the car on screen leaves its box.
    const int32 Cars=FMath::Min3(int32(A.CarCount),int32(B.CarCount),MaxCars);
    for(int32 C=0;C<Cars;++C)
    {
        const bool bWas=A.Status[C].pit_phase==SIM_PIT_STATIONARY, bIs=B.Status[C].pit_phase==SIM_PIT_STATIONARY;
        if(bIs && !bWas) StationarySince[C]=Frame;
        else if(!bIs && bWas && StationarySince[C]>=0)
        {
            const double Seconds=double(Frame-StationarySince[C])/SimFrameHz;
            StationarySince[C]=-1;
            if(Seconds>=2.5 && Seconds<40.5 && B.Status[C].run_state==SIM_RUN_RUNNING)
            { PendingStop={true,C,INDEX_NONE,Frame}; StopSeconds=Seconds; }
        }
    }
    auto& P=PendingStop;
    if(!P.bValid) return;
    const int32 Slot=CastSecondsSlot(FMath::RoundToInt(StopSeconds));
    if(Frame-P.Frame>6*SimFrameHz || Slot==INDEX_NONE) { P.bValid=false; return; }
    if(!OnAir.Shows(P.Car) || Busy(Frame) || Frame-ClipEndedAt<SimFrameHz || PendingPass.bValid || PendingIncident.bValid) return;
    FParts Parts; Parts.Slot=Slot;
    if(PlayComposed(ECall::CastStopTime,2,Frame,P.Car,Parts)) { TraceFact(Frame,ECall::CastStopTime,P.Car,Slot,StopSeconds); P.bValid=false; }
    else if(LastDropReason==1) P.bValid=false;
}

bool FRaceAudio::DispatchBackground(int64 Frame,const FSimFrame& B)
{
    // Common gaps item 9: who the driver on screen is, once for each driver and four times a race at most:
    // their nation, their team or where they started.
    const int32 Car=OnAir.Car;
    if(BackgroundCount>=4 || Car<0 || Car>=FMath::Min(int32(B.CarCount),MaxCars) || (BackgroundSaid&(1u<<Car)) ||
        !RaceRoster::Find(Car) || B.Status[Car].run_state!=SIM_RUN_RUNNING || B.Status[Car].pit_phase!=SIM_PIT_RACING) return false;
    // Not on the heels of a driver's story: 45 s after any, 120 s for the same car.
    if(Frame-LastBioAt<45*SimFrameHz || (WhoSaidAt.IsValidIndex(Car) && Frame-WhoSaidAt[Car]<120*SimFrameHz)) return false;
    const int32 Nation=CastNationSlot(Car);
    const ECall Cues[3]={ECall::CastFromNation,ECall::CastTeam,ECall::CastStartedFrom};
    const int32 Slots[3]={Nation,CastTeamSlot(Car),GridPos[Car]>0 ? CastPositionSlot(uint32(GridPos[Car])) : INDEX_NONE};
    const double Values[3]={double(Nation-CastFirstNation+1),double(Car+1),double(GridPos[Car])};
    const int32 First=int32(SpeechHash(Frame,Car+307,VoiceSeed)%3);
    for(int32 K=0;K<3;++K)
    {
        const int32 N=(First+K)%3;
        if(Slots[N]==INDEX_NONE || !HasCue(Cues[N],BroadcastMask)) continue;
        FParts Parts; Parts.Slot=Slots[N]; Parts.bForceCallout=true;
        if(PlayComposed(Cues[N],1,Frame,Car,Parts))
        {
            BackgroundSaid|=1u<<Car; ++BackgroundCount; LastFillAt=Frame;
            LastWhoAt=Frame; bLastWhoBio=false;
            if(WhoSaidAt.IsValidIndex(Car)) WhoSaidAt[Car]=Frame;
            TraceFact(Frame,Cues[N],Car,Slots[N],Values[N]);
            return true;
        }
        if(LastDropReason!=1) return false;
    }
    return false;
}

bool FRaceAudio::DispatchBio(int64 Frame,const FSimFrame& B,uint32 RaceLaps)
{
    // docs/driver-backstories.md 3.2: a fictional story about the driver on screen, once for each driver, in the
    // middle of the race only, with the analyst's note on it.
    const int32 Car=OnAir.Car;
    const int32 Cars=FMath::Min(int32(B.CarCount),MaxCars);
    if(!bBioReady || RacePhase!=EPhase::Middle || bFinishHeard || Car<0 || Car>=Cars || (BioSaid&(1u<<Car)) ||
        BioCount>=(RaceLaps<=5 ? 3 : 4) || int64(B.SimTick-B.GreenTick)<90*SimFrameHz) return false;
    if(!RaceRoster::Find(Car) || B.Status[Car].run_state!=SIM_RUN_RUNNING || B.Status[Car].pit_phase!=SIM_PIT_RACING ||
        !HasCue(ECall::CastBio,BroadcastMask)) return false;
    if(Frame-LastBioAt<90*SimFrameHz || Frame-LastWhoAt<45*SimFrameHz || !WhoSaidAt.IsValidIndex(Car) ||
        Frame-WhoSaidAt[Car]<120*SimFrameHz) return false;
    // Not near an incident, and nothing urgent waiting.
    if(Frame-LastIncidentAt<30*SimFrameHz || Frame-LastKind[int32(ECall::CastContact)]<30*SimFrameHz ||
        Frame-LastKind[int32(ECall::CastYellow)]<30*SimFrameHz || Frame-IncidentSpokenAt[Car]<60*SimFrameHz ||
        PendingContact.bValid || PendingYellow.bValid || PendingStop.bValid || PendingRadio.Car!=INDEX_NONE) return false;
    // The fight on screen belongs to the battle calls.
    const int32 Other=OnAir.Car2;
    if(Other>=0 && Other<Cars && B.Status[Other].run_state==SIM_RUN_RUNNING && B.Status[Other].pit_phase==SIM_PIT_RACING)
    {
        int32 Front=Car, Back=Other;
        if(B.Status[Front].position>B.Status[Back].position) Swap(Front,Back);
        if(B.Status[Back].position==B.Status[Front].position+1)
        {
            const double G=GapFact(Front,Back,B.SimTick);
            if(G>=0. && G<1.) return false;
        }
    }
    const int32 Kind=BioKindOf[Car], Option=BioOptionOf[Car];
    if(Kind<0 || Option<0) return false;
    // The analyst's note: one of two wordings by a hash of the frame, never one already used in this race.
    const int32 First=1+int32(SpeechHash(Frame,409+Car,VoiceSeed)&1);
    int32 Wording=0;
    for(int32 T=0;T<2 && !Wording;++T)
    {
        const int32 Try=1+((First-1+T)&1);
        if(!(BioNoteUsed&(1ull<<DriverBios::NoteBit(Kind,Option,Try)))) Wording=Try;
    }
    if(!Wording) return false;
    FParts Parts; Parts.BioWording=Wording; Parts.bNoCallout=true;
    if(PlayComposed(ECall::CastBio,1,Frame,Car,Parts))
    {
        BioSaid|=1u<<Car; ++BioCount; LastFillAt=LastBioAt=LastWhoAt=WhoSaidAt[Car]=Frame; bLastWhoBio=true;
        BioNoteUsed|=1ull<<DriverBios::NoteBit(Kind,Option,Wording);
        if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
            VoiceTrace+=FString::Printf(TEXT("voice_bio tick=%lld car=%d pool=%d kind=%d option=%d wording=%d lead=%d seed=%llu\n"),
                Frame,Car+1,RaceRoster::PoolIndexOf(Car)+1,Kind,Option,Wording,bLastBioLead ? 1 : 0,VoiceSeed);
        return true;
    }
    if(LastDropReason==1) BioSaid|=1u<<Car;   // a part is missing: do not try this driver again
    return false;
}

void FRaceAudio::DispatchWrapUp(int64 Frame,const FSimFrame& A,const FSimFrame& B)
{
    if(!bFinishHeard || !HasCastSlots()) return;
    const int32 Cars=FMath::Min3(int32(A.CarCount),int32(B.CarCount),MaxCars);
    // Second and third are taken as they cross the line, never from the order at the flag.
    for(int32 C=0;C<Cars;++C)
    {
        if(C==WrapWinner || B.Status[C].laps<=A.Status[C].laps) continue;
        if(B.Status[C].position==2 && WrapSecond==INDEX_NONE) { WrapSecond=C; SecondTick=B.SimTick; }
        else if(B.Status[C].position==3 && WrapThird==INDEX_NONE) { WrapThird=C; ThirdTick=B.SimTick; }
    }
    if(WrapWinner==INDEX_NONE || B.SimTick<FinishTick) return;
    const int64 Since=int64(B.SimTick-FinishTick);
    // Stage 1 C: the lines of this race go into the saved memory once the race is over.
    if(Since>=115*SimFrameHz) SaveHeardMemory();
    // Ask for the car each pending wrap-up line is about. Second and third stay good for 10 s after crossing.
    const int64 Crossed=WrapStage==2 ? int64(SecondTick) : WrapStage==3 ? ThirdTick : 0;
    if(WrapStage==0 && Since<=30*SimFrameHz) Want(EWant::Winner,WrapWinner,INDEX_NONE,80,true,Frame,0,Frame+30*SimFrameHz-Since);
    else if((WrapStage==2 && WrapSecond!=INDEX_NONE) || (WrapStage==3 && WrapThird!=INDEX_NONE))
    {
        const int64 Left=Crossed+10*SimFrameHz-int64(B.SimTick);
        if(Left<0) { ++WrapStage; return; }
        Want(WrapStage==2 ? EWant::Second : EWant::Third,WrapStage==2 ? WrapSecond : WrapThird,INDEX_NONE,70,true,Frame,0,Frame+Left);
    }
    if(Busy(Frame) || Frame-ClipEndedAt<SimFrameHz*6/5) return;
    const double Margin=WrapSecond!=INDEX_NONE ? double(SecondTick-FinishTick)/SimFrameHz : -1.;
    const auto Say=[&](ECall Cue,int32 Car,const FParts& Parts)
    {
        if(PlayComposed(Cue,3,Frame,Car,Parts)) { ++WrapStage; return; }
        if(LastDropReason==1) ++WrapStage;
    };
    // Without a series its stage takes no time at all, so everything after it is said when it always was.
    if(WrapStage==4 && (!bSeriesTalk || !SeriesBefore || SeriesBefore->Complete())) ++WrapStage;
    switch(WrapStage)
    {
    case 0:
    {
        FParts Parts; Parts.bForceCallout=true;
        if(Since>30*SimFrameHz) ++WrapStage; else Say(ECall::CastWinner,WrapWinner,Parts);
        return;
    }
    case 1:
    {
        const int32 Slot=CastGapSlot(Margin);
        if(Since>40*SimFrameHz || (WrapSecond!=INDEX_NONE && Slot==INDEX_NONE)) { ++WrapStage; return; }
        if(Slot==INDEX_NONE) return;
        FParts Parts; Parts.Slot=Slot;
        const int32 Before=WrapStage;
        Say(ECall::CastMargin,INDEX_NONE,Parts);
        if(WrapStage!=Before) TraceFact(Frame,ECall::CastMargin,INDEX_NONE,Slot,Margin);
        return;
    }
    case 2: case 3:
    {
        const int32 Car=WrapStage==2 ? WrapSecond : WrapThird;
        if(Since>60*SimFrameHz) { ++WrapStage; return; }
        if(Car==INDEX_NONE) return;
        FParts Parts; Parts.TailCar=Car;
        Say(WrapStage==2 ? ECall::CastSecond : ECall::CastThird,INDEX_NONE,Parts);
        return;
    }
    case 4:
    {
        // Stage 4 S: what the race did to the standings, once the ten places that score are settled.
        if(Since>60*SimFrameHz) { ++WrapStage; return; }
        if(!SeriesNow || !bSeriesTopTen) return;
        const RaceSeries::FRace Order=*SeriesNow;
        const int32 Was=SeriesBefore->Leader(), Is=SeriesLeaderWith(*SeriesBefore,Order);
        const bool bLast=SeriesBefore->Races==RaceSeries::Length-1;
        const ECall Cue=bLast ? ECall::CastSeriesChampion : Is==WrapWinner ? ECall::CastSeriesWinLead : Is==Was ? ECall::CastSeriesSameLead : ECall::CastSeriesNewLead;
        if(!HasCue(Cue,BroadcastMask)) { ++WrapStage; return; }
        FParts Parts;
        if(bLast) { Parts.TailCar=Is; Want(EWant::Third,Is,INDEX_NONE,75,true,Frame,0,Frame+20*SimFrameHz); }
        const int32 Before=WrapStage;
        Say(Cue,INDEX_NONE,Parts);
        if(WrapStage!=Before && LastDropReason==0) TraceSeries(Frame,Cue,Is,INDEX_NONE,&Order);
        return;
    }
    case 5:
    {
        if(Since>75*SimFrameHz) { ++WrapStage; return; }
        const int32 Grid=GridPos[WrapWinner];
        FParts Parts;
        if(Margin>=0. && Margin<.5) Say(ECall::CastWrapClose,INDEX_NONE,Parts);
        else if(LedMask==1u<<WrapWinner && Grid==1) Say(ECall::CastWrapLedAll,INDEX_NONE,Parts);
        else if(Grid>0 && Grid-1>=3)
        {
            Parts.Slot=CastPositionSlot(uint32(Grid));
            const int32 Before=WrapStage;
            Say(ECall::CastWrapStarted,INDEX_NONE,Parts);
            if(WrapStage!=Before) TraceFact(Frame,ECall::CastWrapStarted,WrapWinner,Parts.Slot,Grid);
        }
        else
        {
            bool bClean=WrapSecond!=INDEX_NONE && WrapThird!=INDEX_NONE;
            for(const FRaceIncidentNote& Note:Notes)
            {
                if(Note.Frame>Frame) break;
                // A touch counts too, whichever of the two cars is on the podium (common gaps item 3).
                const bool bTouch=Note.Kind==FRaceIncidentNote::Contact;
                const auto OnPodium=[&](int32 C){ return C!=INDEX_NONE && (C==WrapWinner || C==WrapSecond || C==WrapThird); };
                if(((Note.Kind<=FRaceIncidentNote::Retired && !Note.bMinor) || bTouch) &&
                    (OnPodium(Note.Car) || (bTouch && OnPodium(Note.Car2)))) bClean=false;
            }
            if(bClean) Say(ECall::CastWrapClean,INDEX_NONE,Parts); else ++WrapStage;
        }
        return;
    }
    case 6:
    {
        // Stage 2 R: the driver of the day, the car that gained the most places from the grid (four or more), not the
        // winner, with the analyst's reason. The name follows the presenter's lead-in, as for second and third.
        if(!bPostRace || bDriverOfDaySaid || Since>110*SimFrameHz || !HasCue(ECall::CastDriverOfDay,BroadcastMask)) { ++WrapStage; return; }
        int32 Star=INDEX_NONE, Gain=3;
        for(int32 C=0;C<Cars;++C)
        {
            if(C==WrapWinner || GridPos[C]<=0 || B.Status[C].position==0 || B.Status[C].dnf_reason!=SIM_DNF_NONE) continue;
            const int32 Gn=int32(GridPos[C])-int32(B.Status[C].position);
            if(Gn>Gain) { Star=C; Gain=Gn; }
        }
        if(Star==INDEX_NONE) { ++WrapStage; return; }
        Want(EWant::Third,Star,INDEX_NONE,60,true,Frame,0,Frame+20*SimFrameHz);
        FParts Parts; Parts.TailCar=Star;
        if(HasCue(ECall::CastDriverOfDayWhy,BroadcastMask)) Parts.Follow=ECall::CastDriverOfDayWhy;
        const int32 Before=WrapStage;
        Say(ECall::CastDriverOfDay,INDEX_NONE,Parts);
        if(WrapStage!=Before)
        {
            bDriverOfDaySaid=true;
            if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
                VoiceTrace+=FString::Printf(TEXT("voice_driver_of_day tick=%lld car=%d grid=%d position=%u gain=%d\n"),
                    Frame,Star+1,int32(GridPos[Star]),B.Status[Star].position,Gain);
        }
        return;
    }
    default: SaveHeardMemory(); return;
    }
}

void FRaceAudio::DispatchSpeech(const FSimRecording& Rec,int64 From,int64 To,int64 Finish,int32 Cabin,
    uint32 RaceLaps,TConstArrayView<SimPassEvent> Passes)
{
    Recording=&Rec;
    if(To<=From) return;
    ScanHistory(Rec,From);
    const double Length=Geometry ? Geometry->Length : 0.;
    const bool bWet=Wetness>.5f;
    const auto Gap=[Length](const SimCarStatus& Car,const SimCarStatus& Other)
    {
        double D=Other.s-Car.s;
        if(Length>0.)
        {
            if(D>Length*.5) D-=Length;
            else if(D<-Length*.5) D+=Length;
        }
        return D;
    };
    const auto OnTrack=[](const SimCarStatus& S)
    {
        return S.run_state==SIM_RUN_RUNNING && S.pit_phase==SIM_PIT_RACING;
    };
    // Seconds the car behind needs to reach the car ahead's spot (spatial, so it works mid-lap).
    const auto Behind=[&Gap](const SimCarStatus& Ahead,const SimCarStatus& Follower)
    {
        const double D=Gap(Follower,Ahead);
        return D>0. ? D/FMath::Max(1.,Follower.speed_mps) : TNumericLimits<double>::Max();
    };
    int32 PassAt=Algo::UpperBoundBy(Passes,Rec.Get(From).SimTick,[](const SimPassEvent& P){ return P.tick; });
    for(int64 I=FMath::Max<int64>(1,From+1);I<=To;++I)
    {
        const auto& A=Rec.Get(I-1);
        const auto& B=Rec.Get(I);
        OnAir=ShotAt(I);
        ON_SCOPE_EXIT { if(Speech==ESpeech::Broadcast) ResolveRequest(I); };
        FLapNews News;
        if(I>HistoryTo) { News=TrackFrame(A,B,I); HistoryTo=I; }
        const int32 Cars=FMath::Min3(int32(A.CarCount),int32(B.CarCount),MaxCars);
        if(B.SimTick<B.GreenTick) continue;
        const int64 SinceGreen=int64(B.SimTick-B.GreenTick);
        const bool bGreen=A.SimTick<A.GreenTick;
        const uint32 Grid=FFieldFinish::GridLineCrossings;
        const auto Lap=[Grid](const SimCarStatus& S){return S.laps>Grid ? S.laps-Grid+1 : 1u;};
        int32 PassCar=INDEX_NONE, PassedCar=INDEX_NONE, PassN=0, PassCars[4], PassedCars[4];
        if(Busy(I)) bClipSeen=true; else if(bClipSeen) { ClipEndedAt=Speech==ESpeech::Broadcast ? ClipEndFrame : I; bClipSeen=false; }
        for(; Passes.IsValidIndex(PassAt) && Passes[PassAt].tick<=B.SimTick; ++PassAt)
        {
            const auto& P=Passes[PassAt];
            const int32 Car=int32(P.car), Opp=P.opponent;
            if(P.tick<=A.SimTick || Car<0 || Car>=Cars || Opp<0 || Opp>=Cars
                || !OnTrack(B.Status[Car]) || !OnTrack(B.Status[Opp])
                || B.Status[Car].position>=B.Status[Opp].position
                || B.Status[Car].laps!=B.Status[Opp].laps) continue;
            if(Speech==ESpeech::Radio && Car!=Cabin && Opp!=Cabin) continue;
            if(PassN<4) { PassCars[PassN]=Car; PassedCars[PassN]=Opp; ++PassN; }
            // Broadcast speaks for the highest-placed pass of the frame; radio keeps the last one.
            if(Speech!=ESpeech::Broadcast || PassCar==INDEX_NONE || B.Status[Car].position<B.Status[PassCar].position)
            { PassCar=Car; PassedCar=Opp; }
        }
        if(Speech==ESpeech::Broadcast)
        {
            int32 Lead=INDEX_NONE, Second=INDEX_NONE;
            for(int32 C=0;C<Cars;++C)
            {
                const auto& S=B.Status[C];
                if(S.run_state!=SIM_RUN_RUNNING) continue;
                if(S.position==1) Lead=C; else if(S.position==2) Second=C;
            }
            if(bGreen && !PlayRaceOpening(RaceOpeningCue(RaceLaps),I))
                PlaySpeech(bWet ? Situational(ECall::RaceGreenWet) : ECall::RaceGreen,4,I,INDEX_NONE);
            if(I==Finish)
            {
                // Idea 3: a close finish when the second car is within a second of the line.
                const double Margin=Lead!=INDEX_NONE && Second!=INDEX_NONE && Length>0.
                    ? Behind(B.Status[Lead],B.Status[Second]) : TNumericLimits<double>::Max();
                const ECall Plain=Margin<1. ? Situational(ECall::RaceFinishClose) : ECall::RaceFinish;
                if(PlaySpeech(HotOr(ECall::RaceFinishHot,Plain,Margin<.3,I),5,I,INDEX_NONE,0,Lead))
                { bFinishHeard=true; WrapWinner=Lead; FinishTick=B.SimTick; }
            }
            if(Finish>=0 && I>=Finish)
            {
                DropPendingPass(I,TEXT("finish"));
                PendingIncident.bValid=false; PitCar=INDEX_NONE; PendingFastest=INDEX_NONE;
                PendingContact.bValid=PendingYellow.bValid=PendingStop.bValid=false; PendingRadio={};
                if(I>Finish) DispatchWrapUp(I,A,B);
                continue;
            }
            for(int32 C=0;C<Cars;++C)
            {
                const auto& S=B.Status[C];
                if(S.run_state!=SIM_RUN_RUNNING) continue;
                if(A.Status[C].pit_phase==SIM_PIT_BOXING && S.pit_phase==SIM_PIT_IN_LANE && S.position<=5)
                { PitCar=C; PitAt=I; }
            }
            // The pit entry call waits for the car to be on air, for six seconds.
            if(PitCar!=INDEX_NONE)
            {
                if(I-PitAt>6*SimFrameHz || PitCar>=Cars || B.Status[PitCar].run_state!=SIM_RUN_RUNNING) PitCar=INDEX_NONE;
                else if(PlaySpeech(ECall::CastPitEntry,2,I,PitCar,30) || LastDropReason==1 || LastDropReason==4) PitCar=INDEX_NONE;
                else Want(EWant::Pit,PitCar,INDEX_NONE,66,true,I,0,PitAt+6*SimFrameHz);
            }
            TakeIncidentNotes(I,B);
            DispatchStopTime(I,A,B);
            if(Lead==INDEX_NONE) { CandidateLeader=INDEX_NONE; continue; }
            const auto& First=B.Status[Lead];
            const uint32 LapNow=Lap(First);
            // Common gaps item 8: the race builds up. The first lap, the middle, and the last two laps.
            const int32 LeaderToGo=int32(RaceLaps)-int32(LapNow)+1;
            RacePhase=RaceLaps>1 && LeaderToGo<=2 ? EPhase::Closing : LapNow<=1 ? EPhase::Early : EPhase::Middle;
            const double HotGap=RacePhase==EPhase::Closing ? .9 : .6;
            if(CandidateLeader!=Lead) { CandidateLeader=Lead; LeaderSince=I; }
            if(I-LeaderSince>=2*SimFrameHz && StableLeader!=Lead)
            {
                if(StableLeader!=INDEX_NONE && SinceGreen>=10*SimFrameHz)
                {
                    const auto& Old=B.Status[StableLeader];
                    const bool bPits=Old.pit_phase>=SIM_PIT_IN_LANE && Old.pit_phase<=SIM_PIT_STATIONARY;
                    const bool bHot=Second!=INDEX_NONE && (Behind(First,B.Status[Second])<HotGap || LapNow>=RaceLaps);
                    const ECall Change=bPits ? ECall::CastLeadPit : HotOr(ECall::LeadChangeHot,ECall::LeadChange,bHot,I);
                    if(PlaySpeech(Change,2,I,Lead,12)) StableLeader=Lead;
                    else if(I-LeaderSince>8*SimFrameHz) StableLeader=Lead;
                    else Want(EWant::Lead,Lead,INDEX_NONE,78,true,I,0,LeaderSince+8*SimFrameHz);
                }
                else StableLeader=Lead;
            }
            if(SinceGreen>=8*SimFrameHz) DispatchIncidents(I,B);
            // A replay ran to its end: about half the time the analyst hands back, unless there is news waiting.
            if(ReplayBackAt>=0 && I>=ReplayBackAt+SimFrameHz/3)
            {
                const bool bNews=Busy(I) || PendingPass.bValid || PendingIncident.bValid || PendingContact.bValid || PassCar!=INDEX_NONE;
                if(!bNews && (SpeechHash(ReplayBackAt,617,VoiceSeed)&1) && HasCue(ECall::CastReplayBack,BroadcastMask))
                {
                    FParts Word; Word.bNoCallout=true;
                    PlayComposed(ECall::CastReplayBack,2,I,INDEX_NONE,Word);
                }
                ReplayBackAt=-1;
            }
            const bool bLog=!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty();
            const auto Deferrable=[this]{ return LastDropReason==2 || LastDropReason==3 || LastDropReason==6 || LastDropReason==7 || LastDropReason==8; };
            if(PendingPass.bValid)
            {
                // A refused pass waits for the clip/cooldown, but only while it is still true and recent.
                const auto& PC=B.Status[PendingPass.Car]; const auto& PO=B.Status[PendingPass.Opp];
                const bool bFront=PC.position<=3;
                if(I-PendingPass.EventFrame>(bFront ? 420 : 270)) DropPendingPass(I,TEXT("expired"));
                else if(!OnTrack(PC) || !OnTrack(PO) || PC.laps!=PO.laps || PC.position>=PO.position || PC.position==1)
                    DropPendingPass(I,TEXT("invalid"));
                else if(PlayPass(PendingPass.Car,PendingPass.Opp,I,B,Behind(PC,PO)))
                {
                    if(bLog) VoiceTrace+=FString::Printf(TEXT("voice_defer_play tick=%lld car=%d opponent=%d age_s=%.2f pos=%u opp_pos=%u\n"),
                        I,PendingPass.Car+1,PendingPass.Opp+1,double(I-PendingPass.EventFrame)/SimFrameHz,PC.position,PO.position);
                    PendingPass.bValid=false;
                }
                else if(!Deferrable()) DropPendingPass(I,TEXT("invalid"));
            }
            if(PassCar!=INDEX_NONE && SinceGreen>=9*SimFrameHz)
            {
                // The stable lead-change call already describes a confirmed pass for P1.
                if(B.Status[PassCar].position!=1)
                {
                    const bool bFront=B.Status[PassCar].position<=3;
                    bool bTry=true;
                    if(PendingPass.bValid)
                    {
                        // Keep the more valuable pass (top three first); equal value keeps the newer one.
                        if(B.Status[PendingPass.Car].position<=3 && !bFront)
                        {
                            bTry=false;
                            if(bLog) VoiceTrace+=FString::Printf(TEXT("voice_defer_drop reason=superseded tick=%lld car=%d opponent=%d age_s=0.00\n"),I,PassCar+1,PassedCar+1);
                        }
                        else DropPendingPass(I,TEXT("superseded"));
                    }
                    if(bTry && !PlayPass(PassCar,PassedCar,I,B,Behind(B.Status[PassCar],B.Status[PassedCar]))
                        && Deferrable())
                    {
                        PendingPass={true,PassCar,PassedCar,I};
                        if(bLog) VoiceTrace+=FString::Printf(TEXT("voice_defer tick=%lld car=%d opponent=%d reason=%d front=%d\n"),I,PassCar+1,PassedCar+1,LastDropReason,bFront);
                    }
                }
                for(int32 N=0;N<PassN;++N)
                {
                    RememberPass(BroadcastStories,I,PassCars[N],PassedCars[N]);
                    NoteIntensity(I,PassCars[N],PassedCars[N],true,ECall::Count);
                }
            }
            if(PendingPass.bValid)
            {
                // UpInto names only the passer, but the plain and front pass lines point at both cars.
                Want(EWant::Pass,PendingPass.Car,PendingPass.Opp,75,true,I,0,
                    PendingPass.EventFrame+(B.Status[PendingPass.Car].position<=3 ? 420 : 270));
            }
            if(News.Fastest!=INDEX_NONE && News.Fastest<Cars)
            { PendingFastest=News.Fastest; PendingFastestAt=I; }
            if(PendingFastest!=INDEX_NONE && (PendingFastest!=FastestCar || I-PendingFastestAt>12*SimFrameHz))
                PendingFastest=INDEX_NONE;
            if(PendingFastest!=INDEX_NONE && !Busy(I) && I-PendingFastestAt>=SimFrameHz &&
                PlaySpeech(ECall::CastFastestLap,2,I,PendingFastest,10)) PendingFastest=INDEX_NONE;
            if(PendingFastest!=INDEX_NONE) Want(EWant::Fastest,PendingFastest,INDEX_NONE,68,true,I,0,PendingFastestAt+12*SimFrameHz);
            TakeRadioInserts(I,A,B,News.Best,RaceLaps);
            DispatchRadioInsert(I,B);
            if(I%15!=0 || SinceGreen<7*SimFrameHz) continue;
            if(!bMentionedFormat && !bRaceOpeningCommitted && SinceGreen<=26*SimFrameHz && (RaceLaps==5 || RaceLaps==8))
                bMentionedFormat=PlaySpeech(RaceLaps==5 ? ECall::CastFormat5 : ECall::CastFormat8,1,I,Lead);
            if(bRaceOpeningCommitted && !bLaunchNews && SinceGreen>=9*SimFrameHz &&
                SinceGreen<=32*SimFrameHz && HasCue(ECall::CastLaunchGain,BroadcastMask))
            {
                int32 Candidate=INDEX_NONE, MaxGain=1;
                for(int32 C=0;C<Cars;++C)
                {
                    const auto& S=B.Status[C];
                    if(!OnTrack(S) || S.laps!=First.laps || S.speed_mps<15. || S.position==0) continue;
                    const int32 Gain=int32(GridPos[C])-int32(S.position);
                    if(Gain>MaxGain || (Gain==MaxGain && C==LaunchNewsCar))
                    { Candidate=C; MaxGain=Gain; }
                }
                const uint32 Position=Candidate==INDEX_NONE ? 0 : B.Status[Candidate].position;
                if(Candidate!=LaunchNewsCar || Position!=LaunchNewsPosition)
                { LaunchNewsCar=Candidate; LaunchNewsPosition=Position; LaunchNewsSince=I; }
                if(Candidate!=INDEX_NONE && I-LaunchNewsSince>=2*SimFrameHz &&
                    I-LastKind[int32(ECall::CastPass)]>=8*SimFrameHz &&
                    I-LastKind[int32(ECall::CastPassFront)]>=8*SimFrameHz &&
                    I-LastKind[int32(ECall::LeadChange)]>=8*SimFrameHz &&
                    I-LastKind[int32(ECall::CastPassFrontHot)]>=8*SimFrameHz &&
                    I-LastKind[int32(ECall::LeadChangeHot)]>=8*SimFrameHz &&
                    I-LastKind[int32(ECall::CastUpInto)]>=8*SimFrameHz)
                {
                    bLaunchNews=PlaySpeech(ECall::CastLaunchGain,1,I,Candidate);
                    if(!bLaunchNews && bLastOffAir) Want(EWant::Launch,Candidate,INDEX_NONE,68,true,I,15,I+int64(32*SimFrameHz-SinceGreen));
                    if(bLaunchNews && (!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty()))
                        VoiceTrace+=FString::Printf(TEXT("voice_launch tick=%lld car=%d grid=%d position=%u\n"),
                            I,Candidate+1,int32(GridPos[Candidate]),Position);
                }
            }
            if(!bMentionedFinal && RaceLaps>1 && LapNow==RaceLaps && Length>0. && First.s<Length*.35)
            {
                bool bClose=Second!=INDEX_NONE && OnTrack(B.Status[Second]) && Behind(First,B.Status[Second])<1.2;
                const bool bNose=bClose && Behind(First,B.Status[Second])<(RacePhase==EPhase::Closing ? .8 : .5);
                // The close and hot lines speak of second place too; without it in the picture, the plain line.
                const int32 Other=bClose && Settled(I,Second) ? Second : INDEX_NONE;
                const bool bWaitPair=bClose && Other==INDEX_NONE && First.s<Length*.2;
                if(bWaitPair) Want(EWant::Final,Lead,Second,68,true,I,15,I+60*SimFrameHz);
                else
                {
                    bClose&=Other!=INDEX_NONE;
                    bMentionedFinal=PlaySpeech(HotOr(ECall::CastFinalLapHot,bClose ? ECall::CastFinalLapClose : ECall::CastFinalLap,bNose && bClose,I),2,I,Lead,0,Other);
                    if(!bMentionedFinal && bLastOffAir) Want(EWant::Final,Lead,INDEX_NONE,68,true,I,15,I+60*SimFrameHz);
                }
            }
            if(!bMentionedPitWindow && RaceLaps==8 && LapNow==3 && Length>0. && First.s<Length*.36)
                bMentionedPitWindow=PlaySpeech(ECall::CastPitWindow,2,I,Lead);
            if(Second!=INDEX_NONE && Length>0. && OnTrack(First) && OnTrack(B.Status[Second]) &&
                First.laps==B.Status[Second].laps && First.speed_mps>14. && B.Status[Second].speed_mps>14.)
            {
                const auto& Follower=B.Status[Second];
                const double D=Gap(Follower,First);
                if(Lead!=TrackedLeader || Second!=TrackedSecond)
                { TrackedLeader=Lead; TrackedSecond=Second; TrackedGap=PreviousTrackedGap=D; GapSince=I; }
                else if(I-GapSince>=2*SimFrameHz)
                { PreviousTrackedGap=TrackedGap; TrackedGap=D; GapSince=I; }
                if(D>3. && D<85. && PreviousTrackedGap-D>6. &&
                    Follower.speed_mps>First.speed_mps+1.)
                    PlayBattle(BroadcastStories,EBattleBeat::Closing,ECall::CastClosing,I,Second,Lead,D);
                else if(D>0. && D<28.)
                    PlayBattle(BroadcastStories,EBattleBeat::Pressure,
                        ByIntensity(ECall::CastPressureCalm,ECall::CastLeadPressure,ECall::CastPressureHot,I,Lead,Second),I,Second,Lead,D);
                else if(D>145. && SinceGreen>34*SimFrameHz)
                    PlayBattle(BroadcastStories,EBattleBeat::Clear,ECall::CastLeadClear,I,Lead,Second,D);
            }
            else TrackedLeader=TrackedSecond=INDEX_NONE;
            // Look beyond the leaders even when their unchanged gap generated no
            // narration. The broadcast explains a different verified battle.
            if(Length>0.)
            {
                int32 ByPosition[MaxCars+1];
                for(int32& Pos:ByPosition) Pos=INDEX_NONE;
                for(int32 C=0;C<Cars;++C)
                    if(B.Status[C].position>0 && B.Status[C].position<=MaxCars) ByPosition[B.Status[C].position]=C;
                // Position 2 here stands for the pair the director is showing, tried before the usual order.
                for(int32 Pos=2;Pos<=15;++Pos)
                {
                    int32 C=Pos>2 ? ByPosition[Pos] : OnAir.Car, J=Pos>2 ? ByPosition[Pos+1] : OnAir.Car2;
                    if(C<0 || J<0 || C>=Cars || J>=Cars || C==J) continue;
                    if(B.Status[C].position>B.Status[J].position) Swap(C,J);
                    if(B.Status[C].position<3 || B.Status[C].position>15) continue;
                    const auto& X=B.Status[C]; const auto& Y=B.Status[J];
                    if(!OnTrack(X) || !OnTrack(Y) || X.laps!=Y.laps || FMath::Min(X.speed_mps,Y.speed_mps)<15.) continue;
                    const double D=FMath::Abs(Gap(X,Y)), T=FMath::Abs(X.t-Y.t);
                    if(D<5. && T>1.55 && T<5.4 &&
                        PlayBattle(BroadcastStories,EBattleBeat::Alongside,ECall::CastPackBattle,I,C,J,D)) break;
                }
            }
            // One context-setting exchange if the race really is quiet, not a
            // periodic substitution of the same tyre/wet/late-race advice.
            // The battle on screen (screen match revision 2): the director shows it, so talk about it.
            // With the topics scored it is one of the candidates of DispatchScored instead.
            if(!(bTopicScore && HasCastSlots()) && (OnAir.Story.StartsWith(TEXT("battle:")) || OnAir.Story.StartsWith(TEXT("pack:"))) &&
                OnAir.Car>=0 && OnAir.Car<Cars && OnAir.Car2>=0 && OnAir.Car2<Cars && !Busy(I) && I-ClipEndedAt>=6*SimFrameHz &&
                I-LastOnAirBattleAt>=25*SimFrameHz && !PendingPass.bValid && !PendingIncident.bValid &&
                PendingFastest==INDEX_NONE && PitCar==INDEX_NONE &&
                !Wants.ContainsByPredicate([I](const FWant& W){ return W.bUrgent && I<=W.Expiry && I<=W.Deadline; }) &&
                Settled(I,OnAir.Car) && Settled(I,OnAir.Car2))
            {
                int32 Front=OnAir.Car, Back=OnAir.Car2;
                if(B.Status[Front].position>B.Status[Back].position) Swap(Front,Back);
                const auto& X=B.Status[Front]; const auto& Y=B.Status[Back];
                const double Seconds=Behind(X,Y);
                const int64* Said=OnAirBattleSaid.Find(StoryKey(Front,Back));
                // Stage 1 B: the same two cars are not talked about again within 60 s, whichever line it would be.
                const uint32 TalkKey=RaceCommentary::FactKey(RaceCommentary::EFact::PairTalk,Front,Back);
                const bool bPairRested=!bFactMemory || !bTopicScore || Facts.LastAt(TalkKey)<0 || I-Facts.LastAt(TalkKey)>=60*SimFrameHz;
                if(Y.position==X.position+1 && X.laps==Y.laps && OnTrack(X) && OnTrack(Y) && Seconds<=1.5 &&
                    (!Said || I-*Said>=40*SimFrameHz) && bPairRested)
                {
                    FParts Parts; Parts.bForceCallout=true; Parts.Car2=Front;
                    if(PlayComposed(ECall::CastOnAirBattle,1,I,Back,Parts))
                    {
                        LastOnAirBattleAt=I; OnAirBattleSaid.Add(StoryKey(Front,Back),I);
                        Facts.Note(TalkKey,0.,I);
                        if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
                            VoiceTrace+=FString::Printf(TEXT("voice_story mode=2 tick=%lld car=%d opponent=%d beat=6 gap_m=%.2f\n"),
                                I,Back+1,Front+1,Gap(Y,X));
                    }
                }
            }
            if(HasCastSlots()) DispatchQuiet(I,B,Lead,Second,LapNow,RaceLaps,bWet);
            else if(!bQuietAnalysis && !Busy(I) && I-LastCall>=46*SimFrameHz && SinceGreen>=55*SimFrameHz && !bMentionedFinal)
            {
                ECall Quiet=bWet ? Situational(ECall::CastQuietWet) : RaceLaps>1 && LapNow*2>RaceLaps
                    ? Situational(ECall::CastQuietLate) : ECall::CastQuiet;
                bQuietAnalysis=PlaySpeech(Quiet,1,I,INDEX_NONE);
            }
            continue;
        }

        if(Cabin<0 || Cabin>=Cars) continue;
        const auto& Prev=A.Status[Cabin];
        const auto& Car=B.Status[Cabin];
        if(bGreen && OnTrack(Car))
        {
            PlaySpeech(bWet ? Situational(ECall::RadioGreenWet) : ECall::RadioGreen,3,I,Cabin);
            StintSince=I; bTyresIn=bTyresCold=bTyresGood=false; HotSince=-1;
        }
        if(Prev.run_state==SIM_RUN_RUNNING && Car.run_state==SIM_RUN_RETIRED
            && (Finish<0 || I<Finish))
            PlaySpeech(Car.dnf_reason==SIM_DNF_BEACHED ? Situational(ECall::RetiredGravel) : ECall::Retired,5,I,Cabin);
        if(Car.run_state!=SIM_RUN_RUNNING) continue;
        if(Finish>=0 && I>=Finish)
        {
            if(!bRadioFinished && I-Finish<=110*SimFrameHz && Car.laps>Prev.laps && OnTrack(Car))
            {
                // Idea 3: the flag call follows the result against the grid.
                ECall Flag=ECall::RadioFlag;
                const int32 Start=GridPos[Cabin], Now=int32(Car.position);
                if(Now==1) Flag=Situational(ECall::RadioFlagWin);
                else if(Now<=3) Flag=Situational(ECall::RadioFlagPodium);
                else if(Start>0 && Now<Start) Flag=Situational(ECall::RadioFlagGained);
                else if(Start>0 && Now>Start+1) Flag=Situational(ECall::RadioFlagLost);
                bRadioFinished=PlaySpeech(Flag,4,I,Cabin);
            }
            continue;
        }
        if(Prev.pit_phase==SIM_PIT_RACING && Car.pit_phase==SIM_PIT_BOXING)
            PlaySpeech(ECall::Box,4,I,Cabin);
        if(Prev.pit_phase==SIM_PIT_BOXING && Car.pit_phase==SIM_PIT_IN_LANE)
            PlaySpeech(ECall::RadioLane,3,I,Cabin,8);
        if(Prev.pit_phase==SIM_PIT_STATIONARY && Car.pit_phase==SIM_PIT_RELEASED)
            PlaySpeech(ECall::ServiceDone,4,I,Cabin);
        if(Prev.pit_phase==SIM_PIT_RELEASED && Car.pit_phase==SIM_PIT_RACING)
        {
            PlaySpeech(ECall::RadioRejoin,3,I,Cabin,12);
            StintSince=I; bTyresIn=bTyresCold=bTyresGood=false; HotSince=-1;
        }
        if(PassCar==Cabin || PassedCar==Cabin)
        {
            PlaySpeech(PassCar==Cabin ? ECall::RadioPassed : ECall::RadioLost,2,I,Cabin);
            RememberPass(RadioStories[Cabin],I,PassCar,PassedCar);
        }

        // Idea 4: new moments for the engineer. Each is optional and quiet when its clip is missing.
        if(OnTrack(Car))
        {
            const uint32 Done=Car.laps>Grid ? Car.laps-Grid : 0u;
            const uint32 LapNow=Lap(Car);
            const bool bEarlyInLap=Length>0. && Car.s<Length*.3;
            if(Car.laps>Prev.laps)
            {
                if(News.Fastest==Cabin) PlaySpeech(ECall::RadioFastestLap,3,I,Cabin,60);
                else if(News.Best & (1u<<Cabin)) PlaySpeech(ECall::RadioPersonalBest,2,I,Cabin,90);
            }
            if(!bMentionedStart && Done==1 && bEarlyInLap && GridPos[Cabin]>0)
            {
                const int32 Delta=int32(GridPos[Cabin])-int32(Car.position);
                bMentionedStart=Delta>=2 ? PlaySpeech(ECall::RadioGoodStart,2,I,Cabin)
                    : Delta<=-2 ? PlaySpeech(ECall::RadioBadStart,2,I,Cabin) : true;
            }
            if(!bMentionedThreeToGo && RaceLaps>=5 && LapNow==RaceLaps-2 && bEarlyInLap)
                bMentionedThreeToGo=PlaySpeech(ECall::RadioThreeToGo,2,I,Cabin);
            if(!bMentionedHalfway && RaceLaps==8 && LapNow==5 && bEarlyInLap)
                bMentionedHalfway=PlaySpeech(ECall::RadioHalfway,2,I,Cabin);
            // A lap fact waits for a quiet moment: against the car ahead, the car behind, or the last lap.
            if(Car.laps>Prev.laps && Done>=2 && FMath::IsFinite(Car.last_lap_s) && Car.last_lap_s>=10.)
            {
                CabinCrossAt=I;
                PendingLapFact={};
                for(int32 J=0;J<Cars && PendingLapFact.Cue==INDEX_NONE;++J)
                {
                    const auto& Other=B.Status[J];
                    if(J==Cabin || Other.position+1!=Car.position || !OnTrack(Other) || Other.laps!=Car.laps ||
                        !FMath::IsFinite(Other.last_lap_s) || Other.last_lap_s<10.) continue;
                    if(Car.last_lap_s<=Other.last_lap_s-.20)
                        PendingLapFact={int32(ECall::RadioQuickerThanAhead),1,I+20*SimFrameHz,Car.last_lap_s,Other.last_lap_s};
                    else if(Car.last_lap_s>=Other.last_lap_s+.30)
                        PendingLapFact={int32(ECall::RadioAheadQuicker),1,I+20*SimFrameHz,Car.last_lap_s,Other.last_lap_s};
                }
                if(PendingLapFact.Cue==INDEX_NONE && Done>=3 && PrevLap[Cabin]>0. && News.Fastest!=Cabin &&
                    !(News.Best & (1u<<Cabin)))
                {
                    const double Change=Car.last_lap_s-PrevLap[Cabin];
                    if(Change<=-.25) PendingLapFact={int32(ECall::RadioLapImproved),3,I+20*SimFrameHz,Car.last_lap_s,PrevLap[Cabin]};
                    else if(FMath::Abs(Change)<=.15) PendingLapFact={int32(ECall::RadioLapConsistent),3,I+20*SimFrameHz,Car.last_lap_s,PrevLap[Cabin]};
                }
            }
            if(I-CabinCrossAt<=15*SimFrameHz && PendingLapFact.Rule!=1 && FMath::IsFinite(Car.last_lap_s))
            {
                for(int32 J=0;J<Cars;++J)
                {
                    const auto& Other=B.Status[J];
                    if(J==Cabin || Other.position!=Car.position+1 || !OnTrack(Other) || Other.laps!=Car.laps ||
                        Other.laps<=A.Status[J].laps || !FMath::IsFinite(Other.last_lap_s) || Other.last_lap_s<10.) continue;
                    if(Other.last_lap_s<=Car.last_lap_s-.20)
                        PendingLapFact={int32(ECall::RadioBehindQuicker),2,I+20*SimFrameHz,Car.last_lap_s,Other.last_lap_s};
                    else if(Other.last_lap_s>=Car.last_lap_s+.30)
                        PendingLapFact={int32(ECall::RadioBehindLostTime),2,I+20*SimFrameHz,Car.last_lap_s,Other.last_lap_s};
                }
            }
            if(!bMentionedTwoToGo && RaceLaps>=4 && LapNow==RaceLaps-1 && bEarlyInLap)
                bMentionedTwoToGo=PlaySpeech(ECall::RadioTwoToGo,2,I,Cabin);
            if(!bMentionedLastLap && RaceLaps>=2 && LapNow==RaceLaps && bEarlyInLap)
                bMentionedLastLap=PlaySpeech(ECall::RadioLastLap,3,I,Cabin);
            // Tyres: cold out of the pits, then once up to temperature, once per stint.
            const double Temp=.5*(Car.tyre_temp_c[0]+Car.tyre_temp_c[1]);
            if(StintSince>=0 && FMath::IsFinite(Temp))
            {
                const double Window=TyreWindow(Car.compound_id);
                const int64 Into=I-StintSince;
                if(Temp<Window-15.) bTyresCold=true;
                if(Into>=4*SimFrameHz && Into<12*SimFrameHz && Temp<Window-25.)
                    PlaySpeech(ECall::RadioTyresCold,2,I,Cabin,90);
                else if(!bTyresIn && bTyresCold && Into>=6*SimFrameHz && Temp>=Window-15.)
                    bTyresIn=PlaySpeech(ECall::RadioTyresIn,1,I,Cabin) || Into>=150*SimFrameHz;
                if(Temp>Window+12.) { if(HotSince<0) HotSince=I; }
                else HotSince=-1;
            }
            // Push or save when the pace mode changes and holds for three seconds.
            if(SinceGreen>=20*SimFrameHz)
            {
                if(PaceShown==MAX_uint32) PaceShown=PaceCandidate=Car.pace_mode;
                if(Car.pace_mode!=PaceCandidate) { PaceCandidate=Car.pace_mode; PaceSince=I; }
                if(PaceCandidate!=PaceShown && I-PaceSince>=3*SimFrameHz)
                {
                    const bool bLate=I-PaceSince>15*SimFrameHz;
                    if(PaceCandidate==SIM_PACE_PUSH) { if(PlaySpeech(ECall::RadioPush,2,I,Cabin,45) || bLate) PaceShown=PaceCandidate; }
                    else if(PaceCandidate==SIM_PACE_SAVE) { if(PlaySpeech(ECall::RadioSave,2,I,Cabin,45) || bLate) PaceShown=PaceCandidate; }
                    else PaceShown=PaceCandidate;
                }
            }
            // Idea 6: the new position once it has held for five seconds, and a gap at some lap ends.
            if(int32(Car.position)!=CandidatePosition) { CandidatePosition=int32(Car.position); PositionSince=I; }
            if(HeardPosition==0 || SinceGreen<20*SimFrameHz) HeardPosition=CandidatePosition;
            else if(CandidatePosition!=HeardPosition && I-PositionSince>=5*SimFrameHz)
            {
                if(PlayNumber(ECall::RadioNumPosition,CastPositionSlot(uint32(CandidatePosition)),I,Cabin,25)
                    || I-PositionSince>=15*SimFrameHz) HeardPosition=CandidatePosition;
            }
        }

        int32 Near=INDEX_NONE, Side=INDEX_NONE, Ahead=INDEX_NONE;
        double Best=100., SideGap=5., AheadGap=50.;
        if(Length>200. && OnTrack(Car) && Car.speed_mps>8.)
        {
            for(int32 C=0;C<Cars;++C)
            {
                const auto& Other=B.Status[C];
                if(C==Cabin || Other.run_state==SIM_RUN_WITHDRAWN || Other.pit_phase!=SIM_PIT_RACING) continue;
                const double D=Gap(Car,Other), Lateral=FMath::Abs(Other.t-Car.t);
                if(FMath::Abs(Other.speed_mps)<1. && Lateral<=2.8 && D>=14. && D<Best)
                { Best=D; Near=C; }
                if(!OnTrack(Other) || Other.speed_mps<12.) continue;
                if(FMath::Abs(D)<SideGap && Lateral>=1.6 && Lateral<=4.9 && Car.speed_mps>12.)
                { SideGap=FMath::Abs(D); Side=C; }
                if(D>12. && D<AheadGap && Lateral<2.6 && Car.speed_mps>Other.speed_mps+2.7)
                { AheadGap=D; Ahead=C; }
            }
        }
        if(Near!=Hazard) { Hazard=Near; HazardSince=I; }
        if(Near==INDEX_NONE && I-HazardSince>=3*SimFrameHz) AnnouncedHazard=INDEX_NONE;
        if(Near!=INDEX_NONE && Near!=AnnouncedHazard && I-HazardSince>=SimFrameHz/2
            && PlaySpeech(ECall::StoppedAhead,4,I,Cabin,12))
            AnnouncedHazard=Near;
        if(Side!=Alongside)
        {
            if(Side==INDEX_NONE && bCalledAlongside) { Clearing=Alongside; ClearanceSince=I; }
            else Clearing=INDEX_NONE;
            Alongside=Side; AlongsideSince=I; bCalledAlongside=false;
        }
        if(Side!=INDEX_NONE && !bCalledAlongside && I-AlongsideSince>=SimFrameHz/3 &&
            (Near==INDEX_NONE || I-HazardSince<SimFrameHz/2))
            bCalledAlongside=PlayBattle(RadioStories[Cabin],EBattleBeat::Alongside,ECall::RadioAlongside,I,Cabin,Side,SideGap,3);
        if(Clearing!=INDEX_NONE && Side==INDEX_NONE && Near==INDEX_NONE &&
            I-ClearanceSince>=SimFrameHz/2 && I-ClearanceSince<3*SimFrameHz)
        {
            const double Clearance=FMath::Abs(Gap(Car,B.Status[Clearing]));
            if(Clearance>=7. && Car.speed_mps>8. && OnTrack(Car) && Clip<0)
            {
                if(PlayBattle(RadioStories[Cabin],EBattleBeat::Clear,ECall::RadioClear,I,Cabin,Clearing,Clearance,3)) Clearing=INDEX_NONE;
            }
        }
        if(Ahead!=ClosingOn) { ClosingOn=Ahead; ClosingSince=I; }
        if(Ahead!=INDEX_NONE && Side==INDEX_NONE && Near==INDEX_NONE && I-ClosingSince>=2*SimFrameHz)
            PlayBattle(RadioStories[Cabin],EBattleBeat::Closing,ECall::RadioClosing,I,Cabin,Ahead,AheadGap);

        // The observer can offer a measured number instead of repeating
        // "defend": same race lap progress, a verified adjacent position and
        // a stable live time estimate. A valid line interval can corroborate
        // the estimate but an older interval alone never triggers a call.
        if(I%15!=0 || SinceGreen<11*SimFrameHz || Length<=200. || !OnTrack(Car) ||
            Car.speed_mps<15. || Near!=INDEX_NONE || Side!=INDEX_NONE) continue;
        // The direction heard least recently goes first; one read-out per 45 s across both.
        const bool bBehindFirst=HeardRadioGaps[Cabin][1].At<HeardRadioGaps[Cabin][0].At;
        for(int32 Dir:{bBehindFirst ? 1 : -1, bBehindFirst ? -1 : 1})
        {
            const int64 LastRead=FMath::Max(HeardRadioGaps[Cabin][0].At,HeardRadioGaps[Cabin][1].At);
            if(LastRead>=0 && I-LastRead<45*SimFrameHz) break;
            const int32 DirectionIndex=Dir<0 ? 0 : 1;
            auto& State=RadioGaps[Cabin][DirectionIndex];
            auto& Heard=HeardRadioGaps[Cabin][DirectionIndex];
            const int32 Position=int32(Car.position)+Dir;
            for(int32 J=0;J<Cars;++J)
            {
                const auto& Other=B.Status[J];
                if(J==Cabin || int32(Other.position)!=Position || !OnTrack(Other) || Other.speed_mps<15.) continue;
                const double RaceGap=Other.s-Car.s+double(int64(Other.laps)-int64(Car.laps))*Length;
                const double TrackGap=Gap(Car,Other);
                if(FMath::Abs(RaceGap-TrackGap)>.02 || (Dir<0 ? TrackGap : -TrackGap)<7.) break;
                const double Live=Dir<0 ? Behind(Other,Car) : Behind(Car,Other);
                if(!FMath::IsFinite(Live) || Live<.25 || Live>3.5) break;
                if(State.Candidate!=J || I-State.LastSeen>SimFrameHz/2 || FMath::Abs(Live-State.Sample)>.34)
                { State.Candidate=J; State.Sample=Live; State.Since=I; }
                State.LastSeen=I;
                const auto* Battle=RadioStories[Cabin].Find(StoryKey(Cabin,J));
                const bool bAlreadyTalking=Battle && Battle->HeardAt>=0 && I-Battle->HeardAt<10*SimFrameHz;
                if(Clip>=0 || bAlreadyTalking || I-State.Since<2*SimFrameHz) break;

                const double Timing=Dir<0 ? Car.interval_s : Other.interval_s;
                const double Fact=Car.laps>Prev.laps && FMath::IsFinite(Timing) && FMath::Abs(Live-Timing)<.25
                    ? Timing : Live;
                const int32 Slot=GapSlot(Fact);
                // The rounded asset is what the driver actually hears. A fresh report on the same car needs a
                // different spoken number and material movement, and says which way it moved.
                if(Slot<0) break;
                const bool bSame=Heard.Opponent==J && Heard.At>=0 && I-Heard.At<=120*SimFrameHz &&
                    Heard.CarStops==Car.stops && Heard.OppStops==Other.stops;
                if(bSame && (Heard.Slot==Slot || FMath::Abs(Fact-Heard.Seconds)<FMath::Max(.40,Heard.Seconds*.25))) break;
                const ECall Plain=Dir<0 ? ECall::RadioNumGapAhead : ECall::RadioNumGapBehind;
                const int32 Trend=!bSame ? 0 : SlotSeconds(Slot)<SlotSeconds(Heard.Slot) ? -1 : 1;
                ECall Opener=Plain;
                // Stage 2 M: now and then the driver asks for the gap ahead and the engineer answers with the number.
                if(bRadioStrategy && Dir<0 && Trend==0 && (SpeechHash(I,887,VoiceSeed)%3)==0) Opener=Situational(ECall::RadioAskGapAhead);
                if(Trend<0) Opener=Situational(Dir<0 ? ECall::RadioNumGapAheadDown : ECall::RadioNumGapBehindDown);
                else if(Trend>0) Opener=Situational(Dir<0 ? ECall::RadioNumGapAheadUp : ECall::RadioNumGapBehindUp);
                // "Closing" has just been said as its own call.
                if(Dir<0 && Trend<0 && I-LastKind[static_cast<int32>(ECall::RadioClosing)]<20*SimFrameHz) break;
                if(PlayNumber(Opener,Slot,I,Cabin,0))
                {
                    if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
                        VoiceTrace+=FString::Printf(TEXT("voice_fact mode=1 tick=%lld car=%d opponent=%d direction=%d gap_s=%.3f trend=%d prev_gap_s=%.3f prev_tick=%lld cue=%d\n"),
                            I,Cabin+1,J+1,Dir,Fact,Opener==Plain ? 0 : Trend,bSame ? SlotSeconds(Heard.Slot) : -1.,
                            bSame ? Heard.At : int64(-1),int32(Opener));
                    Heard={J,Slot,I,Fact,Car.stops,Other.stops};
                }
                break;
            }
        }

        // Quiet-time facts. Only what the recording shows, never over traffic, and well apart.
        if(Clip>=0 || SinceGreen<25*SimFrameHz || I-LastCall<10*SimFrameHz || I-LastFillerAt<25*SimFrameHz ||
            !RadioCalm(I)) continue;
        if(PendingLapFact.Cue!=INDEX_NONE && I>PendingLapFact.Expires) PendingLapFact={};
        const double Front=Car.tyre_temp_c[0], Rear=Car.tyre_temp_c[1], Window=TyreWindow(Car.compound_id);
        const FLapFact Fact=PendingLapFact;
        int32 Said=INDEX_NONE;
        if(Fact.Cue!=INDEX_NONE && PlaySpeech(static_cast<ECall>(Fact.Cue),1,I,Cabin))
        { Said=Fact.Cue; PendingLapFact={}; }
        else if(HotSince>=0 && I-HotSince>=10*SimFrameHz && PlaySpeech(ECall::RadioTyresHot,1,I,Cabin,150))
            Said=int32(ECall::RadioTyresHot);
        else if(!bTyresGood && !bTyresIn && StintSince>=0 && I-StintSince>=60*SimFrameHz &&
            FMath::Abs(Front-Window)<=8. && FMath::Abs(Rear-Window)<=8. && PlaySpeech(ECall::RadioTyresGood,1,I,Cabin))
        { bTyresGood=true; Said=int32(ECall::RadioTyresGood); }
        else if(EncourageCount<3 && I-LastCall>=30*SimFrameHz && PlaySpeech(ECall::RadioEncourage,1,I,Cabin,100))
        { ++EncourageCount; Said=int32(ECall::RadioEncourage); }
        if(Said!=INDEX_NONE)
        {
            LastFillerAt=I;
            if(!VoiceReportPath.IsEmpty() || !CapturePath.IsEmpty())
                VoiceTrace+=FString::Printf(TEXT("voice_filler tick=%lld car=%d cue=%d pos=%u own_s=%.3f rival_s=%.3f temp_f=%.1f temp_r=%.1f window=%.0f\n"),
                    I,Cabin+1,Said,Car.position,Said==Fact.Cue ? Fact.Own : -1.,Said==Fact.Cue ? Fact.Rival : -1.,
                    Front,Rear,Window);
        }
    }
}

namespace
{
    const TCHAR* AudioSection=TEXT("RaceSpectator.Audio");
    const TCHAR* SubtitleSection=TEXT("RaceSpectator.Subtitles");
    const TCHAR* VolumeKeys[]={TEXT("RadioVolume"),TEXT("CommentaryVolume"),TEXT("CabinVolume"),TEXT("LiveVolume")};
    static_assert(UE_ARRAY_COUNT(VolumeKeys)==static_cast<int32>(ERaceAudioBus::Count));
}

void FRaceAudio::LoadSettings()
{
    if(!GConfig) return;
    GConfig->GetBool(TEXT("RaceSpectator.Speech"),TEXT("TeamRadio"),bRadioEnabled,GGameUserSettingsIni);
    GConfig->GetBool(TEXT("RaceSpectator.Speech"),TEXT("Commentary"),bCommentaryEnabled,GGameUserSettingsIni);
    GConfig->GetBool(AudioSection,TEXT("Muted"),bMuted,GGameUserSettingsIni);
    GConfig->GetBool(AudioSection,TEXT("Surround51"),bSurround,GGameUserSettingsIni);
    GConfig->GetBool(SubtitleSection,TEXT("English"),bEnglishSubtitles,GGameUserSettingsIni);
    GConfig->GetBool(SubtitleSection,TEXT("Japanese"),bJapaneseSubtitles,GGameUserSettingsIni);
    for(int32 I=0;I<UE_ARRAY_COUNT(VolumeKeys);++I)
    {
        float Gain=1.f;
        GConfig->GetFloat(AudioSection,VolumeKeys[I],Gain,GGameUserSettingsIni);
        UserVolumes[I]=FMath::IsFinite(Gain)?FMath::Clamp(Gain,0.f,MaxUserVolume):1.f;
    }
}

void FRaceAudio::SaveSettings() const
{
    if(!GConfig) return;
    GConfig->SetBool(AudioSection,TEXT("Muted"),bMuted,GGameUserSettingsIni);
    GConfig->SetBool(AudioSection,TEXT("Surround51"),bSurround,GGameUserSettingsIni);
    GConfig->SetBool(SubtitleSection,TEXT("English"),bEnglishSubtitles,GGameUserSettingsIni);
    GConfig->SetBool(SubtitleSection,TEXT("Japanese"),bJapaneseSubtitles,GGameUserSettingsIni);
    for(int32 I=0;I<UE_ARRAY_COUNT(VolumeKeys);++I)
        GConfig->SetFloat(AudioSection,VolumeKeys[I],UserVolumes[I],GGameUserSettingsIni);
    GConfig->Flush(false,GGameUserSettingsIni);
}

void FRaceAudio::SetSurround(bool bOn)
{
    if(bOn==bSurround) return;
    bSurround=bOn;
    if(GConfig) GConfig->SetBool(AudioSection,TEXT("Surround51"),bSurround,GGameUserSettingsIni);
    // The procedural wave's channel count is fixed when it is made, so make a new one.
    if(auto* A=Component.Get())
    {
        A->Stop();
        A->DestroyComponent();
    }
    Component.Reset(); Stream.Reset();
    LastQueued=0; bDidPlay=false; LfeA=LfeB=0.f;
    for(auto& V:Voice) V.Front=V.TFront;
    ++SurroundRebuilds;
    CreateOutput();
}

FString FRaceAudio::SurroundReport() const
{
    return FString::Printf(TEXT("surround51=%d\nsurround_blocks=%lld\nsurround_rebuilds=%d\noutput_channels=%d\n"),
        bSurround?1:0,SurroundBlocks,SurroundRebuilds,Stream.IsValid()?Stream->NumChannels:0);
}

void FRaceAudio::SetVolume(ERaceAudioBus Bus,float Gain)
{
    const int32 I=static_cast<int32>(Bus);
    if(I>=0 && I<UE_ARRAY_COUNT(VolumeKeys) && FMath::IsFinite(Gain))
    {
        UserVolumes[I]=FMath::Clamp(Gain,0.f,MaxUserVolume);
        if(GConfig) GConfig->SetFloat(AudioSection,VolumeKeys[I],UserVolumes[I],GGameUserSettingsIni);
    }
}

void FRaceAudio::ToggleRadio()
{
    bRadioEnabled=!bRadioEnabled;
    if(GConfig)
    {
        GConfig->SetBool(TEXT("RaceSpectator.Speech"),TEXT("TeamRadio"),bRadioEnabled,GGameUserSettingsIni);
        GConfig->Flush(false,GGameUserSettingsIni);
    }
}
void FRaceAudio::ToggleCommentary()
{
    bCommentaryEnabled=!bCommentaryEnabled;
    if(GConfig)
    {
        GConfig->SetBool(TEXT("RaceSpectator.Speech"),TEXT("Commentary"),bCommentaryEnabled,GGameUserSettingsIni);
        GConfig->Flush(false,GGameUserSettingsIni);
    }
}

void FRaceAudio::ToggleSubtitle(ERaceSubtitle Language)
{
    bool& Enabled=Language==ERaceSubtitle::English ? bEnglishSubtitles : bJapaneseSubtitles;
    Enabled=!Enabled;
    SaveSettings();
}
void FRaceAudio::ToggleMute()
{
    bMuted=!bMuted;
    Discontinuity();
    SaveSettings();
}
void FRaceAudio::SaveCaptureWave(const FString& Path,const TArray<int16>& PCM)
{
    TArray<uint8> Bytes;
    FMemoryWriter W(Bytes);
    auto Four=[&](const ANSICHAR* P) { W.Serialize(const_cast<ANSICHAR*>(P),4); };
    uint32 Size=uint32(PCM.Num()*2), Riff=Size+36, Fmt=16, SampleRate=Rate, ByteRate=Rate*4;
    uint16 Format=1, Channels=2, Align=4, Bits=16;
    Four("RIFF"); W<<Riff; Four("WAVE"); Four("fmt "); W<<Fmt<<Format<<Channels<<SampleRate<<ByteRate<<Align<<Bits;
    Four("data"); W<<Size; if(Size) W.Serialize(const_cast<int16*>(PCM.GetData()),Size);
    FFileHelper::SaveArrayToFile(Bytes,*Path);
}

void FRaceAudio::Save() const
{
    if(!VoiceReportPath.IsEmpty()) FFileHelper::SaveStringToFile(VoiceCastReport()+VoiceTrace,*VoiceReportPath,FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
    if(CapturePath.IsEmpty() || !bEnabled) return;
    SaveCaptureWave(CapturePath,Capture);
    if(bCaptureStems)
    {
        const FString Base=FPaths::ChangeExtension(CapturePath,TEXT(""));
        SaveCaptureWave(Base+TEXT(".engine.wav"),CaptureEngine);
        SaveCaptureWave(Base+TEXT(".road.wav"),CaptureRoad);
        SaveCaptureWave(Base+TEXT(".other.wav"),CaptureOther);
    }
    const FString Out=FString::Printf(TEXT("blocks=%lld\ntrack_blocks=%d\ncabin_blocks=%d\nmax_voices=%d\n"
        "audible_samples=%lld\nsilent_samples=%lld\npause_blocks=%lld\nhigh_speed_blocks=%lld\n"
        "pa_green_samples=%d\npa_finish_samples=%d\nstart=%d\nfinish=%d\nshift=%d\nfire=%d\n"
        "kerb_blocks=%d\ngravel_blocks=%d\nslide_blocks=%d\nseeks=%d\npeak=%d\ndevice_started=%d\ndevice_frames=%lld\npatches=%d\n"),
        Blocks,TrackBlocks,CabinBlocks,MaxVoices,AudibleSamples,PausedSamples,PausedBlocks,HighSpeedBlocks,
        PA[0].Num(),PA[1].Num(),StartEvents,FinishEvents,ShiftEvents,PopEvents,KerbBlocks,GravelBlocks,SlipBlocks,
        SeekCount,MaxSample,bDidPlay,DeviceSamples,Patches.Num());
    const FString Acoustics=FString::Printf(TEXT("acoustic_walls=%d\nacoustic_bays=%d\nacoustic_cuts=%d\npit_room_blocks=%d\nfence_blocks=%d\ngrid_rev_blocks=%d\n"),
        AcousticWalls.Num(),AcousticBays.Num(),CutCount,PitRoomBlocks,FenceBlocks,GridRevBlocks);
    FString Styles=FString::Printf(TEXT("down_cabin=%d\ndown_track=%d\nup_cabin=%d\nup_track=%d\n"),
        DownCabinEvents,DownTrackEvents,UpCabinEvents,UpTrackEvents);
    for(int32 S=0;S<StyleCount(bRoadSport);++S)
        Styles+=FString::Printf(TEXT("style%d cars=%d blocks=%d shifts=%d texture_samples=%d\n"),
            S,StyleCounts[S],StyleBlocks[S],StyleShifts[S],EngineTexture[S].Num());
    Styles+=FString::Printf(TEXT("radio_samples=%lld\ncommentary_samples=%lld\n"),RadioSamples,CommentarySamples);
    FString Report=Out+Acoustics+Styles+FString::Printf(TEXT("rain_road_blocks=%d\nrain_glass_blocks=%d\nrain_road_peak=%.6f\nrain_glass_peak=%.6f\n"),
        RainRoadBlocks,RainGlassBlocks,RainRoadPeak,RainGlassPeak)+Trace+VoiceCastReport()+VoiceTrace;
    for(const FCaptureTap& Tap:CaptureTaps)
        Report.Appendf(TEXT("engine_tap audio_s=%.3f car=%d style=%d rpm=%.3f trpm=%.3f recorded_rpm=%.3f load=%.5f gear=%d speed=%.4f cabin=%d range=%.4f dop=%.6f target_dop=%.6f rear=%.6f\n"),
            double(Tap.Sample)/Rate,Tap.Car,Tap.Style,Tap.Rpm,Tap.TargetRpm,Tap.RecordedRpm,Tap.Load,Tap.Gear,Tap.Speed,Tap.Cabin,Tap.Range,Tap.Dop,Tap.TargetDop,Tap.Rear);
    for(const FCaptureTiming& Timing:CaptureTimings)
        Report.Appendf(TEXT("audio_generate audio_s=%.6f frames=%d ms=%.6f\n"),double(Timing.Sample)/Rate,Timing.Frames,Timing.Milliseconds);
    FFileHelper::SaveStringToFile(Report,*(CapturePath+TEXT(".txt")));
}
void FRaceAudio::Stop()
{
    if(auto* A=Component.Get()) A->Stop();
    if(auto* W=Stream.Get()) W->ResetRaceAudio();
}
