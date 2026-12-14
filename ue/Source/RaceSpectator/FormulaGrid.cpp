#include "FormulaGrid.h"
#include "PitCrewPlayback.h"

#include "Engine/World.h"
#include "GameFramework/Actor.h"
#include "Materials/MaterialInterface.h"
#include "ProceduralMeshComponent.h"
#include "SimCoords.h"
#include "SimRecording.h"

// Original AX-26 single-seater. +X points along the nose, Z=0 is the road.
// A single opaque, vertex-painted surface per moving assembly, no tick rebuilding.
namespace FormulaArt
{
    const FColor Carbon(30,33,39,215), Inlet(8,10,14,235), Satin(56,61,71,125);
    const FColor Alloy(184,187,189,119), White(230,235,238,94), Rubber(36,35,38,233);
    const FColor Glass(20,46,71,40), Flash(255,185,39,99);
    const FVector X(1,0,0), Y(0,1,0), Z(0,0,1);
    struct FSection { double XPos, HalfWidth, Base, Top, Centre=0; };

    struct FMesh
    {
        TArray<FVector> P,N;
        TArray<int32> I;
        TArray<FLinearColor> C;
        TArray<FVector2D> UV;

        void Vertex(FVector Pos,FVector Normal,FColor Colour)
        {
            P.Add(Pos); N.Add(Normal);
            FLinearColor Paint=FLinearColor::FromSRGBColor(Colour);
            Paint.A=Colour.A/255.f;
            C.Add(Paint);
            if (FMath::Abs(Normal.Z)>.65) UV.Add(FVector2D(Pos.X,Pos.Y));
            else if (FMath::Abs(Normal.Y)>.65) UV.Add(FVector2D(Pos.X,Pos.Z));
            else UV.Add(FVector2D(Pos.Y,Pos.Z));
        }
        void Tri(int32 A,int32 B,int32 D)
        {
            const FVector Area=FVector::CrossProduct(P[B]-P[A],P[D]-P[A]);
            if (Area.SizeSquared()<1.e-13) return;
            if (FVector::DotProduct(Area,N[A]+N[B]+N[D])>0) Swap(B,D);
            I.Append({A,B,D});
        }

        // Radial section skins. Recompute normals across both neighbours to
        // avoid the flat-faceted highlights of individual cones or panels.
        template<typename F>
        void Skin(int32 Rows,int32 Sides,F At,FColor Paint,bool bSeal=true)
        {
            const int32 First=P.Num();
            for(int32 J=0;J<Rows;++J)
                for(int32 K=0;K<Sides;++K)
                    Vertex(At(J,2.*PI*K/Sides),Z,Paint);
            for(int32 J=0;J<Rows;++J)
            {
                const int32 R=First+J*Sides;
                FVector Centre=FVector::ZeroVector;
                for(int32 K=0;K<Sides;++K) Centre+=P[R+K]/double(Sides);
                for(int32 K=0;K<Sides;++K)
                {
                    const int32 L=R+K, M=R+(K+1)%Sides;
                    const FVector Along=P[J+1<Rows ? L+Sides : L]-P[J>0 ? L-Sides : L];
                    const FVector Tangent=P[M]-P[R+(K+Sides-1)%Sides];
                    FVector Out=FVector::CrossProduct(Tangent,Along).GetSafeNormal();
                    if (FVector::DotProduct(Out,P[L]-Centre)<0.) Out=-Out;
                    N[L]=Out;
                }
                if (J) for(int32 K=0;K<Sides;++K)
                {
                    const int32 L=R+K, M=R+(K+1)%Sides;
                    Tri(L-Sides,M-Sides,L); Tri(L,M-Sides,M);
                }
                if (bSeal && (J==0 || J==Rows-1))
                {
                    const int32 A=P.Num();
                    FVector FaceNormal=FVector::CrossProduct(P[R]-Centre,P[R+1]-Centre).GetSafeNormal();
                    if (FVector::DotProduct(FaceNormal,P[J ? R-Sides : R+Sides]-P[R])>0) FaceNormal=-FaceNormal;
                    Vertex(Centre,FaceNormal,Paint);
                    for(int32 K=0;K<Sides;++K) { const FVector V=P[R+K]; Vertex(V,FaceNormal,Paint); }
                    for(int32 K=0;K<Sides;++K) Tri(A,A+1+K,A+1+(K+1)%Sides);
                }
            }
        }
        static double Round(double T,double Power)
        {
            return FMath::Sign(T)*FMath::Pow(FMath::Abs(T),Power);
        }
        void Loft(std::initializer_list<FSection> List,FColor Paint,double Power=.72,int32 Sides=24)
        {
            Skin(int32(List.size()),Sides,[&](int32 J,double A){
                const auto& S=List.begin()[J];
                return FVector(S.XPos,S.Centre+S.HalfWidth*Round(FMath::Cos(A),Power),
                    .5*(S.Top+S.Base+(S.Top-S.Base)*Round(FMath::Sin(A),Power)));
            },Paint);
        }
        void Rod(FVector A,FVector B,double R,FColor Paint,int32 Count=9,double Depth=1.)
        {
            const FVector Axis=(B-A).GetSafeNormal();
            const FVector Right=FVector::CrossProduct(Axis,FMath::Abs(Axis.Z)<.97 ? Z : Y).GetSafeNormal();
            const FVector Up=FVector::CrossProduct(Axis,Right);
            Skin(2,Count,[&](int32 J,double T) {
                return (J ? B : A)+R*(Right*FMath::Cos(T)+Up*(Depth*FMath::Sin(T)));
            },Paint);
        }
        void Oval(FVector Pos,FVector Scale,FColor Paint,int32 Sides=16)
        {
            Skin(11,Sides,[&](int32 J,double A){
                const double T=(J-5)*.31;
                return Pos+Scale*FVector(FMath::Cos(T)*FMath::Cos(A),FMath::Cos(T)*FMath::Sin(A),FMath::Sin(T));
            },Paint);
        }
        void Ring(FVector Mid,double Radius,double Half,FColor Paint,int32 Sides=40)
        {
            Skin(2,Sides,[&](int32 J,double A){
                return Mid+FVector(Radius*FMath::Cos(A),J ? Half : -Half,Radius*FMath::Sin(A));
            },Paint);
        }
        UProceduralMeshComponent* Install(AActor* Owner,UMaterialInterface* Material) const
        {
            auto* Part=NewObject<UProceduralMeshComponent>(Owner);
            Owner->AddInstanceComponent(Part);
            if (!Owner->GetRootComponent()) Owner->SetRootComponent(Part);
            else Part->SetupAttachment(Owner->GetRootComponent());
            Part->SetMobility(EComponentMobility::Movable);
            Part->SetCanEverAffectNavigation(false);
            Part->SetCollisionEnabled(ECollisionEnabled::NoCollision);
            Part->SetGenerateOverlapEvents(false);
            Part->SetMaterial(0,Material);
            Part->RegisterComponent();
            Part->CreateMeshSection_LinearColor(0,P,I,N,UV,C,{},false,false);
            return Part;
        }
    };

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
        },Rubber,false);
        M.Ring(FVector::ZeroVector,22.95,W-.6,Carbon);
        M.Ring(Side*Y*(W-.62),21.7,.16,Inlet);
        M.Ring(Side*Y*(W-.43),16.9,.09,Satin);
        for(double R0:{22.55,24.1,29.4,30.15})
        {
            M.Skin(2,56,[&](int32 J,double A) {
                const double Radius=R0+J*(R0==29.4?.55:.21);
                return FVector(Radius*FMath::Cos(A),Side*(W+(R0<23.?-.35:.045)),Radius*FMath::Sin(A));
            },R0<23.?Alloy : R0<29.?Satin : Flash,false);
        }
        const FVector Hub=Side*Y*(W+.03);
        for (int32 K=0;K<10;++K)
        {
            const double A=2.*PI*K/10.;
            const FVector D(FMath::Cos(A),0,FMath::Sin(A));
            const FVector E(-D.Z,0,D.X);
            M.Rod(Hub+3.*D,Hub+14.*D,1.25,Satin,8,.72);
            for(double S:{-1.,1.}) M.Rod(Hub+12.*D,Hub+21.6*D+S*2.4*E,.93,Satin,7,.68);
            M.Rod(Hub+.10*Side*Y+26.5*D-E*1.65,Hub+.10*Side*Y+26.5*D+E*1.65,.26,K%5 ? Satin : Flash,6);
        }
        M.Ring(Hub,5.5,.9,Carbon,20);
        M.Ring(Hub+.9*Side*Y,3.7,.55,Alloy,12);
        M.Ring(Hub+1.5*Side*Y,2.6,.28,Inlet,16);
        return M;
    }

    // Every blade has a closed airfoil section. The centre spoon, tips and
    // spanwise sweep are modelled rather than painting a stripe across a slab.
    void Wing(FMesh& M,bool bRear,FColor Paint,FColor Trim)
    {
        const double Span=bRear ? 59.0 : 88.0;
        for(int32 Blade=0;Blade<3;++Blade)
        {
            const double Chord=bRear ? (Blade ? 12. : 23.) : (Blade ? 13. : 25.);
            M.Skin(29,22,[&](int32 J,double T){
                const double F=(J-14)/14.;
                const double Tip=F*F;
                const double Angle=bRear ? .28+.22*Blade : .13+.22*Blade;
                const double U=.5*(1.-FMath::Cos(T));
                const double Leading=bRear ? -204.-Blade*12.5 : 293.-Blade*14.5;
                const double H=bRear ? 64.+Blade*9.+5.*Tip : 7.6+Blade*6.25+3.*Tip+2.*FMath::Exp(-16.*Tip);
                return FVector(Leading-Chord*U*FMath::Cos(Angle)-(bRear ? 0. : Tip*11.),Span*F,
                    H+Chord*(U*U*FMath::Sin(Angle)+.079*FMath::Sin(T)*(1.45-U)));
            },Blade==0 ? Carbon : Blade==1 ? Paint : Trim);
        }
        for(double S:{-1.,1.})
        {
            const double D=S*(Span-.45);
            if (bRear)
            {
                M.Loft({{-244,.45,66,92,D},{-237,1.1,54,93,D},{-218,1.,49,93,D},
                    {-205,.95,53,91,D},{-201,.55,68,82,D}},Paint,.37);
                M.Loft({{-246,.6,51,52,D},{-242,1.1,53,67,D},{-218,1.25,46,55,D},{-206,.65,47,55,D}},Carbon,.55);
                M.Rod({-241,D,88},{-207,D,88},1.25,Trim,8,.69);
                M.Rod({-206,7*S,27},{-218,10*S,68},3.,Carbon,12,.67);
                M.Rod({-194,7*S,31},{-211,10*S,66},2.1,Carbon,12,.67);
            }
            else
            {
                M.Loft({{228,.57,9,12,D},{234,.98,7,26,D},{249,1.2,6,30,D},{266,1.1,6,29,D},
                    {282,.8,7,18,D},{284,.48,9,16,D}},Paint,.43);
                M.Loft({{228,2.,6,7,D},{248,6.5,5.4,7.8,D},{273,4.5,6.2,8.8,D},
                    {282,1.,7,9,D}},Carbon,.54);
                M.Rod({270,S*7,10},{262,S*7,25},2.4,Carbon,9,.73);
                for(double K:{33.,66.}) M.Rod({270,K*S,9},{256,K*S,24},.63,Carbon,7,.7);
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
    void Cockpit(FMesh& M,FColor Paint,FColor Trim)
    {
        M.Loft({{-45,24,11,31},{11,26,10,30},{65,24,10,34}},Inlet,.42);
        M.Oval({-11,0,42},{19,20,19},Carbon);
        M.Oval({-13,0,49},{12,19,10},Carbon);
        M.Rod({50,0,49},{35,0,55},2.5,Carbon);
        for(double S:{-1.,1.})
        {
            M.Loft({{-49,10,18,61,17*S},{-30,7,15,62,22*S},{8,5.,14,56,24*S},
                {40,6,13,54,23*S},{59,10,11,55,18*S},{68,12,13,54,14*S}},Paint,.49);
            M.Loft({{-39,7.,52,70,16*S},{-26,6.,53,69,18*S},{-8,4.,52,65,20*S},
                {6,3.5,53,59,21*S},{20,2.5,53,56,22*S}},Carbon);
            M.Rod({-10,15*S,51},{14,16*S,46},5.,Carbon);
            M.Oval({14.,16.*S,46.},{5.,4.5,4.5},Carbon,12);
            M.Rod({-10,7*S,61},{10,5*S,35},2.3,Flash,9,.56);
            M.Rod({-28,21*S,56},{-36,22*S,80},2.91,Carbon);
            M.Rod({37,25*S,50},{38,48*S,62},1.53,Carbon,12,.54);
            M.Rod({51,25*S,50},{40,43*S,61},1.03,Carbon);
            M.Loft({{33.,10.,59.,65.,47*S},{36.,10.9,58.6,65.5,47*S},
                {40.,10.,59.,65.,47*S},{43.,7.,60.,64.,47*S}},Paint,.58);
            M.Oval({32.9,47*S,62},{.48,9.3,2.64},Glass);
        }
        // Halo ring with two continuous rear legs and the flattened centre pillar.
        M.Skin(35,12,[](int32 Row,double A){
            const double T=(Row-17)*1.93/17.;
            const FVector D(FMath::Cos(T),FMath::Sin(T),0);
            return FVector(-15.+64.*D.X,23.5*D.Y,80.+4.*D.X)+
                D*(2.95*FMath::Cos(A))+Z*(2.24*FMath::Sin(A));
        },Carbon);
        M.Loft({{47,1.25,80,84},{49,1.5,69,84},{53,1.4,51,82},{57,.85,51,64}},Carbon,.51);
        M.Rod({-37.,-14.,96.},{-37.,14.,96.},1.03,Flash,12,.74);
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
                const double U=Points[J].Y, V=Points[J].X+Offset;
                return FVector(159+U,V,47.9-.094*U-.011*V*V);
            };
            const int32 N=ID>9 && !D ? ID/10 : ID%10;
            for(int32 J=0;J<7;++J) if (Digits[N] & (1<<J))
                M.Rod(OnNose(J==6?5:J),OnNose(J==6?2:(J+1)%6),1.05,White,9,.74);
        }
    }

    FMesh Chassis(FColor Paint,FColor Trim,int32 ID)
    {
        FMesh M;
        // Ground effects floor, diffuser throat, stepped deck and dorsal engine cover.
        M.Loft({{-239,43,21,23},{-221,49,15,21},{-180,50,8,17},{-129,55,6,15},
            {-110,75,5,12},{-30,77,4.7,10},{69,74,4.7,10},{92,71,5,10},
            {105,54,5,9},{117,22,5,8}},Carbon,.35);
        for(double K:{-40.,-21.,0.,21.,40.})
            M.Loft({{-239,.55,11,22,K},{-214,.85,6,19,K},{-181,.55,6,13,K}},Satin,.47,12);
        M.Loft({{-223,8,20,31},{-201,13,17,42},{-147,19,12,52},{-105,28,9,64},
            {-62,30,9,72},{-41,27,10,72},{-27,25,12,64},{-25,19,18,49}},Paint);
        M.Loft({{-194,1.24,35,46},{-166,2.2,43,59},{-108,5,51,76},
            {-60,12,57,94},{-43,13,62,97},{-34,12,72,96}},Paint,.89);
        M.Loft({{-174,.8,47,69},{-145,.93,56,81},{-70,1.2,69,91},{-49,1.1,77,92}},Trim,.41,14);
        M.Loft({{-46,12,75,96},{-36,12.4,75,96},{-30,11.8,76,95}},Carbon,.82);
        M.Loft({{-32,10.4,77,94},{-29.8,10.4,77,94}},Inlet,.82);
        M.Rod({-29.6,0,77},{-29.6,0,94},.55,Satin);
        M.Rod({-36,0,93},{-37,0,96},1.9,Carbon);
        M.Rod({-37,-14,96},{-37,-9,96},1.25,Carbon,10,.8);
        M.Rod({-37,9,96},{-37,14,96},1.25,Carbon,10,.8);
        M.Rod({-200,0,39},{-229,0,42},5.3,Satin,24);
        M.Rod({-229,0,42},{-229.3,0,42},4.7,Inlet,24);
        M.Loft({{-238,4,23,32},{-230,5,21,32},{-213,6,20,34}},Carbon,.45);
        for(int32 J=0;J<4;++J) M.Rod({-238.2,-2.8,24.+J*2},{-238.2,2.8,24.+J*2},.7,FColor(157,21,29,90));
        // High tub, spoon-shaped nose, raised shoulders and a narrow tip.
        M.Loft({{47,24,8,46},{55,27,7,54},{75,28,7,56},{99,25,8,54},{125,21,14,51},
            {158,17,19,47.8},{190,14,22,44.8},{217,12,22,39},{245,10,19,32},
            {269,9,14,25},{279,7,13,21},{282,4,14,19}},Paint,.55,32);
        M.Loft({{48,21,48,54},{57,20,51,56},{78,16,54,56.7},{122,7,50,51.9},
            {135,3.,49,50.8}},Trim,.63);
        M.Loft({{180,4,43,46.1},{206,4,38,42.5},{244,3.4,25,33.1},{275,2.9,17,23.5}},Trim,.68);
        Number(M,ID);
        for(double S:{-1.,1.})
        {
            // Wide inlet lip over an undercut leading corner; dark lower tunnel.
            M.Loft({{-136,10,12,25,27*S},{-110,16,11,30,34*S},{-86,22,10,35,39*S},
                {-47,25,11,42,43*S},{-5,26,13,46,44*S},{28,24,20,48,44*S},
                {51,17,31,48,43*S},{61,9,36,48,40*S}},Carbon,.64);
            M.Loft({{-133,7,21,27,28*S},{-104,16,22,34,35*S},{-73,24,26,40,41*S},
                {-32,26,31,46,45*S},{4,26,34,49,46*S},{35,26,36,51,45*S},
                {51,24,38,51,43*S},{57,21,41,51,43*S}},Paint,.61);
            M.Loft({{51,21,37,50,43*S},{58,20,38,50,43*S},{59.2,18,39,49,43*S}},Inlet,.56);
            M.Loft({{23,11,48.7,50.6,43*S},{39,21,49,51.6,43*S},{54,22,48,51.65,43*S},{59,21,48,51.4,43*S},{63,16,48,50,42*S},{64,9,48.1,49.,42*S}},Paint,.72);
            M.Loft({{-102,1.8,27,29,50*S},{-74,2.,31,33,64*S},{-35,1.9,37,39,71*S},
                {5,1.6,42,44,72*S},{36,1.6,43,45,70*S},{52,.8,43,45,66*S}},Trim);
            M.Loft({{-110,.9,6,10,73*S},{-92,1.,6,14,75*S},{38,1.,6,14,75*S},
                {74,1.,7,16,73*S},{98,.8,8,25,64*S}},Carbon,.46);
            for (double T:{36.,49.,61.})
                M.Loft({{52,.7,6,8,T*S},{83,.75,6,15,(T+2)*S},{106,.68,8,26,(T+3)*S}},Satin,.48,12);
            // Tapered cooling louvres face the airbox, inside the shoulder line.
            for(int32 K=0;K<6;++K)
            {
                const double U=-43.-5.5*K;
                const double H=49.45+.149*(U+43.);
                M.Rod({U,41*S,H-5.},{U-2.6,50*S,H-5.65},.91,Carbon,8,.32);
            }
            Suspension(M,S,true); Suspension(M,S,false);
        }
        Wing(M,true,Paint,Trim); Wing(M,false,Paint,Trim);
        Cockpit(M,Paint,Trim);
        return M;
    }

    FMesh Helmet(FColor Paint,FColor Trim)
    {
        FMesh M;
        M.Oval({0,0,0},{15.1,12.6,14.8},Trim,28);
        M.Oval({2,0,-4.1},{14.9,12.7,10.5},Paint,24);
        M.Oval({6,0,1},{10.7,12.25,6.15},Inlet,28);
        M.Oval({6.5,0,1.2},{10.5,12.,5.36},Glass,28);
        M.Oval({7.,0,5.5},{9.5,11.6,1.9},White,24);
        M.Oval({12.,0,-7.},{6.,8.,3.45},Trim);
        M.Oval({0.,0.,10.1},{11.6,9.8,5.2},Paint,24);
        M.Oval({6.8,0.,1.3},{10.5,12.05,4.5},FColor(36,85,129,48),28);
        for (double S:{-1.,1.})
        {
            M.Ring(Y*(S*12.6),1.42,.4,Alloy,12);
            M.Rod({-8.,8.*S,9.},{6.,8.*S,10.},1.3,White);
        }
        return M;
    }

    FMesh Controls(FColor Trim)
    {
        FMesh M;
        M.Loft({{-2.,11.8,-6.7,7.5},{1.,13.6,-6.8,7.6},{3.,11.,-6.2,7.1}},Carbon,.48);
        M.Loft({{-2.42,6.8,-3.1,5.3},{-1.,7.,-3.4,5.6}},Glass,.39);
        for(double S:{-1.,1.})
        {
            M.Rod({0.,11.*S,6.},{0.,14.*S,5.},1.96,Inlet);
            M.Rod({0.,14.*S,5.},{0.,14.*S,-6.},1.92,Inlet);
            M.Rod({0.,14.*S,-6.},{0.,8.*S,-6.},1.92,Inlet);
            M.Oval({-1.,14.*S,-.5},{4.4,3.45,5.6},Trim);
            for(int32 K=0;K<4;++K) M.Oval({1.,13.*S,2.3-K*1.58},{3.,2.8,1.05},Carbon,10);
            M.Oval({-3.,11.9*S,1.2},{2.,2.47,3.75},Trim);
            for (int32 K=0;K<3;++K)
            {
                M.Rod({-2.8,8.7*S,4.-3.1*K},{-1.9,8.7*S,4.-3.1*K},1.,K==0?Flash:K==1?White:Trim);
                M.Rod({-2.52,2.8*S,3.-1.3*K},{-2.52,5.8*S,3.-1.3*K},.16,K==2?Flash:White,6);
            }
        }
        return M;
    }

    // A 20-cell emissive panel on the rotating wheel. Only this tiny section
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
        return M;
    }
}

bool FFormulaGrid::Bind(UWorld* World,const TArray<FLinearColor>& Paint)
{
    using namespace FormulaArt;
    auto* Material=LoadObject<UMaterialInterface>(nullptr,
        TEXT("/Game/Spike/Materials/M_GT3CabinStable.M_GT3CabinStable"));
    if (!World || !Material || Cars.Num()) return false;
    const FMesh Wheels[]={MakeWheel(true,-1),MakeWheel(true,1),MakeWheel(false,-1),MakeWheel(false,1)};
    Cars.Reserve(SimMaxCars);
    for (int32 J=0;J<SimMaxCars;++J)
    {
        auto* Owner=World->SpawnActor<AActor>();
        if (!Owner) return false;
        FColor Livery=Paint.IsValidIndex(J) ? Paint[J].ToFColor(true) : White;
        Livery.A=74;
        const FColor Trim=J%3==0 ? Flash : J%3==1 ? White : FColor(76,231,208,88);
        auto& Car=Cars.AddDefaulted_GetRef();
        Car.Tub=Chassis(Livery,Trim,J+1).Install(Owner,Material);
        Car.Helm=Helmet(Livery,Trim).Install(Owner,Material);
        Car.Controls=Controls(Trim).Install(Owner,Material);
        FMesh Sleeve;
        Sleeve.Loft({{0.,4.,-4.,4.},{7.,4.5,-4.5,4.5},{16.,3.5,-3.5,3.5}},Carbon,.86,12);
        Sleeve.Loft({{14.,3.7,-3.7,3.7},{17.,3.7,-3.7,3.7},{20.,3.35,-3.35,3.35}},Trim,.9,12);
        for (auto& Arm:Car.Arm) Arm=Sleeve.Install(Owner,Material);
        Car.Panel=Instruments(0,0).Install(Owner,Material);
        Car.Panel->SetCastShadow(false);
        Car.Panel->AttachToComponent(Car.Controls.Get(),FAttachmentTransformRules::SnapToTargetNotIncludingScale);
        for (int32 W=0;W<4;++W) Car.Wheel[W]=Wheels[W].Install(Owner,Material);
        Owner->SetActorHiddenInGame(true);
    }
    return true;
}

UProceduralMeshComponent* FFormulaGrid::CreatePitWheel(AActor* Owner,bool bFront)
{
    auto* Material=LoadObject<UMaterialInterface>(nullptr,
        TEXT("/Game/Spike/Materials/M_GT3CabinStable.M_GT3CabinStable"));
    // The +Y face is always turned towards the handler by FormulaService.
    return Owner && Material ? FormulaArt::MakeWheel(bFront,1).Install(Owner,Material) : nullptr;
}

void FFormulaGrid::Apply(int32 Index,const FTransform& Body,const FSimFrame& A,const FSimFrame& B,double Alpha,const FPitCrewPlayback& PitCrew)
{
    if (!Cars.IsValidIndex(Index)) return;
    auto& Car=Cars[Index];
    auto* Root=Car.Tub.Get();
    if (!Root) return;
    auto* Owner=Root->GetOwner();
    const bool bHidden=A.Status[Index].run_state==SIM_RUN_WITHDRAWN;
    if (Owner->IsHidden()!=bHidden) Owner->SetActorHiddenInGame(bHidden);
    if (bHidden) return;
    Root->SetWorldTransform(Body);
    double Steer=0.;
    for(int32 K=0;K<4;++K)
    {
        const SimPose& U=A.Wheel[4*Index+K];
        const SimPose& V=B.Wheel[4*Index+K];
        const FVector Hub=FMath::Lerp(SimCoords::ToUeLocation(U.position),SimCoords::ToUeLocation(V.position),Alpha);
        const FQuat Q=FQuat::Slerp(SimCoords::ToUeRotation(U.orientation),SimCoords::ToUeRotation(V.orientation),Alpha);
        if (auto* Wheel=Car.Wheel[K].Get())
        {
            Wheel->SetWorldLocationAndRotation(Hub+FVector(0.,0.,PitCrew.HubLiftCm(Index)),Q);
            const bool bInstalled=!PitCrew.WheelOff(Index,K);
            if (Wheel->IsVisible()!=bInstalled) Wheel->SetVisibility(bInstalled);
        }
        if(K<2)
        {
            // The wheel's spin axis is invariant to rotation about the axle.
            const FVector Axis=Body.InverseTransformVectorNoScale(Q.GetRightVector());
            Steer+=.5*FMath::Atan2(-Axis.X,Axis.Y);
        }
    }
    const int32 Gear=Alpha<.5 ? A.Gear[Index] : B.Gear[Index];
    const int32 Lit=FMath::Clamp(FMath::RoundToInt((FMath::Lerp(A.EngineRpm[Index],B.EngineRpm[Index],Alpha)-7850.)/315.),0,13);
    const int32 State=Gear*16+Lit;
    if (State!=Car.LastPanel && Car.Panel.IsValid())
    {
        const auto M=FormulaArt::Instruments(Gear,Lit);
        Car.Panel->UpdateMeshSection_LinearColor(0,M.P,M.N,M.UV,M.C,{},false);
        Car.LastPanel=State;
    }
    if (auto* Helm=Car.Helm.Get())
        Helm->SetRelativeLocationAndRotation({-14.,0.,66.},FRotator(-3.,FMath::Clamp(Steer*70.,-16.,16.),0.));
    if (auto* Wheel=Car.Controls.Get())
    {
        const FTransform Grip(FRotator(9.,0.,FMath::Clamp(Steer*415.,-66.,66.)),FVector(34.,0.,56.8));
        Wheel->SetRelativeTransform(Grip);
        for(int32 K=0;K<2;++K) if (auto* Arm=Car.Arm[K].Get())
        {
            const double Side=K ? 1. : -1.;
            const FVector Elbow(14.,16.*Side,46.);
            const FVector Reach=Grip.TransformPosition(FVector(-1.,14.*Side,-.5))-Elbow;
            Arm->SetRelativeTransform(FTransform(Reach.Rotation(),Elbow,FVector(Reach.Length()/20.,1.,1.)));
        }
    }
}

bool FFormulaGrid::View(FVector& Eye,FVector& Target)
{
    // Slightly off axis as with an eye camera, clear of the helmet and brow.
    Eye=FVector(4.,4.1,69.5);
    Target=FVector(320.,4.1,39.);
    return true;
}
