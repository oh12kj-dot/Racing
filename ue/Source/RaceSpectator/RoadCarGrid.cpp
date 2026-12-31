#include "RoadCarGrid.h"
#include "DriverQaOptions.h"
#include "OfficialDriverRuntime.h"
#include "Components/PoseableMeshComponent.h"
#if !UE_BUILD_SHIPPING
#include "HumanDriverV2QA.h"
#include "Serialization/BufferArchive.h"
#include "Misc/Paths.h"
#endif
#include "PitCrewPlayback.h"
#include "SimAppOptions.h"
#include "RoadSportRoster.h"
#include "RoadDriverFitV2.h"
#include "HumanDriverMotion.h"
#include "Engine/SkeletalMesh.h"
#if !UE_BUILD_SHIPPING
#include "DriverLODMetadata.h"
namespace {
    struct FRoadSteeringAudit {int64 Frames=0,Withdrawn=0,Missing=0,Invalid=0,Compared=0,Wrong=0,MissingControls=0,Hidden=0,FirstBad=-1;double MaxError=0.,MaxInputDeg=0.;};
    TMap<int32,FRoadSteeringAudit> RoadSteeringAudit;
}
#include "DriverLODCameraQA.h"
#endif
#include "Materials/MaterialInstanceDynamic.h"
#include "Misc/FileHelper.h"
#include "Algo/Reverse.h"
#include "Engine/World.h"
#include "SimCoords.h"
#include "DriverPlayback.h"
#include "CourseLook.h"
#include "SpectatorBodyMesh.h"
#include "RoadMoldedSeatArt.h"
#include "RoadSupraControlArt.h"
#include "RoadM2ControlArt.h"
#include "RoadMustangControlArt.h"
#include "RoadZR1MountedArt.h"
#include "RoadGR86MeasuredArt.h"
#include "RoadZApproxArt.h"
#include "RoadCamaroApproxArt.h"
#include "RoadCivicApproxArt.h"
#include "RoadMidEngineApproxArt.h"
#include "RoadCaymanApproxArt.h"

// Original road coupes. All dimensions are centimetres about
// the axle midpoint. The recorded poses, not this mesh, locate the wheels.
namespace RoadArt
{
    using namespace SpectatorBody;
    const FColor Black(20,23,28,114), Hide(41,45,50,193), Fabric(52,55,60,240);
    const FColor Steel(148,157,166,122), Bright(231,236,239,116), Rubber(36,36,38,228);
    const FColor Ice(181,210,228,62), Ruby(153,9,24,52), Hot(255,29,19,19);
    const FColor Pixel(149,224,251,19), Gold(244,161,53,19), Screen(11,24,33,51);
#include "RoadCamaroLowSeat.inl"
#include "RoadR8LowSeat.inl"
#include "Road296LowSeat.inl"
#include "RoadMC20LowSeat.inl"
#include "RoadMC20Footrest.inl"
    // Exact prototype support surfaces, sampled from the adult skin and
    // verified against the existing immutable body/trim/glass. Separate from
    // the legacy vehicle seat. Closed thin upholstered shells with actual
    // contour, no body or vehicle geometry scaling.
    FMesh MeasuredLowSeat(bool bBack,bool bR8,bool b296=false,bool bMC20=false)
    {
        const FVector* Grid=bMC20?(bBack?MC20BackSurface:MC20CushionSurface):b296?(bBack?F296BackSurface:F296CushionSurface):bR8?(bBack?R8BackSurface:R8CushionSurface):(bBack?CamaroBackSurface:CamaroCushionSurface);
        const int32 Rows=bMC20?(bBack?MC20BackRows:MC20CushionRows):b296?(bBack?F296BackRows:F296CushionRows):bR8?(bBack?R8BackRows:R8CushionRows):(bBack?CamaroBackRows:CamaroCushionRows);
        const int32 Cols=bMC20?(bBack?MC20BackCols:MC20CushionCols):b296?(bBack?F296BackCols:F296CushionCols):bR8?(bBack?R8BackCols:R8CushionCols):(bBack?CamaroBackCols:CamaroCushionCols);
        const int32 Count=Rows*Cols;
        const FVector Front=bBack?FVector::ForwardVector:FVector::UpVector;
        const FVector Depth=-Front*(bBack?2.2:2.0);
        FMesh M;
        for(int32 Layer=0;Layer<2;++Layer)for(int32 R=0;R<Rows;++R)for(int32 K=0;K<Cols;++K)
        {
            const FVector U=Grid[R*Cols+FMath::Min(Cols-1,K+1)]-Grid[R*Cols+FMath::Max(0,K-1)];
            const FVector V=Grid[FMath::Min(Rows-1,R+1)*Cols+K]-Grid[FMath::Max(0,R-1)*Cols+K];
            FVector N=U.Cross(V).GetSafeNormal();if(N.Dot(Front)<0.)N=-N;
            M.Vertex(Grid[R*Cols+K]+Layer*Depth,Layer?-N:N,Layer?Hide:Fabric);
        }
        for(int32 R=0;R<Rows-1;++R)for(int32 K=0;K<Cols-1;++K)
        {
            const int32 A=R*Cols+K,B=A+1,C=A+Cols,D=C+1;
            M.Tri(A,C,B);M.Tri(B,C,D);M.Tri(A+Count,B+Count,C+Count);M.Tri(B+Count,D+Count,C+Count);
        }
        TArray<int32> Edge;for(int32 K=0;K<Cols;++K)Edge.Add(K);
        for(int32 R=1;R<Rows;++R)Edge.Add(R*Cols+Cols-1);
        for(int32 K=Cols-2;K>=0;--K)Edge.Add((Rows-1)*Cols+K);
        for(int32 R=Rows-2;R>0;--R)Edge.Add(R*Cols);
        const FVector Centre=Grid[(Rows/2)*Cols+Cols/2];
        for(int32 J=0;J<Edge.Num();++J)
        {
            const FVector A=Grid[Edge[J]],B=Grid[Edge[(J+1)%Edge.Num()]];
            FVector N=(B-A).Cross(Depth).GetSafeNormal();if(N.Dot((A+B)*.5-Centre)<0.)N=-N;
            const int32 S=M.P.Num();M.Vertex(A,N,Hide);M.Vertex(A+Depth,N,Hide);M.Vertex(B,N,Hide);M.Vertex(B+Depth,N,Hide);
            M.Tri(S,S+1,S+2);M.Tri(S+2,S+1,S+3);
        }
        return M;
    }

    #include "RoadPressTools.h"
    #include "RoadCoupePress.h"
    #include "RoadCoach.h"
    #include "RoadCoachFace.h"
#include "RoadNewCoupeArt.h"
#include "RoadNewCoupeRear.h"
#include "RoadNewCoupeCabin.h"

#include "RoadRunningGear.h"

    // Steering wheel and switch packs. Replay fits each glove to its own
    // rim and can release the inboard hand to a manual transmission.
    FMesh Steering(int32 Family)
    {
        const bool A90=Family==0,Zed=Family==1,GT=Family==2,G87=Family==3,Mid=Family==4;
        const FColor Alloy=Zed?FColor(91,96,101,127):Steel;
        FMesh M;
        const auto Edge=[&](double T,double A){
            const double U=FMath::Cos(T),V=FMath::Sin(T);
            const double Thumb=Bell((FMath::Abs(V)-.264)/.167);
            const double Thick=(G87?1.94:Mid?1.64:1.77)+.28*Thumb;
            const double R=16.45+Thick*FMath::Cos(A);
            const double H=G87?-14.31:GT?-15.12:-17.;
            // Blend into the D section without clipping individual points
            // of the rim cross-section independently at the corner.
            const double Rise=16.45*V-H;
            const double Base=H+.5*(Rise+FMath::Sqrt(Sq(Rise)+.84));
            return FVector(Thick*FMath::Sin(A)-.327*Thumb,
                R*U,GT||G87?Base+V*Thick*FMath::Cos(A):R*V);
        };
        M.Skin(65,12,[&](int J,double A){
            return Edge(J*UE_DOUBLE_PI/32.,A);
        },Mid?Fabric:Black,false);
        if(G87) M.Rod({0.,-.97,16.45},{0.,.97,16.45},2.,Ruby,16);
        const FColor Thread=G87?FColor(103,119,173,177):Zed?FColor(47,95,151,181):
            GT?FColor(139,91,93,174):FColor(122,124,127,192);
        for(int K=0;K<87;++K){
            const auto Stitch=[&](double T){
                return Edge(T*UE_DOUBLE_PI*2./87.,3.97)-X*.07;
            };
            M.Line(Stitch(K),Stitch(K+.61),-X,.135,Thread);
        }

        // Rounded trapezoidal airbag on the S650, broader A90 horizontal
        // centre, compact circular horn cushions on the other cars.
        const auto Pad=[&](int K,double R,double Depth){
            const double T=2.*UE_DOUBLE_PI*K/40.,P=GT?.54:A90?.72:.98;
            const double V=FMesh::Round(FMath::Cos(T),P);
            const double W=GT?(7.33+1.19*V):A90?7.53:Mid?5.65:6.21;
            return FVector(Depth,W*R*FMesh::Round(FMath::Sin(T),P),
                (A90?7.08:GT?6.21:Mid?5.65:6.27)*R*V-(GT?.58:0.));
        };
        M.Patch(8,40,[&](int J,int K){
            const double Rad[]={.58,.94,1.,.99,.943,.835,.412,.056};
            const double X0[]={2.63,.75,-1.74,-2.78,-3.36,-3.61,-3.91,-4.03};
            return Pad(K,Rad[J],X0[J]);
        },Hide,true);
        M.Patch(2,40,[&](int J,int K){
            return Pad(K,.951+J*.023,-3.32+J*.28);
        },Black,true);
        M.Rod({-4.04,0.,0.},{-3.67,0.,0.},2.29,Black,26);
        M.Rod({-4.13,0.,0.},{-4.02,0.,0.},1.91,Hide,26);

        for(double S:{-1.,1.})
        {
            // Multiple swept sections replace the previous horizontal rod.
            M.Patch(10,17,[&](int J,int K){
                const double U=K/16.,V=J/4.5-1.;
                return FVector(-2.13+.99*U+.81*Sq(V),S*(4.3+12.3*U),
                    (Mid?1.23:GT?3.36:2.73)*(1.-.43*U)*V+(Mid?-.32:.5)+.55*U);
            },Mid?Alloy:Black);
            M.Patch(4,23,[&](int J,int K){
                const double U=K/22.;
                return FVector(-2.46+.96*U+.12*J,S*(5.1+9.9*U),
                    (GT?-2.76:Mid?-1.19:-2.36)+1.97*U+.179*J);
            },Alloy);
            // Lower fork blends into the airbag edge at its upper end.
            M.Patch(16,7,[&](int J,int K){
                const double U=J/15.,V=K/6.;
                const double Splay=GT?2.9:Mid?1.41:G87?1.78:Zed?1.53:2.37;
                return FVector(-2.51+1.41*U+.26*Sq(2.*V-1.),
                    S*(Splay+1.2*(1.-U)+(1.63+.99*(1.-U))*V),
                    -4.1-(G87?10.22:GT?10.7:11.71)*U);
            },Zed?Black:Alloy);
            if(!Mid) {
                const double A=GT?3.2:2.81;
                M.Loft({{-2.94,A,-1.4,2.16,9.52*S},{-2.21,A+.27,-1.87,2.53,9.52*S},
                    {-1.,A-.05,-1.62,1.97,9.52*S}},Black,.36,14);
                for(int Row=0;Row<2;++Row) for(int Col=0;Col<3;++Col) {
                    const double V=-.29+1.48*Row,U=(7.94+Col*1.59)*S;
                    M.Loft({{-3.23,.65,V-.57,V+.57,U},{-2.91,.72,V-.63,V+.63,U}},Hide,.22,8);
                    M.Line({-3.26,U-.31,V},{-3.26,U+.31,V},-X,.094,Ice);
                    if(Col==1&&Row==1) M.Line({-3.26,U,V-.28},{-3.26,U,V+.28},-X,.095,Ice);
                }
                if(G87) M.Loft({{-2.09,1.2,2.,3.69,S*9.1},{1.02,1.29,1.82,3.97,S*9.1}},Ruby,.35,10);
                if(A90) {
                    M.Rod({3.8,S*6.66,-1.5},{4.4,S*11.,1.9},.83,Black);
                    M.Loft({{3.92,1.,.41,6.36,S*11.},{4.51,1.37,.11,6.68,S*11.}},Steel,.36,8);
                }
            } else {
                M.Rod({-.41,S*6.92,.93},{-.63,S*12.84,.84},.83,Black,9);
                if(S>0.) {
                    M.Rod({-2.79,8.,-4.36},{.29,8.,-4.36},1.92,Black,18);
                    M.Rod({-2.82,8.,-4.36},{-2.73,8.,-4.36},1.31,Steel,18);
                    M.Rod({-2.87,8.,-4.36},{-2.8,8.,-4.36},1.16,Hide,18);
                }
            }
        }
        return M;
    }
    constexpr int Masks[]={84,6,91,79,102,109,125,7,127,111};
#include "RoadEmblems.h"
    // Event identifiers, not government registrations or manufacturer
    // badges. Keep the race number high and sharp in the chase camera;
    // avoid the old pair of floating seven-segment shapes ("- 01 -").
    void Registration(FMesh& M,FVector Plate,int Number,bool Front=false)
    {
        const FVector Axis=Front?-Y:Y,Normal=Front?X:-X;
        const FColor Ink(18,32,43,168);
        const auto Point=[&](double U,double V){
            return Plate+Axis*U+Z*(Front?.699*V:V);
        };
        const auto Stroke=[&](double U,std::initializer_list<FVector2D> Path){
            auto P=Path.begin(); FVector A=Point(P->X+U,P->Y);
            for(++P;P!=Path.end();++P){
                const FVector B=Point(P->X+U,P->Y);
                const FVector Pad=(B-A).GetSafeNormal()*.18;
                M.Line(A-Pad,B+Pad,Normal,Front?.68:1.05,Ink);
                A=B;
            }
        };
        // RS and two digits, cut from the same condensed stroke set.
        Stroke(-10.74,{{-2.,-3.35},{-2.,3.35},{1.1,3.35},{2.,2.44},{2.,1.04},{1.,.1},{-2.,.1}});
        Stroke(-10.74,{{-.14,.1},{2.1,-3.35}});
        Stroke(-4.43,{{1.85,2.45},{1.04,3.35},{-1.1,3.35},{-2.,2.4},{-2.,1.27},{-1.2,.49},
            {1.27,-.45},{2.,-1.29},{2.,-2.47},{1.14,-3.35},{-1.2,-3.35},{-2.,-2.49}});
        for(int J=0;J<2;++J){
            const double U=4.12+6.78*J;
            switch(J? Number%10:Number/10){
                case 0:Stroke(U,{{-1.16,3.35},{1.16,3.35},{2.,2.5},{2.,-2.5},{1.16,-3.35},{-1.16,-3.35},
                    {-2.,-2.5},{-2.,2.5},{-1.16,3.35}});break;
                case 1:Stroke(U,{{-1.5,1.75},{.37,3.35},{.37,-3.35}});Stroke(U,{{-1.4,-3.35},{1.98,-3.35}});break;
                case 2:Stroke(U,{{-2.,2.31},{-1.,3.35},{1.,3.35},{2.,2.45},{2.,1.1},{-2.,-2.51},{-2.,-3.35},{2.12,-3.35}});break;
                case 3:Stroke(U,{{-2.,3.35},{2.,3.35},{-.53,.25},{1.1,.25},{2.,-.76},{2.,-2.44},{1.,-3.35},{-1.,-3.35},{-2.,-2.46}});break;
                case 4:Stroke(U,{{1.,-3.35},{1.,3.35},{-2.23,-.83},{-2.23,-1.41},{2.33,-1.41}});break;
                case 5:Stroke(U,{{2.,3.35},{-1.75,3.35},{-2.,.41},{1.03,.41},{2.,-.6},{2.,-2.4},{1.,-3.35},{-1.,-3.35},{-2.,-2.4}});break;
                case 6:case 8:case 9:{
                    const int N=Number%10;
                    if(N!=6) Stroke(U,{{2.,0.},{2.,2.51},{1.12,3.35},{-1.,3.35},{-2.,2.51},{-2.,.83},{-1.,0.},{1.,0.},{2.,.85}});
                    else Stroke(U,{{-2.,-.85},{-2.,1.35},{.18,3.35}});
                    if(N!=9) Stroke(U,{{-2.,0.},{-2.,-2.51},{-1.12,-3.35},{1.,-3.35},{2.,-2.51},{2.,-.83},{1.,0.},{-1.,0.},{-2.,-.85}});
                    else Stroke(U,{{2.,.85},{2.,-1.35},{-.18,-3.35}});
                    break;
                }
                case 7:Stroke(U,{{-2.,3.35},{2.,3.35},{-.98,-3.35}});break;
            }
        }
        if(!Front) {
            M.Line(Point(-13.49,-5.38),Point(13.49,-5.38),Normal,.5,FColor(33,74,122,159));
            M.Line(Point(-7.31,5.11),Point(7.31,5.11),Normal,.65,FColor(33,74,122,159));
        }
    }

    // Topology is constant across all recorded gears/RPM. The readout
    // must lie on the actual display (not a third floating black box).
    FMesh Readout(int32 Gear,int32 RPM,int32 Family)
    {
        FMesh M;
        const auto Dial=[&](double U,double V){
            const double X0=Family==2?22.55:Family==3?22.14+3.*(1.-Sq((U-19.)/35.)):19.84;
            const double H=Family==2?83.9:Family==3?81.9:80.;
            return FVector(X0,-37.+U,H+V);
        };
        const int Bits=Masks[FMath::Clamp(Gear,0,9)];
        const auto Segment=[&](double U,double V,double W,double H,bool On){
            M.Line(Dial(U,V),Dial(U+W,V+H),-X,.61,On?Pixel:Screen);
        };
        Segment(-1.35,3.,2.7,0.,Bits&1);
        Segment(1.35,3.,0.,-3.,Bits&2);
        Segment(1.35,0.,0.,-3.,Bits&4);
        Segment(-1.35,-3.,2.7,0.,Bits&8);
        Segment(-1.35,-3.,0.,3.,Bits&16);
        Segment(-1.35,0.,0.,3.,Bits&32);
        Segment(-1.35,0.,2.7,0.,Bits&64);
        if(Family==0)
        {
            // GR Supra: one round tachometer, lit clockwise from the lower
            // left, red zone at the end, gear numeral inside the ring.
            const double R=6.6;
            // Redline numerals 0-7 (x1000 rpm) inside the ring.
            const ConsoleArt::FPanel Face{M,{19.8,-37.,80.}};
            for(int N=0;N<8;++N)
            {
                const double T=(1.25-1.5*N/7.)*UE_DOUBLE_PI;
                const char Digit[2]={char('0'+N),0};
                Face.Mark(Digit,FMath::Cos(T)*R*.62,FMath::Sin(T)*R*.62,.8,N>=6?FColor(215,41,33,19):FColor(150,170,182,19));
            }
            for(int K=0;K<18;++K)
            {
                const double T=(1.25-1.5*K/17.)*UE_DOUBLE_PI;
                const double C=FMath::Cos(T),S=FMath::Sin(T);
                const bool Red=K>=15;
                const FColor On=Red?FColor(215,41,33,19):FColor(190,214,228,19);
                M.Line(Dial(C*R*.82,S*R*.82),Dial(C*R,S*R),-X,K%2?.34:.5,RPM<=K?(Red?FColor(96,30,28,19):FColor(78,90,100,19)):On);
            }
            return M;
        }
        for(int K=0;K<18;++K)
        {
            const bool Analog=Family==4;
            const double T=(Analog?-.726+1.452*K/17.:-.5+K/17.)*UE_DOUBLE_PI;
            const double U=(Analog?5.44:9.39)*FMath::Sin(T);
            const double V=(Analog?5.44:4.13)*FMath::Cos(T);
            M.Line(Dial(U*.78,V*.78),Dial(U,V),-X,Analog?.32:.63,
                Analog?(RPM==K+1?Gold:Ice):RPM<=K?Screen:K<15?Pixel:Gold);
        }
        if(Family==4) {
            const double T=(-.726+1.452*RPM/18.)*UE_DOUBLE_PI;
            const FVector Tip=Y*FMath::Sin(T)+Z*FMath::Cos(T);
            // The needle sweeps outside the live gear glyph.
            M.Line(Dial(0.,0.)+Tip*3.5-X*.075,Dial(0.,0.)+Tip*5.26-X*.075,-X,.44,
                FColor(215,41,33,19));
        }
        return M;
    }
#include "RoadSculpt.h"
#include "RoadR8GtrArt.h"
#include "RoadCivicGr86Art.h"
#include "RoadGmArt.h"
#include "RoadDb11Mc20Art.h"
#include "RoadAdd4.h"
#include "RoadBlowerFlaps.h"

    namespace RoadFamily = RoadSportRoster;

    HeroRoadModel HeroFor(int32 Family)
    {
        return Family==RoadFamily::R8 ? HeroRoadModel::R8 : HeroRoadModel::Gtr;
    }

    bool IsHero(int32 Family) { return Family==RoadFamily::R8 || Family==RoadFamily::Gtr; }
    bool IsGm(int32 Family) { return Family==RoadFamily::Zr1 || Family==RoadFamily::Camaro; }
    // Exteriors baked from calibrated photographs; nothing downstream may reshape them.
    const FSculptBody* Sculpted(int32 Family)
    {
        static const FSculptBody* const Shapes[]={&RoadSculptData::Supra,&RoadSculptData::Z,&RoadSculptData::Mustang,
            &RoadSculptData::M2,&RoadSculptData::Cayman,&RoadSculptData::R8,&RoadSculptData::Gtr,&RoadSculptData::Civic,
            &RoadSculptData::Gr86,&RoadSculptData::Zr1,&RoadSculptData::Camaro,&RoadSculptData::Db11,&RoadSculptData::Mc20,
            &RoadSculptData::F296,&RoadSculptData::Lt765,&RoadSculptData::Revuelto,&RoadSculptData::Charger70};
        static_assert(UE_ARRAY_COUNT(Shapes)==RoadFamily::FamilyCount);
        return Shapes[Family];
    }
    // Where the interior mirror is glued to the measured windscreen.
    FVector MirrorBond(int32 Family)
    {
        if(Family==RoadFamily::Ferrari) return {49.,0.,111.4};
        if(Family==RoadFamily::McLaren) return {44.,0.,114.6};
        if(Family==RoadFamily::Lamborghini) return {63.,0.,109.2};
        if(Family==RoadFamily::Charger) return {38.,0.,132.2};
        static const FVector Bond[]={{15.5,0.,116.3},{14.2,0.,121.3},{17.6,0.,128.9},{15.5,0.,126.6},{37.5,0.,114.2},{58.6,0.,116.6},{23.2,0.,126.8}};
        return Bond[Family];
    }
    // Photographed shell round a cabin that was laid out for the earlier body.
    template<class FBody,class FCabin>
    int32 Assemble(FBody& Body,int32 Family,FColor Paint,const FVector& MirrorBond,FCabin&& Cabin,double Pan=0.,FMesh* LegacyLegs=nullptr,FMesh* Pedals=nullptr,FMesh* Seat=nullptr,FMesh* OriginalToeBoard=nullptr,FMesh* CandidateToeBoard=nullptr)
    {
        FSculptedShell Form;
        const FSculptBody& Shape=*Sculpted(Family);
        if(!Form.Unpack(Shape,Paint,Body.M,Body.Glass,Body.Stop,Body.Optics)) return INDEX_NONE;
        Body.PlatePos=Shape.Plate;
        CabinMirror(Body.M,MirrorBond,Family==RoadFamily::Charger?2:IsAdd4(Family)?5:Family);
        const int32 CabinStart=Body.M.P.Num();
        Cabin();
        Form.Tuck(Body.M,CabinStart,Pan);
        if(LegacyLegs && !LegacyLegs->P.IsEmpty())Form.Tuck(*LegacyLegs,0,Pan);
        if(Pedals)for(int32 K=0;K<3;++K)if(!Pedals[K].P.IsEmpty())Form.Tuck(Pedals[K],0,Pan);
        if(Seat)for(int32 K=0;K<2;++K)if(!Seat[K].P.IsEmpty())Form.Tuck(Seat[K],0,Pan);
        if(OriginalToeBoard&&!OriginalToeBoard->P.IsEmpty())Form.Tuck(*OriginalToeBoard,0,Pan);
        // M2 candidate is reconstructed from exact post-Tuck RFIT coordinates.
        if(Family!=RoadFamily::M2&&CandidateToeBoard&&!CandidateToeBoard->P.IsEmpty())Form.Tuck(*CandidateToeBoard,0,Pan);
        return CabinStart;
    }
    // The Charger is the black film-style car whoever drives it.
    bool OnlyBlack(int32 Family) { return Family==RoadFamily::Charger; }

    // The trim material is a dielectric, so plated and machined parts look like
    // grey plastic in it. Lift those triangles out for a real metal instead.
    void LiftMetal(FMesh& From,FMesh& Mirror,FMesh& Cast)
    {
        const auto Is=[](const FLinearColor& C,const FColor& Tone)
        {
            return C.Equals(FLinearColor::FromSRGBColor(Tone),2.e-3f);
        };
        const auto Kind=[&](int32 V)
        {
            const auto& C=From.C[V];
            return Is(C,Steel)||Is(C,Add4Road::Chrome)?1:Is(C,FColor(118,121,126,96))?2:0;
        };
        FMesh Rest;
        FMesh* const Parts[3]={&Rest,&Mirror,&Cast};
        TArray<int32> Maps[3];
        for(auto& Map:Maps) Map.Init(INDEX_NONE,From.P.Num());
        for(int32 I=0;I+2<From.I.Num();I+=3)
        {
            const int32 A=Kind(From.I[I]);
            const int32 Use=A==Kind(From.I[I+1])&&A==Kind(From.I[I+2])?A:0;
            for(int32 K=0;K<3;++K)
            {
                const int32 V=From.I[I+K];
                int32& To=Maps[Use][V];
                if(To==INDEX_NONE)
                {
                    To=Parts[Use]->P.Add(From.P[V]);
                    Parts[Use]->N.Add(From.N[V]);
                    Parts[Use]->UV.Add(From.UV[V]);
                    Parts[Use]->C.Add(From.C[V]);
                }
                Parts[Use]->I.Add(To);
            }
        }
        From=MoveTemp(Rest);
    }
    bool IsEuro(int32 Family) { return Family==RoadFamily::Db11 || Family==RoadFamily::Mc20; }

    bool ManualGearbox(int32 Family)
    {
        return Family==RoadFamily::Camaro || Family==RoadFamily::Charger || (Family<RoadFamily::Zr1 && Family!=RoadFamily::Supra && !IsHero(Family));
    }
    FVector SelectorCentre(int32 Family)
    {
        if(Family==RoadFamily::Camaro) return GmRoadRig(false).Selector;
        if(Family==RoadFamily::Charger) return {2.,0.,65.};
        if(RoadFamily::IsRightHandDrive(Family)) return {3.05,0.,63.06};
        return {Family>=RoadFamily::M2?2.:4.,0.,56.};
    }
    FVector HeadMount(int32 Family)
    {
        if(IsHero(Family)) return HeroDriverRig(HeroFor(Family)).Helmet;
        if(IsGm(Family)) return GmRoadRig(Family==RoadFamily::Zr1).Helmet;
        if(IsEuro(Family)) return EuroDriverRig(Family==RoadFamily::Mc20).Helmet;
        if(IsAdd4(Family)) return Add4DriverRig(Family).Helmet;
        const bool Rhd=RoadFamily::IsRightHandDrive(Family);
        const double ZPos=Family==RoadFamily::Civic ? 109. :
            (Family==RoadFamily::M2 || Family==RoadFamily::Mustang) ? 108. : 102.;
        return {-42.,Rhd?37.:-37.,ZPos};
    }
    // Thighs, calves and shoes for the cabins that were built without them. Same sections as the R8's
    // driver, shifted between the seat and each car's own pedals so that they pass under its wheel.
    void DriverLegs(FMesh& M,int32 Family)
    {
        const FVector Head=HeadMount(Family);
        const double Toe=Family==RoadFamily::Zr1?49.:Family==RoadFamily::Camaro?40.:Family==RoadFamily::Charger?66.:69.;
        const double Lift=IsGm(Family)?0.:4.2;
        const auto At=[&](double Q){return FMath::Lerp(Head.X-11.,Toe,(Q+43.)/116.66);};
        for(double Sign:{-1.,1.})
        {
            const double Pelvis=Head.Y+Sign*8.25,Knee=Head.Y+Sign*10.74,Shoe=Head.Y+(Sign<0.?-8.:9.1);
            M.Loft({{At(-43.),6.9,34.,60.,Pelvis},{At(-30.),9.25,33.,51.,Pelvis},
                {At(-5.),7.4,36.8,52.5,Knee},{At(11.9),6.33,39.5,52.,Knee},
                {At(19.4),5.78,38.9,50.5,Knee},{At(23.1),5.47,37.3,47.8,Knee},
                {At(49.),4.8,24.1+Lift,34.4+Lift,FMath::Lerp(Knee,Shoe,.68)},
                {At(57.),4.25,22.3+Lift,30.5+Lift,Shoe}},Fabric,.81,14);
            M.Loft({{At(53.),3.41,21.+Lift,30.+Lift,Shoe},{At(56.8),4.32,20.2+Lift,31.5+Lift,Shoe},
                {At(65.7),4.66,21.+Lift,32.65+Lift,Shoe},{At(72.1),4.48,26.2+Lift,35.35+Lift,Shoe},
                {At(73.66),3.41,29.+Lift,34.1+Lift,Shoe}},Hide,.76,16);
        }
    }
    FMesh SelectorMesh(int32 Family)
    {
        FMesh M;
        M.Rod({1.10,0.,-10.},{0.,0.,0.},1.34,Steel,16);
        M.Oval({0.,0.,0.},{3.01,3.16,3.36},Family==RoadFamily::Civic?Steel:Family==RoadFamily::Charger?Add4Road::Wood:Hide,24);
        M.Oval({-.37,0.,2.91},{1.85,2.10,.52},Steel,20);
        M.Line({-.45,-1.32,3.41},{-.45,1.32,3.41},Z,.15,Black);
        for(double U:{-1.1,0.,1.1}) M.Line({-1.31,U,3.38},{.53,U,3.38},Z,.15,Black);
        return M;
    }

    FMesh FamilySteering(int32 Family)
    {
        if(IsHero(Family)) return HeroSteering(HeroFor(Family));
        if(IsGm(Family)) return GmRoadSteering(Family==RoadFamily::Zr1);
        if(IsEuro(Family)) return EuroSteering(Family==RoadFamily::Mc20);
        if(IsAdd4(Family)) return Add4Steering(Family);
        if(RoadFamily::IsRightHandDrive(Family)) return CivicGr86Steering(Family==RoadFamily::Civic);
        return Steering(Family);
    }

    FMesh FamilyReadout(int32 Gear,int32 RPM,int32 Family)
    {
        if(IsHero(Family)) return HeroReadout(Gear,RPM,HeroFor(Family));
        if(IsGm(Family)) return GmRoadReadout(Gear,RPM,Family==RoadFamily::Zr1);
        if(IsEuro(Family)) return EuroReadout(Gear,RPM,Family==RoadFamily::Mc20);
        if(IsAdd4(Family)) return Add4Readout(Gear,RPM,Family);
        if(RoadFamily::IsRightHandDrive(Family)) return CivicGr86Readout(Gear,RPM,Family==RoadFamily::Civic);
        return Readout(Gear,RPM,Family);
    }

    int32 RpmBand(float Rpm,int32 Family)
    {
        // Retain the five legacy layouts. Subsequent vehicles use the
        // configured limiter of the corresponding simulation spec.
        static constexpr float AddedLimiter[]={8700.f,7100.f,7000.f,7500.f,8000.f,6600.f,7200.f,8000.f,8500.f,8500.f,9500.f,7000.f};
        static_assert(UE_ARRAY_COUNT(AddedLimiter)==RoadFamily::FamilyCount-RoadFamily::R8);
        const float Step=Family<RoadFamily::R8 ? 410.f : AddedLimiter[Family-RoadFamily::R8]/18.f;
        return FMath::Clamp(FMath::RoundToInt(Rpm/Step),0,18);
    }
}

// Installation context for one road field. Bind configures shared materials and
// the vehicle-specific mesh sources; this builder owns per-family installation.
struct FRoadCarGrid::FBindContext
{
    UWorld* World;
    const TArray<FLinearColor>& Paint;
    TArray<FCar>& Cars;
    bool bRain,bDriverFigureV2;
    UMaterialInterface *Surface,*Glazing,*PaintMaster,*FrontCover,*RearCover,*Reflector,*Metal;
    USkeletalMesh *Asset,*OfficialAsset,*AnatomicalAsset,*MC20Asset;
    bool bOfficialRoad,bOfficialReady,bHumanAsset,bAnatomicalAsset,bMC20Asset,StockFinish;
    SpectatorBody::FMesh (&LegacyLegs)[RoadSportRoster::FamilyCount];
    SpectatorBody::FMesh (&DriverPedals)[RoadSportRoster::FamilyCount][3];
    SpectatorBody::FMesh (&DriverSeat)[RoadSportRoster::FamilyCount][2];
    SpectatorBody::FMesh &SupraOriginalToeBoard,&SupraCandidateToeBoard,&M2OriginalToeBoard,&M2CandidateToeBoard,&MustangOriginalToeBoard,&MustangCandidateToeBoard;
    double& FinishSeconds;
    void FinishCabin(SpectatorBody::FMesh& Mesh,int32 First)
    {
        using namespace RoadArt;
        if(StockFinish) return;
        using Colour=FLinearColor;
        struct FSwatch {
            Colour Old,New;
            FSwatch(FColor Source,FColor Target)
                : Old(Colour::FromSRGBColor(Source)),New(Colour::FromSRGBColor(Target)) {}
        };
        static const FSwatch Palette[]={
            {Black,{41,43,46,114}}, {{35,36,40,170},{60,62,65,170}},
            {Hide,{65,68,71,193}}, {Carbon,{49,52,57,215}}, {Fabric,{63,65,69,240}}
        };
        for(int32 I=First;I<Mesh.C.Num();++I)
        {
            auto& C=Mesh.C[I];
            for(const auto& Swatch:Palette)
                if(C.Equals(Swatch.Old,1.e-5f)) { C=Swatch.New; break; }
        }
    }
    template<class TBody> bool InstallFamily(int Id,TBody& Body,int32 CabinStart,TOptional<FVector> FrontPlate={})
    {
        using namespace RoadArt;
        if(CabinStart==INDEX_NONE) return false;
        const FSculptBody* Form=Sculpted(Id);
        FMesh& Occupant=bHumanAsset?LegacyLegs[Id]:Body.M;
        RaceDriver::RoadSuit(Occupant,HeadMount(Id),RoadFamily::IsRightHandDrive(Id),IsHero(Id)||IsGm(Id)||IsEuro(Id)||IsAdd4(Id));
        if(IsGm(Id)||IsEuro(Id)||IsAdd4(Id)) DriverLegs(Occupant,Id);
        if(bHumanAsset)FinishCabin(Occupant,0);
        if(bHumanAsset && Id<3 && Id!=RoadFamily::Supra)
        {
            // These source cabins had no plates. Fit a visual pedal set inside
            // their authored footwell, ahead of the existing parked shoes and
            // rear of the hard firewall at X55. This is a visual estimate, not
            // a measured real-car pedal or a simulation control change.
            for(int32 K=0;K<3;++K)if(K||ManualGearbox(Id))
            {
                const double PadY=-48.+K*11.,Zp=K==2?26.:31.;auto& P=DriverPedals[Id][K];
                P.Rod({54.,PadY,Zp+9.},{53.,PadY,Zp},.65,Black,12);
                P.Oval({52.,PadY,Zp},{.82,K==2?2.55:3.05,K==2?5.4:3.1},Steel,18);
                for(int32 L=-1;L<=1;++L)P.Rod({51.14,PadY-2.,Zp+1.3*L},{51.14,PadY+2.,Zp+1.3*L},.18,Black,8);
            }
        }
        FMesh Controls=FamilySteering(Id);
        FinishCabin(Controls,0);
        static_assert(UE_ARRAY_COUNT(BodyBuck::Departure)==RoadFamily::Zr1);
        static_assert(UE_ARRAY_COUNT(BodyBuck::GlassFit)==RoadFamily::Zr1);
        // New body meshes have their wheelhouse and glazing clearances built in;
        // the archival shape adjustments belong only to the original nine.
        if(Id<RoadFamily::Zr1 && !Form) BodyBuck::Departure[Id].Form(Body.M,CabinStart);
        FinishCabin(Body.M,CabinStart);
#if RACE_QA_TOOLS
        if(FSimAppOptions::Get().bRoadBounds)
        {
            FBox PaintBox(ForceInit),All(ForceInit);
            for(int32 V=0;V<Body.M.P.Num();++V)
            {
                All+=FVector(Body.M.P[V]);
                if(FMath::Abs(Body.M.C[V].A-74.f/255.f)<.001f) PaintBox+=FVector(Body.M.P[V]);
            }
            UE_LOG(LogTemp,Display,TEXT("RoadBounds id=%d paint x=[%.1f,%.1f] y=[%.1f,%.1f] z=[%.1f,%.1f] all x=[%.1f,%.1f] y=[%.1f,%.1f] z=[%.1f,%.1f]"),
                Id,PaintBox.Min.X,PaintBox.Max.X,PaintBox.Min.Y,PaintBox.Max.Y,PaintBox.Min.Z,PaintBox.Max.Z,All.Min.X,All.Max.X,All.Min.Y,All.Max.Y,All.Min.Z,All.Max.Z);
            // Silhouette profile: per 20 cm x-bin, highest paint z and widest paint |y|.
            FString Prof;
            for(int32 B=-14;B<14;++B)
            {
                const double X0=B*20.,X1=X0+20.;
                double Zm=-1.,Ym=0.;
                for(int32 V=0;V<Body.M.P.Num();++V)
                {
                    const FVector P(Body.M.P[V]);
                    if(P.X<X0||P.X>=X1||FMath::Abs(Body.M.C[V].A-74.f/255.f)>=.001f) continue;
                    Zm=FMath::Max(Zm,P.Z);
                    if(P.Z<100.) Ym=FMath::Max(Ym,(double)FMath::Abs(P.Y));
                }
                if(Zm>=0.) Prof+=FString::Printf(TEXT(" %d:%.0f/%.0f"),(int32)X0,Zm,Ym);
            }
            UE_LOG(LogTemp,Display,TEXT("RoadProfile id=%d%s"),Id,*Prof);
            // Same, every material (wings and spoilers are often carbon), 5 cm bins: top/bottom.
            FString AllProf;
            for(int32 B=-60;B<60;++B)
            {
                double Zm=-1.,Zl=1.e9;
                for(int32 V=0;V<Body.M.P.Num();++V)
                {
                    const FVector P(Body.M.P[V]);
                    if(P.X>=B*5.&&P.X<B*5.+5.) { Zm=FMath::Max(Zm,P.Z); Zl=FMath::Min(Zl,(double)P.Z); }
                }
                if(Zm>=0.) AllProf+=FString::Printf(TEXT(" %d:%.1f/%.1f"),B*5,Zm,Zl);
            }
            UE_LOG(LogTemp,Display,TEXT("RoadProfileAll id=%d%s"),Id,*AllProf);
        }
#endif
        const double Began=FPlatformTime::Seconds();
        if(!Form)
        {
        BodyFinish::FaceRear(Body.Stop,[](int32){return true;});
        BodyFinish::FaceRear(Body.Optics.Reflectors,[&](int32 V){return Body.Optics.Reflectors.P[V].X<-150.;});
        BodyFinish::FaceRear(Body.M,[&](int32 V){
            const FLinearColor& C=Body.M.C[V];
            return V<CabinStart && Body.M.P[V].X<-150. && C.R>.02f && C.R>3.f*C.G && C.R>2.5f*C.B;
        });
        }
        if(Id==RoadFamily::R8 && !Form)
        {
            // The 4S nose and tail met the wings in hard vertical folds.
            BodyFinish::Roll(Body.M,CabinStart,[](const FVector& P){
                return Ease((FMath::Abs(P.X)-(P.X>0.?160.:182.))/(P.X>0.?22.:14.))*Ease((P.Z-24.)/10.);
            },60,Body.Optics.Polycarbonate,Body.Optics.Garnet,Body.Optics.Reflectors,Body.Stop);
        }
        if(Id!=RoadFamily::R8 && Id!=RoadFamily::Gtr && Id<RoadFamily::Zr1 && !Form)
        {
            // Pressed walls around the plate cross the sheet grid at an angle
            // and showed as steps. Ease them; the plate's own seat stays flat.
            const FVector Seat=Body.PlatePos;
            BodyFinish::Roll(Body.M,CabinStart,[Seat](const FVector& P){
                const double Y1=FMath::Abs(P.Y),Z1=FMath::Abs(P.Z-Seat.Z);
                return Ease((Seat.X+34.-P.X)/8.)*Ease(FMath::Max((Y1-17.)/4.,(Z1-8.)/3.))
                    *Ease((46.-Y1)/9.)*Ease(((P.Z<Seat.Z?14.:22.)-Z1)/(P.Z<Seat.Z?4.:7.));
            },18,Body.Optics.Polycarbonate,Body.Optics.Garnet,Body.Optics.Reflectors,Body.Stop);
        }
        // Use the opaque PBR paint already cooked with the app. A single
        // alpha tag separates exterior body panels from lamps and cabin trim;
        // the latter keep the original readable textured material.
        FMesh Panels, Trim, Mirror, Cast, WheelMirror[4], WheelCast[4];
        const bool bMetal=Metal && Id==RoadFamily::Charger;
        TArray<int32> PanelMap, TrimMap;
        PanelMap.Init(INDEX_NONE,Body.M.P.Num());
        TrimMap.Init(INDEX_NONE,Body.M.P.Num());
        const auto IsPaint=[&](int32 V) { return FMath::Abs(Body.M.C[V].A-74.f/255.f)<.001f; };
        for(int32 I=0;I+2<Body.M.I.Num();I+=3)
        {
            const bool bPaint=IsPaint(Body.M.I[I]) && IsPaint(Body.M.I[I+1]) && IsPaint(Body.M.I[I+2]);
            FMesh& Part=bPaint ? Panels : Trim;
            TArray<int32>& Remap=bPaint ? PanelMap : TrimMap;
            for(int32 K=0;K<3;++K)
            {
                const int32 V=Body.M.I[I+K];
                if(Remap[V]==INDEX_NONE)
                {
                    Remap[V]=Part.P.Add(Body.M.P[V]);
                    Part.N.Add(Body.M.N[V]);
                    Part.UV.Add(Body.M.UV[V]);
                    Part.C.Add(Body.M.C[V]);
                }
                Part.I.Add(Remap[V]);
            }
        }
        if(Panels.I.IsEmpty() || Trim.I.IsEmpty()) return false;
        FMesh MeasuredLegacyTrim,MeasuredHumanTrim;
        const bool bMeasuredGR86=bHumanAsset&&Id==RoadFamily::Gr86&&RoadArt::SplitMeasuredGR86Trim(Trim,MeasuredLegacyTrim,MeasuredHumanTrim);
        const bool bApproxZ=bHumanAsset&&Id==RoadFamily::Z&&RoadArt::SplitApproxZTrim(Trim,MeasuredLegacyTrim,MeasuredHumanTrim);
        const bool bApproxCamaro=bHumanAsset&&Id==RoadFamily::Camaro&&RoadArt::SplitApproxCamaroTrim(Trim,MeasuredLegacyTrim,MeasuredHumanTrim);
        const bool bApproxCivic=bHumanAsset&&Id==RoadFamily::Civic&&RoadArt::SplitApproxCivicTrim(Trim,MeasuredLegacyTrim,MeasuredHumanTrim);
        const bool bApproxMid=bHumanAsset&&RoadArt::IsApproxMidEngineFamily(Id)&&RoadArt::SplitApproxMidEngineTrim(Id,Trim,MeasuredLegacyTrim,MeasuredHumanTrim);
        const bool bApproxCayman=bHumanAsset&&Id==RoadFamily::Cayman&&RoadArt::SplitApproxCaymanTrim(Trim,MeasuredLegacyTrim,MeasuredHumanTrim);
        const bool bMeasuredInterior=bMeasuredGR86||bApproxZ||bApproxCamaro||bApproxCivic||bApproxMid||bApproxCayman;
        // The Supra and GT-R have real open shut gaps with a dark seal in
        // them; treat that trim like a lamp so the gaps are not bridged.
        const FMesh NoSeal;
        if(bMetal) LiftMetal(Trim,Mirror,Cast);
        if(!Form)
        {
            BodyFinish::Blend(Panels,Body.Optics.Polycarbonate,Body.Optics.Garnet,Body.Optics.Reflectors,Body.Stop,
                Id==RoadFamily::Supra||Id==RoadFamily::Gtr?Trim:NoSeal);
            BodyFinish::SeatLines(Trim,Panels);
        }
        FinishSeconds+=FPlatformTime::Seconds()-Began;
        BodyFinish::Dump(Panels,Id,TEXT("paint"));
        BodyFinish::Dump(Trim,Id,TEXT("trim"));
        BodyFinish::Dump(Body.Stop,Id,TEXT("stop"));
        BodyFinish::Dump(Body.Optics.Garnet,Id,TEXT("garnet"));
        BodyFinish::Dump(Body.Optics.Reflectors,Id,TEXT("reflect"));
        BodyFinish::Dump(Body.Glass,Id,TEXT("glass"));
        BodyFinish::Dump(Body.Optics.Polycarbonate,Id,TEXT("lens"));
        BodyFinish::Dump(Controls,Id,TEXT("controls"));
        BodyFinish::Dump(FamilyReadout(3,9,Id),Id,TEXT("readout"));
        FMesh Flap[3],FlapMirror[3],FlapCast[3];
        if(Id==RoadFamily::Charger)
        {
            Flap[0]=BlowerFlaps::Butterflies();Flap[1]=BlowerFlaps::Levers();Flap[2]=BlowerFlaps::PushRods();
            for(int K=0;K<3;++K)
            {
                BodyFinish::Dump(Flap[K],Id,*FString::Printf(TEXT("flap%d"),K));
                if(bMetal) LiftMetal(Flap[K],FlapMirror[K],FlapCast[K]);
            }
        }
        const int32 Start=Trim.P.Num(),StartI=Trim.I.Num();
        FMesh Wheels[4],Calipers[4];
        for(int K=0;K<4;++K) {
            const double Side=(K&1)?1.:-1.;
            const auto Mount=[&](const auto& Axle)
            {
                Wheels[K]=Axle.RollingMesh();
                Calipers[K]=Axle.BrakeCaliper();
            };
            if(IsHero(Id)) Mount(FHeroRoadAxle(HeroFor(Id),K<2,Side));
            else if(IsGm(Id)) Mount(FGmRoadAxle(Id==RoadFamily::Zr1,K<2,Side));
            else if(IsEuro(Id)) Mount(FEuroRoadAxle(Id==RoadFamily::Mc20,K<2,Side));
            else if(IsAdd4(Id)) Mount(FAdd4Axle(Id,K<2,Side));
            else if(RoadFamily::IsRightHandDrive(Id)) Mount(FCivicGr86Axle(Id==RoadFamily::Civic,K<2,Side));
            else Mount(FRoadAxle(Id,K<2,Side));
            // The Camaro's published track and tyre width add up to more than its
            // published body width; seat its wheels just inside the arch lips.
            if(Id==RoadFamily::Camaro) for(FMesh* Part:{&Wheels[K],&Calipers[K]})
                for(auto& P:Part->P) P.Y-=Side*(K<2?1.6:2.2);
            if(bMetal) LiftMetal(Wheels[K],WheelMirror[K],WheelCast[K]);
            BodyFinish::Dump(Wheels[K],Id,*FString::Printf(TEXT("wheel%d"),K));
            BodyFinish::Dump(Calipers[K],Id,*FString::Printf(TEXT("caliper%d"),K));
        }
        for(int Index=0;Index<Cars.Num();++Index)
        {
            if(RoadSportRoster::FamilyBySlot(Index)!=Id) continue;
            auto* Owner=World->SpawnActor<AActor>();
            if(!Owner) return false;
            FColor Colour=Paint.IsValidIndex(Index)? Paint[Index].ToFColor(true):Bright;
            FLinearColor Tint=FLinearColor::FromSRGBColor(Colour);
            const float Luma=Tint.GetLuminance();
            // Keep driver colours recognisable. Very bright base coats
            // clipped upper surfaces to white; very dark ones lost the folds.
            Tint=FMath::Lerp(FLinearColor(Luma,Luma,Luma,1.f),Tint,.79f)*
                FMath::Lerp(.93f,.72f,FMath::Clamp((Luma-.37f)/.54f,0.f,1.f));
            Tint+=FLinearColor(.012f,.014f,.017f,0.f)*FMath::Clamp((.12f-Luma)/.11f,0.f,1.f);
            if(OnlyBlack(Id)) Tint=FLinearColor(.0065f,.007f,.008f);
            Tint.A=1.f;
            auto* PaintFinish=UMaterialInstanceDynamic::Create(PaintMaster,Owner);
            if(!PaintFinish) return false;
            PaintFinish->SetVectorParameterValue(TEXT("BaseColor"),Tint);
            // The base pigment is diffuse with a small flake contribution.
            // Separate its broad lobe from the sharper, colourless clear film.
            // Reduce the analytic sky floor; never brighten it as a substitute
            // for a reflection of the actual grandstand or passing traffic.
            const float Flake=StockFinish?(Luma<.13f?.24f:.18f):(Luma<.13f?.153f:.089f);
            PaintFinish->SetScalarParameterValue(TEXT("Metallic"),Flake);
            PaintFinish->SetScalarParameterValue(TEXT("Roughness"),StockFinish?.246f:.313f);
            PaintFinish->SetScalarParameterValue(TEXT("ClearCoat"),StockFinish?.88f:.90f);
            PaintFinish->SetScalarParameterValue(TEXT("ClearCoatRoughness"),StockFinish?.109f:.087f);
            PaintFinish->SetScalarParameterValue(TEXT("CoatSkyReturn"),StockFinish?1.f:.83f);
            auto& Car=Cars[Index];
            Car.ManualRecording=nullptr;Car.ManualScannedThrough=0;Car.ManualEvents.Reset();
            Car.OriginalPaint=Tint;
            Car.Shell=Panels.Install(Owner,PaintFinish);
            FVector PlateAt=Body.PlatePos;
            if(Id>=RoadFamily::Zr1 || Form)
            {
                // These tails had the characters but no plate behind them.
                double Rear=PlateAt.X;
                const FMesh Local=Emblems::Window(Body.M,PlateAt.Y-17.,PlateAt.Y+17.,PlateAt.Z-8.,PlateAt.Z+8.);
                for(int A=-4;A<=4;++A) for(int B=-3;B<=3;++B)
                {
                    FVector P,N;
                    if(Emblems::Surface(Local,PlateAt.Y+A*4.1,PlateAt.Z+B*2.4,false,P,N)&&P.X>PlateAt.X-9.) Rear=FMath::Min(Rear,P.X);
                }
                const double Zp=PlateAt.Z,Back=PlateAt.X+2.5;
                Trim.Loft({{Rear-.62,16.83,Zp-7.45,Zp+7.45},{Rear-.45,17.38,Zp-7.74,Zp+7.74},
                    {Back,17.53,Zp-7.92,Zp+7.92}},Black,.184,32);
                Trim.Loft({{Rear-.86,16.13,Zp-6.9,Zp+6.9},{Rear-.64,16.33,Zp-7.1,Zp+7.1},
                    {Rear-.4,16.36,Zp-7.16,Zp+7.16}},FColor(204,211,214,171),.208,32);
                PlateAt.X=Rear-1.04;
            }
            Registration(Trim,PlateAt,Index+1);
            if(!FSimAppOptions::Get().bNoEmblems)
            {
                if(Form) Emblems::Seated(Trim,*Form,Id);
                else Emblems::Add(Trim,Body.M,Id);
            }
            if(FrontPlate) Registration(Trim,FrontPlate.GetValue(),Index+1,true);
            Car.CabinTrim=Trim.Install(Owner,Surface);
            Trim.P.SetNum(Start,EAllowShrinking::No);
            Trim.N.SetNum(Start,EAllowShrinking::No);
            Trim.C.SetNum(Start,EAllowShrinking::No);
            Trim.UV.SetNum(Start,EAllowShrinking::No);
            Trim.I.SetNum(StartI,EAllowShrinking::No);
            const auto Plate=[&](FMesh& Mesh,FLinearColor Shade,float Rough,USceneComponent* On=nullptr)
            {
                if(!bMetal || Mesh.I.IsEmpty()) return;
                auto* Finish=UMaterialInstanceDynamic::Create(Metal,Owner);
                if(!Finish) return;
                Finish->SetVectorParameterValue(TEXT("Tint"),Shade);
                Finish->SetScalarParameterValue(TEXT("Roughness"),Rough);
                auto* Part=Mesh.Install(Owner,Finish);
                if(On) Part->AttachToComponent(On,FAttachmentTransformRules::KeepRelativeTransform);
            };
            const FLinearColor Plated(.80f,.81f,.83f), Machined(.66f,.67f,.69f);
            Plate(Mirror,Plated,.085f);
            Plate(Cast,Machined,.29f);
            if(Id==RoadFamily::Charger)
            {
                TWeakObjectPtr<UProceduralMeshComponent>* const Parts[]={&Car.Flaps,&Car.FlapLevers,&Car.FlapRods};
                const auto Shut=BlowerFlaps::Pose(0.);
                for(int K=0;K<3;++K)
                {
                    auto* Part=Flap[K].Install(Owner,Surface);
                    Plate(FlapMirror[K],Plated,.10f,Part);
                    Plate(FlapCast[K],FLinearColor(.56f,.040f,.052f),.22f,Part); // red anodised plates
                    Part->SetRelativeLocationAndRotation(K==0?BlowerFlaps::Shaft:K==1?BlowerFlaps::Lever:Shut.Slide,
                        K==2?FQuat::Identity:Shut.Turn);
                    *Parts[K]=Part;
                }
            }
            // Only exterior, near-vertical glazing sees this attenuation.
            // Eye positions inside the cabin keep their existing transmission.
            auto* WindowFilm=UMaterialInstanceDynamic::Create(Glazing,Owner);
            if(!WindowFilm) return false;
            WindowFilm->SetScalarParameterValue(TEXT("SideGlassOpacity"),Id==1||Id==3?.486f:.461f);
            Car.Glass=Body.Glass.Install(Owner,WindowFilm);
            Car.Glass->SetCastShadow(false);
            UMaterialInterface* LensFinish=FrontCover?FrontCover:Glazing;
            if(IsEuro(Id) || IsAdd4(Id))
            {
                // These two low, long road-car covers are laminated over
                // dark cassettes. The race optic's uniform environment glow
                // made the whole aperture a white bowl in the axial shot.
                // Reuse the cooked angular transmission material, keeping
                // a narrow reflection at grazing angles and safe end caps.
                if(auto* Laminate=UMaterialInstanceDynamic::Create(Glazing,Owner))
                {
                    Laminate->SetVectorParameterValue(TEXT("GlassTint"),Id==RoadFamily::Mc20?
                        FLinearColor(.032f,.044f,.056f,1.f):FLinearColor(.036f,.045f,.054f,1.f));
                    Laminate->SetScalarParameterValue(TEXT("SideGlassOpacity"),.337f);
                    LensFinish=Laminate;
                }
            }
            Body.Optics.Polycarbonate.Install(Owner,LensFinish)->SetCastShadow(false);
            Body.Optics.Garnet.Install(Owner,RearCover?RearCover:Glazing)->SetCastShadow(false);
            Body.Optics.Reflectors.Install(Owner,Reflector?Reflector:Surface)->SetCastShadow(false);
            Car.Stop=Body.Stop.Install(Owner,Surface);
            Car.Stop->SetCastShadow(false);
            Car.Helm=RaceDriver::ShellHelmet(Colour,FColor(47,52,61,143),true).Install(Owner,Surface);
            Car.bRoadV2=bDriverFigureV2;
            if(bHumanAsset)
            {
                Car.LegacyBody=LegacyLegs[Id].Install(Owner,Surface);
                const auto* Fit=RoadFitV2::Find(Id);
                if(Fit)
                {
                    const bool bUseAnatomical=FRoadHumanV2::HasCalibratedGrip(Id);
                    auto* Selected=bOfficialReady?OfficialAsset:bUseAnatomical?(Id==RoadFamily::Mc20?(bMC20Asset?MC20Asset:nullptr):(bAnatomicalAsset?AnatomicalAsset:nullptr)):Asset;
                    const bool bBound=((Id!=RoadFamily::Gr86&&Id!=RoadFamily::Z&&Id!=RoadFamily::Camaro&&Id!=RoadFamily::Civic&&Id!=RoadFamily::Cayman&&!RoadArt::IsApproxMidEngineFamily(Id))||bMeasuredInterior)&&Car.Human.Bind(Car.Shell.Get(),Selected,*Fit,Id,Controls.P);
                    Car.Human.SetVisible(false);
                    UE_LOG(LogTemp,Display,TEXT("RoadDriverV2 family=%d car=%d asset=1 candidate_bound=%d official=%d"),Id,Index+1,bBound?1:0,bOfficialReady?1:0);
                    if(!DriverSeat[Id][0].P.IsEmpty()||!DriverSeat[Id][1].P.IsEmpty())
                    {
                        // Separate original driver chair from the rest of the
                        // cabin without moving it. Candidate chairs use only
                        // the measured RFIT visual fit transform; retain legacy
                        // geometry and visibility for failed/unresolved figures.
                        TArray<UPoseableMeshComponent*> Humans;Owner->GetComponents(Humans);
                        for(int32 J=0;J<2;++J)
                        {
                            if(DriverSeat[Id][J].P.IsEmpty())continue;
                            auto* Original=DriverSeat[Id][J].Install(Owner,Surface);
                            Original->ComponentTags.Add(J?TEXT("RoadSeatOriginal1"):TEXT("RoadSeatOriginal0"));
                            const auto* SeatFit=RoadFitV2::FindSeat(Id);
                            if(!SeatFit||!bBound||Humans.Num()!=1)continue;
                            if(Car.LegacyBody.IsValid())Original->AttachToComponent(Car.LegacyBody.Get(),FAttachmentTransformRules::KeepRelativeTransform);
                            FMesh Candidate=DriverSeat[Id][J];const FVector Pivot=SeatFit->BackPivot;
                            const FQuat Q(FVector::RightVector,J?-FMath::DegreesToRadians(SeatFit->Recline):0.);
                            const FVector Delta=SeatFit->Translation;
                            for(FVector& P:Candidate.P)P=Pivot+Q.RotateVector(P-Pivot)+Delta;
                            for(FVector& N:Candidate.N)N=Q.RotateVector(N);
                            // Actual RFIT vertical rays at the two unique
                            // colliding underside vertices (11 triangle
                            // occurrences) give the exact existing floor/sill
                            // surface +0.10cm. No upper support/backrest
                            // change. Tight source-coordinate matching avoids
                            // silently applying this calibration to changed art.
                            if(J==0 && (Id==RoadFamily::Supra||Id==RoadFamily::Z))
                            {
                                const FVector Points0[]={
                                    FVector(-51.,-36.98024,20.),
                                    Id==RoadFamily::Supra?FVector(7.,-60.,10.8):FVector(-30.,-60.,12.00074)};
                                const double Height0[]={20.03671,Id==RoadFamily::Supra?23.42081:23.86408};
                                TArray<uint8> Moved;Moved.Init(0,Candidate.P.Num());int32 Matches[2]{};
                                for(int32 Vertex0=0;Vertex0<Candidate.P.Num();++Vertex0)
                                    for(int32 K0=0;K0<2;++K0)if(Candidate.P[Vertex0].Equals(Points0[K0],.015)){Moved[Vertex0]=uint8(K0+1);++Matches[K0];}
                                if(Matches[0]>0&&Matches[1]>0)
                                {
                                    for(int32 Vertex0=0;Vertex0<Candidate.P.Num();++Vertex0)if(Moved[Vertex0])Candidate.P[Vertex0].Z=Height0[Moved[Vertex0]-1];
                                    TArray<uint8> Affected=Moved;TArray<FVector> Sum;Sum.Init(FVector::ZeroVector,Candidate.P.Num());
                                    for(int32 Face0=0;Face0+2<Candidate.I.Num();Face0+=3)
                                    {
                                        const int32 I0=Candidate.I[Face0],I1=Candidate.I[Face0+1],I2=Candidate.I[Face0+2];
                                        if(Moved[I0]||Moved[I1]||Moved[I2])Affected[I0]=Affected[I1]=Affected[I2]=1;
                                    }
                                    for(int32 Face0=0;Face0+2<Candidate.I.Num();Face0+=3)
                                    {
                                        const int32 I0=Candidate.I[Face0],I1=Candidate.I[Face0+1],I2=Candidate.I[Face0+2];if(!Affected[I0]&&!Affected[I1]&&!Affected[I2])continue;
                                        FVector Normal0=(Candidate.P[I1]-Candidate.P[I0]).Cross(Candidate.P[I2]-Candidate.P[I0]);
                                        if(Normal0.Dot(Candidate.N[I0]+Candidate.N[I1]+Candidate.N[I2])<0.)Normal0=-Normal0;
                                        Sum[I0]+=Normal0;Sum[I1]+=Normal0;Sum[I2]+=Normal0;
                                    }
                                    for(int32 Vertex0=0;Vertex0<Candidate.P.Num();++Vertex0)if(Affected[Vertex0]&&!Sum[Vertex0].IsNearlyZero())Candidate.N[Vertex0]=Sum[Vertex0].GetSafeNormal();
                                }
                                else UE_LOG(LogTemp,Warning,TEXT("RoadSeatUnderbody calibration mismatch family=%d matched=%d,%d"),Id,Matches[0],Matches[1]);
                            }
                            if(Id==RoadFamily::R8||Id==RoadFamily::Ferrari||Id==RoadFamily::Mc20)Candidate=RoadArt::MeasuredLowSeat(J!=0,Id==RoadFamily::R8,Id==RoadFamily::Ferrari,Id==RoadFamily::Mc20);
                            else if(Id==RoadFamily::M2)Candidate=RoadArt::MeasuredMoldedSeat(J!=0,false);
                            else if(Id==RoadFamily::Cayman)Candidate=RoadArt::ApproxCaymanMountedSeat(J!=0);
                            else if(Id==RoadFamily::Db11)Candidate=RoadArt::MeasuredDB11Seat(J!=0);
                            else if(Id==RoadFamily::Civic)Candidate=RoadArt::ApproxCivicMountedSeat(J!=0);
                            else if(Id==RoadFamily::Gr86)Candidate=RoadArt::MeasuredGR86MountedSeat(J!=0);
                            else if(Id==RoadFamily::Z)Candidate=RoadArt::ApproxZMountedSeat(J!=0);
                            else if(Id==RoadFamily::Camaro)Candidate=RoadArt::ApproxCamaroMountedSeat(J!=0);
                            else if(Id==RoadFamily::Gtr)Candidate=RoadArt::MeasuredGtrSeat(J!=0);
                            else if(Id==RoadFamily::Supra)Candidate=RoadArt::MeasuredSupraSeat(J!=0);
                            else if(Id==RoadFamily::Mustang)Candidate=RoadArt::MeasuredMustangLowMountedSeat(J!=0);
                            else if(Id==RoadFamily::Zr1)Candidate=RoadArt::MeasuredZR1MountedSeat(J!=0);
                            else if(Id==RoadFamily::Charger&&J==1&&!RoadArt::AdjustChargerLumbarCandidate(Candidate))UE_LOG(LogTemp,Warning,TEXT("RoadChargerLumbar calibration mismatch"));
                            if(bApproxMid)Candidate=RoadArt::ApproxMidEngineMountedSeat(Id,J!=0);
                            auto* NewSeat=Candidate.Install(Owner,Surface);NewSeat->ComponentTags.Add(TEXT("RoadHumanSeat"));
                            NewSeat->AttachToComponent(Humans[0],FAttachmentTransformRules::KeepRelativeTransform);
                            const auto* MountedSeat=RoadFitV2::FindSeat(Id);
                            const double Advance=bOfficialReady&&MountedSeat?Humans[0]->GetRelativeLocation().X-MountedSeat->H.X:0.;
                            NewSeat->SetRelativeLocation(-Humans[0]->GetRelativeLocation()+FVector(Advance,0.,0.));NewSeat->SetVisibility(false,true);
                        }
                    }
                    const bool bMountedM2=Id==RoadFamily::M2,bMountedMustang=Id==RoadFamily::Mustang;
                    if((Id==RoadFamily::Supra&&!SupraOriginalToeBoard.P.IsEmpty())||(bMountedM2&&!M2OriginalToeBoard.P.IsEmpty())||(bMountedMustang&&!MustangOriginalToeBoard.P.IsEmpty()))
                    {
                        // Keep the authored closed toe board in the legacy cabin.
                        // Adult diagnostic uses only the measured driver-side pocket;
                        // passenger/terminal/outer surfaces and original fallback stay.
                        FMesh Toe0=bMountedM2?M2OriginalToeBoard:bMountedMustang?MustangOriginalToeBoard:SupraOriginalToeBoard;FinishCabin(Toe0,0);
                        auto* Original=Toe0.Install(Owner,Surface);Original->ComponentTags.Add(TEXT("RoadToeBoardOriginal"));
                        TArray<UPoseableMeshComponent*> Humans;Owner->GetComponents(Humans);
                        // Original authored M2 pedal set is static legacy art.
                        // Retain it on fallback and hide only with the adult.
                        if(bMountedM2||bMountedMustang)for(int32 K=0;K<3;++K)if(!DriverPedals[Id][K].P.IsEmpty())
                        {
                            FMesh OldPedal=DriverPedals[Id][K];FinishCabin(OldPedal,0);auto* LegacyPedal=OldPedal.Install(Owner,Surface);
                            if(Car.LegacyBody.IsValid())LegacyPedal->AttachToComponent(Car.LegacyBody.Get(),FAttachmentTransformRules::KeepRelativeTransform);
                        }
                        if(bBound&&Humans.Num()==1)
                        {
                            Original->AttachToComponent(Car.LegacyBody.Get(),FAttachmentTransformRules::KeepRelativeTransform);
                            auto* Human=Humans[0];const FVector H=Human->GetRelativeLocation();
                            auto Attach=[&](FMesh& M,const FVector& P,const TCHAR* Tag)
                            {
                                FinishCabin(M,0);auto* Part=M.Install(Owner,Surface);Part->ComponentTags.Add(FName(Tag));
                                Part->AttachToComponent(Human,FAttachmentTransformRules::KeepRelativeTransform);
                                Part->SetRelativeLocation(P-H);Part->SetVisibility(false,true);return Part;
                            };
                            FMesh Toe=bMountedM2?M2CandidateToeBoard:bMountedMustang?MustangCandidateToeBoard:SupraCandidateToeBoard;Attach(Toe,FVector::ZeroVector,TEXT("RoadHumanToeBoard"));
                            FMesh Mount=bMountedM2?RoadArt::MeasuredM2FixedFootwell():bMountedMustang?RoadArt::MeasuredMustangFixedFootwell():RoadArt::MeasuredSupraFixedFootwell();Attach(Mount,FVector::ZeroVector,TEXT("RoadHumanFootrest"));
                            for(int32 K=(bMountedM2||bMountedMustang)?0:1;K<=2;++K)
                            {
                                FMesh Part=bMountedM2?RoadArt::MeasuredM2Pedal(K):bMountedMustang?RoadArt::MeasuredMustangPedal(K):RoadArt::MeasuredSupraPedal(K);
                                const FVector P=(bMountedM2||bMountedMustang)?RoadFitV2::VisualPedalPivot(Id,K,Fit->Pedals[K].Centre,Fit->Pedals[K].HalfSize):(K==1?FVector(70.5,-37.,47.5):FVector(70.5,-26.,20.5));
                                for(FVector& V:Part.P)V-=P;
                                const FString Tag=FString::Printf(TEXT("RoadHumanPedal%d"),K);
                                Car.Pedals[K]=Attach(Part,P,*Tag);Car.PedalCentre[K]=Fit->Pedals[K].Centre;Car.PedalHalf[K]=Fit->Pedals[K].HalfSize;Car.PedalPivot[K]=P;
                            }
                        }
                    }
                    if(Id==RoadFamily::Gr86||Id==RoadFamily::Z||Id==RoadFamily::Camaro||Id==RoadFamily::Civic||Id==RoadFamily::Cayman||RoadArt::IsApproxMidEngineFamily(Id))
                    {
                        if(bMeasuredInterior&&!MeasuredLegacyTrim.I.IsEmpty())
                        {
                            auto* Original=MeasuredLegacyTrim.Install(Owner,Surface);Original->ComponentTags.Add(TEXT("RoadTrimOriginal"));
                            if(bBound&&Car.LegacyBody.IsValid())Original->AttachToComponent(Car.LegacyBody.Get(),FAttachmentTransformRules::KeepRelativeTransform);
                        }
                        for(int32 K=0;K<3;++K)if(!DriverPedals[Id][K].P.IsEmpty())
                        {
                            FMesh OldPedal=DriverPedals[Id][K];FinishCabin(OldPedal,0);
                            auto* LegacyPedal=OldPedal.Install(Owner,Surface);
                            if(Car.LegacyBody.IsValid())LegacyPedal->AttachToComponent(Car.LegacyBody.Get(),FAttachmentTransformRules::KeepRelativeTransform);
                        }
                        TArray<UPoseableMeshComponent*> GR86Humans;Owner->GetComponents(GR86Humans);
                        if(bBound&&GR86Humans.Num()==1)
                        {
                            auto* AdultMesh=GR86Humans[0];const FVector AdultH=AdultMesh->GetRelativeLocation();
                            const auto AttachGR86=[&](FMesh& M,const FVector& P,const TCHAR* Tag)
                            {
                                FinishCabin(M,0);auto* Part=M.Install(Owner,Surface);Part->ComponentTags.Add(FName(Tag));
                                Part->AttachToComponent(AdultMesh,FAttachmentTransformRules::KeepRelativeTransform);
                                Part->SetRelativeLocation(P-AdultH);Part->SetVisibility(false,true);return Part;
                            };
                            if(!MeasuredHumanTrim.I.IsEmpty())
                             {
                                 FMesh TrimCandidate=MeasuredHumanTrim;auto* NewTrim=TrimCandidate.Install(Owner,Surface);NewTrim->ComponentTags.Add(TEXT("RoadHumanTrim"));
                                NewTrim->AttachToComponent(AdultMesh,FAttachmentTransformRules::KeepRelativeTransform);NewTrim->SetRelativeLocation(-AdultH);NewTrim->SetVisibility(false,true);
                             }
                            FMesh Mount=bApproxCayman?RoadArt::ApproxCaymanFixedFootwell():bApproxMid?RoadArt::ApproxMidEngineFixedFootwell():bApproxCivic?RoadArt::ApproxCivicFixedFootwell():bApproxCamaro?RoadArt::ApproxCamaroFixedFootwell():bApproxZ?RoadArt::ApproxZFixedFootwell():RoadArt::MeasuredGR86FixedFootwell();AttachGR86(Mount,FVector::ZeroVector,TEXT("RoadHumanFootrest"));
                            for(int32 K=0;K<3;++K)
                            {
                                if(bApproxMid&&K==0)continue;
                                FMesh Part=bApproxCayman?RoadArt::ApproxCaymanPedal(K):bApproxMid?RoadArt::ApproxMidEnginePedal(K):bApproxCivic?RoadArt::ApproxCivicPedal(K):bApproxCamaro?RoadArt::ApproxCamaroPedal(K):bApproxZ?RoadArt::ApproxZPedal(K):RoadArt::MeasuredGR86Pedal(K);
                                const FVector P=bApproxCayman?RoadArt::ApproxCaymanPedalPivot(K):bApproxMid?RoadArt::ApproxMidEnginePedalPivot(K):bApproxCivic?RoadArt::ApproxCivicPedalPivot(K):bApproxCamaro?RoadArt::ApproxCamaroPedalPivot(K):bApproxZ?RoadArt::ApproxZPedalPivot(K):RoadFitV2::VisualPedalPivot(Id,K,Fit->Pedals[K].Centre,Fit->Pedals[K].HalfSize);
                                for(FVector& V:Part.P)V-=P;
                                const FString Tag=FString::Printf(TEXT("RoadHumanPedal%d"),K);
                                Car.Pedals[K]=AttachGR86(Part,P,*Tag);Car.PedalCentre[K]=Fit->Pedals[K].Centre;Car.PedalHalf[K]=Fit->Pedals[K].HalfSize;Car.PedalPivot[K]=P;
                            }
                        }
                    }
                    if(Id==RoadFamily::Zr1)
                    {
                        // Original tunnel is proved unchanged; replace controls
                        // only while the fitted adult is visible.
                        for(int32 K=1;K<=2;++K)if(!DriverPedals[Id][K].P.IsEmpty())
                        {
                            FMesh OldPedal=DriverPedals[Id][K];FinishCabin(OldPedal,0);
                            auto* LegacyPedal=OldPedal.Install(Owner,Surface);
                            if(Car.LegacyBody.IsValid())LegacyPedal->AttachToComponent(Car.LegacyBody.Get(),FAttachmentTransformRules::KeepRelativeTransform);
                        }
                        TArray<UPoseableMeshComponent*> ZR1Humans;Owner->GetComponents(ZR1Humans);
                        if(bBound&&ZR1Humans.Num()==1)
                        {
                            auto* AdultMesh=ZR1Humans[0];const FVector AdultH=AdultMesh->GetRelativeLocation();
                            const auto AttachZR1=[&](FMesh& M,const FVector& P,const TCHAR* Tag)
                            {
                                FinishCabin(M,0);auto* Part=M.Install(Owner,Surface);Part->ComponentTags.Add(FName(Tag));
                                Part->AttachToComponent(AdultMesh,FAttachmentTransformRules::KeepRelativeTransform);
                                Part->SetRelativeLocation(P-AdultH);Part->SetVisibility(false,true);return Part;
                            };
                            FMesh Mount=RoadArt::MeasuredZR1FixedFootwell();AttachZR1(Mount,FVector::ZeroVector,TEXT("RoadHumanFootrest"));
                            for(int32 K=1;K<=2;++K)
                            {
                                FMesh Part=RoadArt::MeasuredZR1Pedal(K);
                                const FVector P=RoadFitV2::VisualPedalPivot(Id,K,Fit->Pedals[K].Centre,Fit->Pedals[K].HalfSize);
                                for(FVector& V:Part.P)V-=P;
                                const FString Tag=FString::Printf(TEXT("RoadHumanPedal%d"),K);
                                Car.Pedals[K]=AttachZR1(Part,P,*Tag);Car.PedalCentre[K]=Fit->Pedals[K].Centre;Car.PedalHalf[K]=Fit->Pedals[K].HalfSize;Car.PedalPivot[K]=P;
                            }
                        }
                    }
                }
                for(int32 K=0;K<3;++K)if(Id!=RoadFamily::M2&&Id!=RoadFamily::Mustang&&Id!=RoadFamily::Zr1&&Id!=RoadFamily::Gr86&&Id!=RoadFamily::Z&&Id!=RoadFamily::Camaro&&Id!=RoadFamily::Civic&&Id!=RoadFamily::Cayman&&!RoadArt::IsApproxMidEngineFamily(Id)&&!DriverPedals[Id][K].P.IsEmpty())
                {
                    const FMesh& Source=DriverPedals[Id][K];FMesh Part=Source;
                    // Tuck is already applied. Track the actual ensemble AABB
                    // relative to its authored hinge. Do not rescale the pad.
                    FVector Centre=Fit->Pedals[K].Centre,Half=Fit->Pedals[K].HalfSize;
                    if(Id<3){Centre=FVector(52.,-48.+K*11.,K==2?26.:31.);Half=FVector(.82,K==2?2.55:3.05,K==2?5.4:3.1);}
                    if(Fit->bPedalArtRoleMismatch){Centre.Z=K==2?25.1:29.36;Half.Z=K==2?5.76:3.38;}
                    const FVector SourcePivot=RoadFitV2::VisualPedalPivot(Id,K,Centre,Half);
                    // The v2 Civic/GR86 toe board opens the actual footwell;
                    // retain the authored pedal and pivot instead of the prior
                    // FL5 -8 cm workaround that forced an elevated knee.
                    const FVector Pivot=SourcePivot;
                    for(FVector& V:Part.P)V-=SourcePivot;
                    Car.Pedals[K]=Part.Install(Owner,Surface);Car.Pedals[K]->SetRelativeLocation(Pivot);
                    Car.Pedals[K]->ComponentTags.Add(FName(*FString::Printf(TEXT("RoadHumanPedal%d"),K)));
                    Car.PedalCentre[K]=Centre;Car.PedalHalf[K]=Half;Car.PedalPivot[K]=Pivot;
                }
            }
            if(bHumanAsset && Id==RoadFamily::Mc20)
                RoadArt::MeasuredMC20Footrest().Install(Owner,Surface)->ComponentTags.Add(TEXT("RoadHumanFootrest"));
            if(bHumanAsset&&Id==RoadFamily::Db11)RoadArt::MeasuredDB11Footrest().Install(Owner,Surface)->ComponentTags.Add(TEXT("RoadHumanFootrest"));
            Car.Controls=Controls.Install(Owner,Surface);if(bDriverFigureV2)Car.Controls->ComponentTags.Add(TEXT("RoadHumanWheel"));
            Car.Cluster=FamilyReadout(0,0,Id).Install(Owner,Surface);
            Car.Cluster->SetCastShadow(false);
            for(int K=0;K<2;++K)
                Car.Arms[K].Bind(Owner,Surface,K?1.:-1.,Colour,!ManualGearbox(Id));
            if(ManualGearbox(Id)){Car.Selector=SelectorMesh(Id).Install(Owner,Surface);if(bDriverFigureV2)Car.Selector->ComponentTags.Add(TEXT("RoadHumanSelector"));}
            for(int K=0;K<4;++K) {
                Car.Wheel[K]=Wheels[K].Install(Owner,Surface);
                Plate(WheelMirror[K],Plated,.10f,Car.Wheel[K].Get());
                Plate(WheelCast[K],Machined,.30f,Car.Wheel[K].Get());
                Car.Caliper[K]=Calipers[K].Install(Owner,Surface);
            }
            Owner->SetActorHiddenInGame(true);
        }
        return true;
    }

};

bool FRoadCarGrid::Bind(UWorld* World,const TArray<FLinearColor>& Paint,bool bRain,bool bDriverFigureV2)
{
    using namespace RoadArt;
    BodyBuck::bWorkingWipers=bRain && CourseLook::WetGlass();
    auto* Surface=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_GT3CabinStable.M_GT3CabinStable"));
    auto* Glazing=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_RoadLaminatedGlass.M_RoadLaminatedGlass"));
    auto* PaintMaster=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_RoadAutoCoat.M_RoadAutoCoat"));
    // Use the existing cooked optical shaders only on the physical
    // covers and silvered bowls, not on the dashboard or body glass.
    auto* FrontCover=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/CarEffects/M_GT3OpticPolycarbonate.M_GT3OpticPolycarbonate"));
    auto* RearCover=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/CarEffects/M_GT3OpticGarnet.M_GT3OpticGarnet"));
    auto* Reflector=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/CarEffects/M_GT3OpticReflector.M_GT3OpticReflector"));
    auto* Metal=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_RoadBrightMetal.M_RoadBrightMetal"));
    if(!World || !Surface || !Glazing || !PaintMaster || Cars.Num()) return false;
    Cars.SetNum(RaceLineup::Num());
    auto* Asset=bDriverFigureV2?LoadObject<USkeletalMesh>(nullptr,TEXT("/Game/DriverRedesign20261229/DriverCrestAdult.DriverCrestAdult")):nullptr;
#if !UE_BUILD_SHIPPING
    Asset=DriverLODCameraQA::SafeCopy(Asset,0);
#endif
    const bool bOfficialRoad=bDriverFigureV2&&(OfficialDriverRuntime::Enabled()||DriverQaOptions::RoadOfficialAdultPreview());
            auto* OfficialAsset=bOfficialRoad?LoadObject<USkeletalMesh>(nullptr,TEXT("/Game/DriverRedesign20261229/OfficialCC0FormulaGripV2LODProof/DriverAdultOfficialLODProof.DriverAdultOfficialLODProof")):nullptr;
            const bool bOfficialReady=bOfficialRoad&&FRoadHumanV2::ValidAsset(OfficialAsset);
    if(bOfficialRoad)UE_LOG(LogTemp,Display,TEXT("RoadOfficialAdult ready=%d"),bOfficialReady?1:0);
            const bool bHumanAsset=bOfficialReady||FRoadHumanV2::ValidAsset(Asset);
    // Private experimental anatomical hand shares the exact same body;
    // only statically certified operator profiles use the changed rest rig.
    auto* AnatomicalAsset=bDriverFigureV2?LoadObject<USkeletalMesh>(nullptr,TEXT("/Game/DriverRedesign20261229/Anatomical/DriverCrestAdultAnatomical.DriverCrestAdultAnatomical")):nullptr;
#if !UE_BUILD_SHIPPING
    AnatomicalAsset=DriverLODCameraQA::SafeCopy(AnatomicalAsset,1);
#endif
    const bool bAnatomicalAsset=FRoadHumanV2::ValidAsset(AnatomicalAsset);
    // MC20 isolated 0.8mm soft palm pad variant; original V17 stays untouched.
    auto* MC20Asset=bDriverFigureV2?LoadObject<USkeletalMesh>(nullptr,TEXT("/Game/DriverRedesign20261229/AnatomicalMC20/DriverCrestAdultMC20Pad.DriverCrestAdultMC20Pad")):nullptr;
#if !UE_BUILD_SHIPPING
    MC20Asset=DriverLODCameraQA::SafeCopy(MC20Asset,2);
#endif
    const bool bMC20Asset=FRoadHumanV2::ValidAsset(MC20Asset);
    if(bDriverFigureV2&&!bHumanAsset)UE_LOG(LogTemp,Warning,TEXT("RoadDriverV2 adult asset unavailable; retaining legacy geometry"));
    FMesh LegacyLegs[RoadSportRoster::FamilyCount],DriverPedals[RoadSportRoster::FamilyCount][3],DriverSeat[RoadSportRoster::FamilyCount][2],SupraOriginalToeBoard,SupraCandidateToeBoard,M2OriginalToeBoard,M2CandidateToeBoard,MustangOriginalToeBoard,MustangCandidateToeBoard;
    const bool StockFinish=FSimAppOptions::Get().bRoadStockFinish;
    // The cooked trim path quantises to *linear* vertex bytes. The old
    // injection plastic (20 sRGB) was only two steps above actual black;
    // the G87 dash (35 sRGB) was four. Keep the recesses, illuminated ink,
    // metals and screen faces as they are, and separate these five swatches
    // in the cabin only. Preserve finish tags, even on the wheel and gloves.
    double FinishSeconds=0.;
    FBindContext Builder{World,Paint,Cars,bRain,bDriverFigureV2,Surface,Glazing,PaintMaster,FrontCover,RearCover,Reflector,Metal,
        Asset,OfficialAsset,AnatomicalAsset,MC20Asset,bOfficialRoad,bOfficialReady,bHumanAsset,bAnatomicalAsset,bMC20Asset,StockFinish,
        LegacyLegs,DriverPedals,DriverSeat,SupraOriginalToeBoard,SupraCandidateToeBoard,M2OriginalToeBoard,M2CandidateToeBoard,MustangOriginalToeBoard,MustangCandidateToeBoard,FinishSeconds};

    // Both paths provide their own shell, glazing, lamps and suspension-aligned
    // rolling meshes. They only share the playback mounting and registration.
    for(int Id=0;Id<RoadSportRoster::FamilyCount;++Id) if(RoadSportRoster::InField(Id))
    {
        const FColor BasePaint(255,255,255,74);
        if(Id<3)
        {
            FCoach Body(Id,BasePaint);
            if(bHumanAsset&&Id==RoadFamily::Supra)SupraCandidateToeBoard=RoadArt::MeasuredSupraToeBoard(Fabric);
            if(bHumanAsset&&Id==RoadFamily::Mustang)MustangCandidateToeBoard=RoadArt::MeasuredSupraToeBoard(Fabric);
            FMesh* ToeOriginal=bHumanAsset?(Id==RoadFamily::Supra?&SupraOriginalToeBoard:Id==RoadFamily::Mustang?&MustangOriginalToeBoard:nullptr):nullptr;
            FMesh* ToeCandidate=bHumanAsset?(Id==RoadFamily::Supra?&SupraCandidateToeBoard:Id==RoadFamily::Mustang?&MustangCandidateToeBoard:nullptr):nullptr;
            if(!Builder.InstallFamily(Id,Body,Assemble(Body,Id,BasePaint,MirrorBond(Id),[&]{Body.Cabin(bHumanAsset?&LegacyLegs[Id]:nullptr,bHumanAsset?DriverSeat[Id]:nullptr,ToeOriginal);},0.,bHumanAsset?&LegacyLegs[Id]:nullptr,nullptr,bHumanAsset?DriverSeat[Id]:nullptr,ToeOriginal,ToeCandidate))) return false;
        }
        else if(Id<RoadFamily::R8)
        {
            FNewCoach Body(Id,BasePaint);
            if(bHumanAsset&&Id==RoadFamily::M2)M2CandidateToeBoard=RoadArt::MeasuredM2ToeBoard(Fabric);
            if(!Builder.InstallFamily(Id,Body,Assemble(Body,Id,BasePaint,MirrorBond(Id),[&]{Body.Cabin(bHumanAsset?&LegacyLegs[Id]:nullptr,bHumanAsset?DriverPedals[Id]:nullptr,bHumanAsset?DriverSeat[Id]:nullptr,bHumanAsset&&Id==RoadFamily::M2?&M2OriginalToeBoard:nullptr);},0.,bHumanAsset?&LegacyLegs[Id]:nullptr,bHumanAsset?DriverPedals[Id]:nullptr,bHumanAsset?DriverSeat[Id]:nullptr,bHumanAsset&&Id==RoadFamily::M2?&M2OriginalToeBoard:nullptr,bHumanAsset&&Id==RoadFamily::M2?&M2CandidateToeBoard:nullptr))) return false;
        }
        else if(IsHero(Id))
        {
            FHeroCoach Body;
            const HeroRoad::FCoachSkin Skin(HeroFor(Id),BasePaint);
            const int32 CabinStart=Assemble(Body,Id,BasePaint,MirrorBond(Id),[&]{
                if(Id==RoadFamily::R8) HeroRoad::EngineGlassBay(Body.M);
                HeroRoad::Cabin(Body.M,Skin,bHumanAsset?&LegacyLegs[Id]:nullptr,bHumanAsset?DriverPedals[Id]:nullptr,bHumanAsset?DriverSeat[Id]:nullptr);
            },0.,bHumanAsset?&LegacyLegs[Id]:nullptr,bHumanAsset?DriverPedals[Id]:nullptr,bHumanAsset?DriverSeat[Id]:nullptr);
            if(!Builder.InstallFamily(Id,Body,CabinStart)) return false;
        }
        else if(IsGm(Id))
        {
            FGmRoadCoach Body(Id==RoadFamily::Zr1,BasePaint);
            const int32 CabinStart=Body.Build(bHumanAsset?DriverPedals[Id]:nullptr,bHumanAsset?DriverSeat[Id]:nullptr);
            if(!Builder.InstallFamily(Id,Body,CabinStart)) return false;
        }
        else if(IsEuro(Id))
        {
            FEuroCoach Body(Id==RoadFamily::Mc20,BasePaint);
            const int32 CabinStart=Body.Build(bHumanAsset?DriverPedals[Id]:nullptr,bHumanAsset?DriverSeat[Id]:nullptr);
            if(!Builder.InstallFamily(Id,Body,CabinStart)) return false;
        }
        else if(RoadFamily::IsRightHandDrive(Id))
        {
            FCivicGr86Coach Body(Id==RoadFamily::Civic,BasePaint);
            const int32 CabinStart=Body.Build(bHumanAsset?&LegacyLegs[Id]:nullptr,bHumanAsset?DriverPedals[Id]:nullptr,bHumanAsset?DriverSeat[Id]:nullptr);
            if(!Builder.InstallFamily(Id,Body,CabinStart)) return false;
        }
        else if(IsAdd4(Id))
        {
            FEuroCoach Body(true,BasePaint);
            const int32 CabinStart=Assemble(Body,Id,BasePaint,MirrorBond(Id),[&]{Add4Cabin(Body.M,Id,bHumanAsset?DriverPedals[Id]:nullptr,bHumanAsset?DriverSeat[Id]:nullptr);},16.,nullptr,bHumanAsset?DriverPedals[Id]:nullptr,bHumanAsset?DriverSeat[Id]:nullptr);
            if(!Builder.InstallFamily(Id,Body,CabinStart)) return false;
        }
        else return false;
    }
    if(const auto& DumpDir=FSimAppOptions::Get().RoadMeshDump)
        FFileHelper::SaveStringToFile(FString::Printf(TEXT("finish_s=%.3f\n"),FinishSeconds),*(*DumpDir/TEXT("time.txt")));
    for(int32 I=0;I<Cars.Num();++I) if(!Cars[I].Shell.IsValid() && RoadSportRoster::IsFamily(RoadSportRoster::FamilyBySlot(I))) return false;
    return true;
}

void FRoadCarGrid::SetGaragePaint(int32 Index, const FLinearColor* Color)
{
    if (!Cars.IsValidIndex(Index) || !Cars[Index].Shell.IsValid()) return;
    if (RoadArt::OnlyBlack(RoadSportRoster::FamilyBySlot(Index))) Color=nullptr;
    if (auto* Mat=Cast<UMaterialInstanceDynamic>(Cars[Index].Shell->GetMaterial(0)))
        Mat->SetVectorParameterValue(TEXT("BaseColor"), Color ? *Color : Cars[Index].OriginalPaint);
}

void FRoadCarGrid::SetPhotoSubject(int32 Index)
{
    if(PhotoSubject==Index) return;
    PhotoSubject=Index;
    for(int32 Slot=0;Slot<Cars.Num();++Slot)
    {
        const FCar& Car=Cars[Slot];
        if(auto* Shell=Car.Shell.Get())
        {
            auto* Owner=Shell->GetOwner();
            const bool Hidden=Car.bWithdrawn || (PhotoSubject!=INDEX_NONE && Slot!=PhotoSubject);
            if(Owner->IsHidden()!=Hidden) Owner->SetActorHiddenInGame(Hidden);
        }
    }
}

void FRoadCarGrid::Apply(int32 Index,const FTransform& Body,const FSimRecording& Recording,int64 Frame,int64 Next,double Alpha,const FPitCrewPlayback& PitCrew)
{
    if(!Cars.IsValidIndex(Index)) return;
    const auto& A=Recording.Get(Frame);
    const auto& B=Recording.Get(Next);
    auto& Car=Cars[Index];
    auto* Root=Car.Shell.Get();
    if(!Root) return;
    auto* Owner=Root->GetOwner();
    Car.bWithdrawn=A.Status[Index].run_state==SIM_RUN_WITHDRAWN;
    const bool Hidden=Car.bWithdrawn || (PhotoSubject!=INDEX_NONE && Index!=PhotoSubject);
    if(Owner->IsHidden()!=Hidden) Owner->SetActorHiddenInGame(Hidden);
    if(Car.bWithdrawn) return;
    Root->SetWorldTransform(Body);
    double Steer=0.;
    for(int K=0;K<4;++K)
    {
        const SimPose& U=A.Wheel[4*Index+K];
        const SimPose& V=B.Wheel[4*Index+K];
        const FVector Hub=FMath::Lerp(SimCoords::ToUeLocation(U.position),SimCoords::ToUeLocation(V.position),Alpha)
            + FVector(0.,0.,PitCrew.HubLiftCm(Index));
        const FQuat Q=FQuat::Slerp(SimCoords::ToUeRotation(U.orientation),SimCoords::ToUeRotation(V.orientation),Alpha);
        if(auto* Wheel=Car.Wheel[K].Get())
        {
            Wheel->SetWorldLocationAndRotation(Hub,Q);
            const bool bInstalled=!PitCrew.WheelOff(Index,K);
            if(Wheel->IsVisible()!=bInstalled) Wheel->SetVisibility(bInstalled,true);
        }
        // Recover the unsprung carrier orientation from the axle only.
        // Tyre spin around that axle must never rotate the brake caliper.
        if(auto* Caliper=Car.Caliper[K].Get()) {
            const FQuat Carrier=FQuat::FindBetweenNormals(Body.GetRotation().GetRightVector(),Q.GetRightVector());
            Caliper->SetWorldLocationAndRotation(Hub,Carrier*Body.GetRotation());
        }
        if(K<2) {
            const FVector Axis=Body.InverseTransformVectorNoScale(Q.GetRightVector());
            Steer+=.5*FMath::Atan2(-Axis.X,Axis.Y);
        }
    }
    if(auto* Stop=Car.Stop.Get())
    {
        static const bool bPhotoBrake=[]{
            const auto& Options=FSimAppOptions::Get();
            return Options.Garage && Options.Garage->Equals(TEXT("road"),ESearchCase::IgnoreCase) &&
                Options.GaragePhoto &&
                FSimAppOptions::Get().bGaragePhotoBrake;
        }();
        const bool Lit=PhotoSubject!=INDEX_NONE ? bPhotoBrake && Index==PhotoSubject :
            FMath::Lerp(A.Pedals[Index].brake,B.Pedals[Index].brake,Alpha)>.02;
        if(Stop->IsVisible()!=Lit) Stop->SetVisibility(Lit);
    }
    if(auto* Flaps=Car.Flaps.Get())
    {
        // In the garage the car stands still; a photograph can ask for an opening.
        static const float PhotoPedal=[]{
            float V=0.f; FSimAppOptions::Get().GaragePhotoThrottle.Read(V); return V;
        }();
        const auto Pose=RoadArt::BlowerFlaps::Pose(PhotoSubject!=INDEX_NONE ? double(PhotoPedal) :
            RoadArt::BlowerFlaps::Pedal(Recording,Frame,Next,Alpha,Index));
        Flaps->SetRelativeRotation(Pose.Turn);
        if(auto* Levers=Car.FlapLevers.Get()) Levers->SetRelativeRotation(Pose.Turn);
        if(auto* Rods=Car.FlapRods.Get()) Rods->SetRelativeLocation(Pose.Slide);
    }
    const int32 Family=RoadSportRoster::FamilyBySlot(Index);
    if(!RoadSportRoster::IsFamily(Family)) return;
    const bool bRhd=RoadSportRoster::IsRightHandDrive(Family);
    const double DriverY=bRhd ? 37. : -37.;
    const FVector HelmAt=RoadArt::HeadMount(Family);
    FVector GripAt(6.,DriverY,74.);
    const bool Hero=RoadArt::IsHero(Family),R8=Family==RoadSportRoster::R8;
    const bool Gm=RoadArt::IsGm(Family),Euro=RoadArt::IsEuro(Family);
    double RimHalf=Hero?16.25:bRhd?17.30:16.45;
    FVector ShoulderAnchor(-36.,DriverY,79.);
    double ShoulderHalf=15., Upper=28.1, Fore=24.5;
    if(Hero)
    {
        const auto Rig=RoadArt::HeroDriverRig(RoadArt::HeroFor(Family));
        GripAt=Rig.Grip;
        ShoulderAnchor=HelmAt+FVector(R8?1.2:3.3,0.,-25.3);
        ShoulderHalf=13.4; Upper=R8?32.:34.5; Fore=R8?27.6:29.75;
    }
    else if(Gm)
    {
        const auto Rig=RoadArt::GmRoadRig(Family==RoadSportRoster::Zr1);
        GripAt=Rig.Grip;
        RimHalf=Rig.RimHalf;
        ShoulderAnchor=Rig.Shoulder;
        ShoulderHalf=12.62; Upper=33.; Fore=28.5;
    }
    else if(Euro)
    {
        const bool Mc20=Family==RoadSportRoster::Mc20;
        GripAt=RoadArt::EuroDriverRig(Mc20).Grip;
        RimHalf=Mc20?15.65:16.25;
        ShoulderAnchor=HelmAt+FVector(1.4,0.,-25.3);
        ShoulderHalf=12.62; Upper=34.5; Fore=29.75;
    }
    else if(RoadArt::IsAdd4(Family))
    {
        GripAt=RoadArt::Add4DriverRig(Family).Grip;
        RimHalf=RoadArt::Add4Rim(Family);
        ShoulderAnchor=HelmAt+FVector(1.4,0.,-25.3);
        ShoulderHalf=12.62; Upper=34.5; Fore=29.75;
    }
    const auto Cue=RaceDriver::Helmet(Recording,Frame,Next,Alpha,Index,false);
    if(auto* Helm=Car.Helm.Get()) Helm->SetRelativeLocationAndRotation(HelmAt+Cue.Shift,Cue.Look);
    const auto* Fit=RoadFitV2::Find(Family);
    const bool bV2=Car.bRoadV2 && Fit;
    if(bV2 && Family==RoadSportRoster::R8)GripAt+=FVector(1.,0.,3.);
    if(bV2 && Family==RoadSportRoster::Mc20)GripAt+=FVector(-2.,0.,3.);
    if(bV2 && Family==RoadSportRoster::Db11)GripAt+=FVector(-2.,0.,0.);
    if(bV2 && Family==RoadSportRoster::Gtr)GripAt+=FVector(-2.,0.,0.);
    if(bV2 && Family==RoadSportRoster::Supra)GripAt+=FVector(-2.,0.,2.);
    const FVector LegacyGripAt=GripAt;
    const bool bApproxControls=bV2&&Car.Human.IsBound()&&(Family==RoadSportRoster::Z||Family==RoadSportRoster::Civic||Family==RoadSportRoster::Cayman||RoadArt::IsApproxMidEngineFamily(Family));
    if(bApproxControls)GripAt=Fit->Wheel;
    const double WheelPitch=bApproxControls&&Family==RoadSportRoster::Civic?-21.:bApproxControls&&Family==RoadSportRoster::Cayman?-19.96197622:-14.;
    const double RoadInput=A.bSteeringValid&&B.bSteeringValid?.5*FMath::Lerp(A.Steering[Index],B.Steering[Index],Alpha):Steer;
    const FTransform Grip(FRotator(WheelPitch,0.,FMath::Clamp((bV2?RoadInput:Steer)*510.,-71.,71.)),GripAt);
    if(auto* Rim=Car.Controls.Get()) Rim->SetRelativeTransform(Grip);
    const bool Manual=RoadArt::ManualGearbox(Family);
    const auto Lever=Manual?RaceDriver::Manual(Recording,Frame,Alpha,Index):RaceDriver::FManual{};
    const auto Shift=Manual||bV2?RaceAnatomy::FShift{}:RaceDriver::Paddle(Recording,Frame,Alpha,Index);
    RoadShiftV2::FPose ManualPose;
    if(bV2 && Manual)
    {
        if(Family==RoadSportRoster::M2)
        {
            // One scan of the requested published prefix. Cached starts are
            // independent of seek direction and keep the original grasp over
            // arbitrary consecutive shifts. No per-frame geometric search.
            if(Car.ManualRecording!=&Recording){Car.ManualRecording=&Recording;Car.ManualScannedThrough=0;Car.ManualEvents.Reset();}
            const int Gears=Fit->ManualGears();
            for(int64 I=Car.ManualScannedThrough+1;I<=Frame;++I)
            {
                const auto& Observed=Recording.Get(I);const int32 From=Recording.Get(I-1).Gear[Index],To=Observed.Gear[Index];
                if(Observed.SimTick<Observed.GreenTick || From==To || !RoadShiftV2::Forward(From,Gears) || !RoadShiftV2::Forward(To,Gears))continue;
                RoadShiftV2::FPose Start{RoadShiftV2::Gate(From,Gears)};
                if(Car.ManualEvents.Num()) {const auto& Prior=Car.ManualEvents.Last();Start=RoadShiftV2::Advance(Prior.Start,Prior.To,Gears,double(I-Prior.Tick),2.7,2.05);}
                Start=RoadShiftV2::BeginEvent(Start,From,To,Gears);
                Car.ManualEvents.Add({I,To,Start});
            }
            Car.ManualScannedThrough=FMath::Max(Car.ManualScannedThrough,Frame);
            if(RoadShiftV2::Forward(A.Gear[Index],Gears))
            {
                int32 Lo=0,Hi=Car.ManualEvents.Num();
                while(Lo<Hi){const int32 Mid=Lo+(Hi-Lo)/2;if(Car.ManualEvents[Mid].Tick<=Frame)Lo=Mid+1;else Hi=Mid;}
                if(Lo>0){const auto& Last=Car.ManualEvents[Lo-1];ManualPose=RoadShiftV2::Advance(Last.Start,Last.To,Gears,Frame+Alpha-Last.Tick,2.7,2.05);}
                else ManualPose={RoadShiftV2::Gate(A.Gear[Index],Gears)};
            }
        }
        else
        {
            RoadShiftV2::FEvent Events[90];int32 Count=0;
            for(int64 I=FMath::Max<int64>(1,Frame-89);I<=Frame;++I)
            {
                const auto& Observed=Recording.Get(I);const int32 From=Recording.Get(I-1).Gear[Index],To=Observed.Gear[Index];
                if(Observed.SimTick<Observed.GreenTick || From==To || !RoadShiftV2::Forward(From,Fit->ManualGears()) || !RoadShiftV2::Forward(To,Fit->ManualGears()))continue;
                Events[Count++]={From,To,double(I)};
            }
            ManualPose=RoadShiftV2::Pose(A.Gear[Index],Fit->ManualGears(),Frame+Alpha,Events,Count);
        }
    }
    FQuat Stroke(FVector::RightVector,.139*Lever.Stroke);
    const FVector Stem(-.44,0.,4.6);
    FVector Knob=RoadArt::SelectorCentre(Family)+Stroke.RotateVector(Stem)-Stem;
    const FVector LegacyKnob=Knob;const FQuat LegacyStroke=Stroke;
    if(bV2&&Manual)
    {
        // The actual SelectorMesh shaft begins at local (1.10,0,-10).
        // Keep this boot pivot fixed; solve the knob's vertical arc and shaft
        // rotation from the required horizontal gate, preserving shaft length.
        const FVector ShaftBase(1.10,0.,-10.);
        const FVector Pivot=Fit->Selector+ShaftBase;
        const FVector Rest=-ShaftBase;
        FVector LeverAxis(ManualPose.Gate.X-ShaftBase.X,ManualPose.Gate.Y,0.);
        LeverAxis.Z=FMath::Sqrt(FMath::Max(0.,Rest.SizeSquared()-LeverAxis.SizeSquared()));
        Knob=Pivot+LeverAxis;
        Stroke=FQuat::FindBetweenVectors(Rest,LeverAxis).GetNormalized();
    }
    if(auto* Selector=Car.Selector.Get()) Selector->SetRelativeLocationAndRotation(Knob,Stroke);
    bool bHuman=false;
    if(bV2)
    {
        const double Brake=FMath::Clamp(double(FMath::Lerp(A.Pedals[Index].brake,B.Pedals[Index].brake,Alpha)),0.,1.);
        const double Gas=FMath::Clamp(double(FMath::Lerp(A.Pedals[Index].throttle,B.Pedals[Index].throttle,Alpha)),0.,1.);
        double ClutchTravel=ManualPose.Clutch;
        if(Family==RoadSportRoster::Charger||Family==RoadSportRoster::M2||Family==RoadSportRoster::Mustang||Family==RoadSportRoster::Gr86||Family==RoadSportRoster::Camaro||Family==RoadSportRoster::Cayman)
        {
            const double Press=FMath::Clamp((ClutchTravel-.2)/.8,0.,1.);
            ClutchTravel=Press*Press*(3.-2.*Press);
        }
        if(Family==RoadSportRoster::Z)ClutchTravel=RoadArt::ZApproxClutchPressure(ManualPose.Clutch);
        if(Family==RoadSportRoster::Civic)ClutchTravel=RoadArt::CivicApproxClutchPressure(ManualPose.Clutch);
        const double Travel[]={ClutchTravel,Brake,Gas};FVector Pads[3];
        for(int32 K=0;K<3;++K)
        {
            if(auto* Pedal=Car.Pedals[K].Get())
            {
                const double TravelDeg=Family==RoadSportRoster::Cayman?RoadArt::ApproxCaymanPedalTravel(K):RoadArt::IsApproxMidEngineFamily(Family)?RoadArt::ApproxMidEnginePedalTravel(K):Family==RoadSportRoster::Civic?RoadArt::ApproxCivicPedalTravel(K):Family==RoadSportRoster::Camaro?RoadArt::ApproxCamaroPedalTravel(K):Family==RoadSportRoster::Z?RoadArt::ApproxZPedalTravel(K):Family==RoadSportRoster::Gr86?(K==0?-15.:K==1?-12.:-8.):Family==RoadSportRoster::Mustang?(K==0?-15.:K==1?-12.:-7.):(Car.PedalCentre[K].Z>Car.PedalPivot[K].Z?8.:-12.);
                const FQuat Q(FVector::RightVector,FMath::DegreesToRadians(TravelDeg*Travel[K]));
                Pedal->SetRelativeRotation(Q);Pads[K]=Car.PedalPivot[K]+Q.RotateVector(Car.PedalCentre[K]-Car.PedalPivot[K]-FVector(Car.PedalHalf[K].X+.10,0.,0.));
            }
            else if(K==0 && Fit->DeadPedal.bPresent)Pads[K]=Fit->DeadPedal.Centre-FVector(Fit->DeadPedal.HalfSize.X+.10,0.,0.);
            else Pads[K]=FVector(Fit->Wheel.X+42.,Fit->Wheel.Y-12.,Fit->FloorTopCm+9.);
        }
        const FVector Load=HumanDriverMotion::LoadedAcceleration(Recording,Frame,Index);
        double FootBlend=0.;
        if(Family==RoadSportRoster::R8||Family==RoadSportRoster::Mc20||Family==RoadSportRoster::Db11||Family==RoadSportRoster::Gtr||Family==RoadSportRoster::Supra||Family==RoadSportRoster::M2||Family==RoadSportRoster::Mustang||Family==RoadSportRoster::Zr1||Family==RoadSportRoster::Gr86||Family==RoadSportRoster::Z||Family==RoadSportRoster::Camaro||Family==RoadSportRoster::Civic||Family==RoadSportRoster::Cayman||RoadArt::IsApproxMidEngineFamily(Family))
        {
            // Causal finite history; deterministic direct seek, no future
            // actuator or invisible clutch. Transfer takes up to .25s and
            // leaves both pedals while the right boot moves across.
            constexpr int32 Samples=15;
            for(int32 J=0;J<Samples;++J)
            {
                const auto& Hist=Recording.Get(FMath::Max<int64>(0,Frame-J));
                const auto& P=Hist.Pedals[Index];
                FootBlend+=(P.brake>.04f && P.brake>=P.throttle)?1.:0.;
            }
            FootBlend/=Samples;
        }
        bHuman=Car.Human.IsBound() && Car.Human.Apply(*Fit,Grip,Knob,Stroke,ManualPose,Cue.Look,Load,Pads[1],Pads[2],Pads[0],Brake,Gas,FootBlend);
        Car.Human.SetVisible(bHuman);Car.bHumanVisible=bHuman;
    }
    Car.HumanWheel=Grip;Car.HumanKnob=Knob;Car.HumanShift=ManualPose;
    FTransform VisibleGrip=Grip;FVector VisibleKnob=Knob;
    if(!bHuman&&bV2&&(Family==RoadSportRoster::Z||Family==RoadSportRoster::Civic||Family==RoadSportRoster::Cayman||RoadArt::IsApproxMidEngineFamily(Family)))
    {
        VisibleGrip=FTransform(FRotator(-14.,0.,Grip.GetRotation().Rotator().Roll),LegacyGripAt);
        if(auto* Rim=Car.Controls.Get())Rim->SetRelativeTransform(VisibleGrip);
        VisibleKnob=LegacyKnob;if(auto* Selector=Car.Selector.Get())Selector->SetRelativeLocationAndRotation(LegacyKnob,LegacyStroke);
    }
    if(Car.LegacyBody.IsValid())Car.LegacyBody->SetVisibility(!bHuman,true);
    if(bV2 && Car.Helm.IsValid())Car.Helm->SetVisibility(!bHuman,true);

    for(int K=0;K<2;++K)
    {
        const double S=K?1.:-1.;
        // Adjust to the actual recline and wheel station, not the outside
        // dimensions of the vehicle. The joint lives inside the shoulder pad.
        const FVector Shoulder=ShoulderAnchor+FVector(0.,S*ShoulderHalf,0.)+Cue.Shift*.3;
        const double Reach=K==(bRhd?0:1) ? (bV2&&(!bApproxControls||bHuman)?ManualPose.Reach:Lever.Grip) : 0.;
        auto& Hand=Car.Arms[K];for(auto* Part:{Hand.Upper.Get(),Hand.Lower.Get(),Hand.Palm.Get(),Hand.Finger.Get(),Hand.Blade.Get()})if(bV2&&Part)Part->SetVisibility(!bHuman,true);
        if(bHuman)continue;
        const FVector Contact(Hero?-.75:0.,S*RimHalf,0.);
        Car.Arms[K].Pose(VisibleGrip,Contact,Shoulder,{-.27,S*(.67+.54*Reach),-1.},S,Upper,Fore,
            K==Shift.Side?Shift.Pull:0.,K==Shift.Side?Shift.Curl:0.,Reach,VisibleKnob);
    }
    if(bV2&&Family==RoadSportRoster::Civic&&Car.Cluster.IsValid())
    {
        const FVector Offset=bHuman?FVector(35.5,0.,12.6):FVector::ZeroVector;
        if(!Car.Cluster->GetRelativeLocation().Equals(Offset,.001))Car.Cluster->SetRelativeLocation(Offset);
    }
    const int Gear=Alpha<.5 ? A.Gear[Index] : B.Gear[Index];
    const int RPM=RoadArt::RpmBand(FMath::Lerp(A.EngineRpm[Index],B.EngineRpm[Index],Alpha),Family);
    const int Read=Gear*32+RPM;
    if(Read!=Car.LastReadout && Car.Cluster.IsValid())
    {
        const auto M=RoadArt::FamilyReadout(Gear,RPM,Family);
        Car.Cluster->UpdateMeshSection_LinearColor(0,M.P,M.N,M.UV,M.C,{},false);
        Car.LastReadout=Read;
    }
}

bool FRoadCarGrid::View(int32 Index,bool bPassenger,FVector& Eye,FVector& Target)
{
    if(Index<0 || Index>=SimMaxCars) return false;
    const int32 Family=RoadSportRoster::FamilyBySlot(Index);
    if(!RoadSportRoster::IsFamily(Family)) return false;
    if(RoadArt::IsHero(Family))
        return RoadArt::HeroRoadView(RoadArt::HeroFor(Family),bPassenger,Eye,Target);
    if(RoadArt::IsGm(Family))
    {
        const auto Rig=RoadArt::GmRoadRig(Family==RoadSportRoster::Zr1);
        Eye=bPassenger ? Rig.EyePassenger : Rig.EyeDriver;
        Target=FVector(320.,bPassenger ? Eye.Y-18. : Eye.Y,Eye.Z-31.);
        return true;
    }
    if(RoadArt::IsEuro(Family))
    {
        RoadArt::EuroRoadView(Family==RoadSportRoster::Mc20,bPassenger,Eye,Target);
        return true;
    }
    if(RoadArt::IsAdd4(Family))
    {
        RoadArt::Add4View(Family,bPassenger,Eye,Target);
        return true;
    }
    const bool bRhd=RoadSportRoster::IsRightHandDrive(Family);
    static constexpr double LegacyEyeHeight[]={105.,105.,111.,111.,105.};
    static_assert(UE_ARRAY_COUNT(LegacyEyeHeight)==RoadSportRoster::R8);
    const double EyeZ=bRhd ? (Family==RoadSportRoster::Civic?112.:105.) : LegacyEyeHeight[Family];
    const double MirrorY=bRhd?-1.:1.;
    Eye=FVector(bPassenger?-39.:-24.,(bPassenger?37.:-37.)*MirrorY,EyeZ);
    Target=FVector(320.,(bPassenger?19.:-37.)*MirrorY,66.);
    return true;
}

void FRoadCarGrid::UpdateDriverLODCamera(const FVector& Eye,int32 Cabin,bool bCloseUp)
{
    if(!OfficialDriverRuntime::Enabled())
    {
#if !UE_BUILD_SHIPPING
        if(!DriverLODCameraQA::Requested())return;
#else
        return;
#endif
    }
    for(int32 I=0;I<Cars.Num();++I)Cars[I].Human.UpdateLODCamera(Eye,Cabin==I,bCloseUp);
}
#if !UE_BUILD_SHIPPING
void FRoadCarGrid::WriteDriverReport(const FString& Path,int32 Index,int64 Frame,double Alpha) const
{
    if(Path.EndsWith(TEXT("driver-lod-resource"))){DriverLODMetadata::Report();return;}
    if(Path.EndsWith(TEXT("driver-lod-camera-qa"))){if(DriverLODCameraQA::Requested()&&Cars.IsValidIndex(Index))Cars[Index].Human.ReportLOD(Index,Frame);return;}
    if(!Cars.IsValidIndex(Index))return;
    const auto& C=Cars[Index];const int32 F=RoadSportRoster::FamilyBySlot(Index);
    // Internal NullRHI QA tokens only; Alpha is the raw recorded steering
    // on sample (Max sentinel = absent export). No file or mesh scan.
    if(Path==TEXT("driver-audit-reset")||Path==TEXT("driver-audit-sample")||Path==TEXT("driver-audit-final"))
    {
        if(Path==TEXT("driver-audit-reset"))RoadSteeringAudit.Add(Index,FRoadSteeringAudit{});
        auto* S=RoadSteeringAudit.Find(Index);if(!S)return;
        if(Path==TEXT("driver-audit-sample"))
        {
            ++S->Frames;
            if(C.bWithdrawn){++S->Withdrawn;return;}
            if(C.Shell.IsValid()&&C.Shell->GetOwner()->IsHidden())++S->Hidden;
            bool Bad=false;
            if(Alpha==TNumericLimits<double>::Max()){++S->Missing;Bad=true;}
            else if(!FMath::IsFinite(Alpha)||FMath::Abs(Alpha)>1.001){++S->Invalid;Bad=true;}
            else if(!C.Controls.IsValid()){++S->MissingControls;Bad=true;}
            else
            {
                const double Expected=FMath::Clamp(.5*Alpha*510.,-71.,71.);
                const double Actual=C.Controls->GetRelativeRotation().Roll;
                if(!FMath::IsFinite(Actual)){++S->Invalid;Bad=true;}
                else
                {
                    ++S->Compared;
                    const double Error=FMath::Abs(FMath::FindDeltaAngleDegrees(Expected,Actual));
                    S->MaxError=FMath::Max(S->MaxError,Error);
                    S->MaxInputDeg=FMath::Max(S->MaxInputDeg,FMath::Abs(Expected));
                    if(Error>.01){++S->Wrong;Bad=true;}
                }
            }
            if(Bad&&S->FirstBad<0)S->FirstBad=Frame;
        }
        else if(Path==TEXT("driver-audit-final"))
        {
            const bool Pass=S->Frames==Frame&&S->Frames>S->Withdrawn&&S->Compared==S->Frames-S->Withdrawn&&S->Wrong==0&&S->Hidden==0;
            UE_LOG(LogTemp,Display,TEXT("RoadDriverAuditSteering car=%d family=%d frames=%lld expected=%lld withdrawn=%lld hidden=%lld compared=%lld missing=%lld invalid=%lld controls_missing=%lld wrong=%lld first_bad=%lld input_abs_max_deg=%.6f error_max_deg=%.8f pass=%d"),
                Index+1,F,S->Frames,Frame,S->Withdrawn,S->Hidden,S->Compared,S->Missing,S->Invalid,S->MissingControls,S->Wrong,S->FirstBad,S->MaxInputDeg,S->MaxError,Pass?1:0);
        }
        const TArray<UProceduralMeshComponent*> None;
        C.Human.Report(Path,F,Index,Frame,0.,C.HumanWheel,C.HumanKnob,C.HumanShift,None);
        if(Path==TEXT("driver-audit-final"))RoadSteeringAudit.Remove(Index);
        return;
    }
    if(Path.EndsWith(TEXT("fit-export")))
    {
        const auto* Fit=RoadFitV2::Find(F);if(!Fit||!C.Shell.IsValid())return;
        FString Directory;if(!DriverQaOptions::Out().Read(Directory)||Directory.IsEmpty())return;
        Directory=FPaths::ConvertRelativePathToFull(Directory);FPaths::NormalizeDirectoryName(Directory);FPaths::CollapseRelativeDirectories(Directory);
        FString Root=FPaths::ConvertRelativePathToFull(FPaths::ProjectDir()/TEXT(".."));FPaths::NormalizeDirectoryName(Root);FPaths::CollapseRelativeDirectories(Root);
        FString Out=FPaths::ConvertRelativePathToFull(Path+FString::Printf(TEXT(".%02d.bin"),F));FPaths::NormalizeFilename(Out);FPaths::CollapseRelativeDirectories(Out);
        if(!Out.StartsWith(Directory+TEXT("/"),ESearchCase::IgnoreCase)||!Directory.StartsWith(Root+TEXT("/"),ESearchCase::IgnoreCase))return;
        if(FPaths::FileExists(Out))return; // explicitly unique run directory; no overwrite
        TArray<TPair<int32,UProceduralMeshComponent*>> Parts;
        const auto Add=[&](int32 Kind,UProceduralMeshComponent* Component){if(Component)Parts.Emplace(Kind,Component);};
        Add(1,C.Shell.Get());Add(2,C.CabinTrim.Get());Add(3,C.Glass.Get());
        TArray<UProceduralMeshComponent*> All;C.Shell->GetOwner()->GetComponents(All);
        for(auto* Part:All)if(Part)
        {
            if(Part->ComponentHasTag(TEXT("RoadSeatOriginal0")))Add(4,Part);
            if(Part->ComponentHasTag(TEXT("RoadSeatOriginal1")))Add(5,Part);
            if(Part->ComponentHasTag(TEXT("RoadHumanSeat")))Add(6,Part);
            if(Part->ComponentHasTag(TEXT("RoadToeBoardOriginal")))Add(12,Part);
            if(Part->ComponentHasTag(TEXT("RoadHumanToeBoard")))Add(13,Part);
            if(Part->ComponentHasTag(TEXT("RoadTrimOriginal")))Add(15,Part);
            if(Part->ComponentHasTag(TEXT("RoadHumanTrim")))Add(16,Part);
            if(Part->ComponentHasTag(TEXT("RoadHumanFootrest"))&&(F==RoadSportRoster::Supra||F==RoadSportRoster::M2||F==RoadSportRoster::Mustang||F==RoadSportRoster::Zr1||F==RoadSportRoster::Gr86))Add(14,Part);
        }
        Add(7,C.Controls.Get());Add(8,C.Selector.Get());
        for(int32 K=0;K<3;++K)Add(9+K,C.Pedals[K].Get());
        // Exact triangles in the assembled vehicle coordinates. Crop only
        // outside a conservative full adult/seat/control near-cabin envelope;
        // retain all control triangles irrespective of crop. Never export an
        // entire vehicle/track or follow a file path outside QA's run output.
        const FTransform Frame=C.Shell->GetComponentTransform();const double DriverY=Fit->Wheel.Y;
        // Keep full roof/outer head envelope; RoofOuterMin is a local ray, not overall roof height.
        const FBox Near(FVector(Fit->PelvisCandidate.X-84.,DriverY-50.,Fit->FloorMinCm-5.),FVector(Fit->Wheel.X+100.,DriverY+50.,Fit->RoofOuterMinCm+40.));
        FBufferArchive Ar;uint32 Magic=0x54494652u,Version=1;int32 Family=F,Num=Parts.Num();Ar<<Magic;Ar<<Version;Ar<<Family;Ar<<Num;
        int32 Total=0;
        for(const auto& Entry:Parts)
        {
            int32 Kind=Entry.Key;const auto Tri=HumanRuntimeQA::ReadProc(Entry.Value,Frame);int32 Count=0;
            for(const auto& T:Tri)if(Kind>=4||T.Box.Intersect(Near))++Count;
            Ar<<Kind;Ar<<Count;Total+=Count;
            for(const auto& T:Tri)if(Kind>=4||T.Box.Intersect(Near))for(const FVector& P:T.V)
            {float Xcoord=float(P.X),Ycoord=float(P.Y),Zcoord=float(P.Z);Ar<<Xcoord;Ar<<Ycoord;Ar<<Zcoord;}
            UE_LOG(LogTemp,Display,TEXT("RoadFitExport family=%d part=%d retained=%d total=%d"),F,Kind,Count,Tri.Num());
        }
        const bool Ok=FFileHelper::SaveArrayToFile(Ar,*Out);
        UE_LOG(LogTemp,Display,TEXT("RoadFitExport family=%d triangles=%d bytes=%lld ok=%d"),F,Total,int64(Ar.Num()),Ok?1:0);return;
    }
    if(!C.Human.IsBound())
    {
        const FString L=FString::Printf(TEXT("family=%d car=%d frame=%lld fallback=1 candidate_bound=0 knob=%s gate=%.3f,%.3f reach=%.5f clutch_est=%.5f\n"),F,Index+1,Frame,*C.HumanKnob.ToString(),C.HumanShift.Gate.X,C.HumanShift.Gate.Y,C.HumanShift.Reach,C.HumanShift.Clutch);
        FFileHelper::SaveStringToFile(L,*Path,FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,&IFileManager::Get(),FILEWRITE_Append);return;
    }
    TArray<UProceduralMeshComponent*> Parts;
    for(auto* P:{C.Shell.Get(),C.CabinTrim.Get(),C.Glass.Get()})if(P)Parts.Add(P);
    TArray<UProceduralMeshComponent*> Meshes;C.Shell->GetOwner()->GetComponents(Meshes);
    for(auto* P:Meshes)if(P&&P->IsVisible()&&(P->ComponentHasTag(TEXT("RoadHumanSeat"))||P->ComponentHasTag(TEXT("RoadSeatOriginal0"))||P->ComponentHasTag(TEXT("RoadSeatOriginal1"))||P->ComponentHasTag(TEXT("RoadHumanFootrest"))||P->ComponentHasTag(TEXT("RoadHumanToeBoard"))||P->ComponentHasTag(TEXT("RoadToeBoardOriginal"))||P->ComponentHasTag(TEXT("RoadHumanTrim"))||P->ComponentHasTag(TEXT("RoadTrimOriginal"))))Parts.Add(P);
    if(C.Controls.IsValid())Parts.Add(C.Controls.Get());if(C.Selector.IsValid())Parts.Add(C.Selector.Get());
    for(int32 Pedal=0;Pedal<3;++Pedal)if(C.Pedals[Pedal].IsValid())Parts.Add(C.Pedals[Pedal].Get());
    if(F==RoadSportRoster::Civic&&C.Cluster.IsValid()&&C.Cluster->IsVisible()){C.Cluster->ComponentTags.AddUnique(TEXT("RoadHumanReadout"));Parts.Add(C.Cluster.Get());}
    C.Human.Report(Path,F,Index,Frame,Alpha,C.HumanWheel,C.HumanKnob,C.HumanShift,Parts);
}
#endif
