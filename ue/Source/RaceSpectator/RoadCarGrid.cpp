#include "RoadCarGrid.h"
#include "Engine/World.h"
#include "SimCoords.h"
#include "SimRecording.h"
#include "SpectatorBodyMesh.h"

// Original, badge-free road coupes. All dimensions are centimetres about
// the axle midpoint. The recorded poses, not this mesh, locate the wheels.
namespace RoadArt
{
    using namespace SpectatorBody;
    const FColor Black(20,23,28,114), Hide(41,45,50,193), Fabric(52,55,60,240);
    const FColor Steel(148,157,166,122), Bright(231,236,239,116), Rubber(36,36,38,228);
    const FColor Ice(181,210,228,62), Ruby(153,9,24,52), Hot(255,29,19,19);
    const FColor Pixel(149,224,251,19), Gold(244,161,53,19), Screen(11,24,33,51);
    struct FShape
    {
        double Axle, Nose, Tail, Width, Height, FrontR, RearR;
        double Cowl, Hatch, Brow, Crown, Eave;
        double NoseZ, FenderZ, BeltZ, HaunchZ, TailZ;
    };
    constexpr FShape Carspec[] = {
        {123.5,214.,224.,93.25,129.4,33.055,33.755, 61.,185.,-2.,72.,56., 62.,80.,88.,94.,89.},
        {127.5,221.,217.,92.25,131.5,34.330,33.755, 69.,183.,6.,73.,57., 66.,82.,89.,93.,86.},
        {135.95,224.,257.,95.8,140.,34.330,35.130, 75.,193.,7.,95.,61., 81.,91.,95.,100.,95.}
    };
    double Sat(double T) { return FMath::Clamp(T,0.,1.); }
    double Ease(double T) { T=Sat(T); return T*T*(3.-2.*T); }
    double Sq(double T) { return T*T; }
    double Bell(double T) { return FMath::Exp(-Sq(T)); }

    // The same parametric perimeter closes at the bumpers, cowl, sills
    // and fenders. An arch is an actual boundary, never a painted black disk.
    struct FCoach
    {
        const int32 Id;
        const FShape& D;
        const FColor Paint;
        FVector PlatePos;
        FMesh M, Glass, Stop;
        FCoach(int32 Family,FColor Colour):Id(Family),D(Carspec[Family]),Paint(Colour) {}
        double Top(double Q) const
        {
            const bool Front=Q>0.;
            const double Peak=Front ? D.FenderZ : D.HaunchZ;
            const double At=FMath::Abs(Q);
            const double End=Front ? D.Nose : D.Tail;
            const double Ramp=Sat((At-D.Axle)/(End-D.Axle));
            const double Value=FMath::Lerp(D.BeltZ,Peak,Ease(At/D.Axle));
            const double Lip=!Id && !Front ? 7.1*Bell((Q+D.Tail-5.)/13.) : 0.;
            return FMath::Lerp(Value,Front?D.NoseZ:D.TailZ,Sq(Ramp))+Lip;
        }
        FVector Skin(double Q,double U,double V=1.) const
        {
            const bool Front=Q>0.;
            const double At=FMath::Abs(Q), T=FMath::Abs(U), E=Front?D.Nose:D.Tail;
            const double Over=Ease((At-D.Axle-42.)/(E-D.Axle-42.));
            const double Arch=Bell((At-D.Axle)/60.);
            const double Hip=Id==0 ? 6. : Id==1 ? 3.8 : 3.;
            const double Low=Sq(1.-V);
            const double W=(D.Width-Hip*(1.-Arch)-Over*(Id==2 ? 2. : 3.))
                *(1.-.075*Low-.043*Sq(Sq(Sq(V)))-.037*Bell((V-.43)/.19)*(1.-Arch)
                  +.014*Bell((V-.726)/.10)*(1.-Arch));
            const double Chin=Front ? (Id==0 ? 8.*Bell(T/.26)*Ease(V) : Id==1 ? 4.*V : 1.5*V)
                                    : (Id==2 ? -4.*Bell((V-.76)/.19):0.);
            const double EndTuck=(Id==2?10.:17.)*Sq(T)+6.*Sq(Sq(T))+5.*Low+5.*Sq(V)-Chin
                 +(Front ? (Id==0?5.:3.)*Bell((V-.55)/.11)*Bell((T-.54)/.32) : 6.*Bell((V-.48)/.125));
            const double Ax=Q+(Front?-1.:1.)*Over*EndTuck;
            const double Crown=(Id==0 ? 6.8 : 4.3)*Arch*Bell((T-.81)/.17)
                -5.*Sq(Sq(Sq(T))) + (Id==1 ? 3. : 1.35)*Bell(T/.285)*Ease(Q/80.);
            const double H=Top(Q)+Crown;
            return {Ax,U*W,FMath::Lerp(14.,H,V)};
        }
        static constexpr double Opening=.89;
        void Shell()
        {
            // Hood, rear deck and shoulder strips terminate on the glazing.
            const auto Deck=[&](double L,double R,double U,double V,int32 Rows,int32 Cols) {
                M.Patch(Rows,Cols,[&](int J,int K) {
                    return Skin(FMath::Lerp(R,L,double(J)/(Rows-1)),FMath::Lerp(U,V,double(K)/(Cols-1)));
                },Paint);
            };
            Deck(-D.Tail,-D.Hatch,-1.,1.,21,49);
            Deck(D.Cowl,D.Nose,-1.,1.,42,49);
            for(double S:{-1.,1.})
            {
                Deck(-D.Hatch,D.Cowl,S>0.?Opening:-1.,S>0.?1.:-Opening,58,7);
                const auto SidePanel=[&](auto At,int Count,bool Well) {
                    const auto Edge=[&](int K,double V) {
                        const FVector2D Line=At(S>0.? K : Count-1-K);
                        const double H=Skin(Line.X,S).Z;
                        return Skin(Line.X,S,FMath::Lerp((Line.Y-14.)/(H-14.),1.,V));
                    };
                    M.Patch(13,Count,[&](int J,int K){return Edge(K,1.-J/12.);},Paint);
                    if(!Well) return;
                    M.Patch(3,Count,[&](int J,int K){
                        const FVector A=Edge(K,0.);
                        return J==0?A:J==1?A-S*Y*1.8:FVector(A.X,S*54.,A.Z);
                    },Black);
                    M.Patch(2,Count,[&](int J,int K) {
                        const FVector A=Edge(K,0.);
                        return FVector(A.X,S*54.,J?14.:A.Z);
                    },Inlet);
                };
                double Last=-D.Tail;
                const auto Straight=[&](double End) {
                    SidePanel([&](int K){return FVector2D(FMath::Lerp(Last,End,K/39.),14.);},40,false);
                    Last=End;
                };
                for(double Axle:{-D.Axle,D.Axle})
                {
                    const double R=Axle<0.? D.RearR : D.FrontR;
                    const double Arc=R+4.4;
                    Straight(Axle-Arc);
                    SidePanel([&](int K){
                        if(K==0||K==50) return FVector2D(Axle+(K?Arc:-Arc),14.);
                        const double A=(K-1)*UE_DOUBLE_PI/48.;
                        return FVector2D(Axle-Arc*FMath::Cos(A),R+Arc*FMath::Sin(A));
                    },51,true);
                    Last=Axle+Arc;
                }
                Straight(D.Nose);
                // Tapered rocker, mirror foot seated in the upper door,
                // two-piece mirror shell and recessed reflective insert.
                const double W=D.Width-10.;
                M.Loft({{-D.Axle+40.,3.,13.,17.,S*W},{-54.,4.,12.,20.,S*(W-3.)},
                    {54.,4.,12.,18.,S*(W-3.)},{D.Axle-40.,3.,13.,16.,S*W}},Black,.55,12);
                const FVector Base=Skin(D.Cowl-19.,S,.966);
                const FVector Mirror=Base+FVector(-7.,S*11.,9.);
                M.Rod(Base-3.*S*Y,Mirror,2.1,Black,10);
                M.Oval(Mirror+X*2.,{6.6,10.,5.},Id==1 ? Black : Paint,20);
                M.Oval(Mirror-1.9*X,{3.,9.75,4.9},Black,18);
                M.Oval(Mirror-3.3*X,{2.05,8.75,4.},FColor(123,152,169,115),20);
                const FVector Latch=Skin(-63.,S,.808);
                M.Oval(Latch,{8.5,1.2,2.},Black,12);
                M.Oval(Latch+S*Y,{7.2,1.3,1.35},Id==1 ? Steel : Paint,12);
                for(double End:{-1.,1.})
                    M.Patch(2,36,[&](int J,int K){
                        const double U=K/35.;
                        const double Q=End<0.? -77.+7.*Sq(1.-U)+6.*Sq(U):65.-7.*U;
                        return Skin(Q+.38*J,S,.105+.895*U)+S*Y*.24;
                    },Black);
                M.Patch(2,46,[&](int J,int K){
                    return Skin(-70.+135.*K/45.,S,.105+.0055*J)+S*Y*.25;
                },Black);
                if(!Id)
                {
                    M.Patch(2,22,[&](int J,int K){
                        const double T=K/21.;
                        return Skin(-73.+41.*T+J*4.*(1.-T),S,.66-.45*T)+S*Y*.48;
                    },Black);
                }
                for(double U:{.4,.67})
                    M.Patch(2,28,[&](int J,int K){
                        const double Q=FMath::Lerp(D.Cowl,D.Nose-16.,K/27.);
                        return Skin(Q,S*(U-.078*K/27.+.003*J))+.10*Z;
                    },U>.5 ? Hide:Paint);
            }
            M.Loft({{-D.Tail+12.,54.,12.,16.},{-D.Axle,54.,12.,16.},{0.,75.,12.,16.},
                {D.Axle,54.,12.,16.},{D.Nose-20.,54.,12.,16.}},Black,.23,16);
        }

        void Canopy()
        {
            const FColor RoofColour=Id==1 ? Black : Paint;
            const auto Roof=[&](double T,double U) {
                const double Q=FMath::Lerp(-D.Crown,D.Brow,T);
                const double Bubble=Id==0 ? 2.2*Bell(U/.23) : 0.;
                return FVector(Q,U*(D.Eave+2.*FMath::Sin(T*UE_DOUBLE_PI)),
                    D.Height-4.5*Sq(2.*T-1.)-6.*Sq(U)-2.*Sq(Sq(U))-Bubble);
            };
            M.Patch(20,29,[&](int J,int K){return Roof(1.-J/19.,K/14.-1.);},RoofColour);
            for(double S:{-1.,1.})
            {
                const auto Wind=[&](double V,double U){
                    const FVector Foot=Skin(S>0.? D.Cowl : -D.Hatch,U*Opening);
                    const FVector TopPoint=Roof(S>0.?1.:0.,U);
                    return FMath::Lerp(Foot,TopPoint,V)+Z*(5.2*4.*V*(1.-V));
                };
                const auto Pane=[&](double V,double T) {
                    return FMath::Lerp(Skin(FMath::Lerp(-D.Hatch,D.Cowl,T),S*Opening),Roof(T,S),V)
                         +Z*(5.2*4.*V*(1.-V));
                };
                const auto PaneRow=[&](double A,double B,FColor Colour,FMesh& Surface) {
                    Surface.Patch(14,29,[&](int J,int K) {
                        const double V=J/13.;
                        const double C=FMath::Lerp(A,B,S>0.?1.-K/28.:K/28.);
                        return Pane(V,C);
                    },Colour);
                };
                const double Pillar=Id==0 ? .326 : Id==1 ? .225 : .26;
                PaneRow(0.,Pillar,RoofColour,M);
                PaneRow(Pillar,.40,Ice,Glass);
                PaneRow(.40,.433,Black,M);
                PaneRow(.433,.958,Ice,Glass);
                PaneRow(.958,1.,RoofColour,M);
                Glass.Patch(14,35,[&](int J,int K){return Wind(J/13.,S*(K/17.-1.));},Ice);
                for(double V:{0.,1.})
                {
                    for(int K=0;K<28;++K)
                    {
                        M.Rod(Pane(V,K/28.),Pane(V,(K+1)/28.),V>0.?1.75:1.05,Id==1&&V>0.?Bright:Black,6);
                        M.Rod(Wind(V,K/14.-1.),Wind(V,(K+1)/14.-1.),1.03,Black,6);
                    }
                }
                for(int J=0;J<13;++J)
                {
                    for(double T:{0.,Pillar,1.})
                        M.Rod(Pane(J/13.,T),Pane((J+1)/13.,T),T==Pillar?1.:2.4,T==Pillar?Black:RoofColour,8);
                }
            }
        }
        // The face is tiled into quadratic cut-outs. The outside of each
        // tile follows the bumper exactly; its inside turns back into the
        // aperture. No hidden paint plane behind grilles or optics.
        void Face(bool Front)
        {
            const double Sign=Front ? 1. : -1.;
            const double Q=Front ? D.Nose : -D.Tail;
            const auto At=[&](double U,double V,double Depth) { return Skin(Q,U,V)-Sign*X*Depth; };
            enum EPort { Intake, Beam, Tail, Solid, Exhaust };
            const auto Cell=[&](double Left,double Right,double Bottom,double TopV,EPort Type) {
                const double S=Left+Right>0.? 1.:-1.;
                const bool IsLight=Type==Beam || Type==Tail;
                const FColor Base=!Front && Id==1 && Bottom>.46 ? Black:Paint;
                const auto P=[&](double H,double V,double Depth=0.) {
                    return At(FMath::Lerp(Left,Right,.5+.5*H),FMath::Lerp(Bottom,TopV,.5+.5*V),Depth);
                };
                if(Type==Solid) {
                    M.Patch(10,17,[&](int J,int K){ return P(Sign*(K/8.-1.),J/4.5-1.); },Base);
                    return;
                }
                const double Width=Type==Exhaust?.36:IsLight?.90:Id==0?.80:Id==2?.845:.91;
                const double Height=Type==Exhaust?.37:IsLight?(Id==0?.51:Id==1?.51:Front?.32:.42):.82;
                const auto Inside=[&](double U,double V,double Depth) {
                    const double Out=U*S;
                    const double Tilt=IsLight ? (Id==0 ? .41*Out+.11*Sq(Out) :
                        Id==1 ? (Front?.20*Out+.14*Sq(Out):0.) : Front?.19+.08*Out:-.04*Out) : 0.;
                    const double Taper=(Type==Intake ? (Id==0?(Left*Right>0.?1.+.167*V:1.-.16*V):Id==2?1.+.093*V:1.):1.);
                    const double Sweep=IsLight && Front && Id==0 ? 1.+.28*Out : 1.;
                    const double Bevel=Id==2 && Type==Intake ? .13*Ease((FMath::Abs(U)-.69)/.32):0.;
                    const double Edge=Type==Intake && Id==0 && Left*Right>0. ? .12*Out : 0.;
                    return P(U*Width*Taper,V*(Height-Bevel)*Sweep+Tilt+Edge,Depth);
                };
                const auto Loop=[&](int K,int Row) {
                    const double A=Sign*2.*UE_DOUBLE_PI*K/64.;
                    const double C=FMath::Cos(A),B=FMath::Sin(A);
                    const double W=FMath::Max(FMath::Abs(C),FMath::Abs(B));
                    if(Row==0) return P(C/W,B/W);
                    const double Power=Type==Exhaust ? 1. : IsLight ? (Id==2?.19:Id==1 && !Front?.32:.84) : Id==1?.26:Id==0?.47:.22;
                    const double Scale=Row==1?1.05:Row==2?1.:Row==3?.955:Row==4?.91:.0;
                    const double Dp=Row==1?0.:Row==2?.26:Row==3?1.:IsLight?5.5:10.;
                    return Inside(FMesh::Round(C,Power)*Scale,FMesh::Round(B,Power)*Scale,Dp);
                };
                M.Patch(3,64,[&](int J,int K){return Loop(K,J);},Base,true);
                M.Patch(2,64,[&](int J,int K){return Loop(K,J+2);},Type==Exhaust ? Bright : Black,true);
                M.Patch(2,64,[&](int J,int K){return Loop(K,J+3);},Type==Exhaust ? Steel : Hide,true);
                const auto Cap=[&](FMesh& Part,int Ring,FVector CentrePoint,FColor Colour) {
                    const int Start=Part.P.Num();
                    Part.Vertex(CentrePoint,Sign*X,Colour);
                    for(int K=0;K<64;++K) Part.Vertex(Loop(K,Ring),Sign*X,Colour);
                    for(int K=0;K<64;++K) Part.Tri(Start,Start+1+K,Start+1+(K+1)%64);
                };
                Cap(M,4,Loop(0,5),Inlet);
                if(IsLight)
                {
                    Cap(Glass,2,Inside(0.,0.,-1.3),Ice);
                    // Lens, projector buckets, floating light guides carried
                    // on the inset backplate; the red channels brighten on pedal.
                    const auto Strip=[&](double U0,double V0,double U1,double V1,double R) {
                        for(int K=0;K<5;++K)
                        {
                            const auto Pt=[&](double T,double Depth) {
                                return Inside(S*FMath::Lerp(U0,U1,T),FMath::Lerp(V0,V1,T),Depth);
                            };
                            M.Rod(Pt(K/5.,2.4),Pt((K+1)/5.,2.4),R,Front?Ice:Ruby,8);
                            if(!Front) Stop.Rod(Pt(K/5.,1.96),Pt((K+1)/5.,1.96),R*.99,Hot,8);
                        }
                    };
                    if(Front)
                    {
                        const int Count=Id==0?5:Id==1?1:3;
                        for(int K=0;K<Count;++K)
                        {
                            const double U=Count==1?0.:S*(K/double(Count-1)-.5)*1.14;
                            const FVector H=Inside(U,.09,3.);
                            const double R=Id==1 ? 3.9:Id==0 ? 1.74:2.2;
                            M.Rod(H-2.6*Sign*X,H+.7*Sign*X,R,Id==0 ? Steel:Bright,14);
                            M.Oval(H+Sign*X,{1.3,.82*R,.82*R},FColor(64,90,118,40),14);
                        }
                        if(Id==1) for(double Dir:{-1.,1.})
                        {
                            Strip(-.72,.12*Dir,-.39,.48*Dir,.76);
                            Strip(-.39,.48*Dir,.27,.56*Dir,.79);
                            Strip(.27,.56*Dir,.62,.33*Dir,.72);
                        }
                        else
                        {
                            Strip(-.71,-.40,.49,-.55,.87);
                            Strip(.49,-.55,.78,-.12,.86);
                            if(Id==0) Strip(-.71,-.40,-.81,-.14,.83);
                        }
                    }
                    else if(Id==2) for(double U:{-.56,0.,.56}) {
                        Strip(U-.07,.73,U+.07,0.,1.59); Strip(U+.07,0.,U-.07,-.73,1.59);
                    }
                    else if(Id==1) for(double V:{-.32,.32}) {
                        Strip(-.76,V,.69,V,1.12);
                    }
                    else {
                        Strip(-.77,.0,.34,.34,1.21); Strip(.34,.34,.72,.11,1.21); Strip(.72,.11,.15,-.36,.96);
                    }
                }
                else if(Type==Intake)
                {
                    for(int J=-3;J<=3;++J) for(int K=-5;K<5;++K)
                        M.Rod(Inside(K*.169,J*.218,5.6),Inside((K+1)*.169,J*.218,5.6),.43,Hide,5);
                    for(int K=-5;K<=5;++K)
                        M.Rod(Inside(K*.15,-.71,6.),Inside(K*.15,.71,6.),.38,Black,5);
                }
            };
            const double Band=Front ? Id==2?.41:.58 : Id==2?.54:.49;
            const double Split=Front?(Id==0?.424:Id==1?.66:.57):.58;
            const double Centre=Front?(Id==0?.275:Id==1?.48:.55):Id==0?.25:.35;
            Cell(-Split,Split,0.,Band,Front?Intake:Solid);
            Cell(-Centre,Centre,Band,1.,Front && Id==2 ? Intake:Solid);
            for(double S:{-1.,1.})
            {
                Cell(S>0.?Split:-1.,S>0.?1.:-Split,0.,Band,!Front?Exhaust:Id==1?Solid:Intake);
                Cell(S>0.?Centre:-1.,S>0.?1.:-Centre,Band,1.,Front?Beam:Tail);
            }
            if(Front)
            {
                M.Patch(3,53,[&](int J,int K) {
                    return At(K/26.-1.,.013,-1.-J*.65)-Z*(1.35*J);
                },Black);
                if(Id==2) for(int J=0;J<6;++J)
                {
                    const double Mid=D.Nose-69.+J*3.;
                    M.Patch(2,15,[&](int L,int K){return Skin(Mid+L*2.1,.28*(K/7.-1.))+.25*Z;},Black);
                }
                return;
            }
            // Raised deck roll, plate carrier, reflector blades and a
            // shaped lower valance. Keep the two exhaust bores uncapped.
            M.Patch(4,55,[&](int J,int K){
                const double U=.92*(K/27.-1.);
                const double Zs[]={.05,1.3,Id==0?4.4:2.65,.0};
                const double Xs[]={8.,4.,-.2,0.};
                return Skin(Q+Xs[J],U)+Z*(Zs[J]*(1.-Sq(U)));
            },Id==1?Black:Paint);
            M.Patch(2,53,[&](int J,int K){
                const double U=K/26.-1.;
                return At(U,.47+J*.009,-.30);
            },Hide);
            M.Patch(7,45,[&](int J,int K){
                const double U=K/22.-1.;
                const double H=.18+.135*Bell(U/.46)-.143*Ease((FMath::Abs(U)-.42)/.21);
                return At(U,H*J/6.,-.4)-Z*(J==0?1.7:0.);
            },Black);
            const FVector Plate=At(0.,Id==1?.355:.634,-1.3);
            PlatePos=Plate-1.51*X;
            M.Loft({{Plate.X-1.,17.,Plate.Z-6.4,Plate.Z+6.4},
                {Plate.X+3.,18.,Plate.Z-7.,Plate.Z+7.}},Black,.2,24);
            M.Loft({{Plate.X-1.3,15.9,Plate.Z-5.4,Plate.Z+5.4},
                {Plate.X-.5,15.9,Plate.Z-5.4,Plate.Z+5.4}},Steel,.18,24);
            for(double S:{-1.,1.})
            {
                for(int K=0;K<8;++K)
                    M.Rod(At(S*(.60+.035*K),.45,-1.),At(S*(.60+.035*(K+1)),.45,-1.),.86,Ruby);
                M.Rod(At(S*.39,.049,-.95),At(S*.39,.197,-.95),.78,Hide);
            }
        }

        void Cabin()
        {
            const FColor Seat=Id==1 ? FColor(167,105,57,190) : Id==2 ? FColor(111,38,43,183) : Hide;
            // Open footwells, parcel shelf behind the seats, padded door liners.
            M.Loft({{-106.,53.,15.,78.},{-91.,58.,15.,77.},{-83.,63.,17.,69.}},Fabric,.24,16);
            M.Loft({{-90.,56.,15.,20.},{0.,79.,15.,20.},{84.,57.,15.,20.}},Fabric,.25,12);
            for(double S:{-1.,1.})
            {
                const double Y0=S*37.;
                M.Loft({{-81.,7.,17.,80.,S*70.},{-36.,6.,17.,83.,S*76.},
                    {33.,6.,17.,83.,S*76.},{77.,6.,17.,77.,S*69.}},Hide,.38,12);
                M.Rod({-48.,S*70.,59.},{20.,S*70.,62.},2.5,Seat,10);
                M.Rod({1.,S*69.,72.},{14.,S*69.,75.},.9,Steel,10);
                M.Loft({{-63.,18.,20.,39.,Y0},{-42.,23.,22.,40.,Y0},{-5.,23.,26.,41.,Y0},
                    {0.,19.,32.,39.,Y0}},Seat,.43,20);
                M.Rod({-53.,Y0,37.},{-66.,Y0,91.},8.,Seat,20,2.32);
                for(double Edge:{-1.,1.})
                {
                    M.Rod({-46.,Y0+Edge*19.,36.},{-60.,Y0+Edge*18.,88.},5.,Seat,12,1.15);
                    M.Rod({-56.,Y0+Edge*17.,90.},{-44.,Y0+Edge*17.,39.},.3,Steel,6);
                    M.Rod({-64.,Y0+Edge*7.,85.},{-66.,Y0+Edge*7.,102.},.81,Bright,8);
                }
                M.Oval({-65.,Y0,100.},{7.3,14.,12.},Seat);
            }
            // Firewall and kick panels keep the footwells closed at full freelook.
            M.Loft({{55.,71.,15.,64.},{73.,60.,15.,67.}},Fabric,.25,20);
            M.Loft({{30.,73.,75.,79.},{51.,74.,76.,85.},{61.,69.,76.,84.}},Hide,.48,20);
            for(double S:{-1.,1.})
                M.Loft({{-75.,8.,15.,24.,S*65.},{10.,8.,15.,24.,S*67.},
                    {54.,9.,15.,35.,S*64.},{72.,6.,15.,54.,S*60.}},Fabric,.38,12);
            // Console, gear gaiter, selector and twin cup wells.
            M.Loft({{-69.,10.,16.,43.},{-25.,11.,16.,47.},{8.,12.,16.,45.},
                {35.,14.,16.,61.},{51.,16.,16.,70.}},Hide,.36,12);
            for(double T:{-1.,1.}) {
                M.Rod({-24.,T*9.,46.},{12.,T*10.,45.},.73,Steel);
                M.Oval({-17.,T*4.5,46.9},{4.,4.,.76},Inlet,12);
            }
            M.Oval({5.,0.,45.},{7.,7.,4.},Black,12);
            M.Rod({5.,0.,45.},{4.,0.,55.},1.42,Steel);
            M.Oval({4.,0.,56.},{3.,3.,3.2},Black);
            M.Loft({{26.,66.,63.,71.},{30.,70.,58.,80.},{47.,74.,51.,82.},{61.,69.,45.,80.},
                {71.,57.,32.,74.}},Hide,.39,24);
            M.Rod({29.,-64.,68.},{29.,64.,68.},.87,Steel);
            M.Rod({30.,-37.,72.},{6.,-37.,75.},4.6,Black,14);
            M.Rod({30.,-53.,80.},{30.,-22.,80.},7.2,Black,14);
            // Coupe A: perched tablet. B: recessed head unit and a trio
            // of round hooded gauges. C: joined widescreen and low vents.
            const double PanelZ=Id==0?85.:Id==1?70.:81.;
            M.Loft({{22.,12.5,47.,61.},{28.,14.,47.,66.},{40.,15.,46.,67.}},Black,.4,16);
            M.Loft({{24.,11.,67.,PanelZ+1.},{33.,13.,65.,PanelZ+1.}},Black,.33,16);
            const double Half=Id==2?34.:Id==1?11.:14.;
            const double Centre=Id==2?-18.:0.;
            M.Loft({{23.,Half,PanelZ-7.7,PanelZ+7.7,Centre},{26.,Half+.4,PanelZ-8.,PanelZ+8.,Centre},
                {31.,Half-1.,PanelZ-7.,PanelZ+6.,Centre}},Black,.18,28);
            M.Loft({{22.8,Half-1.,PanelZ-6.6,PanelZ+6.6,Centre},{23.4,Half-1.,PanelZ-6.6,PanelZ+6.6,Centre}},Screen,.26,28);
            for(int K=0;K<6;++K)
            {
                M.Line({22.63,-9.,PanelZ+4.-1.4*K},{22.63,-4.+.4*K,PanelZ+4.-1.4*K},-X,.29,K==1 ? Gold:Pixel);
                M.Line({22.63,2.+K,PanelZ+3.*FMath::Sin(double(K))},{22.63,3.+K,PanelZ+3.*FMath::Sin(K+1.)},-X,.38,Pixel);
            }
            if(Id==1) for(double U:{-9.,0.,9.})
            {
                M.Loft({{30.,4.,79.,84.,U},{40.,4.,79.,83.,U}},Hide,.4,12);
                M.Rod({30.,U,84.},{40.,U,81.},4.3,Black,18);
                M.Rod({29.5,U,84.},{30.,U,84.},3.7,Bright,18);
                M.Rod({29.,U,84.},{29.5,U,84.},3.43,Screen,18);
                M.Line({28.8,U,84.},{28.8,U+U/6.,86.},-X,.35,Gold);
            }
            for(double U:{-8.,0.,8.})
            {
                M.Rod({21.,U,56.},{26.,U,56.},2.72,Steel,12);
                M.Rod({20.,U,56.},{21.,U,56.},2.38,Black,12);
            }
            for(double U:{-59.,Id==1?19.:-7.,Id==1?33.:7.,57.})
            {
                const double A=Id==1 ? 72.:69.;
                M.Loft({{24.,5.5,A-2.,A+2.,U},{29.,6.,A-2.5,A+2.5,U}},Black,.35,10);
                for(int K=-1;K<=1;++K) M.Line({23.96,U-5.,A+K},{23.96,U+5.,A+K},-X,.19,Steel);
            }
            const FVector Brow(D.Brow,0.,D.Height-6.);
            M.Rod(Brow,Brow+FVector(8.,0.,-9.),1.1,Black);
            M.Oval(Brow+FVector(8.,0.,-9.),{1.8,12.,3.5},Black);
            M.Oval(Brow+FVector(7.2,0.,-9.),{1.2,11.,3.1},Steel);
            // Driver, restrained torso and fixed upper arms. Forearms and
            // gloved hands reach the rotating wheel at playback time.
            M.Oval({-38.,-37.,64.},{12.,18.,27.},Fabric);
            M.Rod({-42.,-37.,82.},{-42.,-37.,97.},6.,Hide);
            M.Rod({-43.,-52.,86.},{-26.,-25.,48.},2.5,Black,9,.4);
            for(double S:{-1.,1.})
            {
                M.Rod({-36.,-37.+S*15.,78.},{-16.,-37.+S*20.,62.},5.5,Fabric,12);
                M.Rod({-39.,-37.+S*8.,44.},{5.,-37.+S*10.,53.},8.,Fabric,12);
                M.Rod({5.,-37.+S*10.,53.},{47.,-37.+S*9.,24.},6.3,Fabric,10);
                M.Oval({49.,-37.+S*9.,24.},{11.,5.,5.},Black,10);
            }
        }
    };

    FMesh Wheel(int32 Family,bool Front,double Side)
    {
        const auto& D=Carspec[Family];
        const double R=Front ? D.FrontR : D.RearR;
        const double W=Front ? 12.75 : 13.75;
        FMesh M;
        const FVector2D Profile[]={{-W+1.,23.7},{-W,26.},{-W,R-3.},{-W+1.,R-1.},{-W+2.5,R},
            {-6.,R},{-5.8,R-.55},{-5.1,R-.55},{-4.9,R},{-.45,R},{-.35,R-.55},{.35,R-.55},
            {.45,R},{4.9,R},{5.1,R-.55},{5.8,R-.55},{6.,R},{W-2.5,R},{W-1.,R-1.},{W,R-3.},{W,26.},{W-1.,23.7}};
        M.Skin(UE_ARRAY_COUNT(Profile),48,[&](int J,double A){
            return FVector(Profile[J].Y*FMath::Cos(A),Profile[J].X,Profile[J].Y*FMath::Sin(A));
        },Rubber,false,true);
        const FVector Axis=Side*Y;
        const FVector Hub=Axis*(W-3.);
        M.Ring(-Axis*2.2,24.3,W-3.1,Black,48);
        M.Ring(Hub-Axis*2.15,17.5,.24,Steel,40);
        M.Ring(Hub-Axis*1.74,11.,.24,Hide,32);
        const FColor Rim=Family==0?Steel:Family==1?FColor(92,83,71,121):FColor(72,78,85,125);
        M.Patch(4,48,[&](int J,int K){
            const double T=Side*2.*UE_DOUBLE_PI*K/48.;
            const double Axial[]={W-6.,W-1.2,W-.63,W-.84};
            const double Radius[]={22.,22.3,23.,24.7};
            return Axis*Axial[J]+FVector(FMath::Cos(T),0.,FMath::Sin(T))*Radius[J];
        },Rim,true);
        const int Spokes=Family==0?5:Family==1?9:10;
        for(int K=0;K<Spokes;++K)
        {
            const double A=2.*UE_DOUBLE_PI*K/Spokes;
            const FVector Along(FMath::Cos(A),0.,FMath::Sin(A));
            const FVector Cross(-Along.Z,0.,Along.X);
            M.Rod(Hub+3.*Along,Hub+15.*Along+Axis,1.76,Rim,8);
            for(double S:{-1.,1.})
                M.Rod(Hub+12.*Along+.5*Axis,Hub+22.7*Along+Cross*S*(Family?2.3:4.3)+Axis*1.45,1.04,Rim,7);
        }
        M.Ring(Hub,6.75,1.54,Rim,24);
        M.Ring(Hub+Axis*1.5,3.16,.47,Black,18);
        for(int K=0;K<5;++K)
        {
            const double T=2.*UE_DOUBLE_PI*K/5.;
            M.Ring(Hub+Axis*1.55+FVector(4.64*FMath::Cos(T),0.,4.64*FMath::Sin(T)),.93,.52,Bright,6);
        }
        return M;
    }

    FMesh Steering(int32 Family)
    {
        FMesh M;
        M.Skin(41,10,[&](int J,double V){
            const double T=J*UE_DOUBLE_PI/20.;
            const double R=16.5+1.68*FMath::Cos(V);
            return FVector(1.8*FMath::Sin(V),R*FMath::Cos(T),
                Family==2 ? FMath::Max(-15.3+1.68*FMath::Cos(V),R*FMath::Sin(T)):R*FMath::Sin(T));
        },Black,false);
        M.Oval({0.,0.,0.},{4.,7.1,6.8},Hide,18);
        M.Rod({0.,0.,-3.},{0.,0.,-16.},2.36,Steel,10);
        for(double S:{-1.,1.})
        {
            M.Rod({0.,S*5.,0.},{0.,S*16.,1.},2.51,Black,10);
            M.Rod({-1.,S*5.,-2.},{-1.,S*14.,-1.6},.54,Steel);
            for(int K=0;K<3;++K) M.Oval({-2.4,S*(7.+2.*K),.48},{.5,.68,.72},Steel,8);
            M.Oval({-.9,S*16.,0.},{4.4,3.3,5.2},Fabric,12);
            M.Oval({-2.,S*13.5,2.},{2.2,2.,2.7},Hide,10);
        }
        return M;
    }
    FMesh Helmet(FColor Coat)
    {
        FMesh M;
        M.Oval({0.,0.,0.},{13.4,11.2,13.55},Coat,22);
        M.Oval({5.,0.,-4.6},{10.8,10.5,7.3},Black,18);
        M.Oval({5.,0.,1.},{9.9,11.7,5.1},FColor(24,40,54,118),22);
        for(double S:{-1.,1.}) M.Ring({4.,11.5*S,1.},1.34,.34,Steel,12);
        return M;
    }
    constexpr int Masks[]={63,6,91,79,102,109,125,7,127,111};
    void Registration(FMesh& M,FVector Plate,int Number)
    {
        const FVector2D Nodes[]={{-2.,3.3},{2.,3.3},{2.,0.},{2.,-3.3},{-2.,-3.3},{-2.,0.}};
        for(int J=0;J<2;++J)
        {
            const auto Pt=[&](int K){return Plate+Y*(Nodes[K].X+J*7.-3.5)+Z*Nodes[K].Y;};
            const int Mask=Masks[J? Number%10:Number/10];
            for(int K=0;K<7;++K) if(Mask&(1<<K))
                M.Line(Pt(K==6?5:K),Pt(K==6?2:(K+1)%6),-X,.94,Inlet);
        }
        for(double S:{-1.,1.}) M.Line(Plate+S*10.*Y-Z*.4,Plate+S*13.*Y-Z*.4,-X,.82,Hide);
    }

    // Fixed index topology: unlit segments change finish, not position.
    FMesh Readout(int32 Gear,int32 RPM)
    {
        FMesh M;
        M.Loft({{20.,12.,74.,86.,-37.},{26.,12.6,73.6,86.4,-37.}},Black,.29,20);
        const int Bits=Masks[FMath::Clamp(Gear,0,9)];
        const auto Segment=[&](double U,double V,double W,double H,bool On){
            M.Line({19.94,-37.+U,80.+V},{19.94,-37.+U+W,80.+V+H},-X,.61,On?Pixel:Screen);
        };
        Segment(-1.35,3.,2.7,0.,Bits&1);
        Segment(1.35,3.,0.,-3.,Bits&2);
        Segment(1.35,0.,0.,-3.,Bits&4);
        Segment(-1.35,-3.,2.7,0.,Bits&8);
        Segment(-1.35,-3.,0.,3.,Bits&16);
        Segment(-1.35,0.,0.,3.,Bits&32);
        Segment(-1.35,0.,2.7,0.,Bits&64);
        for(int K=0;K<18;++K)
        {
            const double T=K*UE_DOUBLE_PI/17.;
            const double U=9.4*FMath::Cos(T);
            const double V=4.13*FMath::Sin(T);
            M.Line({19.94,-37.+U*.78,80.+V*.78},{19.94,-37.+U,80.+V},-X,.63,
                RPM<=K ? Screen : K<15 ? Pixel:Gold);
        }
        return M;
    }
}

bool FRoadCarGrid::Bind(UWorld* World,const TArray<FLinearColor>& Paint)
{
    using namespace RoadArt;
    auto* Surface=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_GT3CabinStable.M_GT3CabinStable"));
    auto* Glazing=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/CarEffects/M_GT3DayPoly.M_GT3DayPoly"));
    if(!World || !Surface || !Glazing || Cars.Num()) return false;
    Cars.SetNum(SimMaxCars);
    FMesh Arm;
    Arm.Loft({{0.,5.,-5.,5.},{11.,4.5,-4.5,4.5},{20.,3.35,-3.35,3.35}},Fabric,.95,12);
    // Build the dense fixed topology once per family. Install takes a
    // private copy, so colours and registration can change between slots.
    for(int Id=0;Id<3;++Id)
    {
        FCoach Body(Id,FColor(255,255,255,74));
        Body.Shell();
        Body.Canopy();
        Body.Face(true);
        Body.Face(false);
        Body.Cabin();
        const auto Controls=Steering(Id);
        const FMesh Wheels[]={Wheel(Id,true,-1.),Wheel(Id,true,1.),Wheel(Id,false,-1.),Wheel(Id,false,1.)};
        TArray<int32> Painted;
        for(int V=0;V<Body.M.C.Num();++V) if(FMath::Abs(Body.M.C[V].A-74.f/255.f)<.001f) Painted.Add(V);
        const int Start=Body.M.P.Num(),StartI=Body.M.I.Num();
        for(int Index=Id;Index<SimMaxCars;Index+=3)
        {
            auto* Owner=World->SpawnActor<AActor>();
            if(!Owner) return false;
            FColor Colour=Paint.IsValidIndex(Index)? Paint[Index].ToFColor(true):Bright;
            Colour.A=74;
            auto Tint=FLinearColor::FromSRGBColor(Colour);
            Tint.A=74.f/255.f;
            for(int V:Painted) Body.M.C[V]=Tint;
            Registration(Body.M,Body.PlatePos,Index+1);
            auto& Car=Cars[Index];
            Car.Shell=Body.M.Install(Owner,Surface);
            Body.M.P.SetNum(Start,EAllowShrinking::No);
            Body.M.N.SetNum(Start,EAllowShrinking::No);
            Body.M.C.SetNum(Start,EAllowShrinking::No);
            Body.M.UV.SetNum(Start,EAllowShrinking::No);
            Body.M.I.SetNum(StartI,EAllowShrinking::No);
            Body.Glass.Install(Owner,Glazing)->SetCastShadow(false);
            Car.Stop=Body.Stop.Install(Owner,Surface);
            Car.Stop->SetCastShadow(false);
            Car.Helm=Helmet(Colour).Install(Owner,Surface);
            Car.Controls=Controls.Install(Owner,Surface);
            Car.Cluster=Readout(0,0).Install(Owner,Surface);
            Car.Cluster->SetCastShadow(false);
            for(auto& Part:Car.Arm) Part=Arm.Install(Owner,Surface);
            for(int K=0;K<4;++K) Car.Wheel[K]=Wheels[K].Install(Owner,Surface);
            Owner->SetActorHiddenInGame(true);
        }
    }
    return true;
}

void FRoadCarGrid::Apply(int32 Index,const FTransform& Body,const FSimFrame& A,const FSimFrame& B,double Alpha)
{
    if(!Cars.IsValidIndex(Index)) return;
    auto& Car=Cars[Index];
    auto* Root=Car.Shell.Get();
    if(!Root) return;
    auto* Owner=Root->GetOwner();
    const bool Hidden=A.Status[Index].run_state==SIM_RUN_WITHDRAWN;
    if(Owner->IsHidden()!=Hidden) Owner->SetActorHiddenInGame(Hidden);
    if(Hidden) return;
    Root->SetWorldTransform(Body);
    double Steer=0.;
    for(int K=0;K<4;++K)
    {
        const SimPose& U=A.Wheel[4*Index+K];
        const SimPose& V=B.Wheel[4*Index+K];
        const FVector Hub=FMath::Lerp(SimCoords::ToUeLocation(U.position),SimCoords::ToUeLocation(V.position),Alpha);
        const FQuat Q=FQuat::Slerp(SimCoords::ToUeRotation(U.orientation),SimCoords::ToUeRotation(V.orientation),Alpha);
        if(auto* Wheel=Car.Wheel[K].Get()) Wheel->SetWorldLocationAndRotation(Hub,Q);
        if(K<2)
        {
            const FVector Axis=Body.InverseTransformVectorNoScale(Q.GetRightVector());
            Steer+=.5*FMath::Atan2(-Axis.X,Axis.Y);
        }
    }
    if(auto* Stop=Car.Stop.Get())
    {
        const bool Lit=FMath::Lerp(A.Pedals[Index].brake,B.Pedals[Index].brake,Alpha)>.02;
        if(Stop->IsVisible()!=Lit) Stop->SetVisibility(Lit);
    }
    if(auto* Helm=Car.Helm.Get())
        Helm->SetRelativeLocationAndRotation({-42.,-37.,102.},FRotator(-3.,FMath::Clamp(Steer*72.,-15.,15.),0.));
    const FTransform Grip(FRotator(-14.,0.,FMath::Clamp(Steer*510.,-71.,71.)),FVector(6.,-37.,74.));
    if(auto* Rim=Car.Controls.Get()) Rim->SetRelativeTransform(Grip);
    for(int K=0;K<2;++K) if(auto* Arm=Car.Arm[K].Get())
    {
        const double S=K?1.:-1.;
        const FVector Elbow(-16.,-37.+S*20.,62.);
        const FVector Reach=Grip.TransformPosition({-1.,S*16.,0.})-Elbow;
        Arm->SetRelativeTransform(FTransform(Reach.Rotation(),Elbow,FVector(Reach.Length()/20.,1.,1.)));
    }
    const int Gear=Alpha<.5 ? A.Gear[Index] : B.Gear[Index];
    const int RPM=FMath::Clamp(FMath::RoundToInt(FMath::Lerp(A.EngineRpm[Index],B.EngineRpm[Index],Alpha)/410.),0,18);
    const int Read=Gear*32+RPM;
    if(Read!=Car.LastReadout && Car.Cluster.IsValid())
    {
        const auto M=RoadArt::Readout(Gear,RPM);
        Car.Cluster->UpdateMeshSection_LinearColor(0,M.P,M.N,M.UV,M.C,{},false);
        Car.LastReadout=Read;
    }
}

bool FRoadCarGrid::View(int32 Index,bool bPassenger,FVector& Eye,FVector& Target)
{
    if(Index<0 || Index>=SimMaxCars) return false;
    Eye=FVector(bPassenger?-39.:-24.,bPassenger?37.:-37.,Index%3==2 ? 111. : 105.);
    Target=FVector(320.,bPassenger?19.:-37.,66.);
    return true;
}
