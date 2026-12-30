#pragma once

#include "CoreMinimal.h"
#include "SpectatorBodyMesh.h"
#include "FormulaAdultGeometry.h"
#if !UE_BUILD_SHIPPING
#include "FormulaAdultTurnClip.h"
#include "FormulaHumanTurnHarness.h"
#include "FormulaCC0RaisedOrigin.h"
#endif

#if !UE_BUILD_SHIPPING
#define CC0_ORIGIN_BEGIN(Name,Mesh) const int32 Name##I=(Mesh).I.Num(),Name##V=(Mesh).P.Num()
#define CC0_ORIGIN_END(Name,Mesh,Role,Kind,Side,...) if(RaisedOrigin)RaisedOrigin->Record(Mesh,FormulaCC0RaisedOrigin::ERole::Role,FormulaCC0RaisedOrigin::EKind::Kind,int32(Side),Name##I,Name##V,TArray<double>{__VA_ARGS__})
#else
#define CC0_ORIGIN_BEGIN(Name,Mesh)
#define CC0_ORIGIN_END(Name,Mesh,Role,Kind,Side,...)
#endif

// Included by FormulaGrid.cpp only.
// Original AX-26 single-seater. +X points along the nose, Z=0 is the road.
// A single opaque, vertex-painted surface per moving assembly, no tick rebuilding.
namespace FormulaArt
{
    const FColor Carbon(30,33,39,215), Inlet(8,10,14,235), Satin(56,61,71,125);
    const FColor Alloy(184,187,189,119), White(230,235,238,94), Rubber(36,35,38,233);
    const FColor Glass(20,46,71,40), Flash(255,185,39,99);
    const FVector X(1,0,0), Y(0,1,0), Z(0,0,1);
    const FColor Film(16,23,34,95), Cloth(39,43,53,240), Cobalt(30,125,228,98);
    const FColor Copper(209,151,88,119), Graphite(83,87,95,126), Signal(239,58,44,92);
    using SpectatorBody::FMesh;
    using SpectatorBody::FSection;

    // Flat contact band and rolled tyre shoulders, then a recessed centre-lock
    // rim, vented barrel, split spokes and moulded sidewall compound rings.
    FMesh MakeWheel(bool bFront,int32 Side)
    {
        FMesh M;
        const double R=bFront ? 35.25 : 35.5;
        const double W=bFront ? 14. : 18.75;
        const FVector2D Profile[]={{-W+.7,22.3},{-W,24.},{-W,30.},{-W+.45,R-2.2},{-W+1.2,R-.8},
            {-W+2.4,R-.2},{-W+4.,R},{0.,R},{W-4.,R},{W-2.4,R-.2},{W-1.2,R-.8},{W-.45,R-2.2},{W,30.},{W,24.},{W-.7,22.3}};
        M.Skin(UE_ARRAY_COUNT(Profile),64,[&](int32 J,double A){
            return FVector(Profile[J].Y*FMath::Cos(A),Profile[J].X,Profile[J].Y*FMath::Sin(A));
        },Rubber,false,true);
        // Inside the sidewall: recessed brake drum, split-spoke face and
        // forged lip. All rotating hardware remains within the tyre width.
        const FVector Axis=Side*Y;
        M.Ring(-Axis*2.25,22.94,W-2.86,Carbon,64);
        M.Ring(Axis*(W-5.27),21.7,.11,Inlet,56);
        M.Ring(Axis*(W-5.05),16.95,.09,Graphite,48);
        M.Ring(Axis*(W-4.88),12.,.12,Carbon,36);
        const FVector2D Rim[]={{W-5.,21.65},{W-1.2,21.45},{W-.38,21.8},{W-.34,22.7},{W-1.,23.25}};
        M.Patch(UE_ARRAY_COUNT(Rim),64,[&](int J,int K){
            const double A=Side*2.*PI*K/64.;
            return Axis*Rim[J].X+FVector(FMath::Cos(A),0,FMath::Sin(A))*Rim[J].Y;
        },Graphite,true);
        const auto Arc=[&](double Radius,double Width,double Start,double Extent,double Axial,FColor Colour,int Count) {
            M.Patch(2,Count,[&](int J,int K){
                const double A=Start+Side*Extent*K/(Count-1);
                return FVector(FMath::Cos(A),0,FMath::Sin(A))*(Radius+J*Width)+Axis*(W+Axial);
            },Colour);
        };
        const FColor Compound(235,189,86,211);
        Arc(22.32,.39,0.,2.*PI,-.25,Alloy,65);
        Arc(23.70,.32,0.,2.*PI,.025,Graphite,65);
        Arc(29.06,.63,0.,2.*PI,.048,Compound,65);
        Arc(30.12,.28,0.,2.*PI,.022,Compound,65);
        const FVector Hub=Axis*(W-2.9);
        for(int K=0;K<8;++K)
        {
            const double A=2.*PI*K/8.;
            const FVector D(FMath::Cos(A),0,FMath::Sin(A));
            const FVector E(-D.Z,0,D.X);
            M.Rod(Hub+3.*D,Hub+13.*D,1.64,Graphite,9,.77);
            for(double S:{-1.,1.})
                M.Rod(Hub+11.5*D,Hub+21.4*D+S*3.6*E+Axis*1.4,1.03,Satin,8,.8);
            M.Rod(Hub+6.2*D,Hub+6.2*D+Axis*1.65,.53,Alloy,8);
        }
        M.Ring(Hub,6.6,1.37,Carbon,32);
        M.Ring(Hub+1.1*Axis,4.43,.66,Copper,12);
        M.Ring(Hub+1.6*Axis,3.0,.53,Graphite,16);
        M.Ring(Hub+1.96*Axis,2.17,.4,Inlet,16);
        // The class name and compound chevrons, tangent to the
        // sidewall. These rotate with the mesh, not a camera-facing decal.
        for(double Base:{0.,double(PI)})
        {
            for(double H:{-.96,.96}) Arc(25.55,1.78,Base+Side*(H-.25),.50,.07,Compound,9);
            const auto Point=[&](double U,double V) {
                const double A=Base+Side*(U-.5*21.)/26.42;
                return Axis*(W+.081)+FVector(FMath::Sin(A),0,FMath::Cos(A))*(24.59+V*3.62);
            };
            const auto Stroke=[&](double U,double V,double U1,double V1) {
                M.Line(Point(U+.74*V,V),Point(U1+.74*V1,V1),Axis,.84,Compound);
            };
            // F1
            Stroke(6.3,0.,6.3,1.); Stroke(6.3,1.,10.,1.); Stroke(6.3,.52,9.2,.52);
            Stroke(13.4,0.,13.4,1.); Stroke(13.4,1.,12.1,.74);
        }
        return M;
    }

    // Every blade has a closed airfoil section. The centre spoon, tips and
    // spanwise sweep are modelled rather than painting a stripe across a slab.
    void Wing(FMesh& M,bool bRear,FColor Paint,FColor Trim)
    {
        const double Span=bRear ? 56.5 : 73.;
        for(int32 Blade=0;Blade<3;++Blade)
        {
            // Independent slots: arrange the flap leading edges above the
            // trailing edges without crossing the neighbouring element.
            const double Chord=bRear ? (Blade ? 12. : 21.) : (Blade ? 13.5 : 24.);
            M.Skin(37,24,[&](int32 J,double T){
                const double F=(J-18)/18.;
                const double Tip=F*F;
                const double Angle=bRear ? .27+.23*Blade : .12+.19*Blade;
                const double U=.5*(1.-FMath::Cos(T));
                const double Leading=bRear ? (Blade==0?-202.:Blade==1?-219.:-228.)
                                           : (Blade==0?293.:Blade==1?273.:262.);
                const double H=bRear ? 67.+Blade*8.7+3.1*Tip :
                    6.5+4.85*Blade+(6.8+1.6*Blade)*Tip-2.7*Tip*Tip;
                return FVector(Leading-Chord*U*FMath::Cos(Angle)-(bRear ? 1.4 : 9.)*Tip,Span*F,
                    H+Chord*(U*U*FMath::Sin(Angle)+.051*FMath::Sin(T)*(1.32-U)));
            },Blade==1 ? Paint : Carbon);
        }
        for(double S:{-1.,1.})
        {
            const double D=S*(Span-.35);
            if (bRear)
            {
                // Upper wing endplate and its narrow curved lower return.
                M.Loft({{-243,.41,74,92,D},{-239,.86,65,94,D},{-225,1.,62,94,D},
                    {-210,.85,62,92,D},{-202,.72,67,89,D},{-201,.39,69,83,D}},Paint,.4);
                M.Loft({{-242,.52,54,65,D},{-238,.88,52,68,D},{-219,.95,51,65,D},
                    {-208,.91,49,67,D},{-203,.62,60,69,D}},Carbon,.53);
                M.Rod({-240,D,92.8},{-212,D,91.5},1.02,Trim,10,.62);
                M.Rod({-214,7*S,32},{-220,9*S,69},2.65,Carbon,12,.6);
                M.Rod({-198,7*S,31},{-211,9*S,67.5},1.92,Carbon,12,.57);
                M.Rod({-238.,D,58.},{-241.,D,66.},.96,Film);
                for(int K=0;K<4;++K)
                    M.Rod({-238.9-.7*K,D,58.+1.8*K},{-239.4-.7*K,D,59.2+1.8*K},.56,Signal);
                M.Line({-238.,D+1.1*S,68.},{-212.,D+1.1*S,68.},S*Y,1.34,Trim);
            }
            else
            {
                // A narrow fence, a broad swept footplate and the outboard
                // wave are one assembly, not wedges perched on the tyre.
                M.Loft({{223,.47,10,16,D},{228,.84,7,27,D},{239,.88,6,31,D},
                    {249,.85,6,31,D},{262,.83,6,26,D},{278,.65,7,18,D},{285,.33,9,13,D}},Carbon,.56);
                M.Skin(20,18,[&](int32 J,double T){
                    const double F=J/19.;
                    const double U=.5*(1.-FMath::Cos(T));
                    const double Rise=4.7*FMath::Exp(-60.*FMath::Square(F-.86));
                    return FVector(284.-6.*F-(58.-9.*F)*U,S*(71.+20.*F),
                        6.+Rise+2.7*FMath::Pow(1.-F,4.)+1.65*U*U+1.08*FMath::Sin(T));
                },Carbon);
                M.Loft({{228,.84,22,27,D},{239,1.02,27,31,D},{249,1.04,27,31,D},
                    {262,.98,22,26,D},{278,.72,15,18,D}},Paint,.55);
                M.Rod({269,S*7,8},{262,S*7,24},1.75,Carbon,10,.68);
                for(double K:{21.,38.,54.,66.})
                {
                    const double T=FMath::Square(K/Span);
                    M.Rod({269.-9.*T,K*S,8.+5.*T},{262.-9.*T,K*S,17.25+7.5*T},.57,Graphite,8,.77);
                    M.Rod({263.-9.*T,K*S,16.+8.*T},{254.-9.*T,K*S,20.+8.7*T},.53,Graphite,8,.71);
                }
                M.Rod({235.,D,29.9},{256.,D,27.8},.65,Trim,8,.85);
            }
        }
    }

    void Suspension(FMesh& M,double S,bool bFront)
    {
        const double Hub=bFront ? 170. : -170.;
        const double W=S*(bFront ? 70. : 60.);
        const double End=bFront ? 198. : -192.;
        const double Start=bFront ? 123. : -129.;
        const double Inner=S*(bFront ? 10. : 8.);
        for(double Level:{22.,43.})
        {
            const FVector Outer(Hub,W,Level);
            M.Rod({End,Inner,bFront ? Level-5. : Level-8.},Outer,2.7,Carbon,12,.37);
            M.Rod({Start,Inner,Level-1.5},Outer,2.8,Carbon,12,.4);
            M.Rod(Outer-3.*S*Y,Outer,1.36,Satin);
        }
        M.Rod({Start+5.,Inner,48.},{Hub,W,22.},1.58,Satin,10,.63);
        M.Rod({Hub-8.,Inner,33.},{Hub-6.,W,33.},1.95,Carbon,9,.54);
        M.Rod({Hub,W,20.},{Hub,W,47.},3.65,Satin);
        if(!bFront) M.Rod({Hub,0,35.},{Hub,W,35.},1.98,Satin);
    }

    // The cockpit is a void between left/right rails, not a dark ellipse on a roof.
    void Cockpit(FMesh& M,FColor Paint,FColor Trim,FMesh* Interior=nullptr,bool bAdult=false
#if !UE_BUILD_SHIPPING
        ,FormulaAdultTurn::FContext* Turn=nullptr,FormulaCC0RaisedOrigin::FContext* RaisedOrigin=nullptr
#endif
        )
    {
#if !UE_BUILD_SHIPPING
        if(RaisedOrigin&&(RaisedOrigin->bTurnTypedOnly?!(Turn&&Interior&&bAdult):(Turn||Interior||bAdult))){RaisedOrigin->bInvalid=true;RaisedOrigin=nullptr;}
#endif
        FMesh& Cushion=Interior?Interior[0]:M;
        FMesh& Back=Interior?Interior[1]:M;
        FMesh& UpperPad=Interior?Interior[2]:M;
        FMesh& Harness=Interior?Interior[3]:M;
        if(bAdult)
        {
            using namespace FormulaAdultGeometry;
            Support(Cushion,AdultCushionP,AdultCushionI,Cloth);
            Support(Back,AdultBackP,AdultBackI,Cloth);
            #if !UE_BUILD_SHIPPING
            if(Turn&&Turn->bVisualTurnPreview)FormulaHumanTurnHarness::Fixed(Harness,Flash,Alloy,Turn->bVisualSixPointPreview);
            else
#endif
            Support(Harness,AdultHarnessP,AdultHarnessI,Flash);
            Support(UpperPad,AdultFeetP,AdultFeetI,Carbon);
            CC0_ORIGIN_BEGIN(AdultColumn,M);
            M.Rod({48,0,57},{59,0,49},2.5,Carbon,16);
            CC0_ORIGIN_END(AdultColumn,M,Column,Rod,0,48,0,57,59,0,49,2.5,16,1);
        }
        else
        {
            CC0_ORIGIN_BEGIN(OldCushion,Cushion);
            Cushion.Loft({{-45,24,11,31},{11,26,10,30},{65,24,10,34}},Inlet,.42);
            CC0_ORIGIN_END(OldCushion,Cushion,LegacyCushion,Loft,0,.42,24,-45,24,11,31,0,11,26,10,30,0,65,24,10,34,0);
            CC0_ORIGIN_BEGIN(OldBack,Back);
            Back.Oval({-11,0,42},{19,20,19},Carbon);
            Back.Oval({-13,0,49},{12,19,10},Carbon);
            CC0_ORIGIN_END(OldBack,Back,LegacyBack,Group,0,-11,0,42,19,20,19,-13,0,49,12,19,10);
            CC0_ORIGIN_BEGIN(ColumnOld,M);
            M.Rod({50,0,49},{35,0,55},2.5,Carbon);
            CC0_ORIGIN_END(ColumnOld,M,Column,Rod,0,50,0,49,35,0,55,2.5,9,1);
        }
        for(double S:{-1.,1.})
        {
            const int32 RailStart=M.I.Num();
            CC0_ORIGIN_BEGIN(RailOld,M);
            M.Loft({{-49,10,18,61,17*S},{-30,7,15,62,22*S},{8,5.,14,56,24*S},
                {40,6,13,54,23*S},{59,10,11,55,18*S},{68,12,13,54,14*S}},Paint,.49);
            CC0_ORIGIN_END(RailOld,M,Rail,Loft,S,.49,24,-49,10,18,61,17*S,-30,7,15,62,22*S,8,5,14,56,24*S,40,6,13,54,23*S,59,10,11,55,18*S,68,12,13,54,14*S);
            #if !UE_BUILD_SHIPPING
            if(Turn)Turn->Capture(M,RailStart,FormulaAdultTurn::EPart::Rail);
#endif
            if(bAdult)FormulaAdultGeometry::Relieve(M,RailStart);
#if !UE_BUILD_SHIPPING
            if(Turn)Turn->Mark(M,RailStart,FormulaAdultTurn::EPart::Rail);
#endif
            if(!bAdult)
            {
                CC0_ORIGIN_BEGIN(LinerOld,UpperPad);
                UpperPad.Loft({{-39,7.,52,70,16*S},{-26,6.,53,69,18*S},{-8,4.,52,65,20*S},
                    {6,3.5,53,59,21*S},{20,2.5,53,56,22*S}},Carbon);
                CC0_ORIGIN_END(LinerOld,UpperPad,Liner,Loft,S,.72,24,-39,7,52,70,16*S,-26,6,53,69,18*S,-8,4,52,65,20*S,6,3.5,53,59,21*S,20,2.5,53,56,22*S);
                // Shoulder pads meet the moving sleeves below the cockpit rim.
                CC0_ORIGIN_BEGIN(ShoulderOld,Back);
                Back.Oval({-10.,13.1*S,49.6},{6.9,5.25,6.13},Cloth,18);
                CC0_ORIGIN_END(ShoulderOld,Back,LegacyShoulder,Oval,S,-10,13.1*S,49.6,6.9,5.25,6.13,18);
                CC0_ORIGIN_BEGIN(HarnessOld,Harness);
                Harness.Rod({-10,7*S,61},{10,5*S,35},2.3,Flash,9,.56);
                CC0_ORIGIN_END(HarnessOld,Harness,LegacyHarness,Rod,S,-10,7*S,61,10,5*S,35,2.3,9,.56);
            }
            CC0_ORIGIN_BEGIN(HaloRear,M);
            M.Rod({-28,21*S,56},{-36,22*S,80},2.91,Carbon);
            CC0_ORIGIN_END(HaloRear,M,HaloRearRod,Rod,S,-28,21*S,56,-36,22*S,80,2.91,9,1);
            // Mirror pod, separate glass and a fork from the tub and deck.
            M.Rod({39,25*S,53.},{39.,43*S,58.8},1.17,Carbon,12,.52);
            M.Rod({40.,52*S,50.},{38.,48*S,59.},1.35,Carbon,12,.65);
            M.Loft({{32.8,10.4,58.5,65.,47*S},{34.,11.2,58.,65.7,47*S},
                {38.,11.25,58.2,65.5,47*S},{41.,10.5,59.,65.,47*S},
                {43.,9.8,60.,63.9,47*S}},Carbon,.46);
            M.Loft({{32.58,9.66,59.1,64.58,47*S},{32.95,9.75,59.1,64.58,47*S}},Glass,.53);
            M.Loft({{34.,11.,64.5,65.9,47*S},{38.,11.09,64.1,65.9,47*S},
                {42.42,9.9,62.9,64.77,47*S}},Paint,.57);
            M.Rod({42.3,54*S,61.8},{43.37,54*S,61.8},1.11,Graphite,12,.63);
            M.Rod({43.4,54*S,61.8},{43.5,54*S,61.8},.76,Alloy,12,.57);
        }
        // Halo ring with two continuous rear legs and the flattened centre pillar.
        CC0_ORIGIN_BEGIN(HaloRing,M);
        M.Skin(35,12,[](int32 Row,double A){
            const double T=(Row-17)*1.93/17.;
            const FVector D(FMath::Cos(T),FMath::Sin(T),0);
            return FVector(-15.+64.*D.X,23.5*D.Y,80.+4.*D.X)+
                D*(2.95*FMath::Cos(A))+Z*(2.24*FMath::Sin(A));
        },Carbon);
        CC0_ORIGIN_END(HaloRing,M,HaloRing,Skin,0,35,12,-15,64,23.5,80,4,2.95,2.24,1.93);
        // The narrow central aerofoil blends into a wide T at the crown.
        // Vary the section in Z to avoid the exposed square top of a loft.
        CC0_ORIGIN_BEGIN(HaloPillar,M);
        M.Skin(13,20,[](int J,double A) {
            const double F=J/12.;
            const double Foot=FMath::Pow(1.-F,6.);
            const double Head=FMath::Pow(F,9.);
            const double T=3.25+1.72*Foot+.43*Head;
            return FVector(53.35-4.7*F+T*FMath::Cos(A),(.91+1.86*Foot+4.48*Head)*FMath::Sin(A),52.+32.*F);
        },Carbon);
        CC0_ORIGIN_END(HaloPillar,M,HaloPillar,Skin,0,13,20,53.35,4.7,52,32,3.25,1.72,.43,.91,1.86,4.48,6,9);
        CC0_ORIGIN_BEGIN(HaloAccent,M);
        M.Skin(35,8,[](int J,double A) {
            const double T=(J-17)*1.93/17.;
            const FVector D(FMath::Cos(T),FMath::Sin(T),0);
            return FVector(-15.+64.*D.X,23.5*D.Y,80.+4.*D.X)+D*(2.81+.32*FMath::Cos(A))+Z*(.24+.31*FMath::Sin(A));
        },Paint);
        CC0_ORIGIN_END(HaloAccent,M,HaloAccent,Skin,0,35,8,-15,64,23.5,80,4,2.81,.32,.24,.31,1.93);
        CC0_ORIGIN_BEGIN(RollLight,M);
        M.Rod({-37.,-14.,96.},{-37.,14.,96.},1.03,Flash,12,.74);
        CC0_ORIGIN_END(RollLight,M,RollLight,Rod,0,-37,-14,96,-37,14,96,1.03,12,.74);
    }

    void Number(FMesh& M,int32 ID)
    {
        // Original raised stencil, lying along the formed nose. Viewed from the front.
        const uint8 Digits[]={0x3f,6,0x5b,0x4f,0x66,0x6d,0x7d,7,0x7f,0x6f};
        const FVector2D Points[]={{-3,-6},{3,-6},{3,0},{3,6},{-3,6},{-3,0}};
        for (int32 D=0;D<(ID>9?2:1);++D)
        {
            const double Offset=ID<10 ? 0. : D ? 4.2 : -4.2;
            auto OnNose=[&](int32 J) {
                const double U=Points[J].Y, V=-Points[J].X-Offset;
                return FVector(159+U,V,47.9-.094*U-.011*V*V);
            };
            const int32 N=ID>9 && !D ? ID/10 : ID%10;
            const auto OnPlate=[&](int J,double S) {
                const double H=-Points[J].Y;
                const double W=Points[J].X+Offset+.15*H-(ID==1 ? 3. : 0.);
                return FVector(-225.+S*1.21*W,S*57.25,79.+H*1.18);
            };
            if(N==1) for(double S:{-1.,1.})
                M.Line(OnPlate(1,S)+FVector(-3.68*S,0.,-2.21),OnPlate(1,S)+FVector(.36*S,0.,-.16),S*Y,2.67,White);
            for(int32 J=0;J<7;++J) if (Digits[N] & (1<<J))
            {
                const int L=J==6?5:J, R=J==6?2:(J+1)%6;
                M.Rod(OnNose(L),OnNose(R),1.05,White,9,.74);
                for(double S:{-1.,1.})
                    M.Line(OnPlate(L,S),OnPlate(R,S),S*Y,2.72,White);
            }
        }
    }

    FMesh Chassis(FColor Paint,FColor Trim,int32 ID,FMesh* Interior=nullptr,bool bAdult=false
#if !UE_BUILD_SHIPPING
        ,FormulaAdultTurn::FContext* Turn=nullptr,FormulaCC0RaisedOrigin::FContext* RaisedOrigin=nullptr
#endif
        )
    {
        FMesh M;
#if !UE_BUILD_SHIPPING
        if(RaisedOrigin&&(RaisedOrigin->bTurnTypedOnly?!(Turn&&Interior&&bAdult):(Turn||Interior||bAdult))){RaisedOrigin->bInvalid=true;RaisedOrigin=nullptr;}
#endif
        // Ground effects floor, diffuser throat, stepped deck and dorsal engine cover.
        M.Loft({{-239,43,21,23},{-221,49,15,21},{-180,50,8,17},{-129,55,6,15},
            {-110,75,5,12},{-30,77,4.7,10},{69,74,4.7,10},{92,71,5,10},
            {105,54,5,9},{117,22,5,8}},Carbon,.35);
        for(double K:{-40.,-21.,0.,21.,40.})
            M.Loft({{-239,.55,11,22,K},{-214,.85,6,19,K},{-181,.55,6,13,K}},Satin,.47,12);
        CC0_ORIGIN_BEGIN(RearTub,M);
        M.Loft({{-223,8,20,31},{-201,13,17,42},{-147,19,12,52},{-105,28,9,64},
            {-62,30,9,72},{-41,27,10,72},{-27,25,12,64},{-25,19,18,49}},Paint);
        CC0_ORIGIN_END(RearTub,M,RearTub,Loft,0,.72,24,-223,8,20,31,0,-201,13,17,42,0,-147,19,12,52,0,-105,28,9,64,0,-62,30,9,72,0,-41,27,10,72,0,-27,25,12,64,0,-25,19,18,49,0);
        CC0_ORIGIN_BEGIN(EngineCover,M);
        M.Loft({{-194,1.24,35,46},{-166,2.2,43,59},{-108,5,51,75},
            {-73,10,57,87},{-58,12,61,92},{-49,13,62,94},{-43,12.5,65,94}},Paint,.89);
        CC0_ORIGIN_END(EngineCover,M,EngineCover,Loft,0,.89,24,-194,1.24,35,46,0,-166,2.2,43,59,0,-108,5,51,75,0,-73,10,57,87,0,-58,12,61,92,0,-49,13,62,94,0,-43,12.5,65,94,0);
        CC0_ORIGIN_BEGIN(DorsalTrim,M);
        M.Loft({{-174,.8,47,69},{-145,.93,56,81},{-70,1.2,69,91},{-49,1.1,77,92}},Trim,.41,14);
        CC0_ORIGIN_END(DorsalTrim,M,DorsalTrim,Loft,0,.41,14,-174,.8,47,69,0,-145,.93,56,81,0,-70,1.2,69,91,0,-49,1.1,77,92,0);
        // Rolled intake lip surrounds a split throat. Keep the bulkhead
        // behind the helmet; the previous black disc covered the opening.
        CC0_ORIGIN_BEGIN(AirboxLip,M);
        M.Loft({{-53,11,73,92},{-45,13.7,74,94.},{-42,13.8,74,94}},Carbon,.72,36);
        CC0_ORIGIN_END(AirboxLip,M,AirboxLip,Loft,0,.72,36,-53,11,73,92,0,-45,13.7,74,94,0,-42,13.8,74,94,0);
        CC0_ORIGIN_BEGIN(AirboxSkin,M);
        M.Skin(3,36,[](int J,double T){
            return FVector(-42.+6.*J,(13.8-.5*J)*FMesh::Round(FMath::Cos(T),.72),
                84.+.45*J+(10.-.55*J)*FMesh::Round(FMath::Sin(T),.72));
        },Paint,false);
        CC0_ORIGIN_END(AirboxSkin,M,AirboxSkin,Skin,0,3,36,-42,6,13.8,.5,.72,84,.45,10,.55,0);
        CC0_ORIGIN_BEGIN(AirboxMouth,M);
        M.Mouth({-30,12.8,76,93.8},{-29.3,11.95,76.8,93.},{-41.9,9.2,78.,92.},Trim,.72);
        CC0_ORIGIN_END(AirboxMouth,M,AirboxMouth,Mouth,0,-30,12.8,76,93.8,0,-29.3,11.95,76.8,93,0,-41.9,9.2,78,92,0,.72);
        CC0_ORIGIN_BEGIN(AirboxBrace,M);
        for (double S:{-1.,1.}) M.Rod({-30.1,5.3*S,76.3},{-30.,1.45*S,93.2},.38,Graphite,8);
        CC0_ORIGIN_END(AirboxBrace,M,AirboxBrace,Group,0,-30.1,5.3,76.3,-30,1.45,93.2,.38,8,1);
        CC0_ORIGIN_BEGIN(RollSupport,M);
        M.Rod({-36,0,92},{-37,0,96},1.72,Carbon);
        CC0_ORIGIN_END(RollSupport,M,RollSupport,Rod,0,-36,0,92,-37,0,96,1.72,9,1);
        CC0_ORIGIN_BEGIN(RollAccent,M);
        M.Rod({-37,-14,96},{-37,-8,96},1.05,Film,14,.72);
        M.Rod({-37,8,96},{-37,14,96},1.05,Film,14,.72);
        CC0_ORIGIN_END(RollAccent,M,RollAccent,Group,0,-37,-14,96,-37,-8,96,-37,8,96,-37,14,96,1.05,14,.72);
        // Heat-discoloured sleeve and a recessed pipe, seen from behind.
        M.Rod({-200,0,39},{-216,0,40.5},5.05,Graphite,32);
        M.Skin(4,36,[](int J,double A) {
            return FVector(-216.-4.5*J,5.28*FMath::Cos(A),40.5+.5*J+5.28*FMath::Sin(A));
        },Alloy,false);
        M.Mouth({-229.5,5.28,36.72,47.28},{-229.75,4.93,37.07,46.93},{-216.4,4.68,35.9,45.26},Copper,1.);
        M.Skin(2,36,[](int J,double A) {
            return FVector(-217.-J,5.39*FMath::Cos(A),40.61+.11*J+5.39*FMath::Sin(A));
        },Copper,false);
        M.Loft({{-238,4,23,32},{-230,5,21,32},{-213,6,20,34}},Carbon,.45);
        for(int32 J=0;J<4;++J) M.Rod({-238.2,-2.8,24.+J*2},{-238.2,2.8,24.+J*2},.7,FColor(157,21,29,90));
        // High tub, spoon-shaped nose, raised shoulders and a narrow tip.
        const int32 NoseStart=M.I.Num();
        CC0_ORIGIN_BEGIN(NoseHull,M);
        M.Loft({{47,24,8,46},{55,27,7,54},{75,28,7,56},{99,25,8,54},{125,21,14,51},
            {158,17,19,47.8},{190,14,22,44.8},{217,12,22,39},{245,10,19,32},
            {269,9,14,25},{279,7,13,21},{282,4,14,19}},Paint,.55,32);
        CC0_ORIGIN_END(NoseHull,M,NoseHull,Loft,0,.55,32,47,24,8,46,0,55,27,7,54,0,75,28,7,56,0,99,25,8,54,0,125,21,14,51,0,158,17,19,47.8,0,190,14,22,44.8,0,217,12,22,39,0,245,10,19,32,0,269,9,14,25,0,279,7,13,21,0,282,4,14,19,0);
        #if !UE_BUILD_SHIPPING
        if(Turn)Turn->Capture(M,NoseStart,FormulaAdultTurn::EPart::Nose);
#endif
        if(bAdult)FormulaAdultGeometry::Relieve(M,NoseStart,true);
#if !UE_BUILD_SHIPPING
        if(Turn)Turn->Mark(M,NoseStart,FormulaAdultTurn::EPart::Nose);
        CC0_ORIGIN_BEGIN(CowlOld,M);
        if(Turn)
        {
            constexpr double F=(53.3-48.)/9.;
            M.Loft({{53.3,21.-F,48.+3.*F,54.+2.*F},{57,20,51,56},{78,16,54,56.7},{122,7,50,51.9},
                {135,3.,49,50.8}},Trim,.63);
        }
        else
#endif
        M.Loft({{48,21,48,54},{57,20,51,56},{78,16,54,56.7},{122,7,50,51.9},
            {135,3.,49,50.8}},Trim,.63);
        CC0_ORIGIN_END(CowlOld,M,Cowl,Loft,0,.63,24,48,21,48,54,0,57,20,51,56,0,78,16,54,56.7,0,122,7,50,51.9,0,135,3,49,50.8,0);
        M.Loft({{180,4,43,46.1},{206,4,38,42.5},{244,3.4,25,33.1},{275,2.9,17,23.5}},Trim,.68);
        // Small antenna with a shrouded base. Keep it behind the race number.
        M.Rod({112.,0.,51.7},{112.,0.,54.},1.18,Graphite);
        M.Rod({112.,0.,54.},{111.5,0.,65.8},.27,Carbon,8);
        Number(M,ID);
        for(double S:{-1.,1.})
        {
            // Wide inlet lip over an undercut leading corner; dark lower tunnel.
            const int32 LowerPodStart=M.I.Num();
            CC0_ORIGIN_BEGIN(LowerPod,M);
            M.Loft({{-136,10,12,25,27*S},{-110,15,11,28,32*S},{-86,19,10,33,36*S},
                {-47,23,11,39,39*S},{-5,23,13,43,41*S},{16,20,18,45,40*S},
                {27,18,23,46,39*S},{35,15,26,43,38*S}},Carbon,.63);
            CC0_ORIGIN_END(LowerPod,M,LowerPod,Loft,S,.63,24,-136,10,12,25,27*S,-110,15,11,28,32*S,-86,19,10,33,36*S,-47,23,11,39,39*S,-5,23,13,43,41*S,16,20,18,45,40*S,27,18,23,46,39*S,35,15,26,43,38*S);
            #if !UE_BUILD_SHIPPING
            if(Turn)Turn->Capture(M,LowerPodStart,FormulaAdultTurn::EPart::LowerPod);
#endif
            if(bAdult)FormulaAdultGeometry::Relieve(M,LowerPodStart);
#if !UE_BUILD_SHIPPING
            if(Turn)Turn->Mark(M,LowerPodStart,FormulaAdultTurn::EPart::LowerPod);
#endif
            const int32 UpperPodStart=M.I.Num();
            CC0_ORIGIN_BEGIN(UpperPod,M);
            M.Loft({{-133,7,21,27,28*S},{-104,14,21,33,34*S},{-73,22,24,38,39*S},
                {-32,25,27,45,44*S},{4,25,30,49,45*S},{24,26,32,51,45*S},{37,25.4,33,51.6,44.5*S}},Paint,.61,36);
            CC0_ORIGIN_END(UpperPod,M,UpperPod,Loft,S,.61,36,-133,7,21,27,28*S,-104,14,21,33,34*S,-73,22,24,38,39*S,-32,25,27,45,44*S,4,25,30,49,45*S,24,26,32,51,45*S,37,25.4,33,51.6,44.5*S);
            #if !UE_BUILD_SHIPPING
            if(Turn)Turn->Capture(M,UpperPodStart,FormulaAdultTurn::EPart::UpperPod);
#endif
            if(bAdult)FormulaAdultGeometry::Relieve(M,UpperPodStart);
#if !UE_BUILD_SHIPPING
            if(Turn)Turn->Mark(M,UpperPodStart,FormulaAdultTurn::EPart::UpperPod);
#endif
            // Open forward-facing pod. The lower edge sweeps back into
            // the undercut and the upper blade rolls over a dark tunnel.
            #if !UE_BUILD_SHIPPING
            const int32 IntakeStart=M.I.Num();
#endif
            CC0_ORIGIN_BEGIN(IntakeLip,M);
            M.Skin(6,36,[&](int J,double A){
                const double U=J/5.;
                const double V=FMesh::Round(FMath::Sin(A),.61);
                return FVector(37.+U*(20.+3.*V),S*(44.5-U)+(25.4-2.*U)*FMesh::Round(FMath::Cos(A),.61),
                    42.3+1.1*U+V*(9.3-1.6*U)+.95*FMath::Sin(PI*U));
            },Paint,false);
            CC0_ORIGIN_END(IntakeLip,M,IntakeLip,Skin,S,6,36,37,20,3,44.5,25.4,2,42.3,1.1,9.3,1.6,.95,.61,0);
#if !UE_BUILD_SHIPPING
            if(Turn){Turn->Capture(M,IntakeStart,FormulaAdultTurn::EPart::Intake);Turn->Mark(M,IntakeStart,FormulaAdultTurn::EPart::Intake);}
#endif
            CC0_ORIGIN_BEGIN(IntakeInner,M);
            M.Patch(2,36,[&](int J,int K){
                const double A=2.*PI*K/36.;
                const double V=FMesh::Round(FMath::Sin(A),.61);
                return FVector(J?57.8:57.+3.*V,S*43.5+(23.4-.8*J)*FMesh::Round(FMath::Cos(A),.61),
                    43.4+V*(7.7-1.*J));
            },Carbon,true);
            M.Mouth({57.8,22.6,36.7,50.1,S*43.5},{57.3,21.6,37.65,49.25,S*43.5},
                {37.12,17.8,36.9,47.9,S*43.5},Graphite,.61);
            CC0_ORIGIN_END(IntakeInner,M,IntakeInner,Group,S,2,36,57.8,57,3,43.5,23.4,.8,43.4,7.7,1,.61,57.8,22.6,36.7,50.1,S*43.5,57.3,21.6,37.65,49.25,S*43.5,37.12,17.8,36.9,47.9,S*43.5);
            M.Rod({38.,S*54.,37.},{38.,S*54.,48.},.51,Satin);
            M.Loft({{-100,1.4,24,27,47*S},{-74,2.,28,32,60.4*S},{-36,2.2,33,38,68.5*S},
                {4,1.7,39,43,69.6*S},{23,1.55,42,46,70.45*S},{38,1.38,44,47,69.3*S},
                {53,.81,45.9,47.9,67.15*S}},Trim,.57);
            M.Loft({{-110,.9,6,10,73*S},{-92,1.,6,14,75*S},{38,1.,6,14,75*S},
                {74,1.,7,16,73*S},{98,.8,8,25,64*S}},Carbon,.46);
            for (double T:{36.,49.,61.})
                M.Loft({{52,.7,6,8,T*S},{83,.75,6,15,(T+2)*S},{106,.68,8,26,(T+3)*S}},Satin,.48,12);
            // Tapered cooling louvres face the airbox, inside the shoulder line.
            for(int32 K=0;K<6;++K)
            {
                const double U=-43.-5.5*K;
                const double H=43.22+.17*(U+43.);
                M.Rod({U,41*S,H},{U-2.6,50*S,H-.81},.93,Carbon,9,.33);
            }
            Suspension(M,S,true); Suspension(M,S,false);
        }
        Wing(M,true,Paint,Trim); Wing(M,false,Paint,Trim);
        Cockpit(M,Paint,Trim,Interior,bAdult
#if !UE_BUILD_SHIPPING
            ,Turn,RaisedOrigin
#endif
            );
#if !UE_BUILD_SHIPPING
        if(RaisedOrigin&&!RaisedOrigin->Verify(M))RaisedOrigin->bInvalid=true;
        if(Turn)Turn->Apply(M);
#endif
        return M;
    }

    FMesh Controls(FColor Trim,bool bMeasuredPaddleRear=false,bool bAuthenticGripRecess=false)
    {
        FMesh M;
        // Moulded wheel body, aperture bezel, paddle pair and thumb controls.
        // X is the wheel-normal axis. Keep switch faces shy of the fingers.
        // Private exact-source recess preview only; all other controls unchanged.
        // Original CAD reference photos support ~2 cm side finger aperture.
        M.Loft({{-2.,10.73,-6.52,7.12},{-1.55,bAuthenticGripRecess?10.15:11.14,-6.86,7.55},
            {1.32,bAuthenticGripRecess?10.15:11.35,-6.58,7.63},{2.92,bMeasuredPaddleRear?6.2:10.14,-5.5,6.93}},Carbon,.39,32);
        M.Loft({{-2.26,7.12,-3.55,5.66},{-1.7,7.32,-3.6,5.8}},Satin,.32,32);
        M.Loft({{-2.42,6.82,-3.2,5.34},{-2.1,6.98,-3.38,5.41}},Film,.29,32);
        M.Loft({{-2.37,6.91,5.62,6.86},{-1.4,7.12,5.51,7.14}},Inlet,.44);
        for(double S:{-1.,1.})
        {
            // Rear pivot and column. Moving paddle blades are rigged to the index fingers.
            M.Rod({1.51,S*5.8,1.5},{2.45,S*7.,2.05},.96,Carbon,13);
            M.Rod({0.,10.4*S,6.},{0.,14.*S,5.},1.56,Cloth,14);
            M.Oval({0.,13.97*S,4.99},{1.77,1.75,1.73},Cloth,16);
            M.Rod({0.,14.*S,5.},{0.,14.*S,-6.},1.72,Cloth,14);
            M.Rod({0.,14.*S,-6.},{0.,8.*S,-6.},1.74,Cloth,14);
            M.Rod({.03,13.99*S,5.13},{.02,13.98*S,4.56},1.82,Trim,16);
            for(int K=0;K<4;++K)
            {
                const FVector P0(-2.,(8.23+.42*(K==0))*S,5.13-2.54*K);
                const FColor Button=K==0 ? (S>0.?Signal:Flash) : K==1 ? Cobalt : K==2 ? FColor(59,196,126,93) : White;
                M.Rod(P0+.5*X,P0-.47*X,1.09,Graphite,16);
                M.Rod(P0-.51*X,P0-.69*X,.95,Inlet,16);
                M.Rod(P0-.64*X,P0-.88*X,.74,Button,18);
                M.Line(P0-.91*X-.36*Y,P0-.91*X+.36*Y,-X,.121,Film);
                if(K==0 || K==1)
                    M.Line(P0-.91*X-.36*Z,P0-.91*X+.36*Z,-X,.121,Film);
            }
            M.Rod({-1.99,10.24*S,2.76},{-1.99,10.24*S,4.5},.95,Copper,14);
            for(int J=0;J<5;++J)
                M.Rod({-2.05,10.24*S,2.8+.34*J},{-2.05,10.24*S,2.93+.34*J},.98,Graphite,12);
            // Static glass rule lines surround the two live RPM bars.
            const FColor Rule(75,112,143,19);
            for(double V:{-2.43,2.43})
                M.Line({-2.5,2.1*S,V+1.1},{-2.5,6.32*S,V+1.1},-X,.073,Rule);
            M.Line({-2.5,1.94*S,-2.61},{-2.5,1.94*S,4.94},-X,.072,Rule);
            for(int K=0;K<5;++K)
                M.Line({-2.5,(2.43+K*.87)*S,3.64},{-2.5,(2.43+K*.87)*S,4.09},-X,.088,Rule);
            for(double H:{6.28,-4.93}) M.Rod({-1.75,7.37*S,H},{-2.31,7.37*S,H},.22,Alloy,10);
        }
        // Detented lower encoders, each with a pointer and a concentric index.
        for(int J=-1;J<=1;++J)
        {
            const FVector C(-2.13,4.25*J,-5.12);
            const FColor Colour=J==0 ? Cobalt : J<0 ? Flash : FColor(61,201,161,117);
            M.Rod(C+X*.51,C-X*.38,1.76,Graphite,18);
            M.Rod(C-X*.3,C-X*1.41,1.22,Colour,12);
            for(int K=0;K<10;++K)
            {
                const double Angle=2.*PI*K/10.;
                const FVector D(0.,FMath::Cos(Angle),FMath::Sin(Angle));
                M.Line(C-.41*X+1.32*D,C-.41*X+1.69*D,-X,.12,White);
            }
            M.Line(C-1.45*X,C-1.45*X+Z*.83+Y*(.51*J),-X,.22,Film);
        }
        return M;
    }

    // An emissive panel on the rotating wheel. Only this tiny section
    // changes with telemetry, and only across a gear/shift-band boundary.
    FMesh Instruments(int32 Gear,int32 Lit)
    {
        FMesh M;
        const auto Cell=[&](double Y0,double Z0,double Width,double Height,FColor Colour)
        {
            const int32 A=M.P.Num();
            for (double H:{-.5,.5}) for (double W:{-.5,.5})
                M.Vertex({-2.61,Y0+W*Width,Z0+H*Height},-X,Colour);
            M.Tri(A,A+1,A+2); M.Tri(A+1,A+2,A+3);
        };
        const uint8 Mask[]={0x40,6,0x5b,0x4f,0x66,0x6d,0x7d,7,0x7f};
        const uint8 Segments=Mask[FMath::Clamp(Gear,0,8)];
        const double Y0[]={0.,1.2,1.2,0.,-1.2,-1.2,0.};
        const double Z0[]={3.9,2.52,-.12,-1.5,-.12,2.52,1.2};
        for(int32 K=0;K<7;++K)
            Cell(Y0[K],Z0[K],Y0[K]?.48:2.26,Y0[K]?2.36:.46,Segments&(1<<K)?FColor(215,245,255,19):Glass);
        for(int32 K=0;K<13;++K)
        {
            const FColor Light=K<5 ? FColor(17,238,117,19) : K<9 ? FColor(252,32,12,19) : FColor(80,151,255,19);
            Cell(K-6.,6.2,.75,.62,K<Lit?Light:Satin);
        }
        // Fixed topology is required for UpdateMeshSection. Both bar
        // ladders use the same real shift band as the LEDs, not mock data.
        for(int K=0;K<13;++K) for(double Side:{-1.,1.})
        {
            const FColor Col=K>=Lit ? FColor(33,56,68,19) :
                K<9 ? FColor(40,209,193,19) : FColor(255,110,42,19);
            Cell(Side*(2.46+.298*K),1.03,.212,3.33,Col);
        }
        return M;
    }
}

#undef CC0_ORIGIN_BEGIN
#undef CC0_ORIGIN_END
