#pragma once

#include "CoreMinimal.h"
#include "RoadSportRoster.h"

// Road_v2 fitting inputs, in authored axle-centred vehicle cm (+X forward,
// +Y vehicle right, +Z up). Fixed control placements are the existing cabin
// art's source coordinates BEFORE FSculptedShell::Tuck (RoadSculpt.h:113).
// They are not metrology of a real car or proof of runtime clearance.
// The pelvis is a measurement-derived solver seed, never a fit guarantee.
namespace RoadFitV2
{
    enum class EGearbox : uint8 { ManualH4, ManualH6, PaddleCapableAutomatic };

    struct FPedal
    {
        FVector Centre=FVector::ZeroVector;
        // Nominal source pad half extents, not the entire support arm.
        // For Tread/RoundedPanel X is a conservative depth/cant envelope.
        FVector HalfSize=FVector::ZeroVector;
        bool bPresent=false;
    };

    struct FCarFit
    {
        FVector Wheel;
        double WheelRadiusCm;          // Existing RoadCarGrid grip radius.
        FVector Helmet;                // Existing RoadCarGrid head mount.
        FVector Eye;                   // Existing driver camera.
        FVector Selector;              // Manual knob, zero when not manual.
        FVector SeatMin;               // Nominal cushion source envelope.
        FVector SeatMax;
        FVector PelvisCandidate;       // Unverified unscaled V15 fitting seed.
        double RoofOuterMinCm;         // Exact baked exterior upper ray min of
                                       // 3x3 sample at legacy helmet XY +/-10.
        double FloorMinCm;             // Lowest authored footwell section.
        double FloorTopCm;             // Authored central footwell upper range.
        EGearbox Gearbox;
        FPedal Pedals[3];              // Physical left -> right:
                                       // clutch, brake, throttle. No fake pad
                                       // when source does not author one.
        bool bPedalArtRoleMismatch=false;
        FPedal DeadPedal;
        bool IsManual() const { return Gearbox!=EGearbox::PaddleCapableAutomatic; }
        int32 ManualGears() const { return Gearbox==EGearbox::ManualH4?4:Gearbox==EGearbox::ManualH6?6:0; }
    };

    inline constexpr double WheelPitchDeg=-14.;
    inline FPedal Pad(double X,double Y,double Z,double HX,double HY,double HZ)
    { return {FVector(X,Y,Z),FVector(HX,HY,HZ),true}; }

    // Seat bounds are the authored support pad/loft envelope, including nominal
    // bolster widths where applicable, not the backrest or occupant. The V15
    // fitted pelvis lies approx. 10.35 cm above its support pad (GT3Cockpit.cpp
    // adult seat_cushion_pad). Road seed uses central cushion height +10.35,
    // with X within the cushion. Fit MUST be solved against actual roof, seat,
    // wheel, lever and foot contact; low-roof cars may be infeasible at this
    // recline. Do not scale limbs or substitute a seed for measurement.
    //
    // Source: RoadCarGrid.cpp HeadMount/SelectorCentre/Apply/View; geometry
    // per comment below. IDs follow immutable RoadSportRoster::EFamily.
    inline const FCarFit Fits[]={
        // 0 Supra, 1 Nissan Z, 2 Mustang: FCoach::Cabin, RoadCoach.h:697-742.
        // No pedal pads authored in Cabin; legacy parked legs are not pedals.
        {{4,-37,76},16.45,{-42,-37,102},{-24,-37,105},{0,0,0},
         {-63,-60,20},{0,-14,41},{-28,-37,42.35},123.60,15,20,
         EGearbox::PaddleCapableAutomatic,{{},Pad(66.5,-37,31,.82,3.05,3.1),Pad(67.5,-26,26,.65,2.55,5.4)},false,Pad(56.75,-49.5,23.12,3.75,3.3,.25)},
        {{4,-37,76},16.45,{-42,-37,102},{-24,-37,105},{4,0,56},
         {-63,-60,20},{0,-14,41},{-28,-37,42.35},127.35,15,20,
         EGearbox::ManualH6,{Pad(66.5,-47.5,31,.82,3.05,3.1),Pad(66.5,-35.5,31,.82,3.05,3.1),Pad(67.5,-26,27.1,.65,2.55,5.4)},false,{}},
        {{6,-37,74},16.45,{-42,-37,108},{-24,-37,111},{4,0,56},
         {-63,-60,20},{0,-14,41},{-36,-37,50.35},135.71,15,20,
         EGearbox::ManualH6,{Pad(66.5,-49,31,.82,3.05,3.1),Pad(66.5,-36.5,31,.82,3.05,3.1),Pad(69,-25.5,27,.82,2.55,5.4)},false,{}},

        // 3 BMW M2, 4 Cayman: FNewCoach::Cabin, RoadNewCoupeCabin.h:66,
        // 99-121, 270-302. Three pads (clutch/brake/throttle), static art.
        {{6,-37,74},16.45,{-42,-37,108},{-24,-37,111},{2,0,56},
         {-61,-60,19},{-4,-14,40.05},{-36,-37,49.35},135.15,13,18,
         EGearbox::ManualH6,{Pad(64.1,-48,31,.82,3.24,3.5),Pad(63.6,-37,31,.82,3.24,3.5),Pad(67.44,-26,25,.65,3.,5.8)},false,{}},
        {{3.401176712,-37,77.32480013},16.45,{-42,-37,102},{-24,-37,105},{.7,-.65,56},
         {-61,-60,19},{-4,-14,40.05},{-22.8,-37,49.2853},121.78,13,18,
         EGearbox::ManualH6,{Pad(74.5,-48,31,.82,3.24,3.5),Pad(76.5,-37,31,.82,3.24,3.5),Pad(77.5,-26,25,.65,3.,5.8)},false,{}},

        // 5 R8, 6 GT-R: HeroDriverRig and HeroRoadView, RoadHeroCoachSurface.h:17.
        // RoadHeroCabin.h:24-80, 514-585. Tread includes separate fixed dead pedal,
        // not a clutch. Bounds intentionally encompass source pad cant.
        {{28,-36.2,74.3},16.25,{-32,-36.2,102.5},{-26.8,-36.2,102.95},{0,0,0},
         {-53.71,-59.8,24},{-3.81,-12.6,39},{-30,-36.2,44.5},118.58,14.3,23.3,
         EGearbox::PaddleCapableAutomatic,{ {},Pad(72.9,-39.02,32.97,2.20,4.52,4.15),Pad(74.9,-27.1,31.1,3.97,2.77,8.26)},false,
         Pad(76.1,-56.9,34,5.44,4.02,11.90)},
        {{33,-38,83.3},16.25,{-35,-38,113},{-29.8,-38,113.45},{0,0,0},
         {-53.71,-61.6,24},{-3.81,-14.4,39},{-30,-38,44.5},132.01,14.3,23.3,
         EGearbox::PaddleCapableAutomatic,{ {},Pad(72.9,-40.82,32.97,2.11,4.31,3.86),Pad(74.9,-28.9,31.1,3.97,2.75,8.26)},false,
         Pad(76.1,-58.7,34,5.44,4.33,11.90)},

        // 7 Civic FL5, 8 GR86: RoadCivicGr86Art.h:137-160, 438-459, 476-488.
        // Existing art has an elongated pad on the vehicle-LEFT edge; for RHD
        // that remains the driver's left. Do not silently label that art as
        // accelerator. Table positional roles are clutch, brake, throttle;
        // mismatch flag requires explicit physical control-art correction.
        // GR86 has the measured OEM-height v2 mounted control set; FL5 retains
        // its former candidate pending the independent physical pedal solution.
        {{41.5,37,86.6},17.30,{-42,37,109},{-24,37,112},{40,0,75},
         {-67,13,22},{-1.8,61,44.9},{5,37,48.6},136.59,14,21,
         EGearbox::ManualH6,{Pad(89.3,25.7,41,3.1,3.2,.6),Pad(89.4,36.8,40.4,3.1,3.2,.6),Pad(94.5,47.7,39,2.5,5.1,.6)},false,{}},
        {{6,37,74},17.30,{-42,37,102},{-24,37,105},{3.05,0,63.06},
         {-67,13,22},{-1.8,61,44.9},{-36,37,52.2},123.86,14,21,
         EGearbox::ManualH6,{Pad(73.,25.7,41.,2.12,3.1,3.07),Pad(74.,36.8,40.,2.12,3.1,3.07),Pad(76.,47.7,39.,3.07,2.5,4.72)},false,{}},

        // 9 Corvette ZR1, 10 Camaro: GmRoadRig, RoadGmArt.h:10, 165-240,
        // 305-310. Two and three pads respectively; static ovals.
        {{16,-35,77},15.2,{-31,-35,101},{-18,-35,103},{0,0,0},
         {-71,-58,32},{-15,-12,49},{-38,-35,59.35},119.76,25.6,28.5,
         EGearbox::PaddleCapableAutomatic,{ {},Pad(78.,-39,34.5,.70,2.75,3.4),Pad(78.,-31,34.,.70,2.75,5.1)},false,{}},
        {{2,-37,83},16.1,{-48,-37,110},{-34,-37,111},{-1,1,67},
         {-81,-60,32},{-25,-14,49},{-48,-37,59.35},128.58,25.6,28.5,
         EGearbox::ManualH6,{Pad(41.6,-47.8,34,.55,2.75,3.4),Pad(41.6,-37,34,.55,2.75,3.4),Pad(41.6,-26.2,34.5,.55,2.55,5.1)},false,{}},

        // 11 DB11 AMR, 12 MC20: EuroDriverRig/RoadDb11Mc20Cabin.h:2,
        // 32-92, 108-130, 228-230, 300-306. RoundedPanel dimensions:
        // full source depth D=1.38 and lean=.85, not oval radius.
        {{27,-37,79},16.25,{-34,-37,108},{-28.8,-37,108.36},{0,0,0},
         {-36.08,-58.5,34.5},{-5.08,-15.5,48},{-25,-37,52.1},123.87,21,26,
         EGearbox::PaddleCapableAutomatic,{ {},Pad(70,-44.3,29.1,2.23,3.2,5.3),Pad(70,-31,27,2.23,3.2,5.3)},false,{}},
        {{23,-37,74},15.65,{-37,-37,102},{-31.8,-37,102.36},{0,0,0},
         {-36.08,-58.5,29.5},{-5.08,-15.5,44.5},{-25,-37,47.1},111.81,21,26,
         EGearbox::PaddleCapableAutomatic,{ {},Pad(70,-44.3,29.1,2.23,3.2,5.3),Pad(70,-31,27,2.23,3.2,5.3)},false,{}},

        // 13 296 GTB, 14 765LT, 15 Revuelto: RoadAdd4.h:14-27, 32-42,
        // 65-68, 539-551. Column(M) creates the same two RoundedPanel pads
        // as Euro. Seat cushion parameters are unchanged across these three.
        {{19,-37,75.5},15.65,{-36,-37,99},{-30.8,-37,99.36},{0,0,0},
         {-36.08,-58.5,28.5},{-5.08,-15.5,43.5},{-25,-37,46.1},113.60,21,26,
         EGearbox::PaddleCapableAutomatic,{ {},Pad(84,-44.3,31.1,2.23,3.2,5.3),Pad(84,-31,31.5,2.23,3.2,5.3)},false,{}},
        {{15,-37,75},16.,{-33,-37,97},{-27.8,-37,97.36},{0,0,0},
         {-36.08,-58.5,28.5},{-5.08,-15.5,43.5},{-25,-37,46.1},105.93,21,26,
         EGearbox::PaddleCapableAutomatic,{ {},Pad(84,-44.3,31.1,2.23,3.2,5.3),Pad(84,-31,31.5,2.23,3.2,5.3)},false,{}},
        {{18,-37,75},15.9,{-35,-37,98},{-29.8,-37,98.36},{0,0,0},
         {-36.08,-58.5,28.5},{-5.08,-15.5,43.5},{-25,-37,46.1},110.94,21,26,
         EGearbox::PaddleCapableAutomatic,{ {},Pad(84,-44.3,31.1,2.23,3.2,5.3),Pad(84,-31,31.5,2.23,3.2,5.3)},false,{}},

        // 16 Charger: RoadAdd4.h:377-395, 483-488, 539-551.
        // Current project trim's 426 Hemi 4MT (not an assertion about original
        // movie car); three stationary embossed source pads.
        {{8,-37,86},18.6,{-42,-37,108},{-36.8,-37,108.36},{2,0,65},
         {-46,-61,31},{3,-13,48.5},{-28,-37,58.35},137.94,22,30,
         EGearbox::ManualH4,{Pad(62,-46,37,1.6,4,3),Pad(62,-35,37,1.6,4,3),Pad(62,-24,33,1.6,2.6,8)},false,{}}
    };
    static_assert(UE_ARRAY_COUNT(Fits)==RoadSportRoster::FamilyCount);
    // RFIT-backed static candidates only. Unresolved families retain legacy
    // until an adult can physically fit. Candidate geometry still requires
    // real neutral/dynamic QA; never a blanket visual or collision pass.
    struct FSeatCandidate { bool bPresent=false; FVector H{},Translation{},BackPivot{};double Recline=0.; };
    inline const FSeatCandidate SeatFits[]={
        {true,{-28,-37,42.35},{8,0,-8.},{-48,-37,38.3},10}, // Supra source measured toe-pocket and supported adult candidate
        {true,{-28,-37,42.35},{0,0,0},{-49.4565,-37,38.1621},10}, // Z independently moulded seat, real mounted controls
        {true,{-28,-37,42.35},{8,0,-8.162},{-49.4565,-37,38.1621},0}, // Mustang measured low seat, real mounted controls
        {true,{-36,-37,49.2853},{0,0,0},{-65.7166,-37,32.2161},0},
        {true,{-22.8,-37,49.2853},{0,0,0},{-65.7166,-37,32.2161},30}, // Cayman approved measured rake/telescope, seat and mounted operators
        {true,{-14,-36.2,38.0354936},{16,0,-6},{-37.516846,-36.2,39.},5}, // R8 exact low-profile seat candidate
        {true,{-18,-38,44.0355},{12,0,0},{-37.9479,-38,39},0},
        {true,{5,37,48.6},{0,0,0},{-51.7425,37,38.6},0}, // FL5 independently moulded adult seat, approved approximate interior
        {true,{-18,36.15,39.2},{0,0,0},{-51.7425,37,38.6},26},
        {true,{-22,-35,42.85},{16,0,-16.5},{-71,-35,32.},15}, // ZR1 compact mounted controls and independently supported GT1-like seat
        {true,{-48,-37,45.2999789},{0,0,-14},{-74.000054,-37,39.400002},0}, // Camaro measured low-profile visual seat
        {true,{-21,-37,40.35},{0,0,0},{-36.08,-37,34.5},0}, // DB11 source measured adult fit
        {true,{-9,-37,40.35},{16,0,-6.75},{-42.0112,-37,12.3354},25}, // MC20 exact brake/gas neutral seat and true footrest candidate
        {true,{-9,-37,40.35},{0,0,0},{-42.,-37,12.3354},25}, // 296 measured mounted carbon seat
        {true,{-9,-37,38.35},{0,0,0},{-42.,-37,12.3354},30}, // 765LT measured low carbon shell
        {true,{-9,-37,38.35},{0,0,0},{-42.,-37,12.3354},25}, // Revuelto measured sport seat
        {true,{-28,-37,57.69},{0,0,0},{-41.00005,-37,41.25},15}
    };
    static_assert(UE_ARRAY_COUNT(SeatFits)==RoadSportRoster::FamilyCount);
    inline const FSeatCandidate* FindSeat(int32 Family)
    {return RoadSportRoster::IsFamily(Family)&&SeatFits[Family].bPresent?&SeatFits[Family]:nullptr;}

    // Match the actual support location authored by each family, rather than
    // rotating every pedal about one arbitrary point. The Euro/Add4 panel-only
    // models and missing plates have estimated visual pivots (not physics).
    inline FVector VisualPedalPivot(int32 Family,int32 K,const FVector& Centre,const FVector& Half)
    {
        using namespace RoadSportRoster;
        if(Family==Supra)return K==2?FVector(70.5,Centre.Y,20.5):FVector(70.5,Centre.Y,47.5);
        if(Family==Mustang)return FVector(K==2?71.:70.5,Centre.Y,47.5);
        if(Family<3)return FVector(54.,Centre.Y,Centre.Z+9.);
        if(Family==M2)return K==2?FVector(71.5,Centre.Y,18.45):FVector(71.5,Centre.Y,45.);
        if(Family==Cayman)return K==2?FVector(55.,Centre.Y,Centre.Z-9.):FVector(52.4,Centre.Y,Centre.Z+2.1);
        if(Family==Gr86)return FVector(85.5,Centre.Y,48.);
        if(Family==Civic)return K==2?FVector(59.,Centre.Y,Centre.Z-3.):FVector(56.2,Centre.Y,Centre.Z+5.);
        if(Family==Zr1)return FVector(91.,Centre.Y,47.);
        if(Family==Camaro)return FVector(53.,Centre.Y,47.);
        if(Family==R8||Family==Gtr)
        {
            if(K==2)return Centre-FVector(0.,0.,8.26);
            const double HalfH=Family==R8?4.15:3.86;
            return FVector(72.9+.31*(HalfH+7.76)+6.1,Centre.Y,32.97+HalfH+7.76);
        }
        if(Family==Charger)return FVector(72.,Centre.Y,52.);
        return Centre+FVector(2.,0.,K==2?-Half.Z:Half.Z+6.);
    }
    inline const FCarFit* Find(int32 Family)
    { return RoadSportRoster::IsFamily(Family)?&Fits[Family]:nullptr; }
}
