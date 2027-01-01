#include "RaceQaViews.h"

#include "FormulaGrid.h"
#include "GT3Cockpit.h"
#include "RoadCarGrid.h"
#include "RoadDriverFitV2.h"
#include "TrackMesh.h"

namespace RaceQaViews
{
namespace
{
struct FArtView { const TCHAR* Name; double From, FromT, Height, To, ToT; float Lens; };
static constexpr FArtView Views[] = {
    {TEXT("gate"), 4108.0,-15.0,6.0, 0.0,0.0,25.f},
    {TEXT("stands"), 4032.0, 8.0, 9.0,3980.0,-32.0,24.f},
    {TEXT("crowdclose"), 3937.0,-24.0,3.0,3937.0,-34.0,35.f},
    {TEXT("local-turn1"), 109.,-1.,5.5,144.,-21.,25.f},
    {TEXT("local-final"), 3929.,-3.,4.0,3974.,-20.,25.f},
    {TEXT("local-pit-straight"), 3902.,-18.,8.8,3990.,1.,24.f},
    {TEXT("fast"), 1057.0, 6.0,10.0,1102.0,-20.0,25.f},
    {TEXT("woodfast"), 1062.0,-5.0,10.5,1112.0,-29.0,27.f},
    {TEXT("servicefast"), 1110.0,-85.0,32.0,1110.0,-48.0,24.f},
    {TEXT("serviceback"), 2570.0,-88.0,32.0,2570.0,-51.0,24.f},
    {TEXT("woodinside"), 2478.0,-8.0,11.2,2546.0,24.0,25.f},
    {TEXT("woodridge"), 3294.0,-8.0,12.0,3337.0,-22.0,26.f},
    {TEXT("woodstands"), 4032.0,8.0,9.0,3980.0,-32.0,24.f},
    {TEXT("meadow"), 690.0,-9.0,10.2,755.0,1.0,25.f},
    {TEXT("cornersign"), 1432.0,-2.0,2.6,1468.0,-12.0,30.f},
    {TEXT("dustview"), 1450.0,0.0,3.5,1496.0,8.0,32.f},
    {TEXT("smokeview"), 935.0,-8.0,3.0,979.0,-1.0,32.f},
    {TEXT("pitcrew"), 3858.0,3.0,3.2,3892.0,22.0,28.f},
    {TEXT("garage-low"), 3887.0,20.0,1.5,3895.0,33.0,24.f},
    {TEXT("acoustic-canopy"), 3885.0,30.0,1.8,3895.0,20.0,25.f},
    {TEXT("acoustic-fence"), 1080.0,-28.0,1.70,1090.0,-3.0,26.f},
    {TEXT("garage-overview"), 3862.0,8.0,21.0,3895.0,26.0,23.f},
    {TEXT("paddock"), 3858.0,22.0,24.0,3892.0,62.0,24.f},
    {TEXT("paddock-back"), 3892.0,110.0,16.0,3892.0,58.0,26.f},
    {TEXT("paddock-low"), 3858.0,59.0,1.7,3900.0,63.0,28.f},
    {TEXT("marshal"), 555.0,-6.0,2.6,598.0,-23.0,30.f},
    {TEXT("tyrerun1"), 1462.0,-5.0,3.0,1520.0,-20.0,30.f},
    {TEXT("tyrerun2"), 2842.0,-5.0,3.0,2880.0,-20.0,30.f},
    {TEXT("edgefast"), 1100.0,-9.0,2.7,1110.0,-13.5,31.f},
    {TEXT("edgehairpin"), 3315.0,-5.5,3.3,3325.0,-8.4,30.f},
    {TEXT("edgelast"), 3518.0,4.0,3.6,3532.0,10.4,29.f},
    {TEXT("wallinside"), 2490.0,5.0,7.5,2537.0,17.0,24.f},
    {TEXT("divider"), 40.0,-7.0,5.5,70.0,11.0,23.f},
    {TEXT("railclose"), 1090.0,-15.0,3.1,1103.0,-22.0,30.f},
    {TEXT("railend"), 1254.0,-14.0,4.1,1270.0,-22.4,29.f},
    {TEXT("back"), 2508.0, 4.0,10.0,2565.0,-24.0,24.f},
    {TEXT("hairpin"), 3294.0, -8.0,12.0,3337.0,-22.0,26.f},
    {TEXT("wall"), 3952.0,-9.0,3.5,3973.0,-23.0,24.f},
    {TEXT("wallpit"), 110.0,12.0,6.5,142.0,24.0,24.f},
    {TEXT("wallhp"), 3313.0,-13.5,3.4,3331.0,-22.0,31.f},
    // Trackside furniture (docs/trackside-furniture.md): flag posts, banners and the added fence.
    {TEXT("flagpostR"), 1538.0,-4.0,1.7,1562.0,-19.4,32.f},
    {TEXT("flagpostL"), 1538.0,4.0,1.7,1562.0,19.4,32.f},
    {TEXT("fencebanner"), 1668.0,-3.0,2.3,1706.0,-15.8,30.f},
    {TEXT("fenceleft"), 1480.0,3.0,2.0,1520.0,15.8,30.f},
    {TEXT("hairpinfence"), 3200.0,-7.0,4.0,3262.0,-15.8,28.f},
    // Venue-liveliness-2 stage 2: a paved corner exit, the fixed rigs toward the backdrop, the screens.
    {TEXT("gravelexit"), 1203.0,-8.0,2.4,1212.0,-13.0,32.f},
    {TEXT("rig1"), 290.0,30.0,7.0,184.0,0.0,45.f},
    {TEXT("rig2"), 520.0,30.0,7.0,450.0,0.0,45.f},
    {TEXT("rig8"), 1900.0,29.0,7.0,1883.0,0.0,45.f},
    {TEXT("rig13"), 3050.0,29.5,7.0,3020.0,0.0,45.f},
    {TEXT("rig15"), 3510.0,28.0,7.0,3345.0,0.0,45.f},
    {TEXT("rig16"), 3740.0,29.5,7.0,3630.0,0.0,45.f},
    {TEXT("backmedia"), 3650.0,-4.0,6.0,3725.0,74.0,35.f},
    {TEXT("backkiosk"), 4070.0,-34.0,4.5,4096.0,-52.0,30.f},
    {TEXT("backbank"), 1690.0,-46.0,6.0,1712.0,-60.0,30.f},
    {TEXT("screenstand"), 3978.0,-38.0,4.0,3978.0,47.0,50.f},
    {TEXT("screenterrace"), 144.0,-36.0,4.0,194.0,-34.0,50.f},
    {TEXT("screenbank"), 1720.0,-45.0,4.5,1702.0,43.0,50.f},
    {TEXT("screenhairpin"), 3345.0,-48.0,4.5,3412.0,-37.0,50.f},
    // Course ground (docs/course-ground): straight down for repeats and seams, and close to the asphalt.
    {TEXT("topstraight"), 2540.0,0.0,240.0,2540.6,0.0,25.f},
    {TEXT("topclose"), 2540.0,0.0,40.0,2540.2,0.0,25.f},
    {TEXT("topfield"), 2540.0,-150.0,240.0,2540.6,-150.0,25.f},
    {TEXT("topentry"), 3240.0,0.0,40.0,3240.2,0.0,25.f},
    {TEXT("toprunoff"), 1206.0,-10.0,40.0,1206.2,-10.0,25.f},
    {TEXT("nearroad"), 2540.0,-5.0,1.6,2556.0,0.0,35.f},
    {TEXT("nearentry"), 3236.0,5.0,1.6,3252.0,0.0,35.f},
    {TEXT("nearverge"), 1538.0,-3.0,2.2,1552.0,-12.0,35.f},
    {TEXT("screenback"), 3425.0,-20.0,4.0,3412.0,-37.0,30.f},
};

void RoadCar(const FScene& S, FPose& P)
{
    if (S.bRoadRace && S.Name.StartsWith(TEXT("road")) && S.Cars.Num())
    {
        const auto& Body=S.Cars[FMath::Clamp(S.ShotCar,0,S.Cars.Num()-1)];
        FVector Eye(690.,-405.,135.),Target(10.,0.,62.);
        if(S.Name==TEXT("roadside")) Eye=FVector(10.,-800.,120.);
        if(S.Name==TEXT("roadrear")) Eye=FVector(-680.,-414.,150.);
        if(S.Name==TEXT("roadsquarefront")) Eye=FVector(820.,0.,114.);
        if(S.Name==TEXT("roadsquarerear")) Eye=FVector(-820.,0.,132.);
        if(S.Name==TEXT("roadcabin"))
        {
            FRoadCarGrid::View(S.ShotCar,true,Eye,Target);
            Target=FVector(91.,-27.,63.);
        }
        P.Focal=S.Name==TEXT("roadcabin") ? 13.5f : 32.f;
        if(const auto* Fit=RoadFitV2::Find(RoadSportRoster::FamilyBySlot(S.ShotCar)))
        {
            const double Side=FMath::Sign(Fit->Wheel.Y);
            if(S.Name==TEXT("roadhuman")){Eye=FVector(Fit->PelvisCandidate.X+43.,-Side*25.,Fit->PelvisCandidate.Z+48.);Target=Fit->PelvisCandidate+FVector(17.,0.,35.);P.Focal=15.f;}
            if(S.Name==TEXT("roadshift")){Eye=FVector(Fit->Selector.X-29.,-Side*34.,Fit->Wheel.Z+20.);Target=Fit->Selector+FVector(6.,Side*10.,5.);P.Focal=20.f;}
            if(S.Name==TEXT("roadfeet")){Eye=FVector(Fit->Wheel.X+20.,Fit->Wheel.Y-Side*10.,Fit->FloorTopCm+22.);Target=FVector(Fit->Wheel.X+43.,Fit->Wheel.Y,Fit->FloorTopCm+9.);P.Focal=12.f;}
        }

        // Script-only fixture for press photos. Match perspective by changing
        // the physical camera, never by squeezing or skewing a render.
        // roadphoto / roadphotorear, range cm, height cm, yaw deg, aim height, mm.
        const bool bRearPhoto=S.Name.StartsWith(TEXT("roadphotorear,"));
        if(bRearPhoto || S.Name.StartsWith(TEXT("roadphoto,")))
        {
            TArray<FString> Fields;
            S.Name.ParseIntoArray(Fields,TEXT(","),false);
            if(Fields.Num()==6&&Fields[1].IsNumeric()&&Fields[2].IsNumeric()&&
               Fields[3].IsNumeric()&&Fields[4].IsNumeric()&&Fields[5].IsNumeric())
            {
                const double Distance=FMath::Clamp(FCString::Atod(*Fields[1]),420.,6500.);
                const double Yaw=FMath::DegreesToRadians(FMath::Clamp(FCString::Atod(*Fields[3]),-22.,22.));
                Eye=FVector((bRearPhoto?-1.:1.)*Distance*FMath::Cos(Yaw),Distance*FMath::Sin(Yaw),
                    FMath::Clamp(FCString::Atod(*Fields[2]),24.,360.));
                Target.Z=FMath::Clamp(FCString::Atod(*Fields[4]),10.,155.);
                P.Focal=FMath::Clamp(FCString::Atof(*Fields[5]),20.f,285.f);
            }
        }
        P.Loc=Body.TransformPosition(Eye);
        P.Rot=(Body.TransformPosition(Target)-P.Loc).Rotation();
    }
}

void Formula(const FScene& S, FPose& P)
{
    if (S.bFormulaRace && S.Name.StartsWith(TEXT("formula")) && S.Cars.Num())
    {
        const FTransform& Body=S.Cars[0];
        FVector At(10.,0.,48.);
        FVector From(840.,-485.,154.);
        P.Focal=34.f;
        if (S.Name==TEXT("formulaside")) { From=FVector(25.,754.,110.); P.Focal=25.f; }
        if (S.Name==TEXT("formularear")) { From=FVector(-660.,-570.,160.); P.Focal=32.f; }
        if (S.Name==TEXT("formulapod")) { From=FVector(299.,355.,155.); At=FVector(-10.,0.,49.); P.Focal=38.f; }
        if (S.Name==TEXT("formulaeye")) { FFormulaGrid::View(0,From,At); P.Focal=15.4f; }
        P.Loc=Body.TransformPosition(From);
        P.Rot=(Body.TransformPosition(At)-P.Loc).Rotation();
    }
}

void Gt3Front(const FScene& S, FPose& P)
{
    if ((S.Name.StartsWith(TEXT("gt3front")) || S.Name.StartsWith(TEXT("gt3square"))))
    {
        const bool bSquare=S.Name.StartsWith(TEXT("gt3square"));
        const int32 C=FCString::Atoi(*S.Name.Mid(bSquare ? 9 : 8))-1;
        if(S.Cars.IsValidIndex(C))
        {
            const FTransform& Body=S.Cars[C];
            P.Loc=Body.TransformPosition(bSquare ? FVector(668.,0.,69.) : FVector(668.,-130.,118.));
            P.Rot=bSquare ? Body.TransformRotation(FRotator(0.,180.,0.).Quaternion()).Rotator() : (Body.TransformPosition(FVector(92.,0.,65.))-P.Loc).Rotation();
            P.Focal=bSquare ? 42.f : 35.f;
        }
    }
}

void Gt3Feet(const FScene& S, FPose& P)
{
    if (S.Name.StartsWith(TEXT("gt3feet")))
    {
        const int32 C=FCString::Atoi(*S.Name.Mid(7))-1;
        FVector Eye,Target;
        if(S.Cars.IsValidIndex(C) && S.Cockpit.FeetView(C,Eye,Target))
        {
            const auto& Body=S.Cars[C];
            P.Loc=Body.TransformPosition(Eye);
            P.Rot=Body.TransformRotation((Target-Eye).Rotation().Quaternion()).Rotator();
            P.Focal=16.f;
        }
    }
}

void Gt3Human(const FScene& S, FPose& P)
{
    if(S.Name.StartsWith(TEXT("gt3human")))
    {
        const int32 C=FCString::Atoi(*S.Name.Mid(8))-1;
        FVector Eye,Target;
        if(S.Cars.IsValidIndex(C) && S.Cockpit.FigureInspectView(C,Eye,Target))
        {
            const auto& Body=S.Cars[C];P.Loc=Body.TransformPosition(Eye);
            P.Rot=Body.TransformRotation((Target-Eye).Rotation().Quaternion()).Rotator();P.Focal=16.f;
        }
    }
}

void Gt3Parts(const FScene& S, FPose& P)
{
    if ((S.Name.StartsWith(TEXT("gt3pipe")) || S.Name.StartsWith(TEXT("gt3wheel"))))
    {
        const bool bPipe=S.Name.StartsWith(TEXT("gt3pipe"));
        const int32 C=FCString::Atoi(*S.Name.Mid(bPipe?7:8))-1;
        if(S.Cars.IsValidIndex(C))
        {
            const auto& Body=S.Cars[C];
            const bool bCentre=C%3==1;
            FVector Target(120.,-89.,35.), Obs(166.,-248.,63.);
            if(bPipe)
            {
                Target=bCentre ? FVector(-228.,0.,41.) : FVector(82.,-94.,27.);
                Obs=bCentre ? FVector(-397.,37.,70.) : FVector(46.,-230.,52.);
            }
            P.Loc=Body.TransformPosition(Obs);
            P.Rot=(Body.TransformPosition(Target)-P.Loc).Rotation();
            P.Focal=bPipe?55.f:49.f;
        }
    }
}

void Reference(const FScene& S, FPose& P)
{
    // Perspective QA cameras matched to representative real-car photo angles.
    // They are scripted only and never change broadcast or free-look controls.
    if (S.Name.StartsWith(TEXT("qaref")))
    {
        TArray<FString> Tokens;
        S.Name.ParseIntoArray(Tokens,TEXT("_"));
        if(Tokens.Num()==3)
        {
            const int32 C=FCString::Atoi(*Tokens[2])-1;
            if(S.Cars.IsValidIndex(C))
            {
                const auto& Body=S.Cars[C];
                const FString& Tag=Tokens[1];
                const bool bCentre=C%3==1, bBMW=C%3==2;
                const bool bOther=Tag==TEXT("right") || Tag==TEXT("portalt");
                const double Side=((bBMW != bOther) ? 1. : -1.);
                FVector Focus(0.,0.,62.), From(340.,-630.,135.);
                float Lens=34.f;
                if(Tag==TEXT("left") || Tag==TEXT("right")) { From=FVector(0.,(Tag==TEXT("left")?-1.:1.)*705.,115.); Lens=46.f; }
                else if(Tag==TEXT("front")) { From=FVector(520.,-355.,150.); Focus.X=35.; }
                else if(Tag==TEXT("rear")) { From=FVector(-560.,C%3==1?-148.:305.,156.); Focus.X=-65.; Lens=40.f; }
                else if(Tag==TEXT("aftleft") || Tag==TEXT("aftright"))
                {
                    // Opposed inspection cuts at equal focal length, not a
                    // reflection of one side. No change to the live director.
                    const double QuarterSide=Tag==TEXT("aftleft")?-1.:1.;
                    From=FVector(-515.,QuarterSide*295.,112.);
                    Focus=FVector(-170.,QuarterSide*67.,49.);
                    Lens=50.f;
                }
                else if(Tag==TEXT("port") || Tag==TEXT("portalt") || Tag==TEXT("portoblique"))
                {
                    const double SideX=bBMW?82.:-25.;
                    Focus=bCentre?FVector(-225.,0.,40.):FVector(SideX,Side*94.,26.);
                    From=bCentre?FVector(-389.,Tag==TEXT("portoblique")?-72.:12.,68.)
                                :FVector(SideX+(Tag==TEXT("portoblique")?(bBMW?-82.:61.):4.),Side*250.,bBMW?46.:57.);
                    Lens=43.f;
                }
                P.Loc=Body.TransformPosition(From);
                P.Rot=(Body.TransformPosition(Focus)-P.Loc).Rotation();
                P.Focal=Lens;
            }
        }
    }
}

void Gt3Side(const FScene& S, FPose& P)
{
    if (S.Name.StartsWith(TEXT("gt3side")))
    {
        const int32 C=FMath::Clamp(FCString::Atoi(*S.Name.Mid(7))-1,0,S.Cars.Num()-1);
        FVector Eye,Target;
        if(S.Cars.IsValidIndex(C) && S.Cockpit.View(C,Eye,Target))
        {
            const auto& Body=S.Cars[C];
            const FVector Near=Eye+FVector(65.0,Eye.Y>0.0 ? -200.0 : 200.0,28.0);
            P.Loc=Body.TransformPosition(Near);
            P.Rot=(Body.TransformPosition(Target+FVector(-43.0,Eye.Y>0.0 ? -30.0 : 30.0,0.0))-P.Loc).Rotation();
            P.Focal=29.f;
        }
    }
}

void Flank(const FScene& S, FPose& P)
{
    // Any class, from beside and a little behind: "gt3flankl7" / "gt3flankr7". For stills of smoke, dust and sparks.
    if (S.Name.StartsWith(TEXT("gt3flank")))
    {
        const int32 C=FMath::Clamp(FCString::Atoi(*S.Name.Mid(9))-1,0,S.Cars.Num()-1);
        if (S.Cars.IsValidIndex(C))
        {
            const FTransform Flat(FRotator(0.,S.Cars[C].Rotator().Yaw,0.),S.Cars[C].GetLocation());
            const double Side=S.Name.Mid(8,1)==TEXT("r") ? 1. : -1.;
            P.Loc=Flat.TransformPosition(FVector(-250.,Side*1050.,190.));
            P.Rot=(Flat.TransformPosition(FVector(-260.,0.,45.))-P.Loc).Rotation();
            P.Focal=26.f;
        }
    }
}

void Gt3Shift(const FScene& S, FPose& P)
{
    if (S.Name.StartsWith(TEXT("gt3shift")))
    {
        const int32 C=FMath::Clamp(FCString::Atoi(*S.Name.Mid(8))-1,0,S.Cars.Num()-1);
        FVector Eye,Target;
        if(S.Cars.IsValidIndex(C) && S.Cockpit.ShiftView(C,Eye,Target))
        {
            const auto& Body=S.Cars[C];
            P.Loc=Body.TransformPosition(Eye);
            P.Rot=Body.TransformRotation((Target-Eye).Rotation().Quaternion()).Rotator();
            P.Focal=31.f;
        }
    }
}

void Gt3Dash(const FScene& S, FPose& P)
{
    if (S.Name.StartsWith(TEXT("gt3dash")))
    {
        const int32 C=FMath::Clamp(FCString::Atoi(*S.Name.Mid(7))-1,0,S.Cars.Num()-1);
        FVector Eye,Target;
        if(S.Cars.IsValidIndex(C) && S.Cockpit.InstrumentView(C,Eye,Target))
        {
            const auto& Body=S.Cars[C];
            P.Loc=Body.TransformPosition(Eye);
            P.Rot=Body.TransformRotation((Target-Eye).Rotation().Quaternion()).Rotator();
            P.Focal=29.f;
        }
    }
}

void Gt3Rear(const FScene& S, FPose& P)
{
    if (S.Name.StartsWith(TEXT("gt3rear")))
    {
        const int32 C=FMath::Clamp(FCString::Atoi(*S.Name.Mid(7))-1,0,S.Cars.Num()-1);
        if(S.Cars.IsValidIndex(C))
        {
            const FTransform& Body=S.Cars[C];
            P.Loc=Body.TransformPosition(FVector(-660.0,165.0,127.0));
            P.Rot=(Body.TransformPosition(FVector(-164.0,0.0,73.0))-P.Loc).Rotation();
            P.Focal=39.f;
        }
    }
}

void RoadSection(const FScene& S, FPose& P)
{
    if (S.Name == TEXT("road") && S.bVenueReady)
    {
        P.Loc = S.Track.ToUe(3225.0,-12.0,12.0);
        P.Rot = (S.Track.ToUe(3281.0,0.0,0.8) - P.Loc).Rotation();
        P.Focal = 25.f;
    }
}
}

void Venue(const FScene& S, FPose& P)
{
    if (S.Name == TEXT("on") && S.bVenueReady)
    {
        P.Loc = S.Track.ToUe(S.Track.StartFinishS + 21.0,-49.0,26.0);
        P.Rot = (S.Track.ToUe(S.Track.StartFinishS - 45.0,6.0,3.5) - P.Loc).Rotation();
        P.Focal = 22.f;
    }
    if (S.bVenueReady && S.Track.PitEntry.Valid() &&
        (S.Name==TEXT("pitentry-driver") || S.Name==TEXT("pitentry-overview")))
    {
        const auto& Pit=S.Track.PitEntry;
        const bool bDriver=S.Name==TEXT("pitentry-driver");
        const double EyeS=FMath::Lerp(Pit.Begin,Pit.End,bDriver?.23:.39);
        const double AimS=FMath::Lerp(Pit.Begin,Pit.End,.60);
        P.Loc=S.Track.ToUe(EyeS,Pit.Centre(EyeS)+(bDriver?0.:-13.),bDriver?1.35:18.5);
        P.Rot=(S.Track.ToUe(AimS,Pit.Centre(AimS),0.)-P.Loc).Rotation();
        P.Focal=bDriver?28.f:30.f;
    }
    if (S.bVenueReady && S.Name.StartsWith(TEXT("at_")))
    {
        // at_FROMS_FROMT_HEIGHT_TOS_TOT_LENS: any place of the course, for a look at the whole lap.
        TArray<FString> F;
        S.Name.ParseIntoArray(F, TEXT("_"));
        if (F.Num() == 7)
        {
            P.Loc = S.Track.ToUe(FCString::Atod(*F[1]), FCString::Atod(*F[2]), FCString::Atod(*F[3]));
            P.Rot = (S.Track.ToUe(FCString::Atod(*F[4]), FCString::Atod(*F[5]), 0.0) - P.Loc).Rotation();
            P.Focal = FCString::Atof(*F[6]);
        }
    }
    if (S.bVenueReady)
    {
        for (const FArtView& View : Views)
            if (S.Name==View.Name)
            {
                P.Loc=S.Track.ToUe(View.From,View.FromT,View.Height);
                P.Rot=(S.Track.ToUe(View.To,View.ToT,S.Name.StartsWith(TEXT("edge")) ? 0.12 : 2.0)-P.Loc).Rotation();
                P.Focal=View.Lens;
                break;
            }
    }
}

void Cars(const FScene& S, FPose& P)
{
    RoadCar(S, P);
    Formula(S, P);
    Gt3Front(S, P);
    Gt3Feet(S, P);
    Gt3Human(S, P);
    Gt3Parts(S, P);
    Reference(S, P);
    Gt3Side(S, P);
    Flank(S, P);
    Gt3Shift(S, P);
    Gt3Dash(S, P);
    Gt3Rear(S, P);
    RoadSection(S, P);
}
}
