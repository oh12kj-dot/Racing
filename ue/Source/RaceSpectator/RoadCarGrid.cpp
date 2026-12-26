#include "RoadCarGrid.h"
#include "PitCrewPlayback.h"
#include "SimAppOptions.h"
#include "RoadSportRoster.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Misc/CommandLine.h"
#include "Misc/FileHelper.h"
#include "Algo/Reverse.h"
#include "Misc/Parse.h"
#include "Engine/World.h"
#include "SimCoords.h"
#include "DriverPlayback.h"
#include "CourseLook.h"
#include "SpectatorBodyMesh.h"

// Original road coupes. All dimensions are centimetres about
// the axle midpoint. The recorded poses, not this mesh, locate the wheels.
namespace RoadArt
{
    using namespace SpectatorBody;
    const FColor Black(20,23,28,114), Hide(41,45,50,193), Fabric(52,55,60,240);
    const FColor Steel(148,157,166,122), Bright(231,236,239,116), Rubber(36,36,38,228);
    const FColor Ice(181,210,228,62), Ruby(153,9,24,52), Hot(255,29,19,19);
    const FColor Pixel(149,224,251,19), Gold(244,161,53,19), Screen(11,24,33,51);

    template<class Seat>
    static void SupraToyotaBadge(FMesh& M, Seat Surface, double Facing, double Width, double Height)
    {
        const auto Oval=[&](double HalfW,double HalfH,double Rise,double Inset,
                             double Profile,FColor Colour)
        {
            M.Patch(2,48,[&](int J,int K){
                const double A=Facing*2.*UE_DOUBLE_PI*K/48.;
                const double W=HalfW-J*Inset, H=HalfH-J*Profile;
                return Surface(W*FMath::Cos(A),Rise+H*FMath::Sin(A))+
                    Facing*X*(Colour==Black?.16:.29);
            },Colour,true);
        };
        const double HalfW=Width*.5,HalfH=Height*.5;
        Oval(HalfW,HalfH,0.,HalfW,HalfH,Black);
        Oval(HalfW,HalfH,0.,.49,.46,Bright);
        Oval(.83*HalfW,.39*HalfH,.36*HalfH,.41,.40,Bright);
        Oval(.22*HalfW,.83*HalfH,0.,.39,.41,Bright);
    }

    template<class Seat>
    static void SupraRearLettering(FMesh& M, Seat Surface)
    {
        const auto Stroke=[&](double W,double H,double Depth,double Radius,FColor Colour,
                              std::initializer_list<FVector2D> Points)
        {
            auto P=Points.begin();
            for(auto Next=P+1;Next!=Points.end();++P,++Next)
                M.Rod(Surface(W+P->X,H+P->Y)-Depth*X,
                      Surface(W+Next->X,H+Next->Y)-Depth*X,Radius,Colour,6);
        };
        // The factory wordmark is one italic script, with a long leading S
        // and connected lowercase letters. Trace the centres of the strokes.
        for(bool Edge:{true,false})
        {
            const auto Script=[&](std::initializer_list<FVector2D> Points)
            {
                Stroke(0.,-5.4,Edge?.30:.53,Edge?.39:.24,Edge?Black:Bright,Points);
            };
            Script({{-5.7,1.42},{-7.6,1.78},{-9.3,1.82},{-9.2,1.47},{-7.1,.82},
                    {-5.7,.12},{-5.6,-.40},{-6.6,-.73},{-8.9,-.76},{-11.35,-.58}});
            Script({{-4.5,.60},{-5.0,-.20},{-4.77,-.53},{-4.14,-.65},{-3.37,-.41},
                    {-2.49,.62},{-2.75,-.23},{-2.53,-.60},{-1.95,-.64},{-.98,.03}});
            Script({{-.37,.67},{-.92,-.22},{-1.02,-1.24},{-.72,-2.0}});
            Script({{-.86,-.26},{.44,.54},{1.54,.72},{2.25,.59},{2.0,.17},
                    {1.13,-.36},{.24,-.61},{-.53,-.46},{-.86,-.26}});
            Script({{2.51,-.57},{2.99,.14},{3.77,.72},{3.25,.04},{4.21,.52},
                    {5.03,.60},{5.49,.83}});
            Script({{7.51,.68},{6.85,.80},{5.84,.36},{5.12,-.22},{5.20,-.49},
                    {6.07,-.57},{7.32,-.21},{8.02,.45},{7.51,.68}});
            Script({{8.16,.63},{7.94,.05},{7.87,-.43},{8.75,-.62},{10.0,-.59},{11.36,-.48}});
        }

        constexpr double W=42.,H=-25.;
        const auto Field=[&](double Left,double Right,double Height,double Lean,double Depth,FColor Colour)
        {
            M.Patch(2,2,[&](int J,int K){
                return Surface(W+(K?Right:Left)+Lean*(J-.5),H+(J-.5)*Height)-Depth*X;
            },Colour,true);
        };
        Field(-3.6,3.6,3.8,1.28,.24,Steel);
        Field(-3.36,0.,3.34,1.14,.39,Black);
        Field(0.,3.36,3.34,1.14,.39,FColor(186,18,21,118));
        Stroke(W,H,.57,.18,Bright,{{-.54,.92},{-2.17,.92},{-2.63,-.83},
            {-1.18,-.83},{-.96,-.04},{-1.79,-.04}});
        Stroke(W,H,.57,.18,Bright,{{.24,-.91},{.75,.92},{2.47,.92},
            {2.35,.14},{.58,.14},{1.97,-.91}});
    }

    #include "RoadSectionLines.h"
    struct FShape
    {
        double Axle, Nose, Tail, Width, Height, FrontR, RearR;
        double Cowl, Hatch, Brow, Crown, Eave;
        BodyBuck::FRun Sections;
    };
    // Nose and Tail locate the section planes, not the extremities:
    // include the projecting nose, valance, registration and roof scallops
    // when matching overall length and height to the simulation in cm.
    constexpr FShape Carspec[] = {
        {123.5,202.98,234.25,93.25,130.15,33.055,33.755, 52.,164.,-10.,70.,58.,BodyBuck::Supra},
        {127.5,213.29,227.52,92.25,131.61,34.330,33.755, 52.,191.,-4.,71.,58.,BodyBuck::Zed},
        {135.95,236.46,253.61,95.8,139.71,34.330,35.130, 67.,183.,-4.,86.,61.,BodyBuck::Fastback}
    };
    double Sat(double T) { return FMath::Clamp(T,0.,1.); }
    double Ease(double T) { T=Sat(T); return T*T*(3.-2.*T); }
    double Sq(double T) { return T*T; }
    double Bell(double T) { return FMath::Exp(-Sq(T)); }

    #include "RoadGlassSeat.h"
    #include "RoadBodyFinish.h"

    // A single die radius around a curved body. Work in the same (station,
    // lateral fraction, height fraction) coordinates on both sides of each
    // seam; do not weld nearby triangles across real bonnet/door shut lines.
    // X is in cm, Y and Z are fractions of the locally curved section.
    struct FPress { double Front,Rear,Crown,Shoulder,Roll; };
    static void RollEdge(double End,FPress Die,double LowerReturn,double& Q,double& U,double& V)
    {
        const double Rx=Q>0.?Die.Front:Die.Rear;
        const double Ry=FMath::Lerp(Die.Roll,Die.Shoulder,Ease((V-.58)/.35));
        const double Rz=V>.5?Die.Crown:LowerReturn;
        const double Fx=Sat(1.-(End-FMath::Abs(Q))/Rx);
        const double Fy=Sat(1.-(1.-FMath::Abs(U))/Ry);
        // Fade both axes of the lower hem. Previously a near-zero
        // vertical radius still pulled the sill 4-6 cm inward on the
        // first column after every wheel, pinching its last triangle.
        const double Fz=Rz>1.e-6?Sat(1.-FMath::Min(1.-V,V)/Rz)*Ease(Rz/.071):0.;
        const double Length2=Fx*Fx+Fy*Fy+Fz*Fz;
        if(Length2<=1.) return;
        const double Cut=1.-1./FMath::Sqrt(Length2);
        Q-=FMath::Sign(Q)*Rx*Fx*Cut;
        U-=FMath::Sign(U)*Ry*Fy*Cut;
        V+=(V>.5?-1.:1.)*Rz*Fz*Cut;
    }
    static void DressCorner(const FShape& D,int Family,double& Q,double& U,double& V)
    {
        constexpr FPress Press[]={
            {13.4,16.1,.126,.100,.176}, // A90
            {14.3,12.2,.113,.096,.142}, // RZ34
            { 7.7, 7.8,.076,.063,.098}, // S650
            { 7.8, 8.1,.067,.061,.106}, // G87
            {21.5,18.5,.161,.105,.222}, // 982
            {10.1,11.5,.087,.068,.131}, // FL5
            {12.4,10.6,.098,.081,.153}  // ZN8
        };
        // Do not shrink the tyre arch or rocker at the base of the opening.
        const double Lower=.075*Ease((FMath::Abs(Q)-D.Axle-41.)/18.);
        RollEdge(Q>0.?D.Nose:D.Tail,Press[Family],Lower,Q,U,V);
    }

    static double DrawLimit(double Draw,double Limit)
    {
        // Ease into the depth constraint. A hard min creates a diagonal
        // ridge on a bumper where the requested return crosses its limit.
        const double W=5.6;
        return FMath::Min(Draw,Limit)-Sq(FMath::Max(0.,W-FMath::Abs(Draw-Limit)))/(4.*W);
    }

    // Sample a recess surround and a plain sheet with the same infinitesimal
    // forming tangents. Chords between neighbouring vertices are unreliable
    // where a 64-sided hole meets a rectangular patch of different density.
    enum class EPressFace { Deck, Side, End };

    template<typename Surface>
    static void FormVertex(FMesh& M,double Nose,double Tail,Surface Skin,EPressFace Face,
                           const FVector& P,FColor Colour)
    {
        const double Q=P.X,U=P.Y,V=P.Z;
        FVector Along=FVector::ZeroVector,Across=Along,Height=Along,N=Along;
        if(Face!=EPressFace::End)
            Along=Skin(FMath::Min(Q+.091,Nose),U,V)-
                  Skin(FMath::Max(Q-.091,-Tail),U,V);
        if(Face!=EPressFace::Side)
            Across=Skin(Q,FMath::Min(1.,U+.001),V)-Skin(Q,FMath::Max(-1.,U-.001),V);
        if(Face!=EPressFace::Deck)
            Height=Skin(Q,U,FMath::Min(1.,V+.0013))-Skin(Q,U,FMath::Max(0.,V-.0013));
        if(Face==EPressFace::Deck) N=FVector::CrossProduct(Along,Across);
        if(Face==EPressFace::Side) N=FVector::CrossProduct(Height,Along)*FMath::Sign(U);
        if(Face==EPressFace::End) N=FVector::CrossProduct(Across,Height)*FMath::Sign(Q);
        M.Vertex(Skin(Q,U,V),N.GetSafeNormal(),Colour);
    }

    // Cut horizontal rows of the press at the actual wheel opening. The
    // previous 22-row strip stretched every column from arch to belt; near
    // the vertical ends the triangles folded across the shoulder crease.
    // Finish the shorter column at the lip and fan only the last cut cell.
    // The ring and the liner still attach to the same unaltered samples.
    template<typename Coach,typename F>
    static void PressArch(Coach& Car,int Count,F Rim)
    {
        constexpr int Bands=21;
        int Previous=0,PreviousEnd=0;
        auto& M=Car.M;
        for(int K=0;K<Count;++K)
        {
            const FVector P=Rim(K);
            const int Start=M.P.Num();
            int End=0;
            for(int J=0;J<=Bands;++J) {
                const double Level=1.-J/double(Bands);
                const bool Last=Level<=P.Z+1.e-6;
                FormVertex(M,Car.D.Nose,Car.D.Tail,[&](double Q,double U,double V) {
                    return Car.Skin(Q,U,V);
                },EPressFace::Side,FVector(P.X,P.Y,Last?P.Z:Level),Car.Paint);
                End=J;
                if(Last) break;
            }
            if(K>0) for(int J=0;J<FMath::Max(PreviousEnd,End);++J)
            {
                const int A=Previous+FMath::Min(J,PreviousEnd),B=Start+FMath::Min(J,End);
                const bool Left=J<PreviousEnd;
                if(Left) M.Tri(A,B,A+1);
                if(J<End) M.Tri(A+(Left?1:0),B,B+1);
            }
            Previous=Start;
            PreviousEnd=End;
        }
    }

    template<typename Surface,typename F>
    static void FormPanel(FMesh& M,double Nose,double Tail,Surface Skin,EPressFace Face,
                          int Rows,int Cols,F Coord,FColor Colour,bool Loop=false)
    {
        const int Start=M.P.Num();
        for(int J=0;J<Rows;++J) for(int K=0;K<Cols;++K)
            FormVertex(M,Nose,Tail,Skin,Face,Coord(J,K),Colour);
        for(int J=1;J<Rows;++J) for(int K=0;K<Cols-(Loop?0:1);++K){
            const int A=Start+J*Cols+K,B=Start+J*Cols+(K+1)%Cols;
            // The surrounding rectangular tile and a slanted lamp rim
            // can be strongly sheared. A fixed diagonal then spans both
            // sides of a rolled return and produces a shading crease.
            if((Loop||Face==EPressFace::End)&&
                (M.P[A-Cols]-M.P[B]).SizeSquared()<(M.P[A]-M.P[B-Cols]).SizeSquared()) {
                M.Tri(A-Cols,B-Cols,B); M.Tri(A-Cols,B,A);
            } else {
                M.Tri(A-Cols,B-Cols,A); M.Tri(A,B-Cols,B);
            }
        }
    }

    template<typename Coach,typename F>
    static void PressPanel(Coach& Car,EPressFace Face,int Rows,int Cols,F Coord,FColor Colour,bool Loop=false)
    {
        FormPanel(Car.M,Car.D.Nose,Car.D.Tail,[&](double Q,double U,double V){
            return Car.Skin(Q,U,V);
        },Face,Rows,Cols,Coord,Colour,Loop);
    }

    // Window ring stations picked in side elevation relative to the two
    // hubs. X runs forward in cm. Holding the post in vehicle coordinates
    // is important: a constant UV on a tapering roof leans it the wrong way.
    struct FSideForm
    {
        double Foot,Header,Post,Lean,Width,RearFoot,RearTip,RearTop,Bottom,Top;
    };
    constexpr FSideForm Windows[]={
        {26.,-13.,-69.,-5.8,3.9, -83.,-104.,-77.,.054,.803},
        {37., -9.,-67.,-3.5,12.5,-82.,-106.,-94.,.079,.852},
        {44., -9.,-66.,-7.0,4.6, -93.,-121.,-94.,.043,.870},
        {60.,  7.,-60.,-6.0,4.0,-116.,-126.,-98.,.037,.880},
        {56.,  9.,-47.,-5.8,3.7, -74., -94.,-70.,.039,.872}
    };

    template<class Patch>
    static void SideLight(FMesh& M,FMesh& Glass,int Id,double Sign,FColor Paint,Patch Pane)
    {
        const auto& W=Windows[Id];
        const FColor Header=Id==1?Black:Paint;
        const FColor Return=Id==1?Paint:Header;
        const auto Row=[&](double H){return FMath::Lerp(W.Bottom,W.Top,H);};
        const auto At=[&](double H,double T,double Reveal) {
            return Pane(Row(H),T)-Reveal*Sign*Y;
        };
        // Each row crosses the quarter pane, its break, and the front
        // window. The outer trailing point sits above the waist, not on it.
        const auto Edge=[&](double H,int Index) {
            const double V=Row(H);
            const double A=Pane(V,0.).X,B=Pane(V,1.).X;
            const auto U=[&](double Q){return Sat((Q-A)/(B-A));};
            const double Corner=Id==3?.35:Id==1?.62:Id==2?.5:.461;
            const double T=H<Corner?H/Corner:(1.-H)/(1.-Corner);
            const double Tail=FMath::Lerp(H<Corner?W.RearFoot:W.RearTop,W.RearTip,
                1.-FMath::Pow(1.-T,Id==3?1.7:Id==4?1.97:1.43));
            const double Post=W.Post+W.Lean*H;
            // A90 front side glazing reaches farther into the painted pillar.
            // Keep the separate mirror mount on the existing door station.
            const double Advance=Id==0?FMath::Lerp(14.,9.,H):0.;
            const double Front=FMath::Lerp(W.Foot,W.Header,H)+3.78*H*(1.-H)+Advance;
            switch(Index) {
                case 0: return 0.;
                case 1: return U(FMath::Max(A+3.9,Tail));
                case 2: return U(Post-W.Width*.5);
                case 3: return U(Post+W.Width*.5);
                case 4: return U(FMath::Min(B-4.5,Front));
                default:return 1.;
            }
        };
        constexpr int N=24;
        const auto Across=[&](double H,int Part,int K,int Count) {
            const double U=double(Sign>0.?Count-1-K:K)/(Count-1);
            return FMath::Lerp(Edge(H,Part),Edge(H,Part+1),U);
        };
        const double Depth=Id==3?1.23:.94;
        for(int Part=0;Part<5;++Part) {
            const bool bGlass=(Part==1||Part==3);
            const int Cols=Part==0?18:Part==1?14:Part==2?4:Part==3?30:9;
            FMesh& Target=bGlass?Glass:M;
            Target.Patch(N+1,Cols,[&](int J,int K) {
                const double H=double(J)/N;
                return At(H,Across(H,Part,K,Cols),bGlass?Depth:0.);
            },bGlass?Ice:(Part==2 || (Id==0 && Part==4))?Black:Part==0?Return:Header);
            for(int Top:{0,1}) {
                // Painted reveal over the door, sill and short return to the
                // recessed glass. The gasket has real depth on both sides.
                M.Patch(5,Cols,[&](int J,int K){
                    const double T=Across(Top,Part,K,Cols);
                    const double V=Top?FMath::Lerp(W.Top,1.,J*.25):W.Bottom*J*.25;
                    return Pane(V,T);
                },Top?Header:Paint);
                if(!bGlass) continue;
                M.Patch(4,Cols,[&](int J,int K){
                    const double T=Across(Top,Part,K,Cols);
                    const double Inset[]={0.,.12,.81,1.},Lip[]={0.,.36,.45,0.};
                    return At(Top,T,Depth*Inset[J])+Z*((Top?-1.:1.)*Lip[J]);
                },Black);
                M.Patch(2,Cols,[&](int J,int K){
                    const double T=Across(Top,Part,K,Cols);
                    const double A=Top?(Id==1?.062:.023):.026;
                    return Pane(Row(Top)+(Top?1.:-1.)*A*J,T)+Sign*(Id==1&&Top?.234:.118)*Y;
                },Id==1&&Top?FColor(181,188,194,124):Black);
            }
        }
        if(Id==1) {
            // The bright roof blade on the Z continues beyond the small
            // quarter glass, down to the black hatch surround.
            M.Patch(4,37,[&](int J,int K){
                const double T=K/36.,U=FMath::Lerp(Edge(1.,1),.015,T);
                const double H=FMath::Lerp(W.Top,.054,T)+J*.021*(1.-.55*T);
                return Pane(H,U)+Y*Sign*(.24+.137*FMath::Sin(UE_DOUBLE_PI*J/3.));
            },FColor(181,188,194,124));
        }
        for(int Part:{1,2,3,4}) {
            M.Patch(N+1,4,[&](int J,int K){
                const double H=double(J)/N,T=Edge(H,Part);
                return At(H,T,Depth*K/3.);
            },Black);
            M.Patch(N+1,2,[&](int J,int K){
                const double H=double(J)/N,T=Edge(H,Part);
                return At(H,T+(Part%2?1.:-1.)*.0065*K,.035);
            },Black);
        }
    }

    // The foot is bonded to the underside of the actual windscreen on
    // each car. A mount referenced to nominal roof height poked through the
    // curved header of the double-bubble coupe.
    static void CabinMirror(FMesh& M,FVector Bond,int Family)
    {
        const bool Rhd=Family>=7;
        const bool LowRoof=Family==0||Family==4||Family==5;
        const FVector C=Bond-X*(LowRoof?6.2:5.)-Z*(LowRoof?6.4:7.7);
        const FVector Pad=Bond-X*.93-Z*1.32;
        M.Oval(Pad,{1.61,3.23,1.04},Black,16);
        M.Rod(Pad,C+Z*1.3,.82,Black,9);
        const auto Case=[&](int K,double R,double Depth){
            const double T=-2.*UE_DOUBLE_PI*K/32.;
            const double U=FMesh::Round(FMath::Cos(T),.388),V=FMesh::Round(FMath::Sin(T),.388);
            return C+FVector(Depth+(Rhd?1.66:-1.66)*R*U+.18*R*V,11.74*R*U,(LowRoof?3.19:3.27)*R*V);
        };
        M.Patch(6,32,[&](int J,int K){
            const double R[]={.06,.79,.987,1.,.961,.897};
            const double D[]={1.9,1.42,.68,-1.,-1.49,-1.43};
            return Case(K,R[J],D[J]);
        },Black,true);
        // Fan the reflective insert to its own centre. A through-bolt
        // used as a cap left a dark pinhole visible from the passenger seat.
        const FColor Silver(91,109,118,105);
        const int32 First=M.P.Num();
        M.Patch(5,32,[&](int J,int K){
            const double R=.897*(1.-J/5.);
            return Case(K,R,-1.62+.19*Sq(R/.897));
        },Silver,true);
        const int32 Pole=M.P.Num();
        M.Vertex(C-X*1.62,(-X+Y*(Rhd?.141:-.141)+Z*.056).GetSafeNormal(),Silver);
        for(int K=0;K<32;++K) M.Tri(Pole,First+128+K,First+128+(K+1)%32);
        M.Rod(C+X*1.41,C+X*1.96,1.14,Black,16);
        M.Rod(C-X*.17-Z*3.12,C-X*.62-Z*3.61,.57,Hide,16);
    }

    template<class Coach>
    static void SillLip(Coach& Car,int Family,double S)
    {
        // Extrude the lower return from the actual rocker. It has a
        // rolled corner and an inward flange, not a constant-height plank.
        const auto& D=Car.D;
        const double Back=-D.Axle+D.RearR+4.28,Front=D.Axle-D.FrontR-4.3;
        const auto Ledge=[&](double T,double H,double Bulge) {
            const double Q=FMath::Lerp(Back,Front,T);
            const double Edge=Ease(T/.087)*Ease((1.-T)/.103);
            const double Lift=Family==0?.12*Bell((T-.19)/.21):Family==1?.094*Bell((T-.32)/.26):
                Family==2?.041*(1.-T):Family==3?.079*Sq(1.-T):.104*Bell(T/.31);
            return Car.Skin(Q,S,H*(.098+Lift))+S*Y*(.08+Edge*Bulge);
        };
        if (Family==0)
        {
            // Split the visible rolled lip at the paint-to-black boundary.
            Car.M.Patch(3,49,[&](int J,int K){
                const double H[]={1.,.76,.60},Out[]={-.07,.58,1.11};
                return Ledge(K/48.,H[J],Out[J]);
            },Car.Paint);
            Car.M.Patch(5,49,[&](int J,int K){
                const double H[]={.60,.38,.21,.095,0.},Out[]={1.11,1.84,2.65,2.88,2.72};
                return Ledge(K/48.,H[J],Out[J]);
            },Carbon);
        }
        else
        {
            Car.M.Patch(6,49,[&](int J,int K){
                const double H[]={1.,.76,.38,.21,.095,0.};
                const double Out[]={-.07,.58,1.84,2.65,2.88,2.72};
                return Ledge(K/48.,H[J],Out[J]);
            },Family==2?Hide:Car.Paint);
        }
        Car.M.Patch(5,49,[&](int J,int K){
            const double Out[]={2.72,3.41,3.37,1.6,-3.6};
            const double Down[]={0.,.39,1.02,1.79,1.83};
            return Ledge(K/48.,0.,Out[J])-Z*Down[J];
        },Family==4?Car.Paint:Carbon);
    }

    template<class Coach>
    static void Apron(Coach& Car,double OriginZ)
    {
        // A rectangular floor used to emerge behind each lower valance at
        // three-quarter angles. Fold the bottom of the skin back into the
        // floor *inboard* of the bumper, clear of the entire wheel envelope.
        const FShape& D=Car.D;
        for(double End:{-1.,1.}) {
            const double A=End>0.?D.Nose:-D.Tail;
            const double B=End*(D.Axle+4.5+(End>0.?D.FrontR:D.RearR));
            Car.M.Patch(17,49,[&](int J,int K){
                const double T=J/16.,U=End*(K/24.-1.);
                const FVector P=Car.Skin(FMath::Lerp(A,B,T),U,0.);
                return P-Z*(OriginZ*Sq(T)*(1.-Sq(U)));
            },Carbon);
        }
    }

    struct FTailTool { double Height,Depth,Width,HalfHeight,Taper,Fillet; };
    static constexpr FTailTool TailTools[]={
        {57.9,13.8,27.1, 9.3, -.022,7.3}, // A90: below the deck ducktail
        {44.6,11.7,22.4, 9.2,  .12,4.4}, // RZ34: trapezoid in lower black insert
        {46.9,14.3,37.2, 9.7, -.095,5.1}, // S650: lower painted load shelf
        {72.0,13.8,37.5, 9.6,  .141,5.1}, // G87: high trunk lid between lights
        {47.6,11.6,21.2,10.3, -.097,4.9}, // 982: narrow central recess
        {59.0,10.4,30.2,10.6,  .123,6.1}, // FL5: hatch pressing below full-width upper blade
        {49.6,11.8,26.8,10.2,  .122,5.5}  // ZN8: licence pocket formed into bumper skin
    };

    // Stake the plate fixture to a real, flat mounting surface in the
    // press. Moving only the black bracket left its upper edge buried
    // in the protruding sheet, with the lower edge hanging free.
    static FVector LicenseReturn(FVector P,const FShape& D,int Family,double TailTravel)
    {
        const auto& Die=TailTools[Family];
        if(TailTravel<.7 || FMath::Abs(P.Z-Die.Height)>Die.HalfHeight+Die.Fillet) return P;
        const double H=(P.Z-Die.Height)/Die.HalfHeight;
        const double W=Die.Width*(1.+Die.Taper*H);
        const double A=FMath::Max(0.,FMath::Abs(P.Y)-W+3.2);
        const double B=FMath::Max(0.,FMath::Abs(P.Z-Die.Height)-Die.HalfHeight+3.2);
        const double Blend=Ease((FMath::Sqrt(A*A+B*B)-3.2)/Die.Fillet);
        P.X=FMath::Lerp(P.X,-D.Tail+Die.Depth,(1.-Blend)*Ease((TailTravel-.7)/.3));
        return P;
    }

    static FVector PlateSeat(FMesh& M,const FShape& D,int Family)
    {
        const auto& Die=TailTools[Family];
        const double X0=-D.Tail+Die.Depth,Z0=Die.Height;
        // Rounded bezel and rolled edge over a contrasting rubber isolator.
        M.Loft({{X0-1.2,16.83,Z0-7.45,Z0+7.45},{X0-.92,17.38,Z0-7.74,Z0+7.74},
            {X0+.92,17.53,Z0-7.92,Z0+7.92}},Black,.184,32);
        M.Loft({{X0-1.43,16.13,Z0-6.9,Z0+6.9},{X0-1.19,16.33,Z0-7.1,Z0+7.1},
            {X0-.95,16.36,Z0-7.16,Z0+7.16}},FColor(204,211,214,171),.208,32);
        for(double S:{-1.,1.}) {
            const FVector Fix(X0-1.47,12.06*S,Z0+5.05);
            M.Rod(Fix+X*.06,Fix-X*.17,.58,Steel,9);
            M.Rod(Fix-X*.16,Fix-X*.22,.32,Black,6);
        }
        return {X0-1.62,0.,Z0};
    }

    #include "RoadProductionDetail.h"
    #include "RoadConsoleArt.h"

    // The overhang on these three cars is sculpted in front elevation.
    // Use physical cuts on the same formed sheet as the wing and hood.
    // Y is a half-width and Z a height from the road (cm); the last few
    // cm of the sheet wrap into the side. X is measured from mid-wheelbase.
    struct FCoupePress
    {
        int Id;
        const double Bay=Id==2?96.:90.;
        static constexpr double Bottom=15.5, Pitch=.75;
        const int Steps=Id==2?128:120;
        double Ridge() const { return Id==2?78.:Id==1?77.:74.; }

        // Horizontal depth sections, sampled at each of the transverse
        // rails. Interpolate the ordinates, not a displacement fitted to
        // every mark. Mirror the first slope at the centreline.
        struct FRail { double X, Sill, Throat, Ridge, Blade, Shoulder, Crown, Top; };
        template<int N>
        static double Press(const FRail (&Data)[N],const double (&Hts)[7],double W,double H)
        {
            const BodyBuck::TStation<FRail> Rail(Data,N,W);
            struct FDepth {double X,D;};
            const FDepth Sheet[]={
                {Hts[0],Rail.Read(&FRail::Sill)},{Hts[1],Rail.Read(&FRail::Throat)},
                {Hts[2],Rail.Read(&FRail::Ridge)},{Hts[3],Rail.Read(&FRail::Blade)},
                {Hts[4],Rail.Read(&FRail::Shoulder)},{Hts[5],Rail.Read(&FRail::Crown)},
                {Hts[6],Rail.Read(&FRail::Top)}
            };
            return BodyBuck::TStation<FDepth>(Sheet,7,H).Read(&FDepth::D);
        }
        double Draw(double W,double H) const
        {
            if(Id==1){
                // RZ34: the grille leans outwards over the lower inlet;
                // the wing turns back by almost half a metre at the lamp.
                static constexpr FRail Zed[]={
                    //  y   15.5    20     27    52     57    66     77
                    {-30.,211.1,214.2,207.9,214.1,214.7,206.2,181.9},
                    {0., 213.9,216.8,210.4,216.4,217.6,208.4,184.7},
                    {30.,211.1,214.2,207.9,214.1,214.7,206.2,181.9},
                    {49.,207.2,210.2,203.7,209.9,210.6,203.2,178.3},
                    {51.,207.1,210.1,203.2,209.3,209.8,201.1,177.7},
                    {55.,205.2,207.6,201.5,206.1,204.4,196.3,176.8},
                    {62.,200.2,202.5,197.1,198.2,194.8,188.3,174.1},
                    {71.,193.1,195.2,191.2,190.5,186.9,178.2,164.1},
                    {78.,186.1,187.3,185.7,184.6,181.6,172.5,156.4},
                    {82.,181.6,181.9,182.0,182.4,179.0,167.1,152.4},
                    {86.,176.4,176.3,176.9,175.9,170.6,160.7,148.1},
                    {90.,169.9,169.8,169.6,167.6,164.6,156.1,145.4}
                };
                static constexpr double Heights[]={Bottom,20.,27.,52.,57.,66.,77.};
                const double Base=Press(Zed,Heights,W,H);
                // The two main press lines issue from the grille corner
                // and the exposed lower edge of the US parking lamp.
                const double Eye=55.94-3.63*Bell((W-67.)/9.);
                const double Return=Ease((W-49.)/4.)*Ease((84.-W)/9.);
                const double Rise=Bell((H-Eye)/3.5)*Return;
                const double Corner=Bell((W-81.1-.04*(H-39.))/3.6)
                    *Ease((H-17.)/5.)*Ease((56.-H)/6.);
                const double Shoulder=Bell((W-53.)/3.1)*Bell((H-39.)/13.);
                const double Sidewall=Base+.54*Rise+.72*Corner-.48*Shoulder;
                // The C-section at the vertical ends of the cut is a
                // ruled surface; otherwise the chord of the rising side
                // wall would slice the entire painted edge diagonally.
                const double Rule=210.32-.002604*Sq(W)+.225*(H-27.);
                const double ReturnWall=Ease((H-21.)/6.)*Ease((59.-H)/3.)*Ease((54.-W)/3.6);
                return FMath::Lerp(Sidewall,Rule,ReturnWall);
            }
            if(Id==2){
                // MY24 GT. The leading edge of the hood stands over the
                // centre of the grille, not the plane of the lamps: the
                // two meet at the angled return beyond the air boxes.
                static constexpr FRail GT[]={
                    //  y   15.5    24    38     51     61     70     78
                    {-35.,226.1,228.4,225.4,224.7,225.6,225.4,213.9},
                    {0.,  229.1,232.1,228.2,227.5,228.4,228.9,218.6},
                    {35., 226.1,228.4,225.4,224.7,225.6,225.4,213.9},
                    {45., 224.9,226.7,223.1,222.7,224.2,224.2,211.4},
                    {50., 222.7,225.1,221.6,220.8,222.7,222.5,208.6},
                    {54., 220.1,223.1,217.3,219.7,216.8,214.3,206.5},
                    {59., 215.8,216.8,212.2,218.1,211.6,212.5,204.2},
                    {62., 212.4,212.9,210.4,215.4,208.3,210.4,202.9},
                    {69., 207.1,205.3,205.9,207.6,203.0,203.4,195.9},
                    {76., 201.6,199.7,202.1,203.3,196.8,195.0,186.7},
                    {80., 198.8,196.6,198.8,200.4,192.9,189.5,180.3},
                    {85., 193.2,192.4,193.9,196.2,186.3,181.8,171.9},
                    {87., 190.1,189.7,190.9,193.1,182.7,178.2,167.8},
                    {90., 185.8,185.4,185.7,187.2,177.1,172.1,165.8},
                    {96., 179.3,180.3,181.6,181.5,174.8,164.7,159.1}
                };
                static constexpr double Heights[]={Bottom,24.,38.,51.,61.,70.,78.};
                const double Base=Press(GT,Heights,W,H);
                const double Knife=53.01+2.11*Ease((W-61.)/21.);
                const double Lip=Ease((W-56.)/5.)*Ease((90.-W)/8.);
                const double Shelf=(.77*Bell((H-Knife)/2.42)-1.04*Bell((H-Knife+3.4)/3.92))*Lip;
                const double Flute=Bell((W-56.37+.64*(H-30.))/3.3)*Bell((H-30.)/6.4);
                const double Sweep=Sq(Ease((65.-W)/20.))*Sq(Sat((H-70.)/8.));
                const double Fold=7.30*Sweep*(1.-Sq(Sat((H-70.)/8.)));
                return Base+Shelf-1.14*Flute+Fold;
            }
            // A90: two deep chamfers either side of a forward central
            // beak. Note the extra 20 cm of wrap at the lamp corners.
            static constexpr FRail Supra[]={
                //   y,   15.5,  25,  44,   54,   61,   69,   74
                {-21., 216.2,217.6,218.0,214.4,210.2,201.2,191.0},
                {  0., 216.8,217.8,218.1,217.5,214.3,204.5,194.4},
                { 21., 216.2,217.6,218.0,214.4,210.2,201.2,191.0},
                { 37., 206.9,206.5,212.6,206.8,201.4,195.1,184.6},
                { 55., 196.5,195.3,204.1,196.2,192.3,184.9,175.5},
                { 67., 187.4,187.7,196.1,187.4,182.3,175.8,164.6},
                { 77., 178.3,178.9,180.4,177.3,172.5,166.7,157.5},
                { 84., 170.2,171.8,170.9,168.2,164.0,158.5,152.4},
                { 90., 164.7,165.2,163.5,161.0,157.8,154.1,149.3}
            };
            static constexpr double Heights[]={Bottom,25.,44.,54.,61.,69.,74.};
            const double Base=Press(Supra,Heights,W,H);
            // Return under the pointed blade, press over the outboard
            // ducts, and the hollow between the side cut and fender.
            const double Fold=Ease((W-19.)/10.)*Ease((74.-W)/12.);
            const double Scallop=Bell((H-50.7-.091*(W-43.))/4.5)*Fold;
            const double Lip=Bell((H-45.8-.067*(W-43.))/2.7)*Fold;
            const double Bridge=Bell((W-24.-.254*(43.-H))/6.6)*Ease((52.-H)/10.);
            const double Hollow=Bell((W-74.+.135*(50.-H))/8.1)*Bell((H-46.)/9.8);
            // On oblique views the side opening turns almost up to the
            // plane of the wheel. Form it into a diagonal return, with
            // the sweep of the lower wing carried around the duct.
            const double Rail=Ease((W-38.)/20.)*Ease((87.-W)/14.);
            const double Outer=Ease((W-62.)/11.)*Ease((85.-W)/10.);
            const double Blade=Rail*1.81*Ease((55.-H)/8.)*Ease((H-30.)/14.);
            const double Wing=7.54*Outer*Ease((46.-H)/16.);
            const double Surface=Base-1.08*Scallop+.53*Lip
                -.97*Bridge-.88*Hollow+Blade+Wing;
            const double Slit=172.74-.79*(H-50.)-.106*(W-80.);
            const double T=W-79.19-.245*(H-50.)-.019*Sq(H-50.);
            const double Span=Ease((10.47+T)/7.5)*Ease((7.3-T)/5.1);
            const double Depth=Ease((H-32.)/10.)*Ease((59.04+.39*(W-80.)-H)/5.44);
            // Keep the painted bumper face continuous outside the cut.
            // The throat behind it is formed separately in Well().
            const double Relief=Slit-Surface;
            const double PressedReturn=Relief/FMath::Sqrt(1.+Sq(Relief/1.1));
            return Surface+PressedReturn*Span*Depth;
        }

        FVector Form(double Sy,double H) const
        {
            const double W=FMath::Abs(Sy);
            const double Tuck=Id==2?2.36+1.42*Ease((H-53.)/25.)+2.74*Ease((27.-H)/12.):
                Id==1?1.21+2.33*Ease((H-62.)/15.):
                1.36+1.88*Ease((H-52.)/22.)+1.94*Ease((27.-H)/12.);
            const double Turn=Sq(Sat(1.-.445*(Bay-W)/Tuck));
            return {Draw(W,H),Sy-FMath::Sign(Sy)*Turn*Tuck,H};
        }

        // One new surface all the way to the near-vertical return of the
        // arch. Its start is behind the lamp only at shoulder height, never
        // in the tyre tub. Preserve the old end of the bonnet at the cowl.
        template<class Sheet>
        FVector Join(const FShape& D,double Q,double U,double V,Sheet Stock) const
        {
            const double Start=D.Axle+(Id==2?39.23-(34.96-1.86*Ease((.86-FMath::Abs(U))/.5))*Ease((V-.45)/.55):
                Id==1?39.16-23.75*Ease((V-.52)/.48)-12.62*Ease((V-.836)/.164):38.-19.5*Ease((V-.455)/.545));
            if(Q<=Start) return Stock(Q,U,V);
            const FVector A=Stock(Start,U,V),B=Form(U*Bay,FMath::Lerp(Bottom,Ridge(),V));
            const FVector Tangent=(A-Stock(Start-.23,U,V))/.23;
            const double Run=B.X-A.X,T=Sat((Q-Start)/(D.Nose-Start));
            // Preserve the tangent plane across the return. Prescribing
            // a common bonnet slope across this whole section leaves a
            // false panel line over the lamp and a pinch in the shoulder.
            const FVector N=Normal(U*Bay,B.Z);
            const double Side=Ease((FMath::Abs(U)-.8)/.2);
            const FVector Rim=Normal(Bay,B.Z);
            const double CornerSlope=-(Id==1?.52:.38)*Ease((V-.83)/.17);
            const double Bend=-(Rim.X+Rim.Z*CornerSlope)/FMath::Max(.3,Rim.Y);
            const double Dy=U*FMath::Lerp(-.023,Bend,Side);
            const double Crown=-(N.X+N.Y*Dy)/FMath::Max(.061,N.Z);
            const double Dz=FMath::Lerp(CornerSlope,FMath::Clamp(Crown,-1.2,-.14),Ease((V-.986)/.014));
            // The GT extractor sits on a short central rise between
            // sloping shoulders. A90 carries its spine further forward.
            // Fair the profile across the bonnet, not the vertical lamp or
            // the cowl. The easing also preserves both boundary tangents.
            const double Width=FMath::Abs(U);
            const double CrownDelta=Id==2 ?
                (1.72*Ease((.59-Width)/.27)*Ease((T-.16)/.26)*Ease((.84-T)/.31)
                -2.66*Ease((Width-.382)/.258)*Ease((1.-Width)/.225)) :
                Id==1?-.61*Sq(1.-Sq(Width)):.38*Sq(1.-Sq(Width));
            const double CrownBlend=Ease((V-(Id==0?.60:.78))/(Id==0?.40:.22));
            const double Relief=CrownDelta*16.*Sq(T*(1.-T))*CrownBlend;
            return {FMath::Lerp(A.X,B.X,T),
                    BodyBuck::Segment(A.Y,B.Y,Tangent.Y*Run,Dy*Run,T),
                    BodyBuck::Segment(A.Z,B.Z,Tangent.Z*Run,Dz*Run,T)+Relief};
        }

        struct FLand { double X,Lo,Hi; };
        enum EKind { Centre,Duct,Curtain,Light,PortCount };
        struct FCut
        {
            const FLand* Points;
            int32 Count;
            template<int32 N> constexpr FCut(const FLand (&In)[N]):Points(In),Count(N) {}
            constexpr FCut():Points(nullptr),Count(0){}
            double First() const {return Points[0].X;}
            double Last() const {return Points[Count-1].X;}
            bool Active(double W) const {return Count && W>=First() && W<=Last();}
            FVector2D Range(double W) const
            {
                const BodyBuck::TStation<FLand> S(Points,Count,W);
                return {S.Read(&FLand::Lo),S.Read(&FLand::Hi)};
            }
        };
        FCut Outline(int Port) const
        {
            if(Id==1){
                // Near and far corners, crown and change of curvature of
                // both returns solved jointly in profile and elevation.
                static constexpr FLand ZedLamp[]={
                    {54.75,61.66,61.66},{58.71,58.98,68.48},{62.1,57.76,72.21},
                    {66.,57.22,73.18},{70.,57.42,73.88},{75.,58.63,74.16},
                    {78.,59.89,74.06},{81.4,62.51,73.60},{83.5,66.79,73.02},
                    {85.5,72.29,72.29}
                };
                static constexpr FLand ZedMouth[]={
                    {0.,27.09,56.07},{26.,27.06,56.26},{46.5,27.02,56.42},
                    {48.75,27.04,56.36},{49.5,27.67,55.58},{50.25,41.53,41.53}
                };
                if(Port==Centre) return ZedMouth;
                if(Port==Light) return ZedLamp;
                return {};
            }
            if(Id==2){
                static constexpr FLand GTLower[]={
                    {0.,23.99,35.35},{34.,24.28,36.05},{43.1,24.43,36.55},
                    {44.25,24.47,36.38},{49.5,24.63,30.39},{54.,24.91,24.91}
                };
                static constexpr FLand GTSide[]={
                    {58.5,36.15,36.15},{61.5,32.29,37.22},{66.,26.69,39.38},
                    {72.,27.14,44.86},{75.66,27.46,47.25},{82.29,27.92,48.19},
                    {84.,28.42,48.27},{86.25,30.03,42.93},{87.75,34.47,34.47}
                };
                static constexpr FLand GTUpper[]={
                    {0.,40.26,68.52},{31.,40.58,68.59},{45.55,41.02,68.88},
                    {48.24,41.21,68.93},{50.25,41.82,68.73},{52.5,43.45,65.71},
                    {57.,47.48,57.28},{59.25,50.18,52.31},{60.,51.14,51.14}
                };
                static constexpr FLand GTLight[]={
                    {54.,68.66,68.66},{56.,65.96,68.81},{59.75,60.89,69.24},
                    {63.,60.4,69.68},{69.,60.75,70.18},{74.,61.09,70.39},
                    {80.,61.54,70.55},{85.,62.19,70.88},{87.,63.45,71.07},
                    {88.5,66.02,71.21},{90.,71.09,71.09}
                };
                switch(Port){
                    case Centre: return GTLower;
                    case Duct: return GTSide;
                    case Curtain: return GTUpper;
                    default: return GTLight;
                }
            }
            // Edges were picked on the full resolution straight-on photo,
            // then back-projected using the fitted depth (not bbox ratios).
            // Cross section knots describe the physical opening, not the
            // diffuse black shadow below it or the front number plate.
            static constexpr FLand SupraLamp[]={
                {24.,53.29,53.29},{24.75,52.43,54.43},{27.5,52.53,55.46},
                {35.,53.,57.05},{37.3,53.18,57.49},{39.8,53.36,59.07},
                {45.4,53.81,63.84},{49.,54.12,66.64},{53.5,54.54,68.34},
                {62.1,55.29,69.54},{72.4,56.49,70.04},{76.1,56.95,69.67},
                {79.6,57.79,68.93},{81.4,58.34,67.98},{82.5,58.73,66.91},
                {83.25,59.29,65.45},{84.,62.46,62.46}
            };
            static constexpr FLand SupraMouth[]={
                {0.,21.04,51.95},{13.5,21.12,51.93},{15.75,21.22,51.67},
                {17.25,21.26,49.67},{19.5,21.28,43.59},{22.5,21.31,31.96},
                {23.25,21.34,28.97},{24.,23.34,23.34}
            };
            static constexpr FLand SupraDuct[]={
                {23.25,44.17,44.17},{24.75,38.65,44.56},{27.75,30.09,44.92},
                {30.75,25.5,45.21},{33.,24.49,45.37},{36.,23.95,45.64},
                {48.,23.54,46.38},{56.75,23.33,47.02},{59.,23.29,46.93},
                {61.7,23.23,45.44},{63.75,23.18,43.63},{66.,22.74,40.84},
                {69.,21.29,35.81},{72.,20.5,29.83},{73.5,20.22,25.71},
                {74.25,20.13,20.13}
            };
            static constexpr FLand SupraCurtain[]={
                {75.75,46.01,46.01},{76.5,41.65,50.86},{77.25,41.09,52.33},
                {78.75,41.58,54.29},{80.25,44.51,56.11},{81.75,49.91,57.53},
                {82.5,53.49,58.32},{83.25,58.61,58.61}
            };
            switch(Port){
                case Centre: return SupraMouth;
                case Duct: return SupraDuct;
                case Curtain: return SupraCurtain;
                default: return SupraLamp;
            }
        }
        // Each column contains only solid runs. Join the common runs by
        // their actual heights rather than stretching a rectangular patch
        // around a curved hole. A cut opens at a single vertex and ends
        // at a single vertex, including on the narrow end of the lamp.
        struct FColumn
        {
            int32 First=0,Last=0;
            int32 Lower[PortCount]={},Upper[PortCount]={};
        };
        FVector Normal(double Sy,double H) const
        {
            const FVector Across=Form(FMath::Min(Bay,Sy+.026),H)-Form(FMath::Max(-Bay,Sy-.026),H);
            const FVector Up=Form(Sy,FMath::Min(Ridge(),H+.026))-Form(Sy,FMath::Max(Bottom,H-.026));
            return FVector::CrossProduct(Across,Up).GetSafeNormal();
        }
        // Match the existing vertices on the wing, floor and bonnet, down
        // to the linear chord between each pair of samples on those skins.
        FVector Boundary(double Sy,double H) const
        {
            if(FMath::Abs(Sy)>=Bay) {
                const double Level=(H-Bottom)*21./(Ridge()-Bottom);
                const int K=FMath::Clamp(int(Level),0,20);
                return FMath::Lerp(Form(Sy,FMath::Lerp(Bottom,Ridge(),K/21.)),
                                   Form(Sy,FMath::Lerp(Bottom,Ridge(),(K+1)/21.)),Level-K);
            }
            if(H>=Ridge() || H<=Bottom) {
                const int N=Id==2 && H>=Ridge()?32:24;
                const double U=FMath::Abs(Sy)*N/Bay;
                const int K=int(U);
                const double Step=FMath::Sign(Sy)*Bay/N;
                return FMath::Lerp(Form(K*Step,H),Form((K+1)*Step,H),U-K);
            }
            return Form(Sy,H);
        }
        void Stamp(FMesh& M,FColor Paint,double S) const
        {
            FColumn Last;
            for(int L=0;L<=Steps;++L) {
                const double W=L*Pitch;
                FColumn Now;
                const auto Dot=[&](double H){
                    M.Vertex(Boundary(S*W,H),Normal(S*W,H),Paint);
                    return M.P.Num()-1;
                };
                Now.First=Dot(Bottom);
                const auto Fill=[&](double H){
                    const double A=M.P[M.P.Num()-1].Z;
                    const bool Shoulder=Id==0 && W>=72. && W<=85.5 && H>41. && A<59.;
                    const int Rows=1+int((H-A)/(Shoulder?.73:1.37));
                    for(int K=1;K<Rows;++K) Dot(FMath::Lerp(A,H,double(K)/Rows));
                    return Dot(H);
                };
                for(int Port=0;Port<PortCount;++Port){
                    const FCut Cut=Outline(Port);
                    if(!Cut.Active(W)) continue;
                    const FVector2D Bounds=Cut.Range(W);
                    Now.Lower[Port]=Fill(Bounds.X);
                    Now.Upper[Port]=Bounds.Y>Bounds.X?Dot(Bounds.Y):Now.Lower[Port];
                }
                if(L==Steps) {
                    // Identical stations along the wing avoid slivers.
                    for(int K=1;K<=21;++K) Now.Last=Dot(FMath::Lerp(Bottom,Ridge(),K/21.));
                } else Now.Last=Fill(Ridge());
                if(L>0) {
                    int A=Last.First,B=Now.First;
                    const auto Zip=[&](int A1,int B1) {
                        while(A<A1 || B<B1) {
                            if(B==B1 || (A<A1 && M.P[A+1].Z<M.P[B+1].Z)) {
                                M.Tri(A,B,A+1);
                                ++A;
                            } else {
                                M.Tri(A,B,B+1);
                                ++B;
                            }
                        }
                    };
                    for(int Port=0;Port<PortCount;++Port){
                        if(!Last.Lower[Port] || !Now.Lower[Port]) continue;
                        Zip(Last.Lower[Port],Now.Lower[Port]);
                        A=Last.Upper[Port]; B=Now.Upper[Port];
                    }
                    Zip(Last.Last,Now.Last);
                }
                Last=Now;
            }
        }

        void Well(FMesh& M,FOpticalHardware& Optics,int Port,double S,FColor Paint) const
        {
            const FCut Cut=Outline(Port);
            if(!Cut.Count) return;
            const bool Lamp=Port==Light;
            const int N=FMath::RoundToInt((Cut.Last()-Cut.First())/Pitch);
            const bool SupraLamp=Id==0 && Lamp;
            const double CoverSeat=SupraLamp?.43:.29;
            const double Depth=Lamp?(SupraLamp?8.2:6.4):Port==Curtain && Id==0?5.15:10.6;
            const auto CoverPoint=[&](double W,double V) {
                const auto Span=Cut.Range(W);
                const double H=FMath::Lerp(Span.X,Span.Y,.5+.5*V*.953);
                const double TipBlend=Ease((Span.Y-Span.X)/6.);
                const double Bow=(SupraLamp?1.14:.78)*(1.-Sq(V));
                return Form(S*W,H)-X*((CoverSeat-Bow)*TipBlend);
            };
            const auto At=[&](int K,double V,double Dp){
                const double W=Cut.First()+Pitch*K;
                const auto Span=Cut.Range(W);
                return Form(S*W,FMath::Lerp(Span.X,Span.Y,.5+.5*V))-X*Dp;
            };
            // Same knots as the pressed edge. Fold the rolled gasket into
            // the throat. The rear baffle is separate from the front grille.
            for(double Sign:{-1.,1.}) {
                const auto Edge=[&](int J,int K) {
                    const double Dp[]={0.,.18,.91,1.24,Depth};
                    const double Scale[]={1.,.979,.933,.905,.897};
                    const int C=Sign*S<0.?K:N-K;
                    if(Lamp) {
                        // Shared edges between the pressing, gasket, cover and housing.
                        const double RollDepth[]={0.,.024,.15,CoverSeat,1.06,0.};
                        constexpr double RollSpan[]={1.,.982,.961,.953,.914,.897};
                        const auto Span=Cut.Range(Cut.First()+Pitch*C);
                        const double TipBlend=Ease((Span.Y-Span.X)/6.);
                        return At(C,Sign*RollSpan[J],J==5?Depth:RollDepth[J]*TipBlend);
                    }
                    if(Id==0 && Port==Duct && Sign<0.) {
                        // The painted sill rolls inward through the lower
                        // half of the opening. Extend its depth around the
                        // inner heel; leave a dark cavity behind the mesh.
                        const double W=Cut.First()+Pitch*C;
                        const double Seat=2.18+5.97*Bell((W-32.9)/6.8);
                        const double Fraction[]={0.,.24,.58,.96,0.};
                        return At(C,-Scale[J],Dp[J]+Fraction[J]*Seat);
                    }
                    return At(C,Sign*Scale[J],Dp[J]);
                };
                const bool Sill=Id==0 && Port==Duct && Sign<0.;
                const bool CurtainLip=Id==0 && Port==Curtain;
                if(Lamp) {
                    M.Patch(3,N+1,Edge,Paint);
                    M.Patch(2,N+1,[&](int J,int K){return Edge(J+2,K);},Black);
                    M.Patch(3,N+1,[&](int J,int K){return Edge(J+3,K);},Hide);
                } else if(Sill) {
                    M.Patch(2,N+1,[&](int J,int K){
                        return FMath::Lerp(Edge(0,K),Edge(1,K),.095*J);
                    },FColor(49,52,56,132));
                    M.Patch(4,N+1,[&](int J,int K){
                        if(!J) return FMath::Lerp(Edge(0,K),Edge(1,K),.095);
                        return Edge(J,K);
                    },Paint);
                    M.Patch(2,N+1,[&](int J,int K){return Edge(J+3,K);},Hide);
                } else if(CurtainLip) {
                    M.Patch(3,N+1,Edge,Paint);
                    M.Patch(3,N+1,[&](int J,int K){return Edge(J+2,K);},Hide);
                } else {
                    M.Patch(3,N+1,Edge,Lamp?Black:FColor(49,52,56,132));
                    M.Patch(3,N+1,[&](int J,int K){return Edge(J+2,K);},
                            Lamp?FColor(58,63,69,112):FColor(37,40,43,171));
                }
            }
            const auto Sheet=[&](FMesh& Part,int Rows,bool Glass,FColor Tint) {
                int Start=0;
                for(int K=0;K<=N;++K) {
                    const int Base=Part.P.Num();
                    const double W=Cut.First()+Pitch*K;
                    const auto Span=Cut.Range(W);
                    const bool Tip=Span.Y-Span.X<.001;
                    const int Segments=Tip?0:Rows;
                    for(int J=0;J<=Segments;++J) {
                        const double T=Tip?0.:2.*J/Rows-1.;
                        const double V=T*(Glass?.953:.897);
                        const double H=FMath::Lerp(Span.X,Span.Y,.5+.5*V);
                        if(Glass) {
                            const double L=FMath::Max(Cut.First(),W-.08);
                            const double R=FMath::Min(Cut.Last(),W+.08);
                            const FVector Across=CoverPoint(R,T)-CoverPoint(L,T);
                            const FVector Up=CoverPoint(W,FMath::Min(1.,T+.02))-
                                CoverPoint(W,FMath::Max(-1.,T-.02));
                            const FVector Nrm=S*FVector::CrossProduct(Across,Up);
                            Part.Vertex(CoverPoint(W,T),Tip?Normal(S*W,H):Nrm.GetSafeNormal(),Tint);
                        } else {
                            Part.Vertex(At(K,V,Depth),Normal(S*W,H),Tint);
                        }
                    }
                    if(K) {
                        const bool Point=Start+1==Base;
                        for(int J=0;J<Rows;++J) {
                            const int A=Point?Start:Start+J,B=Tip?Base:Base+J;
                            if(!Point) Part.Tri(A,B,A+1);
                            if(!Tip) Part.Tri(A+(Point?0:1),B,B+1);
                        }
                    }
                    Start=Base;
                }
            };
            Sheet(M,Lamp?5:4,false,Lamp?FColor(27,33,40,110):Inlet);
            if(Lamp) Sheet(Optics.Polycarbonate,14,true,Ice);
        }

        // A moulded rib or a light pipe swept in the same coordinates as
        // the opening. Width is measured across, not vertically: the elbow
        // of the guide keeps its section as it turns through the corner.
        struct FNode {double X,W,H,R;};
        template<int N>
        void Rib(FMesh& M,double S,const FNode (&Points)[N],double Depth,FColor Colour) const
        {
            const int Samples=FMath::Max(10,int(Points[N-1].X*1.3));
            const auto Rail=[&](double D){
                const BodyBuck::TStation<FNode> At(Points,N,D);
                return FVector(At.Read(&FNode::R),At.Read(&FNode::W),At.Read(&FNode::H));
            };
            M.Patch(5,Samples+1,[&](int J,int K){
                const double D=Points[N-1].X*double(S>0.?K:Samples-K)/Samples;
                const FVector Mark=Rail(D),Tangent=Rail(D+.14)-Rail(D-.14);
                const FVector Across=FVector(0.,-Tangent.Z,Tangent.Y).GetSafeNormal();
                const double V=J*.5-1.;
                const FVector P=Mark+Across*V*Mark.X;
                return Form(S*P.Y,P.Z)-X*(Depth+Sq(V)*FMath::Min(.36,Mark.X*.44));
            },Colour);
        }

        void Diamond(FMesh& M,double S,int Port,double Step,double Rise,double Dp,double VerticalJoin=0.) const
        {
            const FCut Cut=Outline(Port);
            const double Origin=Cut.First();
            const double Radius=.53*Step;
            for(int J=0;J<2.*(Ridge()-Bottom)/Rise;++J) for(int K=0;K<16;++K) {
                const double W=Origin+(K+.5*(J%2))*Step,H=Bottom+(J+1)*Rise*.5;
                if(W+Radius>Cut.Last() || H>=Ridge()) continue;
                if(!K && !(J%2) && (Port!=Centre || S<0.)) continue;
                bool Clear=true;
                for(int L=-1;L<=1;++L) {
                    const double Y0=FMath::Abs(W+L*Radius);
                    if(!Cut.Active(Y0)) { Clear=false;break; }
                    const auto Span=Cut.Range(Y0);
                    const double Gap=(Span.Y-Span.X)*.434-(L==0?.51*Rise:0.);
                    if(FMath::Abs(H-.5*(Span.X+Span.Y))>Gap) {Clear=false;break;}
                }
                if(!Clear) continue;
                const int Sides=VerticalJoin>0.?6:4;
                const auto Cell=[&](int J0,int L) {
                    const double A=S*L*UE_DOUBLE_PI*.5;
                    const double R=J0?.85:1.;
                    double DY=Radius*FMath::Cos(A),DZ=.51*Rise*FMath::Sin(A);
                    if(Sides==6) {
                        const int Corner=S>0.?L:(6-L)%6;
                        static constexpr double Lateral[]={.5,.5,0.,-.5,-.5,0.};
                        const double HalfJoin=.5*VerticalJoin;
                        const double Vertical[]={-HalfJoin,HalfJoin,.51,HalfJoin,-HalfJoin,-.51};
                        DY=Step*Lateral[Corner];
                        DZ=Rise*Vertical[Corner];
                    }
                    return Form(S*(W+R*DY),H+R*DZ)-
                           X*(Dp+(J0==0?.13:J0==1?0.:1.28));
                };
                M.Patch(2,Sides,Cell,FColor(69,74,80,137),true);
                M.Patch(2,Sides,[&](int J0,int L){return Cell(J0+1,L);},Black,true);
            }
        }
        void ZedHardware(FMesh& M,FOpticalHardware& Optics,double S) const
        {
            // Four rows of six round-ended dark metallic ports on the
            // Performance. These are open tubes in front of a deeper
            // baffle. The lower intake has a different pitch and finish.
            const auto Slot=[&](double W,double H,double Rx,double Rz,double Seat,bool Upper) {
                const auto Loop=[&](int J,int K) {
                    const double A=K*UE_DOUBLE_PI/12.;
                    const double End=FMath::Cos(A);
                    const double U=FMath::Sign(End)*(Rx-Rz)+Rz*End;
                    const double R[]={1.,.96,.916,.90};
                    const double Depth[]={.8,.0,.13,3.2};
                    // Follow the bowed grille centreline, not a series
                    // of straight bars on the face of a flat box.
                    const double B=Upper?R[J]:FMath::Lerp(R[J],1.,.54);
                    const double L=W+U*B;
                    const double Z0=H+S*B*Rz*FMath::Sin(A);
                    return Form(S*L,Z0)-X*(Seat+Depth[J]);
                };
                M.Patch(3,24,Loop,Upper?FColor(135,142,146,112):FColor(55,60,65,138),true);
                M.Patch(2,24,[&](int J,int K){return Loop(J+2,K);},Hide,true);
            };
            for(int Col=0;Col<3;++Col) for(int Row=0;Row<4;++Row)
                Slot(8.24+16.28*Col,41.18+3.94*Row,8.04,1.91,1.94,true);
            for(int Col=0;Col<2;++Col) for(int Row=0;Row<2;++Row)
                Slot(18.8+19.64*Col,31.6+4.79*Row,9.84,2.36,4.43,false);
            M.Patch(4,34,[&](int J,int K){
                const double W=(S>0.?K:33-K)*1.46;
                return Form(S*W,38.69+.299*J)-X*(2.18+.193*Sq(J-1.));
            },FColor(65,71,74,144));
            M.Patch(9,18,[&](int J,int K){
                const double V=J/8.,T=S>0.?K:17-K,W=T*(.49+.052*V);
                return Form(S*W,28.49+10.5*V+.96*Sq(Sq(Sq(T/17.))))-X*(3.36+.14*V);
            },FColor(50,54,57,166));

            // The two swept half-moons are independent. The outer amber
            // marker sits between their tapered ends on the US car.
            static constexpr FNode ArcTop[]={
                {0.,58.4,66.61,.14},{4.,62.35,68.73,.62},
                {9.,67.35,70.35,.95},{14.,72.35,71.2,.92},
                {20.,78.35,71.95,.7},{24.,82.35,71.21,.29}
            };
            static constexpr FNode ArcBottom[]={
                {0.,58.91,61.02,.25},{1.35,60.26,60.28,.69},{6.,64.91,59.19,1.14},
                {10.,68.91,59.29,1.02},{14.,72.91,59.93,.82},
                {18.,76.91,61.12,.71},{22.,80.8,63.74,.36}
            };
            static constexpr FNode Reflector[]={
                {0.,80.74,63.94,.28},{2.5,81.53,66.69,1.34},
                {5.,82.37,69.09,1.22},{6.5,82.94,70.47,.4}
            };
            Rib(M,S,ArcTop,1.21,FColor(225,231,235,89));
            Rib(M,S,ArcBottom,1.07,FColor(220,226,230,89));
            Rib(M,S,Reflector,.88,FColor(228,127,28,113));
            // The reflector pocket sweeps from the emitter bank to
            // the upper guide. The module sits ahead of this pocket.
            Optics.Reflectors.Patch(7,27,[&](int J,int K){
                const double U=(S>0.?K:26-K)/26.,V=J/6.;
                const double W=57.27+22.75*U;
                const double H=62.12+3.25*U+5.6*V+2.41*Bell((U-.61)/.37)-.98*Sq(1.-U);
                return Form(S*W,H)-X*(3.58+1.26*Bell((V-.44)/.31));
            },FColor(65,76,88,96));
            const FVector Bowl=Form(S*76.1,65.89)-X*3.02;
            Optics.Projector(M,Bowl,X+S*Y*1.27+Z*1.18,2.38);
            for(int I=0;I<6;++I) {
                const double W=62.26+1.46*I;
                Optics.Reflectors.Patch(4,16,[&](int J,int K){
                    const double A=K*S*UE_DOUBLE_PI/8.;
                    const auto P=ApertureRay(FMath::Cos(A),FMath::Sin(A),.53);
                    const double R=1.-J*.29;
                    return Form(S*(W+.69*P.X*R),65.2+.976*P.Y*R)-X*(2.03+.28*Sq(R));
                },FColor(136,155,169,99),true);
            }
            static constexpr FNode Hood[]={
                {0.,0.,67.22,.153},{19.,19.,67.36,.152},{39.,39.,67.67,.148},
                {54.,54.,68.41,.159},{58.84,58.84,68.68,.162}
            };
            Rib(M,S,Hood,-.24,FColor(32,34,37,145));
            static constexpr FNode Return[]={
                {0.,62.1,72.21,.128},{4.9,64.,77.,.129}
            };
            Rib(M,S,Return,-.26,FColor(32,34,37,145));
            static constexpr FNode Corner[]={
                {0.,85.5,72.29,.151},{5.2,90.,69.06,.138}
            };
            Rib(M,S,Corner,-.267,FColor(38,41,43,144));
            // The plastic chin turns under a body-coloured outer ledge.
            M.Patch(6,Steps+1,[&](int J,int K){
                const double W=(S>0.?Steps-K:K)*Pitch;
                const double Level[]={4.17,3.88,3.15,2.51,1.27,-.16};
                const double Depth[]={.19,.46,.82,.94,.81,-.73};
                const double H=Bottom+Level[J]-.82*Ease((W-53.)/15.);
                return Form(S*W,H)+X*Depth[J];
            },FColor(38,42,46,164));
        }
        void FastbackHardware(FMesh& M,FOpticalHardware& Optics,double S) const
        {
            // Each GT unit has three U-shaped return guides *beneath*
            // separate flat light bars. The flags are not emitters.
            for(int I=0;I<3;++I){
                const double W[]={62.62,71.47,80.72},Z0[]={62.08,62.47,63.06};
                const double U=W[I],H=Z0[I];
                const FNode Foot[]={
                    {0.,U-4.16,H+4.02,.16},{3.4,U-3.26,H+.45,.32},
                    {4.,U-2.55,H-.18,.342},{6.5,U,H,.35},{9.,U+2.55,H+.18,.341},
                    {9.8,U+3.19,H+.67,.334},{13.6,U+3.84,H+4.12,.17}
                };
                Rib(M,S,Foot,.75,FColor(217,225,231,84));
                const FNode Blade[]={
                    {0.,U-4.25,H+5.06,.47},{.44,U-3.81,H+5.15,.81},
                    {4.21,U,H+5.35,.92},{8.21,U+4.,H+5.55,.83},{8.54,U+4.33,H+5.61,.45}
                };
                Rib(Optics.Reflectors,S,Blade,1.07,FColor(188,196,201,95));
                const auto Tray=[&](double A,double B,double Depth) {
                    const double Y0=U+2.86*A+.34*B;
                    return Form(S*Y0,H+2.27+1.82*B+.17*A)-X*Depth;
                };
                Optics.Reflectors.Patch(6,28,[&](int J,int K){
                    const double A=K*S*UE_DOUBLE_PI/14.;
                    const auto UV=ApertureRay(FMath::Cos(A),FMath::Sin(A),.41);
                    const double Scale[]={1.,.948,.893,.863,.736,.589};
                    const double Dp[]={3.75,2.17,1.93,1.93,2.88,3.48};
                    return Tray(Scale[J]*UV.X,Scale[J]*UV.Y,Dp[J]);
                },FColor(101,111,121,123),true);
                M.Patch(7,11,[&](int J,int K){
                    const double A=S*(K/5.-1.),B=J/3.-1.;
                    return Tray(.708*A,.713*B,2.26+.77*Sq(A)+.96*Sq(B));
                },FColor(62,74,84,66));
                M.Patch(3,9,[&](int J,int K){
                    const double A=S*(K/4.-1.);
                    return Tray(.61*A,.197+.094*J-.153*Sq(A),2.26-.35*A+.54*Sq(A));
                },FColor(156,163,171,99));
            }
            // Elliptical hex cells from the grille close-up. Both sides
            // of each tube are formed; the dark rear surface remains set
            // behind it. The two high air intakes have a rolled edge.
            for(int Port:{Centre,Duct,Curtain}){
                const FCut Cut=Outline(Port);
                const double Dx=11.18,Dz=1.752,First=Port==Duct?60.:0.;
                for(int Row=0;Row<11;++Row) for(int Col=0;Col<6;++Col){
                    if(!Col && !(Row%2) && Port!=Duct && S<0.) continue;
                    const double W=First+(Col+.5*(Row%2))*Dx;
                    const double H=(Port==Curtain?51.64:Port==Centre?26.53:29.67)+Row*Dz;
                    // A half cell seats against the inside wall, never
                    // through the painted eyebrow or the lower returns.
                    if(W+3.76>Cut.Last() || H>66.61 || (Port==Curtain && W>39.24-.245*(H-49.))) continue;
                    bool Clear=true;
                    for(int E=-1;E<2;++E){
                        const double U=FMath::Abs(W+3.75*E);
                        const auto Slot=Cut.Range(U);
                        if(!Cut.Active(U) || FMath::Abs(H-.5*(Slot.X+Slot.Y))+(E?0.:1.74)>.447*(Slot.Y-Slot.X)){
                            Clear=false; break;
                        }
                    }
                    if(!Clear) continue;
                    const auto Cell=[&](int J,int K){
                        const double A=K*S*UE_DOUBLE_PI/3.,R=J?.87:1.02;
                        const double Dp=Port==Duct?4.61:5.36;
                        const double W0=W+3.74*R*FMath::Cos(A),H0=H+2.012*R*FMath::Sin(A);
                        return Form(S*W0,H0)-X*(Dp+(J==0?.13:J==1?0.:1.48));
                    };
                    M.Patch(2,6,Cell,FColor(83,86,89,127),true);
                    M.Patch(2,6,[&](int J,int K){return Cell(J+1,K);},Hide,true);
                }
            }
            // The two narrow outboard air boxes each have their own
            // set of textured upright blades, downstream of the lip.
            for(int I=0;I<4;++I) {
                M.Patch(3,8,[&](int J,int K){
                    const double U=(K/7.-.5)*S;
                    const double W=39.71+2.64*I+U+.46*(8.-J);
                    const double H=52.44+5.86*J+.36*I;
                    return Form(S*W,H)-X*(7.07+Sq(U));
                },FColor(58,63,68,135));
            }
            static constexpr FNode Box[]={
                {0.,35.74,66.88,.62},{10.,38.36,57.14,1.04},{17.,40.33,50.52,1.18},
                {19.,41.87,49.64,1.16},{28.,50.81,50.63,1.16},{33.,55.38,52.58,.91}
            };
            Rib(M,S,Box,2.61,FColor(73,77,81,122));
            static constexpr FNode Sill[]={
                {0.,0.,47.78,.44},{17.,17.,47.88,.47},{35.,35.,48.05,.53},
                {49.,49.,48.69,.54},{56.,55.94,50.45,.32}
            };
            Rib(M,S,Sill,2.11,FColor(105,110,114,113));
            M.Patch(6,46,[&](int J,int K){
                const double U=S>0.?K/45.:1.-K/45.,V=J/5.;
                const double W=56.93*U;
                const double H1=40.65+.84*Sq(U)+6.46*Sq(Sq(Sq(U)));
                const double H2=47.74+.36*Sq(U)+2.56*Sq(Sq(Sq(U)));
                return Form(S*W,FMath::Lerp(H1,H2,V))-X*(2.05+.76*Sq(V-.19));
            },FColor(34,36,41,155));
            // The chamfer above the duct shares the edge of the opening.
            const auto Side=Outline(Duct);
            M.Patch(10,51,[&](int J,int K){
                const double U=S>0.?K/50.:1.-K/50.,V=J/9.;
                const double W=58.5+29.25*U;
                const double Hi=51.43+3.57*Ease((W-59.)/24.)-16.88*Sq(Sq(Sq(Sq(U))));
                const double H=FMath::Lerp(Side.Range(W).Y,Hi,V);
                return Form(S*W,H)+X*(.338+.25*Bell((H-Hi+1.11)/1.19));
            },FColor(49,53,58,151));
            static constexpr FNode DuctLip[]={
                {0.,58.67,36.46,.18},{8.,66.18,39.46,.44},{18.,73.99,46.47,.59},
                {22.,77.64,47.87,.69},{29.,84.43,48.45,.53}
            };
            Rib(M,S,DuctLip,-.55,FColor(72,76,81,134));
            static constexpr FNode Hood[]={
                {0.,0.,76.11,.12},{38.,38.,75.64,.134},{53.,53.,74.54,.154},
                {56.,56.,73.94,.136},{66.,65.96,69.94,.119}
            };
            Rib(M,S,Hood,-.282,FColor(35,38,42,162));
            static constexpr FNode Return[]={
                {0.,79.8,70.68,.151},{7.46,80.4,78.,.135}
            };
            Rib(M,S,Return,-.274,FColor(31,34,39,145));
            static constexpr FNode Corner[]={
                {0.,90.,71.11,.124},{6.4,96.,69.48,.133}
            };
            Rib(M,S,Corner,-.277,FColor(39,42,46,153));
            // Painted sill folds over the separate lower air dam.
            M.Patch(7,Steps+1,[&](int J,int K){
                const double W=(S>0.?Steps-K:K)*Pitch;
                const double H=Bottom+3.41+.84*Ease((W-52.)/4.)+.84*Ease((W-67.)/14.);
                const double R[]={1.,.95,.8,.62,.29,.06,-.02},Dp[]={-.13,.14,.47,.62,.68,.44,-1.13};
                return Form(S*W,FMath::Lerp(Bottom,H,R[J]))+X*Dp[J];
            },FColor(34,38,41,168));
        }
        void SupraHardware(FMesh& M,FOpticalHardware& Optics,double S) const
        {
            // The lower edge continues past the six emitters as a long,
            // very thin blade. Neither the guide nor the bowls emit by day.
            static constexpr FNode DRL[]={
                {0.,30.42,54.29,.15},{1.,31.19,54.75,.51},{6.,36.,55.21,.66},
                {19.,49.,56.44,.63},{39.,68.21,58.12,.66},{44.,73.44,58.90,.69},
                {46.,75.05,59.39,.7},{47.,75.95,60.02,.68},
                {51.,77.44,63.86,.65},{54.,78.61,66.72,.44}
            };
            Rib(M,S,DRL,2.12,FColor(211,223,229,79));
            static constexpr FNode Bead[]={
                {0.,25.41,53.13,.11},{10.,35.,53.88,.16},{30.,55.,55.68,.18},
                {44.,69.,57.08,.19},{54.,78.8,58.6,.13}
            };
            Rib(Optics.Reflectors,S,Bead,2.46,Steel);

            // Lens column centres and stagger from two rows of independent
            // picks. A module leans under the clamshell, not over the DRL.
            for(int Row=0;Row<2;++Row) for(int Col=0;Col<3;++Col) {
                const double WC[]={56.92,64.19,71.42},HC[]={63.83,64.71,65.73};
                const auto Module=[&](double U,double V,double Dp){
                    const double W=WC[Col]-.72*Row+2.83*U+.31*V;
                    const double H=HC[Col]-3.79*Row+1.73*V+.296*U;
                    return Form(S*W,H)-X*(Dp+1.44);
                };
                Optics.Reflectors.Patch(5,24,[&](int J,int K){
                    const double A=K*S*UE_DOUBLE_PI/12.;
                    const auto UV=ApertureRay(FMath::Cos(A),FMath::Sin(A),.331);
                    const double Depth[]={3.15,2.0,1.87,2.27,3.37}, R[]={1.,.976,.893,.82,.708};
                    return Module(UV.X*R[J],UV.Y*R[J],Depth[J]);
                },FColor(121,132,148,104),true);
                M.Patch(6,9,[&](int J,int K){
                    const double U=S*(K/4.-1.),V=J/2.5-1.;
                    return Module(.79*U,.8*V,2.48+.318*Sq(U)+.424*Sq(V));
                },FColor(87,101,114,75));
                M.Patch(3,9,[&](int J,int K){
                    const double U=S*(K/4.-1.);
                    return Module(.72*U,.35+.053*J-.21*Sq(U),2.42+.30*Sq(U));
                },FColor(164,181,188,113));
                // Two different facets of the prismatic bowl catch the
                // sky and the dark lower reflector under the clear cover.
                Optics.Reflectors.Patch(4,13,[&](int J,int K) {
                    const double A=K*S*UE_DOUBLE_PI/6.,R=1.-J*.28;
                    return Module(.32+.188*R*FMath::Cos(A),-.44+.15*R*FMath::Sin(A),2.32-.11*J);
                },FColor(219,225,233,93),true);
                M.Patch(3,9,[&](int J,int K) {
                    const double V=S*(K/4.-1.);
                    return Module(-.43-.15*Sq(V)+.058*J,.57*V,2.38+.14*Sq(V));
                },FColor(145,156,163,104));
            }
            // A90 center grille: short vertical joins span 18% of a row pitch.
            Diamond(M,S,Centre,9.25,2.24,4.38,.18);
            // The side intake mesh has shorter vertical joins than the center grille.
            Diamond(M,S,Duct,9.25,2.24,5.04,.13);
            Diamond(M,S,Curtain,2.34,1.06,1.85);
            static constexpr FNode Crossbar[]={
                {0.,34.46,44.44,.86},{8.,37.86,37.54,.87},{10.,39.32,35.81,.87},
                {13.,41.56,34.97,.77},{24.,52.,34.88,.68},{36.,64.45,34.99,.64}
            };
            Rib(M,S,Crossbar,3.71,FColor(74,78,82,145));
            // Blank behind the parking equipment on the shallow outer
            // shelf, inset ahead of the lattice rather than painted on it.
            const auto Insert=[&](double U,double V) {
                const double W=49.21+11.6*U-.53*V-.94*Sq(V)*U;
                return Form(S*W,39.57+4.4*V-.76*Sq(U)*V+.39*U)-X*(4.02+.21*Sq(U));
            };
            M.Patch(9,22,[&](int J,int K) {
                return Insert(S*(K/10.5-1.),J/4.-1.);
            },FColor(45,48,53,170));
            // The upper blank has its own molded hexagonal relief. Clip the
            // rails in the insert's coordinates before following its curvature.
            const auto Rail=[&](FVector2D A,FVector2D B) {
                const FVector2D D=B-A;
                double Low=0.,High=1.;
                const auto Clip=[&](double P,double Step) {
                    constexpr double Extent=.965;
                    if(FMath::Abs(Step)<1.e-6) return FMath::Abs(P)<=Extent;
                    const double T0=(-Extent-P)/Step,T1=(Extent-P)/Step;
                    Low=FMath::Max(Low,FMath::Min(T0,T1));
                    High=FMath::Min(High,FMath::Max(T0,T1));
                    return High>Low;
                };
                if(!Clip(A.X,D.X) || !Clip(A.Y,D.Y)) return;
                const FVector2D Across=FVector2D(-D.Y,D.X).GetSafeNormal()*.025;
                M.Patch(5,3,[&](int J,int K) {
                    const FVector2D P=A+D*FMath::Lerp(Low,High,J/4.)+Across*(S*(K-1.));
                    return Insert(P.X,P.Y)+X*(K==1?.22:.12);
                },FColor(25,28,31,146));
            };
            constexpr double PitchU=.60,PitchV=.66,Join=.044;
            for(int J=-4;J<=4;++J) for(int K=-3;K<=3;++K) {
                const FVector2D C(PitchU*(K+.5*(J&1)),PitchV*.5*J);
                const FVector2D L=C+FVector2D(-.5*PitchU,Join);
                const FVector2D R=C+FVector2D(.5*PitchU,Join);
                const FVector2D Tip=C+FVector2D(0.,.5*PitchV-Join);
                Rail(L,Tip);
                Rail(Tip,R);
                Rail(R,R-FVector2D(0.,2.*Join));
            }
            // Recessed parking transducers on the bumper cheeks.
            const FVector2D Pick[]={{22.82,38.37},{70.24,39.86},{86.92,45.13}};
            for(const auto& C:Pick){
                M.Patch(3,24,[&](int J,int K){
                    const double A=K*S*UE_DOUBLE_PI/12.,R[]={.954,.884,.812};
                    return Form(S*(C.X+R[J]*FMath::Cos(A)),C.Y+R[J]*FMath::Sin(A))+X*(J==1?.09:.168);
                },FColor(62,65,66,131),true);
            }
            static constexpr FNode Hood[]={
                {0.,0.,69.84,.136},{16.3,16.3,69.59,.135},{37.6,37.6,68.73,.138},
                {51.,51.,68.71,.129},{53.65,53.65,68.41,.11}
            };
            Rib(M,S,Hood,-.21,FColor(40,42,43,152));
            static constexpr FNode Corner[]={
                {0.,83.25,65.36,.181},{3.5,86.75,66.01,.181},{6.75,90.,66.33,.181}
            };
            Rib(M,S,Corner,-.276,FColor(40,42,43,152));
        }

        void Build(FMesh& M,FOpticalHardware& Optics,FColor Paint) const
        {
            for(double S:{-1.,1.}){
                Stamp(M,Paint,S);
                for(int Port=0;Port<PortCount;++Port) Well(M,Optics,Port,S,Paint);
                if(Id==2) FastbackHardware(M,Optics,S);
                else if(Id==1) ZedHardware(M,Optics,S);
                else SupraHardware(M,Optics,S);
            }
            if(Id!=0) return;
            SupraToyotaBadge(M,[&](double W,double H){return Form(W,64.4+H);},1.,13.3,6.5);
            // The centre lip and two winglets are one continuous folded
            // return. Its outer ends rise towards the exposed wheel.
            M.Patch(7,Steps*2+1,[&](int J,int K){
                const double Sy=(Steps-K)*Pitch,W=FMath::Abs(Sy);
                const double Lift=5.52-2.76*Ease((W-24.)/33.)+11.78*Ease((W-80.)/10.);
                const double Level[]={1.,.92,.61,.31,.04,-.04,-.02};
                const double Edge[]={-.23,.23,.56,.81,.81,.38,-.88};
                const double H=Bottom+Lift*Level[J];
                return Form(Sy,H)+X*Edge[J];
            },FColor(39,43,49,154));
        }
    };

    // The same parametric perimeter closes at the bumpers, cowl, sills
    // and fenders. An arch is an actual boundary, never a painted black disk.
    struct FCoach
    {
        const int32 Id;
        const FShape& D;
        const FColor Paint;
        FVector PlatePos;
        FMesh M, Glass, Stop;
        FOpticalHardware Optics;
        FCoach(int32 Family,FColor Colour):Id(Family),D(Carspec[Family]),Paint(Colour) {}
        FVector Skin(double Q,double U,double V=1.) const
        {
            const auto Stock=[&](double Q0,double U0,double V0){
                DressCorner(D,Id,Q0,U0,V0);
                return Section(Q0,U0,V0);
            };
            if(Q>D.Axle) return FCoupePress{Id}.Join(D,Q,U,V,Stock);
            return Stock(Q,U,V);
        }
        FVector Section(double Q,double U,double V=1.) const
        {
            const bool Front=Q>0.;
            const double At=FMath::Abs(Q), T=FMath::Abs(U), E=Front?D.Nose:D.Tail;
            const double Run=E-D.Axle-41.;
            const double Travel=Sat((At-D.Axle-41.)/Run), Over=Ease(Travel);
            const double Arch=Bell((At-D.Axle)/60.);
            const BodyBuck::FSection Loft=D.Sections.At(Q);
            const double Low=Sq(1.-V);
            const double Sweep=Sat((Q+D.Axle)/(2.*D.Axle));
            const double Sculpt=Id==0 ?
                -1.46*Bell((V-(.79-.61*Ease((Q+91.)/97.)))/.204)*Bell((Q+39.)/59.)
                +1.11*Bell((V-.18)/.135)*Bell((Q+20.)/64.) :
                Id==1 ? -.8*Bell((V-.43)/.25)*Bell((Q+20.)/72.)
                +1.66*Bell((V-.19)/.098)*Bell(Q/81.) :
                1.21*Bell((V-.788+.077*Sweep)/.054)*Bell((Q+10.)/142.)
                -1.18*Bell((V-.49)/.28)*Bell((Q+12.)/83.)+1.02*Bell((V-.22)/.092)
                +1.22*Arch*Bell((V-.731)/.195);
            const double Corner=(Front?(Id==0?3.98:2.6):(Id==2?3.19:5.04))*Sq(Travel);
            const double ScallopLine=.743-.561*Ease((Q+78.)/63.);
            const double ScallopFade=Ease((Q+101.)/18.)*Ease((-12.-Q)/25.);
            const double SideBreak=Id==0?.62*Bell((V-.756)/.09)*Bell((Q+42.)/89.)+
                ( .29*Bell((V-ScallopLine-.016)/.057)
                 -1.68*Bell((V-ScallopLine+.057)/.114))*ScallopFade:
                Id==1?1.58*Bell((V-.747)/.104)*Bell(Q/98.)-1.1*Bell((V-.211)/.069)*Bell(Q/84.):
                1.24*Bell((V-.706-.026*Sweep)/.099)*Bell((Q-15.)/158.)-1.06*Bell((V-.31)/.117)*Bell(Q/74.);
            // Stamped shoulder/slab differences are carried by the base
            // section, not a strip on top of it. The raised S650 quarter
            // runs forward from the rear arch and disappears into the door.
            const double Swage=Id==0 ?
                -1.28*Bell((V-(.36+.37*Ease((-Q-31.)/78.)))/.16)*Bell((Q+27.)/61.)*(1.-Arch)
                +.91*Bell((V-.78)/.134)*Bell((Q+105.)/42.) :
                Id==1 ? -1.10*Bell((V-.82)/.16)*Bell(Q/61.)*(1.-Arch)
                    +1.04*Bell((V-.545)/.287)*Bell((Q-91.)/58.) :
                    1.31*Bell((V-(.705+.112*Ease((-Q-43.)/72.)))/.105)*Bell((Q+88.)/68.)
                    -.88*Bell((V-.573)/.145)*Bell((Q+5.)/78.)*(1.-Arch);
            const double Waist=Id==0 ? 3.16*Ease((Q-D.Cowl)/21.)*Ease((103.-Q)/28.)
                *Ease((V-.653)/.192) : 0.;
            const double W=-Waist+Loft.Span
                *(1.-.061*Low-.047*Sq(Sq(Sq(V)))-.019*Bell((V-.43)/.23)*(1.-Arch)
                  +.011*Bell((V-.726)/.14)*(1.-Arch))+(Sculpt+SideBreak+Swage)*(1.-Over)-Corner*Sq(Sq(T));
            const double Chin=Front ? (Id==0 ? 9.*Bell(T/.26)*Ease(V) : Id==1 ? 5.*V : 1.1*V)
                                    : (Id==2 ? -6.5*Bell((V-.73)/.16):0.);
            // The pressed return under each boot lid wraps into the flanks.
            // A90: the quarter lamp is a short hooked extension of a long
            // undercut. RZ34: a stepped black band between painted shoulders.
            // S650: two sloping sheets meet along a recessed full-width crease.
            // Front folds have different jobs: a peaked A90 wing return,
            // the upright end of a Z splitter, and a slash across the S650
            // lower cheek that joins the corner inlet to the dark grille.
            const double Return=Front?
                Id==0 ? 1.93*Bell((T-.812)/.19)*Bell((V-.592)/.134)
                    -2.01*Bell((T-.367+.112*V)/.092)*Bell((V-.457)/.255)
                    -1.44*Bell((V-.526-.097*T)/.056)*Bell((T-.537)/.19):
                Id==1 ? -1.24*Bell((T-.834)/.048)*Bell((V-.275)/.24)
                    +.88*Bell((T-.695)/.154)*Bell((V-.266)/.217):
                    1.46*Bell((V-.352-.153*Ease((T-.489)/.454))/.132)*Ease((T-.412)/.279)
                    -1.06*Bell((V-.464+.119*Ease((T-.459)/.286))/.117)*Bell((T-.703)/.329) :
                Id==0?
                2.47*Bell((V-.777)/.093)*Bell((T-.55)/.379)
                +2.36*Bell((T-(.945-.042*Ease((V-.45)/.28)))/.038)*Bell((V-.555)/.22)
                -2.3*Bell((T-.597)/.138)*Bell((V-.484)/.166) :
                Id==1?2.6*Ease((V-.611)/.082)*Ease((.938-V)/.069)*Ease((1.-T)/.063)
                -1.65*Bell((V-.583)/.056)*Ease((1.-T)/.14):
                4.8*Bell((V-.768+.025*Sq(T))/.083)*Ease((1.-T)/.21)
                -1.45*Bell((V-.949)/.045)*Ease((1.-T)/.054);
            const double Rolloff=(Front?(Id==2?9.5:Id==1?11.:11.):(Id==2?4.8:Id==1?9.:10.))*Sq(T)
                +(Front?(Id==2?12.:Id==1?12.:13.5):(Id==2?13.3:Id==1?16.4:13.5))*Sq(Sq(Sq(T)));
            const double Cove=Front ?
                Id==0 ? 1.87*Bell((V-.58)/.128)*Bell((T-.64)/.245) :
                Id==1 ? 1.17*Bell((V-.62)/.19)*Bell((T-.58)/.3) :
                        2.47*Bell((V-.49)/.15)*Bell((T-.67)/.42)
                : (Id==0 ? 4.8 : 2.6)*Bell((V-.47)/.11);
            // Draw the headlamp ends back into the fender and lift
            // the shoulders away from the centre of the grille.
            const double BrowSweep=Front ? (Id==0 ? 3.12 : Id==1 ? 8.29 : 1.66)
                *Ease((V-.52)/.41)*Ease((T-.34)/.49) : 0.;
            const double LampWrap=(Front?(Id==0?5.7:Id==1?8.1:6.5):Id==0?9.1:Id==1?5.3:6.9)
                *Ease((T-.739)/.26)*Bell((V-.791)/.242);
            const double Break=Front?(Id==1?3.88*Bell((V-.361)/.207):Id==2?3.1*Bell((V-.46)/.17):2.7*Low)
                :(Id==2?8.35:Id==1?9.65:7.81)*Low+4.18*Sq(Sq(Sq(V)));
            const double EndTuck=Rolloff+4.*Low+4.*Sq(V)-Chin+Cove+BrowSweep+LampWrap+Break;
            // Sectioned faces of the fastback turn in at the trunk and
            // below the lower apron; the Z sill continues into a rounded
            // bumper rather than ending on a vertical extruded square.
            // S650: the lid face between the lamps is a shallow, painted
            // panel carrying the pony (rear photos, 2024 EcoBoost/GT). A
            // 10.8 cm pocket sat in shade and read as a grey insert.
            const double RearValance=Front ? 0. :
                (Id==2 ? 3.2*Bell((V-.665)/.188)*Bell(T/.65) + 3.1*Low*Sq(T) :
                 Id==1 ? 2.4*Bell((V-.72)/.15)*Bell(T/.81)+3.8*Low*Sq(T) :
                         3.1*Bell((V-.495)/.26)*Bell(T/.88)+3.9*Low*Sq(T));
            // Former smoothstep moved farther than a section advanced on
            // the short A90 nose: longitudinal rows reversed and the wing
            // turned inside out at the headlamp. Keep dX/dQ positive.
            const double Ax=Q+(Front?-1.:1.)*FMath::Pow(Travel,1.125)*
                DrawLimit(EndTuck+RearValance+Return,.831*Run);
            // Three bonnets, three different front rails. The centre dome
            // dies away BEFORE the lamps. Carrying it and a second wing
            // peak over the whole vertical fascia bent the optics and grille.
            const double Dome=Id==2 ?
                1.46*Ease((.58-T)/.29):
                Id==1 ? 1.86*Bell(T/.42):
                    1.38*Bell(T/.415);
            const double PowerBulge=Dome*Ease(Q/82.)*Ease((D.Nose-Q)/(Id==2?45.:58.));
            const double Wing=Front ? Bell((T-.79)/(Id==0?.285:Id==2?.236:.226)) : Bell((T-.81)/.184);
            const double EdgeDrop=Id==2?3.98:5.;
            const double Clamshell=1.-(Id==0?.23:Id==1?.34:0.)*Bell((Q-111.)/48.)*Ease((Q-D.Cowl)/20.);
            const double Crown=Loft.Ridge*Wing*Clamshell-EdgeDrop*Sq(Sq(Sq(T)))+PowerBulge;
            const double BrowLift=Front ? (Id==0?1.63:Id==1?2.51:.85)
                *Over*Ease((T-.363)/.515) : 0.;
            const double DeckFall=Front ? 0. : (Id==2?1.2:Id==1?1.9:3.)*
                Over*Bell((T-.84)/.20);
            // The integrated A90 ducktail is a broad, shallow lift that
            // blends into both shoulders before it reaches the tail lamps.
            const double HatchRise=Id==0 && !Front ? 6.15*Bell((Q+D.Tail-3.8)/25.7)
                *Sq(1.-Sq(Sat(T/.68))) : 0.;
            // Isolate the three outboard and centre lines in the hood/deck
            // section: double haunch, crowned long nose, sprung fastback.
            const double HoodDeck=Front ? (Id==0 ?
                    -.22*Bell((T-.49)/.26)*Bell((Q-138.)/58.) :
                    Id==1 ? -1.22*Bell(T/.463)*Bell((Q-154.)/42.) :
                    .61*Bell((T-.69)/.22)*Bell((Q-155.)/47.)) :
                (Id==0 ? 1.02*Bell((T-.72)/.18)*Bell((Q+154.)/36.) :
                    Id==1 ? -1.01*Bell((T-.47)/.375)*Bell((Q+207.)/33.) :
                    1.27*Bell((T-.76)/.19)*Bell((Q+160.)/46.));
            const double H=Loft.Z+Crown+BrowLift-DeckFall+HatchRise+HoodDeck;
            const double Heel=Front?(Id==2?2.11:1.33)*Sq(Travel):
                Sq(Travel)*(1.26+(Id==2?10.6:Id==1?8.83:8.81)*Sq(T));
            const FVector P=BodyBuck::JoinGlass({Ax,U*W,FMath::Lerp(14.+Heel,H,V)},
                Id,D,Q,U,V,Opening,Loft.Z,H);
            return Front?P:LicenseReturn(P,D,Id,Travel);
        }
        // Tire travel is predominantly vertical: retain the wheel-arch
        // endpoints and add room at the crown, not a larger circular hole.
        static double ArchRise(double Angle)
        {
            return 1.14*Sq(Sq(FMath::Sin(Angle)));
        }
        static constexpr double Opening=.89;
        // Lower valance joint is continuous through the corner. Matching
        // the end height to the side helps avoid a second upward notch.
        double CornerJoint() const { return Id==0?.231:Id==1?.241:.229; }
        void Shell()
        {
            // Treat the bonnet and wing as one strip around the clamshell
            // edge. R=1 is the shared row where the upper skin meets the side.
            constexpr double InsetStart=.852,InsetEnd=1.156,InsetTip=92.7;
            constexpr int InsetColumns=34;
            const auto Garnish=[&](double S,double Start,double End,auto Limits) {
                constexpr int Rows=19,Cols=InsetColumns;
                const bool DeckSide=End<=1.;
                const auto Profile=[&](double R,double Across) {
                    const double T=Sat((R-InsetStart)/(InsetEnd-InsetStart));
                    const double Width=2.20*FMath::Pow(Sat(4.*T*(1.-T)),.72);
                    return InsetTip-19.16*T+Across*Width;
                };
                const auto Coord=[&](double Q,double R) {
                    return FVector(Q,S*FMath::Min(R,1.),1.-FMath::Max(0.,R-1.));
                };
                for(bool Aft:{false,true})
                {
                    PressPanel(*this,DeckSide?EPressFace::Deck:EPressFace::Side,Rows,Cols,
                        [&](int J,int K) {
                            const double R=FMath::Lerp(Start,End,J/double(Rows-1));
                            const FVector2D Span=Limits(R);
                            const double U=(S>0.?K:Cols-1-K)/double(Cols-1);
                            return Coord(Aft?FMath::Lerp(Span.X,Profile(R,-1.),U):
                                FMath::Lerp(Profile(R,1.),Span.Y,U),R);
                        },Paint);
                }
                // The leading roll and the rear edge both descend into the
                // same closed insert. Taper the floor to zero at both tips.
                const auto Section=[&](double Left,double Right,double Low,double High,FColor Colour) {
                    constexpr int Samples=5;
                    M.Patch(Rows,Samples,[&](int J,int K) {
                        const double R=FMath::Lerp(Start,End,J/double(Rows-1));
                        const double U=(S>0.?K:Samples-1-K)/double(Samples-1);
                        const FVector C=Coord(Profile(R,FMath::Lerp(Left,Right,U)),R);
                        const double T=Sat((R-InsetStart)/(InsetEnd-InsetStart));
                        const double Bevel=FMath::Lerp(Low,High,Ease(U));
                        const double Sink=Ease(6.*T)*Ease(6.*(1.-T))*Bevel;
                        const double Angle=1.56*Ease((R-.941)/.101);
                        const FVector Out=Z*FMath::Cos(Angle)+S*Y*FMath::Sin(Angle);
                        return Skin(C.X,C.Y,C.Z)-Out*Sink;
                    },Colour);
                };
                Section(-1.,-.61,0.,.32,Paint);
                Section(-.61,-.39,.32,1.0,Hide);
                Section(-.39,.39,1.0,1.0,Inlet);
                Section(.39,.61,1.0,.32,Hide);
                Section(.61,1.,.32,0.,Paint);
            };
            // Hood, rear deck and shoulder strips terminate on the glazing.
            const auto Deck=[&](double L,double R,double U,double V,int32 Rows,int32 Cols) {
                PressPanel(*this,EPressFace::Deck,Rows,Cols,[&](int J,int K) {
                    return FVector(FMath::Lerp(R,L,double(J)/(Rows-1)),FMath::Lerp(U,V,double(K)/(Cols-1)),1.);
                },Paint);
            };
            Deck(-D.Tail,-D.Hatch,-1.,1.,21,49);
            if(Id==0)
            {
                // Use the same stations as the two garnish patches at the seam.
                Deck(D.Cowl,InsetTip,-InsetStart,InsetStart,InsetColumns,49);
                Deck(InsetTip,D.Nose,-InsetStart,InsetStart,InsetColumns,49);
                for(double S:{-1.,1.})
                    Garnish(S,InsetStart,1.,[&](double){return FVector2D(D.Cowl,D.Nose);});
            }
            else if(Id==1) Deck(D.Cowl,D.Nose,-1.,1.,42,49);
            else
            {
                // The S650 extractor interrupts the hood skin instead of
                // painting vents on a flat sheet. The real unit is shallow.
                const double L=D.Nose-50.08, R=L+22.1, U=.347;
                Deck(D.Cowl,L,-1.,1.,26,65);
                Deck(R,D.Nose,-1.,1.,29,65);
                Deck(L,R,-1.,-U,14,29);
                Deck(L,R,U,1.,14,29);
                // The GT's extractor has a rolled, tapered shoulder,
                // a central rib and slats, not a square black opening.
                const auto Edge=[&](int K,bool Outside) {
                    const double A=K*(UE_DOUBLE_PI/32.);
                    const double Q=FMath::Cos(A), H=FMath::Sin(A);
                    if(Outside) {
                        const double Rho=FMath::Max(FMath::Abs(Q),FMath::Abs(H));
                        return FVector((L+R)*.5+(R-L)*.5*Q/Rho,U*H/Rho,1.);
                    }
                    const FVector2D UV=ApertureRay(Q,H,.253);
                    return FVector((L+R)*.5+10.12*UV.X,.319*(1.-.046*UV.X)*UV.Y,1.);
                };
                PressPanel(*this,EPressFace::Deck,4,64,[&](int J,int K){
                    return FMath::Lerp(Edge(K,true),Edge(K,false),J/3.);
                },Paint,true);
                M.Patch(5,64,[&](int J,int K){
                    constexpr double Lift[]={.0,.42,.95,.82,-1.73};
                    constexpr double Fraction[]={1.,.986,.941,.917,.866};
                    const FVector UV=Edge(K,false);
                    return Skin(FMath::Lerp((L+R)*.5,UV.X,Fraction[J]),UV.Y*Fraction[J])+Z*Lift[J];
                },Black,true);
                M.Patch(9,27,[&](int J,int K){
                    return Skin(FMath::Lerp(R-.83,L+.83,J/8.),.316*(K/13.-1.))-Z*1.69;
                },Inlet);
                for(int J=0;J<5;++J) M.Patch(4,25,[&](int I,int K){
                    const double H=K/12.-1.;
                    return Skin(L+4.54+J*3.46-I*.62,(.283-.005*J)*H)+Z*(.58-.49*I-.13*Sq(H));
                },FColor(49,52,55,151));
                for(int J=0;J<6;++J) M.Rod(Skin(L+1.48+J*3.17,0.)+Z*.57,
                    Skin(L+1.48+(J+1)*3.17,0.)+Z*.57,.58,Black,6);
            }
            for(double S:{-1.,1.})
            {
                Deck(-D.Hatch,D.Cowl,S>0.?Opening:-1.,S>0.?1.:-Opening,58,7);
                const auto SidePanel=[&](auto At,int Count,bool Well,bool RearCorner=false) {
                    const auto SideAt=[&](int K,double V) {
                        const FVector2D Line=At(S>0.?K:Count-1-K);
                        const double H=Section(Line.X,S).Z;
                        return FVector(Line.X,S,FMath::Lerp((Line.Y-14.)/(H-14.),1.,V));
                    };
                    const auto Edge=[&](int K,double V) {
                        const FVector P=SideAt(K,V);
                        return Skin(P.X,P.Y,P.Z);
                    };
                    if(RearCorner) {
                        // The rear undertray does not end at the body corner.
                        // Turn the same joint back along the flank in the
                        // original panel topology; no extra overlay sheet.
                        const auto TrayJoint=[&](int K){
                            const double U=(S>0.?1.-K/double(Count-1):K/double(Count-1));
                            const double Joint=CornerJoint();
                            return FMath::Lerp(.015,Joint,Ease((U-.032)/.968));
                        };
                        PressPanel(*this,EPressFace::Side,19,Count,[&](int J,int K){
                            return SideAt(K,FMath::Lerp(1.,TrayJoint(K),J/18.));
                        },Paint);
                        PressPanel(*this,EPressFace::Side,7,Count,[&](int J,int K){return SideAt(K,TrayJoint(K)*(1.-J/6.));},Carbon);
                        return;
                    }
                    if(!Well) {
                        PressPanel(*this,EPressFace::Side,22,Count,[&](int J,int K){return SideAt(K,1.-J/21.);},Paint);
                        return;
                    }
                    PressArch(*this,Count,[&](int K){return SideAt(K,0.);});
                    // The lip sits flush with the fender. Inside it a
                    // steered front wheel needs room both at the inside
                    // shoulder and at the crown under suspension load.
                    const bool Steered=Edge(0,0.).X>0.;
                    const double TubY=S*(Steered?48.6:54.);
                    M.Patch(Steered?4:3,Count,[&](int J,int K){
                        const FVector A=Edge(K,0.);
                        if(J==0) return A;
                        if(J==1) return A-S*Y*1.2;
                        if(Steered && J==2) {
                            const double Rise=Sat((A.Z-D.FrontR)/(D.FrontR+3.65));
                            return A-S*Y*9.5+Z*(2.85*Rise);
                        }
                        return FVector(A.X,TubY,A.Z);
                    },Black);
                    M.Patch(2,Count,[&](int J,int K) {
                        const FVector A=Edge(K,0.);
                        return FVector(A.X,TubY,J?13.25:A.Z);
                    },Inlet);
                };
                double Last=-D.Tail;
                constexpr double FrontDoorBottom=.142, RearDoorBottom=.252;
                const auto FrontJamb=[](double V) {
                    const double T=Sat((V-.105)/.895);
                    return 49.5-5.*T+2.2*FMath::Sin(T*UE_DOUBLE_PI);
                };
                const auto RearJamb=[](double V) {
                    struct FPick { double X,Q; };
                    static constexpr FPick Picks[]={
                        {.105,-49.5},{.27,-57.},{.55,-76.},{.81,-84.},{1.,-79.}
                    };
                    return BodyBuck::TStation<FPick>(Picks,UE_ARRAY_COUNT(Picks),V).Read(&FPick::Q);
                };
                const auto SupraDoorSide=[&](double End) {
                    constexpr double HalfGap=.2;
                    constexpr double BottomGap=.00525;
                    const auto Span=[&](double V,int K) {
                        const double Edges[]={Last,RearJamb(V)-HalfGap,RearJamb(V)+HalfGap,
                            FrontJamb(V)-HalfGap,FrontJamb(V)+HalfGap,End};
                        return Edges[K];
                    };
                    const auto Bottom=[&](int First,double U) {
                        if(First==2) return FMath::Lerp(RearDoorBottom,FrontDoorBottom,U);
                        return First<2?RearDoorBottom:FrontDoorBottom;
                    };
                    const auto Panel=[&](double Top,int Rows,int First,int Cols,bool bAbove) {
                        PressPanel(*this,EPressFace::Side,Rows,Cols,[&](int J,int K){
                            const double U=(S>0.?K:Cols-1-K)/double(Cols-1);
                            const double Line=Bottom(First,U);
                            const double V=bAbove
                                ? FMath::Lerp(Top,Line+(First==2?BottomGap:0.),J/double(Rows-1))
                                : FMath::Lerp(Line,0.,J/double(Rows-1));
                            const double Q=FMath::Lerp(Span(V,First),Span(V,First+1),U);
                            return FVector(Q,S,V);
                        },Paint);
                    };
                    for(int First:{0,2,4}) {
                        const double Top=First==4?2.-InsetEnd:1.;
                        Panel(Top,32,First,25,true);
                        Panel(0.,6,First,25,false);
                    }
                    M.Patch(4,25,[&](int J,int K) {
                        const double U=(S>0.?K:24-K)/24.;
                        const double Fraction[]={1.,.78,.22,0.};
                        const double V=Bottom(2,U)+BottomGap*Fraction[J];
                        const double Q=FMath::Lerp(Span(V,2),Span(V,3),U);
                        const double Depth=(J==1 || J==2)?.26:0.;
                        return Skin(Q,S,V)-S*Depth*Y;
                    },Hide);
                    Garnish(S,1.,InsetEnd,[&](double R){return FVector2D(Span(2.-R,4),End);});
                    for(int First:{1,3}) {
                        Panel(0.,6,First,2,false);
                        // Two cut edges and the recessed dark face between them.
                        M.Patch(32,4,[&](int J,int K) {
                            const double Line=Bottom(First,0.);
                            const double V=FMath::Lerp(1.,Line,J/31.);
                            const int Col=S>0.?K:3-K;
                            const double Q=Span(V,First+(Col>=2?1:0));
                            const double Depth=(Col==1 || Col==2)?.26*Ease((V-Line)/BottomGap):0.;
                            return Skin(Q,S,V)-S*Depth*Y;
                        },Hide);
                    }
                };
                const auto Straight=[&](double End) {
                    if(Id==0 && Last<0. && End>0.) SupraDoorSide(End);
                    else SidePanel([&](int K){return FVector2D(FMath::Lerp(Last,End,K/39.),14.);},
                        40,false,Last==-D.Tail);
                    Last=End;
                };
                for(double Axle:{-D.Axle,D.Axle})
                {
                    const double R=Axle<0.? D.RearR : D.FrontR;
                    const double Arc=R+3.65;
                    Straight(Axle-Arc-.95);
                    SidePanel([&](int K){
                        // Subdivide the two returns below hub height. Going
                        // straight from the sill to the hub in one 20 cm
                        // diagonal folded the curved shoulder into a fan.
                        const double Step=Sat((FMath::Abs(K-30)-24.)/6.);
                        // Six nearly equidistant returns on the GT land
                        // directly on the 21 horizontal side bands. Stagger
                        // the intervening samples, not the lip or its ends.
                        const double Fall=Step+(Id==2 && Axle>0.?-.078*Step*(1.-Step):0.);
                        const double A=FMath::Clamp(K-6,0,48)*UE_DOUBLE_PI/48.;
                        return FVector2D(Axle-(Arc+.95*Fall)*FMath::Cos(A),
                            FMath::Lerp(R+Arc*FMath::Sin(A)+ArchRise(A),14.,Fall));
                    },61,true);
                    Last=Axle+Arc+.95;
                }
                Straight(D.Nose);
                // Tapered rocker, mirror foot seated in the upper door,
                // two-piece mirror shell and recessed reflective insert.
                SillLip(*this,Id,S);
                MirrorAssembly(M,Id,Skin(Windows[Id].Foot-1.,S,.961),S,Paint);
                const FVector Latch=Skin(Windows[Id].Post+(Id==1?1.5:Id==2?13.:7.),S,Id==1?.815:.829);
                if(Id==1) {
                    M.Oval(Latch,{3.8,1.25,7.9},Hide,14);
                    M.Rod(Latch+Y*S-Z*5.7+X*1.44,Latch+Y*S+Z*6.34-X*.97,1.65,Steel,12,.84);
                } else {
                    const double Grow=Id==2?1.42:1.;
                    M.Oval(Latch,{8.5*Grow,1.2,2.},Black,12);
                    M.Oval(Latch+S*Y,{7.2*Grow,1.3,1.35},Paint,12);
                }
                if(Id!=0) for(double End:{-1.,1.})
                {
                    M.Patch(2,36,[&](int J,int K){
                        const double U=K/35.;
                        const double Q=End<0.? Windows[Id].Post-3.-6.*FMath::Sin(U*UE_DOUBLE_PI)
                            +(Id==1?25.:Id==2?16.:20.)*Sq(1.-U):
                            Id==1?57.+3.5*FMath::Sin(U*UE_DOUBLE_PI)-5.5*Sq(U):D.Cowl-4.*U;
                        return Skin(Q+.38*J,S,.105+.895*U)+S*Y*.24;
                    },Black);
                }
                if(Id!=0) M.Patch(2,46,[&](int J,int K){
                    const double Start=Windows[Id].Post-3.+(Id==1?25.:16.);
                    const double End=Id==1?57.:D.Cowl;
                    return Skin(FMath::Lerp(Start,End,K/45.),S,.105+.0055*J)+S*Y*.25;
                },Black);
                if(Id==0)
                {
                    // On the clamshell the parting line crosses the wing
                    // *below* its crown. It stops and restarts at the arch.
                    const auto Split=[&](double Q1,double Q2,double H1,double H2) {
                        M.Patch(2,26,[&](int J,int K){
                            const double T=(S>0.?K:25-K)/25.,Q=FMath::Lerp(Q1,Q2,T);
                            const double H=FMath::Lerp(H1,H2,T)+.44*(J-.5);
                            double Lo=.58,Hi=1.;
                            for(int I=0;I<12;++I){
                                const double V=.5*(Lo+Hi);
                                if(Skin(Q,S,V).Z<H) Lo=V; else Hi=V;
                            }
                            return Skin(Q,S,.5*(Lo+Hi))+.192*S*Y;
                        },Black);
                    };
                    Split(D.Nose,144.3,66.33,66.81);
                    const double End=FrontJamb(.74);
                    Split(102.9,End,68.14,Skin(End,S,.74).Z);
                }
                else if(Id==1)
                {
                    // Quarter marker and vertical inset handle on the Z.
                    M.Patch(4,17,[&](int J,int K){
                        const double U=K/16.;
                        return Skin(-D.Axle-42.-12.*U,S,.679+.015*J+.014*U)+Y*S*.38;
                    },FColor(128,14,22,101));
                }
                else
                {
                    M.Patch(17,4,[&](int J,int K){
                        const double T=J/16.;
                        return Skin(D.Axle+70.4-29.9*T+2.2*K,S,.264+.161*T)+Y*S*.25;
                    },FColor(183,89,17,87));
                    M.Patch(17,4,[&](int J,int K){
                        const double T=J/16.;
                        return Skin(-D.Axle-45.6+4.1*T-.6*K,S,.271+.155*T)+Y*S*.32;
                    },Ruby);
                    // 5.0 lettering behind the front wheel, read from outside.
                    const auto Flank=[&](double A,double H) {
                        const double Q=81.+S*A;
                        return Skin(Q,S,(69.+H-14.)/(Section(Q,S).Z-14.))+S*Y*.32;
                    };
                    const auto Text=[&](std::initializer_list<FVector2D> Path) {
                        for(auto P=Path.begin();P+1!=Path.end();++P)
                            M.Line(Flank(P->X,P->Y),Flank((P+1)->X,(P+1)->Y),S*Y,.92,Black);
                    };
                    Text({{-2.2,1.7},{-5.4,1.7},{-5.4,.1},{-2.2,.1},{-2.2,-1.7},{-5.6,-1.7}});
                    Text({{-.9,-1.6},{.2,-1.6}});
                    Text({{1.6,1.7},{5.2,1.7},{5.2,-1.7},{1.6,-1.7},{1.6,1.9}});
                    if(S<0.) M.Patch(2,44,[&](int J,int K){
                        const double Theta=K*UE_DOUBLE_PI/22.;
                        const double Radius=7.98+.39*J;
                        const double Q=-D.Axle-45.6+Radius*FMath::Cos(Theta);
                        const double H=(84.3+Radius*FMath::Sin(Theta)-14.)/(Section(Q,S).Z-14.);
                        return Skin(Q,S,H)+S*Y*.27;
                    },Hide,true);
                }
                // The liftback and the conventional trunk expose different
                // lengths of painted return past the base of the backlight.
                const auto ReturnLine=[&](double T){
                    const double Q=FMath::Lerp(-D.Hatch,-D.Tail+3.,T);
                    const double U=Id==0?.712-.222*Ease(T):Id==1?.772-.155*Ease(T):.689-.175*Sq(T);
                    return Skin(Q,S*U)+Z*.145;
                };
                for(int J=0;J<41;++J) M.Line(ReturnLine(J/41.),ReturnLine((J+1.)/41.),Z,.328,Black);
                // The arch reveal follows the true wheel boundary rather than
                // a painted torus. A narrow hem turns inward from its edge.
                for(double Axle:{-D.Axle,D.Axle})
                {
                    const double R=Axle<0.?D.RearR:D.FrontR;
                    M.Patch(4,49,[&](int J,int K){
                        const double Radius=R+3.65+(J==0?.0:J==1?.41:J==2?1.27:2.3);
                        const double Theta=K*UE_DOUBLE_PI/48.;
                        const double Q=Axle-Radius*FMath::Cos(Theta);
                        const double V=(R+Radius*FMath::Sin(Theta)+ArchRise(Theta)-14.)/(Section(Q,S).Z-14.);
                        return Skin(Q,S,V)+S*Y*(J==0?.0:J==1?.47:J==2?.36:.02);
                    },Paint);
                }
                // The long parting line turns around the front corner
                // and meets the same cut as the transverse seam.
                if(Id!=0) {
                    M.Patch(2,66,[&](int J,int K){
                        const double T=K/65.;
                        const double U=Id==1?.771-.0599*T:.809+.0285*T;
                        return Skin(FMath::Lerp(D.Cowl,D.Nose,T),(S*U+.0039*(J-.5)))+.157*Z;
                    },FColor(35,38,41,161));
                    M.Patch(2,19,[&](int J,int K){
                        const double T=(S>0.?K:18-K)/18.,Q=FMath::Lerp(D.Nose,D.Axle+18.7,T);
                        const double H=(Id==1?69.06:69.48)+.67*T+.32*(J-.5);
                        double L=.61,R=1.;
                        for(int I=0;I<12;++I){
                            const double V=.5*(L+R);
                            if(Skin(Q,S,V).Z<H) L=V; else R=V;
                        }
                        return Skin(Q,S,.5*(L+R))+.19*S*Y;
                    },Black);
                }
                {
                    // Bumper interface ends at the arch, not the ground.
                    M.Patch(2,16,[&](int J,int K){
                        const double U=K/15., V=.514+.126*U+.006*J;
                        const double R=D.RearR;
                        // Terminate on the *local* fender silhouette. Using
                        // the taller deck on the axle put the end of this
                        // seam inside the arch on a low A90 nose.
                        double ArchX=D.Axle+R;
                        for(int I=0;I<3;++I) {
                            const double H=Section(-ArchX,S).Z;
                            const double T=Sat((14.+(H-14.)*V-R)/(R+3.65));
                            ArchX=D.Axle+(R+3.65)*FMath::Sqrt(Sat(1.-Sq(T)));
                        }
                        const double Q=-FMath::Lerp(D.Tail,ArchX+1.12,U);
                        return Skin(Q,S,V)+.19*S*Y;
                    },Hide);
                }
            }
            Apron(*this,1.76);
            M.Loft({{-D.Axle-D.RearR-4.63,51.,12.,16.},{-D.Axle,53.,12.,16.},{0.,75.,12.,16.},
                {D.Axle,47.,12.,16.},{D.Axle+D.FrontR+4.63,48.,12.,16.}},Black,.23,16);
        }

        void Canopy()
        {
            const FColor RoofColour=Id==1 ? Black : Paint;
            const auto& Fit=BodyBuck::GlassFit[Id];
            const auto Roof=[&](double T,double U) {
                // The windshield header and hatch header curve toward
                // the pillars. A flat end plane left a vertical cut into
                // the roof in side view, especially on the short coupe.
                const double Cross=Sq(U);
                const double Q=FMath::Lerp(-D.Crown,D.Brow,T)+Fit.Header(T,U);
                // On the A90 the double bubble runs longitudinally and
                // blends out toward the windscreen and liftback header.
                const double Bubble=Id==0 ? 1.45*Bell(U/.29)*Sq(FMath::Sin(T*UE_DOUBLE_PI*.5)) : 0.;
                // Profile references put the ridge farther forward on
                // the Z and Mustang than on the shorter Supra cabin. Move
                // the crown without moving either glazing seam endpoint.
                const double Ridge=Id==0?.55:Id==1?.73:.688;
                const double Rise=T<Ridge ? (Ridge-T)/Ridge : (T-Ridge)/(1.-Ridge);
                const double WidthBow=Id==1?1.34:Id==2?1.62:2.;
                return FVector(Q,U*(D.Eave+WidthBow*FMath::Sin(T*UE_DOUBLE_PI)),
                    D.Height-((Id==1&&T>Ridge?2.85:Id==0?3.27:4.05)+1.73*Cross)*Sq(Rise)-3.08*Cross-1.98*Sq(Cross)-Bubble);
            };
            M.Patch(20,29,[&](int J,int K){return Roof(1.-J/19.,K/14.-1.);},RoofColour);
            M.Patch(15,23,[&](int J,int K){return Roof(J/14.,K/11.-1.)-Z*.84;},Fabric);
            // A90 side profiles put the backlight below its header-to-deck
            // chord. Fade the measured profile change into the C-pillar.
            const auto BacklightDrop=[&](double V){
                return Id==0?2.2*4.*V*(1.-V)*(1.-.76*Ease((V-.55)/.32)):0.;
            };
            for(double S:{-1.,1.})
            {
                const auto Rail=[&](double T,double Side) {
                    return Skin(FMath::Lerp(-D.Hatch,D.Cowl,T),Side*Opening);
                };
                const auto Wind=[&](double V,double U){
                    const FVector Foot=Skin(S>0.? D.Cowl : -D.Hatch,U*Opening);
                    const FVector TopPoint=Roof(S>0.?1.:0.,U);
                    const double Rise=Fit.Rise(V,S>0.?1.:0.)-(S<0.?BacklightDrop(V):0.);
                    return FMath::Lerp(Foot,TopPoint,V)+Z*Rise;
                };
                const auto Pane=[&](double V,double T) {
                    const double Bow=Fit.Rise(V,T)-BacklightDrop(V)*(1.-Ease(T/.28));
                    return FMath::Lerp(Rail(T,S),Roof(T,S),V)+Z*Bow+
                        S*Y*(1.7*4.*V*(1.-V)*4.*T*(1.-T));
                };
                SideLight(M,Glass,Id,S,Paint,Pane);
                if(Id==1)
                {
                    // Bright blade over the side glass, carried down the
                    // edge of the black hatch surround to the deck.
                    const auto Blade=[&](double T) {
                        const double A=Sat(T/.52),B=Sat((T-.52)/.48);
                        return Pane(FMath::Lerp(.945,.03,B),FMath::Lerp(.86,.035,A))+S*Y*.35;
                    };
                    for(int K=0;K<60;++K)
                        M.Rod(Blade(K/60.),Blade((K+1)/60.),1.15,FColor(206,211,215,116),8);
                    // Round Z medallion on the painted quarter.
                    double V=.2,T=.32;
                    for(int I=0;I<16;++I) {
                        const FVector P=Pane(V,T);
                        T=FMath::Clamp(T+.7*(-114.-P.X)/215.,.05,.6);
                        V=FMath::Clamp(V+.7*(102.5-P.Z)/38.,.02,.9);
                    }
                    const FVector Seat=Pane(V,T);
                    FVector N=FVector::CrossProduct(Pane(V+.01,T)-Pane(V-.01,T),Pane(V,T+.01)-Pane(V,T-.01)).GetSafeNormal();
                    if(N.Y*S<0.) N=-N;
                    FVector R=(S*X-N*(S*N.X)).GetSafeNormal();
                    FVector Up=FVector::CrossProduct(R,N); if(Up.Z<0.) Up=-Up;
                    M.Rod(Seat-N*.5,Seat+N*.42,3.1,Steel,32);
                    M.Rod(Seat,Seat+N*.55,2.65,Black,32);
                    const auto Letter=[&](double A,double B,double C,double E,double W) {
                        const FVector O=Seat+N*.66;
                        M.Line(O+R*A+Up*B,O+R*C+Up*E,N,W,Bright);
                    };
                    Letter(-1.3,.95,1.7,.95,.45); Letter(1.3,.85,-1.3,-.85,.6); Letter(-1.7,-.95,1.3,-.95,.45);
                }
                if(S>0.) CabinMirror(M,Wind(.959,0.),Id);
                const auto Trim=[&](double V) {
                    if(S>0.) return .963;
                    if(Id!=0) return Id==1?.852:.766;
                    // The lower corners turn in as the painted C-pillars
                    // broaden. The glass is widest beneath the roof header.
                    return .552+.064*FMath::Sqrt(Sat(V/.17))+.324*Ease(V/.74)
                        -.035*Ease((V-.85)/.15);
                };
                BodyBuck::LaminatedPane(Glass,20,43,[&](double V,double U){return Wind(V,S*Trim(V)*U);});
                BondedGlassMask(M,[&](double V,double U){return Wind(V,U*Trim(V));},S,
                    S<0.?.087:.047,S<0.?.084:.071);
                for(double Side:{-1.,1.})
                {
                    M.Patch(20,9,[&](int J,int K){
                        const double T=K/8., V=J/19.;
                        return Wind(V,Side*FMath::Lerp(Trim(V),1.,T))+Z*(.69*4.*T*(1.-T));
                    },Id==0 && S>0. ? Black : RoofColour);
                    for(int K=0;K<19;++K)
                        M.Rod(Wind(K/19.,Side*Trim(K/19.)),
                            Wind((K+1)/19.,Side*Trim((K+1)/19.)),.83,Black,6);
                }
                if(S<0.) RearStop(M,Stop,Wind,Id==1?.882:.864,Id==2?.343:.276);
                if(S<0.) for(int J=1;J<=9;++J)
                {
                    const double V=.024+J*.09;
                    M.Patch(2,27,[&](int R,int K){
                        return Wind(V+.0024*R,.94*Trim(V)*(K/13.-1.))-Z*.17;
                    },FColor(94,70,54,175));
                }
                if(S>0.) BodyBuck::ParkedWipers(M,Wind,false);
                for(double V:{0.,1.})
                {
                    for(int K=0;K<28;++K)
                    {
                        M.Rod(Wind(V,Trim(V)*(K/14.-1.)),Wind(V,Trim(V)*((K+1)/14.-1.)),
                            V>0.?.53:.83,Black,6);
                    }
                }
                for(int J=0;J<13;++J)
                {
                    for(double T:{0.,1.})
                        M.Rod(Pane(J/13.,T),Pane((J+1)/13.,T),1.04,RoofColour,8);
                }
            }
        }
        // Fronts are a single pressing. The aft cladding is divided
        // into tiles; the outside of each follows the bumper, while
        // the inside turns back into the light or tailpipe aperture.
        void Face(bool Front)
        {
            if(Front) {
                FCoupePress{Id}.Build(M,Optics,Paint);
                return;
            }
            constexpr double Sign=-1.;
            const double Q=-D.Tail;
            const auto Station=[&](double U,double V) {
                // The lower rear cladding wraps under the corners; only
                // displace interior rows so the sill and crown seams stay shut.
                const double T=FMath::Abs(U);
                const double Base=Id==0?.3:Id==1?.305:.311;
                const double Joint=Id==0 ? .416-.021*Ease((T-.524)/.172) :
                    Id==1 ? .509-.087*Ease((T-.258)/.105) : .267+.086*Ease((T-.373)/.129);
                const double Turn=Id==0 ? Ease((T-.854)/.120) :
                    Id==1 ? Ease((T-.676)/.261) : Ease((T-.79)/.122);
                const double Cover=FMath::Lerp(Joint,CornerJoint(),Turn)-Base;
                // The upper ramp must be long enough that its largest
                // derivative is below one, even at the Z plate opening.
                const double Fade=V<Base ? Ease(V/Base) : 1.-Ease((V-Base)/(Id==1?.332:.27));
                return FVector(Q,U,V+Cover*Fade);
            };
            const auto At=[&](double U,double V,double Depth) {
                const FVector C=Station(U,V);
                return Skin(C.X,C.Y,C.Z)-Sign*X*Depth;
            };
            enum EPort { Tail, Solid, Exhaust };
            const double LensPower=Id==0?.553:Id==1?.318:.246;
            const auto Cell=[&](double Left,double Right,double Bottom,double TopV,EPort Type) {
                const double S=Left+Right>0.? 1.:-1.;
                const bool IsLight=Type==Tail;
                const FColor Base=Bottom==0. ? Carbon :
                    Id==1 && Bottom>.6 && TopV<.97 ? Black:Paint;
                // Interpolate on the unpressed sheet, then turn the apron.
                // Interpolating two already displaced heights can fold a
                // thin triangle over itself at an outboard exhaust return.
                const auto Tile=[&](double H,double V) {
                    return FVector(Q,FMath::Lerp(Left,Right,.5+.5*H),FMath::Lerp(Bottom,TopV,.5+.5*V));
                };
                const auto Form=[&](const FVector& C){return Station(C.Y,C.Z);};
                if(Type==Solid) {
                    const bool Tooling=Bottom>0. && (Bottom<.55 || (Id==0 && Left*Right<0.));
                    // The S650 plate shelf has slanted, tightly rolled ends.
                    const int Fine=Id==2 && Tooling && Right-Left>1.1?2:1;
                    const int Cols=Tooling?(Right-Left>1.1?112*Fine+1:43):Right-Left>1.1?57:25;
                    const int Rows=Tooling?32*Fine+1:15;
                    PressPanel(*this,EPressFace::End,Rows,Cols,[&](int J,int K){
                        return Form(Tile(Sign*(2.*K/(Cols-1)-1.),2.*J/(Rows-1)-1.));
                    },Base);
                    return;
                }
                const double Width=Type==Exhaust?(Id==2?.66:.34):(Id==2?.921:Id==0?.957:.931);
                const double Height=Type==Exhaust?.58:(Id==0?.397:Id==1?.748:.48);
                const auto Aperture=[&](double U,double V) {
                    const double Out=U*S;
                    if(Type==Tail && Id==0)
                    {
                        // Taper the inboard point and drop the outboard heel.
                        // Its lower tangent flows into the vertical corner vent.
                        const double Warp=.921*Out-(.168-.058*Sq(Out))*V;
                        const double OuterShoulder=.37*Bell((Out-.54)/.47)*Ease((V+.24)/1.12);
                        const double Level=.082-.153*Out-.051*Sq(Out)+OuterShoulder
                            -.065*Ease((-Out-.44)/.48);
                        const double Span=.833+.402*Out+.153*Bell((Out-.36)/.481);
                        return Tile(S*Warp,Level+V*Height*Span);
                    }
                    if(Type==Tail && Id==2)
                    {
                        // Square lamp with a rounded outer end; only the
                        // edge beside the deck lid comes to a shallow point.
                        const double Point=.055*(1.-FMath::Abs(V))*Ease((-Out-.72)/.28);
                        return Tile(S*(.875*Out-.015-Point),.025*Out+V*Height*(1.-.104*Out));
                    }
                    const double A=U*Width,B=V*Height+(Type==Tail?.039*Out+.009:-.135);
                    // Keep the outer gasket in the same station as its optics.
                    return Tile(FMath::Clamp(A,-.994,.994),FMath::Clamp(B,-.994,.994));
                };
                const auto Inside=[&](double U,double V,double Depth) {
                    const FVector C=Form(Aperture(U,V));
                    return Skin(C.X,C.Y,C.Z)-Sign*X*Depth;
                };
                const double Power=Type==Exhaust ? (Id==2?.52:1.) : LensPower;
                constexpr int Slats=80;
                const auto Bore=[&](int K) {
                    const double A=Sign*2.*UE_DOUBLE_PI*K/Slats;
                    const double C=FMath::Cos(A),B=FMath::Sin(A);
                    return ApertureRay(C,B,Power);
                };
                const auto Loop=[&](int K,int Row) {
                    const FVector2D BoreUV=Bore(K);
                    const double Scale=Row==2?1.:Row==3?.945:Row==4?.91:.0;
                    const double Dp=Row==2?.26:Row==3?1.:IsLight?(Id==0?8.2:6.4):12.;
                    return Inside(BoreUV.X*Scale,BoreUV.Y*Scale,Dp);
                };
                // Interpolate on the die itself. Inferring the rim station
                // from its already formed Y,Z produced creases at the corners.
                PressPanel(*this,EPressFace::End,8,Slats,[&](int J,int K){
                    const double A=Sign*2.*UE_DOUBLE_PI*K/Slats;
                    const double C=FMath::Cos(A),B=FMath::Sin(A);
                    const double W=FMath::Max(FMath::Abs(C),FMath::Abs(B));
                    const FVector2D BoreUV=Bore(K);
                    const FVector Rim=Aperture(BoreUV.X,BoreUV.Y);
                    const double V=B/W;
                    return Form(FMath::Lerp(Tile(C/W,V),Rim,J/7.));
                },Base,true);
                M.Patch(2,Slats,[&](int J,int K){
                    const FVector2D BoreUV=Bore(K);
                    return Inside(BoreUV.X,BoreUV.Y,J*.26);
                },Black,true);
                M.Patch(2,Slats,[&](int J,int K){return Loop(K,J+2);},Type==Exhaust ? Hide : Black,true);
                M.Patch(2,Slats,[&](int J,int K){return Loop(K,J+3);},Type==Exhaust ? Black : Hide,true);
                const auto Cap=[&](FMesh& Part,int Ring,FVector CentrePoint,FColor Colour) {
                    const int Start=Part.P.Num();
                    Part.Vertex(CentrePoint,Sign*X,Colour);
                    for(int K=0;K<Slats;++K) Part.Vertex(Loop(K,Ring),Sign*X,Colour);
                    for(int K=0;K<Slats;++K) Part.Tri(Start,Start+1+K,Start+1+(K+1)%Slats);
                };
                Cap(M,4,Loop(0,5),Inlet);
                if(IsLight)
                {
                    Optics.Lens(Id==0,Sign*X,[&](double U,double V){return Inside(U,V,0.);},
                        LensPower,.26,Id==0?1.12:.74,Slats);
                    // A deep backplate with dark red return facets surrounds
                    // the narrower running/brake channels. No daylight emitters.
                    M.Patch(6,64,[&](int J,int K){
                        const double A=Sign*2.*UE_DOUBLE_PI*K/64., R=.931-.136*J;
                        return Inside(FMesh::Round(FMath::Cos(A),LensPower)*R,
                            FMesh::Round(FMath::Sin(A),LensPower)*R,(Id==0?5.63:4.11)+.36*Sq(R));
                    },Id==2?FColor(17,15,17,66):Id==1?FColor(24,19,21,66):FColor(87,11,22,66),true);
                    if(Id==2) for(double U:{-.604,-.022,.557}) {
                        // Three upright bars, one broad bevelled face each,
                        // with the tops leaning towards the deck lid.
                        const auto Blade=[&](double T,double W,double Depth) {
                            return Inside(S*(U-.057*T+W*.17),T*.862,Depth);
                        };
                        M.Patch(19,7,[&](int J,int K){
                            const double W=K/3.-1.;
                            return Blade(J/9.-1.,W,2.26+.77*Sq(W));
                        },Ruby);
                        Stop.Patch(19,7,[&](int J,int K){
                            const double W=.787*(K/3.-1.);
                            return Blade(.938*(J/9.-1.),W,1.88+.77*Sq(W));
                        },Hot);
                        // Clear reversing element in the dark gap outboard of each bar.
                        Optics.Reflectors.Patch(9,5,[&](int J,int K){
                            const double T=FMath::Lerp(-.80,-.02,J/8.),W=K/2.-1.;
                            return Inside(S*(U+.291-.057*T+.072*W),T*.862,3.3+.35*Sq(W));
                        },FColor(188,194,200,119));
                        for(double Edge:{-1.,1.}) M.Patch(19,3,[&](int J,int K){
                            return Blade(J/9.-1.,Edge*(1.+.044*K),3.03+.58*K);
                        },FColor(76,8,17,83));
                    }
                    else if(Id==1) {
                        // Behind the smoked cover: two short red blocks beside
                        // the hatch, two long hollow outlines outboard and a
                        // clear row along the bottom edge.
                        const auto Bar=[&](double A,double B,double V,double H,double Inset,double Depth,int K) {
                            // Inset is in cm on both axes, so the outline
                            // keeps one thickness round the narrow ends.
                            const double T=2.*UE_DOUBLE_PI*K/40.;
                            const double W=FMath::Max(.004,B-Inset/23.), L=FMath::Max(.004,H-Inset/8.);
                            return Inside(S*(A+W*FMesh::Round(FMath::Cos(T),.37)),
                                V+L*FMesh::Round(FMath::Sin(T),.53),Depth);
                        };
                        const auto Block=[&](double A,double B,double V,double H,FColor Tint) {
                            M.Patch(4,40,[&](int J,int K){
                                const double In[]={0.,.13,.26,1.2},Dp[]={3.5,2.62,2.5,2.46};
                                return Bar(A,B,V,H,In[J],Dp[J],K);
                            },Tint,true);
                        };
                        for(double V:{.32,-.24})
                        {
                            Block(-.60,.33,V,.15,FColor(196,30,28,52));
                            M.Patch(4,40,[&](int J,int K){
                                const double In[]={0.,.13,.48,.62},Dp[]={3.5,2.64,2.64,3.4};
                                return Bar(.315,.515,V,.15,In[J],Dp[J],K);
                            },FColor(112,22,30,57),true);
                            Stop.Patch(2,40,[&](int J,int K){
                                return Bar(.315,.515,V,.15,J?.13:.48,2.24,K);
                            },Hot,true);
                        }
                        const FColor Reverse(112,117,120,70);
                        Block(-.60,.33,-.70,.088,Reverse);
                        Block(.315,.515,-.70,.088,Reverse);
                    }
                    else {
                        // The inner blade narrows toward the hatch. Leave a
                        // visible gap between the blade and the outer guide.
                        const auto Blade=[&](int J,int K,double Depth) {
                            const double T=K/22.,Across=J/2.-1.;
                            const double Edge=.022+.116*Ease(T/.24)*Ease((1.-T)/.14);
                            return Inside(S*FMath::Lerp(-.875,-.212,T),
                                FMath::Lerp(.041,.158,T)+Across*Edge,Depth);
                        };
                        M.Patch(5,23,[&](int J,int K){return Blade(J,K,4.21);},Ruby);
                        Stop.Patch(5,23,[&](int J,int K){return Blade(J,K,3.94);},Hot);
                        // Tail light, always on below the brake level. An unlit
                        // red lens on the sunny side alone looked like one lamp working.
                        const FColor Tail(170,9,8,19);
                        M.Patch(5,23,[&](int J,int K){return Blade(J,K,4.05);},Tail);

                        // Broad top, rounded outside heel and a swept lower
                        // edge rising to the narrow end nearest the hatch.
                        static const FVector2D Guide[]={
                            {-.142,.575},{.124,.639},{.470,.628},{.664,.530},
                            {.800,.205},{.876,-.370},{.819,-.608},
                            {.569,-.610},{.305,-.427},{.072,-.173},{-.089,.155}
                        };
                        constexpr int SamplesPerSpan=6;
                        constexpr int GuideCount=UE_ARRAY_COUNT(Guide);
                        constexpr int Samples=GuideCount*SamplesPerSpan;
                        const FVector2D Centre(.405,.051);
                        const auto LightGuide=[&](int K,double Radius,double Depth) {
                            if(S<0.) K=(Samples-K)%Samples;
                            const int I=K/SamplesPerSpan;
                            const FVector2D& P=Guide[I];
                            const FVector2D& Q=Guide[(I+1)%GuideCount];
                            const FVector2D Before=Guide[(I+GuideCount-1)%GuideCount];
                            const FVector2D After=Guide[(I+2)%GuideCount];
                            const FVector2D Rim=FMath::CubicInterp(P,.38*(Q-Before),Q,.38*(After-P),
                                (K%SamplesPerSpan)/double(SamplesPerSpan));
                            const FVector2D UV=FMath::Lerp(Centre,Rim,Radius);
                            return Inside(S*UV.X,UV.Y,Depth);
                        };
                        M.Patch(4,Samples,[&](int J,int K){
                            const double R[]={1.,.974,.557,.531},Dp[]={4.87,3.96,3.96,4.9};
                            return LightGuide(K,R[J],Dp[J]);
                        },Ruby,true);
                        Stop.Patch(2,Samples,[&](int J,int K){
                            return LightGuide(K,J?.953:.574,3.75);
                        },Hot,true);
                        M.Patch(2,Samples,[&](int J,int K){
                            return LightGuide(K,J?.953:.574,3.86);
                        },Tail,true);
                        const FVector Join=Aperture(.927*S,-.452);
                        M.Patch(7,35,[&](int J,int K){
                            const double T=K/34.,V=J/3.-1.;
                            const double W=.017+.011*FMath::Sin(UE_DOUBLE_PI*T)-.009*Sq(T);
                            const double U=FMath::Lerp(S*Join.Y,.968,T)+.015*FMath::Sin(UE_DOUBLE_PI*T);
                            return At(S*(U+W*V),FMath::Lerp(Join.Z,.381,T),-.411-.26*Sq(V));
                        },Black);
                    }
                }
                else if(Type==Exhaust)
                {
                    // Separate rolled stainless tailpipes in a carbon recess,
                    // not a hole with a bright edge painted in body colour.
                    const int Pipes=Id==2?2:1;
                    for(int K=0;K<Pipes;++K)
                    {
                        const double U=Pipes==2?(K?.47:-.47):0.;
                        const auto Centre=Inside(U,0.,Id==0?-2.2:Id==1?-1.48:-1.36);
                        const double R=Pipes==2?4.01:Id==1?5.7:5.49;
                        const auto Pipe=[&](int J,int L){
                            const double A=L*2.*UE_DOUBLE_PI/32.;
                            const double Radii[]={R-.32,R,R-.12,R-.72,R-.91};
                            const double Depth[]={10.,.7,.03,.03,12.};
                            return Centre+X*(Depth[J]+.72*FMath::Cos(A)*S)+
                                (Y*FMath::Cos(A)+Z*FMath::Sin(A))*Radii[J];
                        };
                        M.Patch(3,32,[&](int J,int L){return Pipe(J,L);},Steel,true);
                        M.Patch(2,32,[&](int J,int L){return Pipe(J+2,L);},Id==0?Bright:Steel,true);
                        M.Patch(2,32,[&](int J,int L){return Pipe(J+3,L);},Black,true);
                    }
                }
            };
            const double Band=Id==2?.542:Id==1?.65:.608;
            const double TopBand=Id==1?.9:1.;
            const double Split=Id==0?.408:Id==1?.36:.47;
            const double Centre=Id==0?.258:Id==1?.452:.467;
            const double Lower=Id==0?.300:Id==1?.305:.311;
            Cell(-Split,Split,0.,Lower,Solid);
            Cell(-1.,1.,Lower,Band,Solid);
            Cell(-Centre,Centre,Band,TopBand,Solid);
            if(TopBand<1.) Cell(-1.,1.,TopBand,1.,Solid);
            for(double S:{-1.,1.})
            {
                Cell(S>0.?Split:-1.,S>0.?1.:-Split,0.,Lower,Exhaust);
                Cell(S>0.?Centre:-1.,S>0.?1.:-Centre,Band,TopBand,Tail);
            }
            // Raised deck roll, plate carrier, reflector blades and a
            // shaped lower valance. Keep the two exhaust bores uncapped.
            // Curl the painted deck into the tail instead of putting a
            // dead-straight extruded blade over the entire upper panel.
            // The Supra's roll is part of Skin already. A second painted
            // sheet crosses that skin where the deflection changes sign.
            if(Id==1) M.Patch(8,61,[&](int J,int K){
                // RZ34 ducktail: a flat blade that kicks up over the lamp
                // band, with a square trailing edge and chamfered ends.
                const double T=K/30.-1.,Wrap=1.-Ease((FMath::Abs(T)-.84)/.16);
                const double Dist[]={27.,19.,11.,4.,-1.2,-1.6,-1.,1.6};
                const double Rise[]={.05,.9,2.5,4.5,6.2,5.9,3.4,.05};
                return Skin(Q+Dist[J],.87*T)+Z*(.05+Rise[J]*Wrap);
            },Paint);
            if(Id==2) M.Patch(7,55,[&](int J,int K){
                const double U=.928*(K/27.-1.), V=J/6., Wrap=1.-.947*Sq(Sq(U/.928));
                const double Rise=2.08;
                return Skin(Q+(11.55-11.72*V)*Wrap,U)+Z*((.091+Rise*FMath::Sin(V*UE_DOUBLE_PI))*Wrap);
            },Paint);
            if(Id==0) {
                // End the liftback cut at the inboard point of the lamp.
                for(double S:{-1.,1.}) M.Patch(2,24,[&](int J,int K){
                    const double U=.295*K/23.;
                    const double Cut=.75+.056*Ease((U-.067)/.278);
                    return At(U*S,Cut+.0051*J,-.28);
                },Hide);
                const double HatchLine=At(0.,.75,0.).Z;
                const auto BadgeSurface=[&](double W,double H){
                    double Bottom=.15,Top=.98;
                    FVector Seat;
                    for(int I=0;I<14;++I)
                    {
                        const double V=(Bottom+Top)*.5;
                        double Left=-.8,Right=.8;
                        for(int J=0;J<14;++J)
                        {
                            const double U=(Left+Right)*.5;
                            Seat=At(U,V,0.);
                            if(Seat.Y<W) Left=U;
                            else Right=U;
                        }
                        if(Seat.Z<HatchLine+H) Bottom=V;
                        else Top=V;
                    }
                    return Seat;
                };
                SupraToyotaBadge(M,[&](double W,double H){return BadgeSurface(W,H+8.5);},
                    -1.,12.4,7.0);
                SupraRearLettering(M,BadgeSurface);
            }
            if(Id==1) {
                // RZ34: horizontal lower hatch seal turns up at the
                // sides of the black lamps, over a trapezoidal plate bridge.
                M.Patch(3,77,[&](int J,int K) {
                    const double U=K/38.-1.;
                    return At(.948*U,.645+.0036*J+.012*Sq(Sq(U)),-.31);
                },Hide);
                for(double S:{-1.,1.}) M.Patch(3,38,[&](int J,int K){
                    const double U=K/37.;
                    return At(S*(.22+.587*U),.292+.011*J-.012*Sq(U),-.59-.46*(J==1));
                },Black);
            }
            if(Id==2) {
                M.Patch(4,79,[&](int J,int K){
                    const double U=.5*(K/39.-1.);
                    const double Level=.551+.108*Ease((FMath::Abs(U)-.352)/.148);
                    return At(U,Level+J*.0036,-.33);
                },Hide);
                // Raised blade over the deck with an open centre and
                // separate supports on the GT Performance Package.
                const auto Wing=[&](double U,double T,double Lift) {
                    const double End=Ease((FMath::Abs(U)-.69)/.18);
                    const double Station=Q+FMath::Lerp(40.-9.*End,7.-3.*End,T);
                    return Skin(Station,U)+Z*(Lift+7.8-5.9*End-1.3*T);
                };
                for(double Side:{-1.,1.}) M.Patch(11,55,[&](int J,int K) {
                    const double T=J/10.,U=Side*.872*(K/27.-1.);
                    return Wing(U,T,Side*.8*FMath::Sin(T*UE_DOUBLE_PI*.5));
                },Black);
                for(double Side:{-1.,1.}) M.Patch(11,3,[&](int J,int K) {
                    const double T=J/10.,Lift=Side*(1-K)*.8*FMath::Sin(T*UE_DOUBLE_PI*.5);
                    return Wing(Side*.872,T,Lift);
                },Black);
                for(double U:{-.832,-.166,.166,.832}) {
                    M.Patch(7,12,[&](int J,int K) {
                        const double V=J/6., A=K*UE_DOUBLE_PI/6.;
                        const double T=.63+.19*FMath::Sin(A);
                        const double W=U+(FMath::Abs(U)>.5?.034:.017)*FMath::Cos(A);
                        const FVector Seat=Skin(Q+FMath::Lerp(40.,7.,T),W)-Z*.28;
                        const double Lower=-.8*FMath::Sin(T*UE_DOUBLE_PI*.5);
                        return FMath::Lerp(Seat,Wing(W,T,Lower+.06),V);
                    },Black,true);
                }
            }
            PlatePos=PlateSeat(M,D,Id);
            // Undertrays are not interchangeable: the A90 has a short
            // central light in a tall cut-out, the Z a continuous low
            // bridge and the S650 a splayed return round a long clear lens.
            const double Bed=Id==0?.224:Id==1?.352:.457;
            M.Patch(14,51,[&](int J,int K) {
                const double T=K/25.-1.,V=J/13.;
                const double High=Id==0?.236-.114*Ease((FMath::Abs(T)-.66)/.32):
                    Id==1?.104-.043*Sq(Sq(T)):.182-.128*Ease((FMath::Abs(T)-.757)/.239);
                const double Roll=1.-Ease((FMath::Abs(T)-.706)/.294);
                const double Width=Id==0?Bed*FMath::Lerp(.68,1.,Ease(V)):Bed;
                return At(T*Width,High*V,-.38-1.06*Sq(1.-V)*Roll)
                    -Z*((Id==1?1.4:2.63)*Sq(1.-V)*Roll);
            },Inlet);
            if(Id==0) {
                // Unlit reverse/fog pod: individual elements behind the
                // dark bezel. Do not emit a permanent solid red rectangle.
                M.Patch(9,33,[&](int J,int K) {
                    const double U=K/16.-1.,V=J/8.;
                    return At(U*(.064+.047*V),.109+.125*V,-1.61-.25*FMath::Sin(UE_DOUBLE_PI*V));
                },Black);
                // A separate clear blade sits above the dot array, inside
                // the upper edge of the central diffuser pocket.
                const auto CentreBlade=[&](double U,double V,bool bLens) {
                    const double Taper=1.-.72*Sq(Sq(Sq(U)));
                    const double W=bLens?.150:.171;
                    const double H=bLens?.011:.018;
                    return At(W*U,.277-.005*Sq(U)+V*H*Taper,
                        bLens?-1.70-.08*(1.-Sq(V)):-1.44-.16*(1.-Sq(V)));
                };
                M.Patch(7,39,[&](int J,int K){
                    return CentreBlade(K/19.-1.,J/3.-1.,false);
                },Black);
                M.Patch(7,39,[&](int J,int K){
                    return CentreBlade(K/19.-1.,J/3.-1.,true);
                },FColor(183,193,204,132));
                // Toyota's rear and detail views agree on the row tapers
                // within the allowed image-ratio error. Start at the bottom.
                constexpr double RowSpanRatio[]={.810,.915,.970,1.};
                for(int J=0;J<4;++J) for(int K=-2;K<=2;++K) {
                    const FVector C=At(.031*RowSpanRatio[J]*K,.132+.026*J,-1.95);
                    M.Rod(C+.18*X,C-.19*X,.6,Steel,8,.86);
                }
            }
            if(Id==2) {
                const double Edge=.232;
                const double V0=.081;
                M.Patch(7,25,[&](int J,int K){
                    const double T=K/12.-1.,V=J/6.;
                    return At(T*Edge*(.873+.127*V),
                        V0+.063*V,-1.23-.55*FMath::Sin(UE_DOUBLE_PI*V));
                },FColor(133,149,162,108));
                for(int K=-5;K<=5;++K) {
                    const double U=Edge*K/6.4;
                    M.Line(At(U,V0+.019,-1.81),At(U,V0+.047,-1.82),-X,.48,Steel);
                }
            }
            for(double S:{-1.,1.})
            {
                // Black mouldings around the reflector blades. The Z has
                // lateral markers at the wing instead of these bars.
                if(Id!=1) for(int L=0;L<2;++L){
                    M.Patch(5,23,[&](int J,int K) {
                        const double U=K/22.,V=J/4.;
                        const double W=(L?.012:.0225)*(.64+.36*FMath::Sin(U*UE_DOUBLE_PI));
                        const double Span=Id==2?(L?.234:.272):(L?.305:.343);
                        return At(S*((Id==2?.556:.516)+(L?.019:.0)+Span*U),
                            (Id==2?.274-.028*Sq(U):.255-.006*Sq(U))+(V*2.-1.)*W,
                            (L?-1.2:-.59)-.27*FMath::Sin(V*UE_DOUBLE_PI));
                    },L?Ruby:Black);
                }
                if(Id==0) {
                    // The small centre pocket tapers down around the lamp;
                    // keep the side walls well inboard of the tailpipes.
                    M.Patch(13,7,[&](int J,int K){
                        const double T=J/12.,V=K/6.;
                        return At(S*(.143+.069*Ease(T)+.026*V),.025+.226*T,
                            -.66-1.23*FMath::Sin(V*UE_DOUBLE_PI)*(1.-Sq(T)))-2.6*Z*Sq(1.-T);
                    },Hide);
                }
                if(Id==1) M.Patch(6,53,[&](int J,int K){
                    const double U=K/52.,V=J/5.;
                    return At(S*.922*U,.011+.026*V,-1.-3.3*FMath::Sin(V*UE_DOUBLE_PI)*Ease((U-.25)/.58));
                },Black);
                if(Id==2) M.Patch(9,48,[&](int J,int K){
                    const double U=K/47.,V=J/8.;
                    return At(S*.499*U,.045+.021*V+.151*Ease((U-.602)/.381),-1.13-2.7*FMath::Sin(V*UE_DOUBLE_PI));
                },Carbon);
            }
            {
                // The axle spacing locates the short rear overhang.
                // Redeploy its surplus to the nose while retaining the
                // physical overall length, plate, optics, wheel openings
                // and cabin as a unit. Compress only the interval aft of
                // the wheel tub. Normals follow the inverse transpose.
                const double Delta=Id==0?9.48:Id==1?2.811:-1.2,A=D.Axle+40.5,B=220.;
                const auto Return=[&](FMesh& Part){
                    for(int32 I=0;I<Part.P.Num();++I){
                        auto& P=Part.P[I];
                        if(P.X>=-A) continue;
                        const double T=Sat((-P.X-A)/(B-A));
                        P.X+=Delta*Ease(T);
                        auto& N=Part.N[I];
                        N.X/=1.-Delta*6.*T*(1.-T)/(B-A);
                        N=N.GetSafeNormal();
                    }
                };
                Return(M); Return(Optics.Garnet); Return(Optics.Reflectors); Return(Stop);
                PlatePos.X+=Delta*Ease((-PlatePos.X-A)/(B-A));
            }
        }

        void Cabin()
        {
            const FColor Seat=Id==1 ? FColor(45,79,123,190) : Id==2 ? FColor(104,42,47,183) : Hide;
            const FColor Upholstery=Id==0?FColor(57,59,63,222):Id==1?FColor(33,44,65,218):FColor(76,40,46,214);
            // Open footwells, parcel shelf behind the seats, padded door liners.
            M.Loft({{-106.,52.,15.,78.},{-86.,52.,15.,76.},{-82.,63.,17.,69.}},Fabric,.24,16);
            M.Loft({{-90.,56.,15.,20.},{0.,79.,15.,20.},{84.,57.,15.,20.}},Fabric,.25,12);
            for(double S:{-1.,1.})
            {
                const double Y0=S*37.;
                M.Loft({{-81.,7.,17.,80.,S*70.},{-36.,5.,17.,80.,S*72.},
                    {33.,5.,17.,81.,S*73.},{77.,6.,17.,77.,S*69.}},Hide,.38,12);
                M.Rod({-48.,S*70.,59.},{20.,S*70.,62.},2.5,Seat,10);
                M.Rod({1.,S*69.,72.},{14.,S*69.,75.},.9,Steel,10);
                M.Loft({{-63.,18.,20.,39.,Y0},{-42.,23.,22.,40.,Y0},{-5.,23.,26.,41.,Y0},
                    {0.,19.,32.,39.,Y0}},Seat,.43,20);
                const auto SeatBack=[&](double T,double U)
                {
                    const double R=FMath::Abs(U);
                    const double B=Id==2?20.7:Id==1?18.3:18.9;
                    const double W=B+3.3*Bell((T-.67)/.19)-4.8*Sq(T);
                    const double Cushion=3.5*Sq(R)+2.32*Bell((R-.782)/.169);
                    return FVector(-48.-16.2*T+Cushion+1.3*Bell((T-.37)/.184),
                        Y0+W*U,38.3+T*(Id==2?50.8:48.7)-1.64*Sq(Sq(R)));
                };
                M.Patch(23,27,[&](int J,int K){return SeatBack(J/22.,1.-K/13.);},Upholstery);
                M.Patch(23,27,[&](int J,int K){return SeatBack(J/22.,K/13.-1.)-X*(8.+1.7*(1.-Sq(K/13.-1.)));},Hide);
                for(double Edge:{-1.,1.})
                {
                    M.Patch(23,9,[&](int J,int K){
                        const double U=K/8.;
                        return SeatBack(J/22.,Edge*(.66+.34*U))+X*(.23+1.55*FMath::Sin(U*UE_DOUBLE_PI));
                    },Seat);
                    M.Patch(23,9,[&](int J,int K){
                        return SeatBack(J/22.,Edge*(1.-K/8.))-X*(8.*FMath::Sin(UE_DOUBLE_PI*.5*K/8.));
                    },Hide);
                    for(int J=0;J<22;++J)
                        M.Rod(SeatBack(J/22.,Edge*.66)+.25*X,
                              SeatBack((J+1)/22.,Edge*.66)+.25*X,.116,Fabric,5);
                    M.Rod({-64.,Y0+Edge*5.7,85.},{-66.,Y0+Edge*5.7,102.},.70,Steel,8);
                }
                for(int Band=0;Band<3;++Band) {
                    const double T=.215+Band*(Id==2?.228:.207);
                    M.Patch(3,22,[&](int J,int K){
                        const double U=1.17*(K/21.-.5);
                        return SeatBack(T+.024*Sq(U)+J*.007,U)+X*(J==1?.084:.205);
                    },Id==2?FColor(67,40,43,178):Hide);
                }
                for(double T:{0.,1.})
                    M.Patch(6,27,[&](int J,int K){return SeatBack(T,K/13.-1.)-X*(J*1.5);},Seat);
                const double Head=Id==2?99.:Id==1?97.3:99.;
                M.Loft({{-71.6,10.2,Head-7.,Head+7.1,Y0},{-69.5,13.2,Head-8.2,Head+8.2,Y0},
                    {-62.1,12.,Head-8.0,Head+7.7,Y0},{-60.37,10.4,Head-6.9,Head+6.6,Y0}},Seat,.44,24);
                M.Loft({{-60.3,9.65,Head-6.1,Head+6.1,Y0},{-59.87,8.9,Head-5.26,Head+5.31,Y0}},Upholstery,.54,20);
            }
            // A road fastback has a rear bench; the two-seaters instead
            // have a storage finish immediately behind the seat backs.
            if(Id==2)
            {
                for(double SeatY:{-28.,28.})
                {
                    M.Loft({{-115.,17.,29.,60.,SeatY},{-110.,23.,28.,64.,SeatY},
                           {-95.,23.,25.,50.,SeatY},{-89.,18.,26.,38.,SeatY}},Seat,.33,18);
                    M.Loft({{-117.,15.,60.,74.,SeatY},{-114.,16.,59.,74.5,SeatY},
                           {-109.,14.,59.,71.,SeatY}},Seat,.36,20);
                }
            }
            // Firewall and kick panels keep the footwells closed at full freelook.
            M.Loft({{55.,71.,15.,64.},{73.,60.,15.,67.}},Fabric,.25,20);
            DashboardPad(M,Id,Hide,[&](double U){return Skin(D.Cowl,U*Opening);});
            for(double S:{-1.,1.})
                M.Loft({{-75.,8.,15.,24.,S*65.},{10.,8.,15.,24.,S*67.},
                    {54.,9.,15.,35.,S*64.},{72.,6.,15.,54.,S*60.}},Fabric,.38,12);
            for(double S:{-1.,1.})
            {
                M.Patch(2,30,[&](int J,int K) {
                    const double Q=FMath::Lerp(-85.,D.Cowl,K/29.);
                    return J ? Skin(Q,S*Opening) : FVector(Q,S*69.,79.);
                },Hide);
            }
            // Close the luggage shelf and the narrow returns up to the
            // C-pillars; no view from the backlight into the wheel wells.
            M.Patch(13,41,[&](int J,int K) {
                const double T=J/12., U=K/20.-1.;
                const FVector Front(-84.,U*69.,73.8-2.1*Sq(U));
                return FMath::Lerp(Front,Skin(-D.Hatch,U*Opening),T)-Z*(4.*T*(1.-T));
            },Fabric);
            for(double S:{-1.,1.})
                M.Patch(2,28,[&](int J,int K){
                    const double T=K/27.;
                    const FVector A=Skin(-D.Hatch,S*Opening);
                    return J ? Skin(FMath::Lerp(-84.,-D.Hatch,T),S*Opening) :
                        FMath::Lerp(FVector(-84.,S*69.,71.7),A,T)-Z*(.114+4.*T*(1.-T));
                },Hide);
            // Console, gear gaiter, selector and twin cup wells.
            M.Loft({{-69.,10.,16.,43.},{-25.,11.,16.,47.},{8.,12.,16.,45.},
                {35.,14.,16.,61.},{51.,16.,16.,70.}},Hide,.36,12);
            for(double T:{-1.,1.})
                M.Rod({-37.,T*9.,46.},{12.,T*10.,45.},.55,Steel);
            for(double X0:{-26.,-15.})
            {
                M.Rod({X0,0.,45.7},{X0,0.,47.8},4.95,Hide,24);
                M.Rod({X0,0.,47.84},{X0,0.,47.98},4.35,Inlet,24);
            }
            if(Id==0)
            {
                M.Loft({{-2.,4.2,45.,49.},{3.,3.1,45.,52.},{8.,2.4,45.,48.}},Black,.38,12);
                M.Loft({{-.6,1.9,50.,58.},{3.,2.5,48.,58.},{5.,1.7,49.,56.}},Hide,.4,16);
                M.Rod({-.31,0.,54.},{-.39,0.,57.},.74,Steel);
                M.Oval({-3.,7.,46.9},{3.32,3.26,1.53},Steel,16);
                M.Oval({-3.,7.,47.68},{3.12,3.05,1.07},Screen,16);
            }
            else
            {
                M.Oval({5.,0.,45.},{7.,7.,4.},Black,12);
                ConsoleArt::SelectorBoot(M,{5.,0.,47.5},{4.24,0.,53.61},5.06,Id==1?Seat:Steel);
            }

            // Door-to-door fascia; a broad stitched bolster on the Z,
            // aluminium horizon in the Supra, double brow on the Mustang.
            const FColor Accent=Id==1?Seat:Id==0?FColor(122,127,132,110):FColor(89,96,102,95);
            M.Patch(5,47,[&](int J,int K){
                const double U=K/23.-1.;
                const double Curve=Id==0 ? 1.6*U : Id==1 ? -4.*Bell(U/.245) : 2.66*Ease((U-.55)/.28);
                return FVector(25.8+3.4*Sq(U)-1.18*FMath::Sin(J*UE_DOUBLE_PI/4.),63.4*U,
                    62.7+Curve+J*(Id==1?1.4:.86));
            },Accent);
            for(int K=0;K<44;++K)
            {
                const auto Arc=[&](double U) {
                    return FVector(25.17+3.4*Sq(U),U*63.4,Id==2?66.2+2.66*Ease((U-.55)/.28):
                        Id==1?68.6-4.*Bell(U/.245):66.34+1.6*U);
                };
                M.Rod(Arc(K/22.-1.),Arc((K+1)/22.-1.),Id==1?.11:.21,Id==1?Fabric:Bright,5);
            }
            PassengerPanel(M,Id);
            if(Id!=2) {
                M.Loft({{20.4,12.6,72.,86.,-37.},{24.,14.1,72.,87.,-37.},{32.,13.,73.,84.,-37.}},Black,.35,20);
                M.Loft({{20.11,11.4,73.,85.,-37.},{20.55,11.8,72.,86.,-37.}},Screen,.31,20);
            }
            const double FaceX=Id==2?22.62:19.87;
            for(double Side:{-1.,1.}) {
                if(Id==0) break; // Supra has one round tach, drawn in Readout
                for(int K=0;K<=11;++K) {
                    const double A=(.56+.07*K)*UE_DOUBLE_PI;
                    const FVector Vec(0.,Side*FMath::Sin(A),FMath::Cos(A));
                    M.Line(FVector(FaceX,-37.+7.4*Side,79.)+Vec*2.4,
                           FVector(FaceX,-37.+7.4*Side,79.)+Vec*(K%3?2.9:3.43),-X,.17,
                           K<9?FColor(141,164,175,19):FColor(163,52,39,19));
                }
                for(int K=0;K<5;++K) {
                    const FVector P(FaceX,-37.+Side*7.85,Id==2?83.8+K*.54:76.45+K*.54);
                    M.Line(P,P+Y*(Side*1.25),-X,.16,Id==1?Pixel:FColor(79,113,150,19));
                }
            }
            M.Rod({30.,-37.,72.},{6.,-37.,75.},4.6,Black,14);
            if(Id!=2) M.Rod({30.,-53.,80.},{30.,-22.,80.},7.2,Black,14);
            // Coupe A: perched tablet. B: recessed head unit and a trio
            // of round hooded gauges. C: joined widescreen and low vents.
            const double PanelZ=Id==0?88.:Id==1?71.:84.;
            M.Loft({{22.,12.5,47.,61.},{28.,14.,47.,66.},{40.,15.,46.,67.}},Black,.4,16);
            M.Loft({{24.,11.,67.,PanelZ+1.},{33.,13.,65.,PanelZ+1.}},Black,.33,16);
            const double Half=Id==2?35.8:Id==1?11.:13.8;
            const double HalfHeight=Id==0?5.01:Id==1?6.8:7.1;
            const double Centre=Id==2?-18.:0.;
            M.Loft({{23.,Half,PanelZ-HalfHeight,PanelZ+HalfHeight,Centre},
                {25.3,Half+.36,PanelZ-HalfHeight-.32,PanelZ+HalfHeight+.32,Centre},
                {27.2,Half-1.,PanelZ-HalfHeight+.55,PanelZ+HalfHeight-.64,Centre}},Black,.18,28);
            M.Loft({{22.8,Half-.8,PanelZ-HalfHeight+.69,PanelZ+HalfHeight-.69,Centre},
                {23.4,Half-.8,PanelZ-HalfHeight+.69,PanelZ+HalfHeight-.69,Centre}},Screen,.26,28);
            // Driver's view: narrow split page, integrated launcher and
            // wide vehicle-settings screen. No OEM bitmap or moving data.
            const FColor Active(153,181,198,19),AccentLight(182,82,37,19);
            const ConsoleArt::FPanel Panel{M,{22.688,0.,PanelZ}};
            if(Id==0)
            {
                Panel.Line(-3.93,-3.91,-3.93,3.92,.075,ConsoleArt::Fog);
                constexpr const char* Items[]={"MEDIA","PHONE","NAV","CAR","SET"};
                for(int K=0;K<5;++K)
                {
                    const double V=2.84-K*1.42;
                    if(K==2) Panel.Line(-11.91,V,-4.22,V,1.15,FColor(116,48,20,19));
                    Panel.Line(-11.48,V,-10.91,V,.54,K==2?Gold:ConsoleArt::Fog,.04);
                    Panel.Mark(Items[K],-8.22,V,.74,K==2?ConsoleArt::Porcelain:Active);
                }
                Panel.Mark("AOYAMA",.27,2.98,.643,Active);
                ConsoleArt::Circuit({M,Panel.At(4.10,-.31),5.24},Pixel,false);
            }
            else if(Id==1)
            {
                for(int J=0;J<2;++J) for(int K=0;K<4;++K)
                {
                    const double U=-6.34+K*4.15,V=2.14-4.19*J;
                    const auto Box=Panel.At(U,V);
                    Panel.Line(U-1.91,V,U+1.91,V,3.85,K==1&&J==0?FColor(99,54,27,19):FColor(42,49,56,19));
                    ConsoleArt::Launcher({M,Box-X*.032,1.06},4*J+K,K==1&&J==0?Gold:Active);
                }
                Panel.Line(-7.76,4.60,7.76,4.60,.081,ConsoleArt::Fog);
                for(double S:{-1.,1.}){
                    M.Rod({22.,S*9.,67.3},{23.,S*9.,67.3},1.18,Steel,14);
                    M.Rod({21.71,S*9.,67.3},{22.1,S*9.,67.3},.94,Black,14);
                }
            }
            else
            {
                constexpr const char* Modes[]={"DRIVE","STEER","SOUND","LIGHTS","SET"};
                for(int J=0;J<5;++J)
                {
                    const double V=4.09-J*1.68;
                    Panel.Line(-16.,V,-15.44,V,.56,J==2?Gold:ConsoleArt::Fog);
                    Panel.Mark(Modes[J],-12.39,V,.744,J==2?ConsoleArt::Porcelain:Active);
                }
                // Shaded fastback silhouette, inset glazing, wheel rims,
                // lamp lenses and a shadow tied to the ground plane.
                Panel.Mark("SPORT",2.31,4.31,.861,Active);
                Panel.Line(-6.62,-2.73,11.72,-2.72,.151,ConsoleArt::Fog);
                const FVector2D Edge[]={{-7.,-.66},{-6.75,.59},{-2.19,1.02},{.71,2.46},
                    {3.82,2.51},{8.37,.85},{11.62,.61},{11.78,-.89},{11.46,-1.47},{-6.79,-1.49},{-7.,-.66}};
                for(int J=0;J<10;++J)
                    Panel.Line(Edge[J].X,Edge[J].Y,Edge[J+1].X,Edge[J+1].Y,.155,Active);
                for(int I=0;I<5;++I)
                {
                    const double V=.316-.37*I;
                    Panel.Line(-6.62,V,11.39,V-.136,.385,FColor(60,81,98,19));
                }
                Panel.Line(-2.01,.92,8.28,.69,.168,Pixel,.061);
                Panel.Line(2.17,2.39,2.51,.85,.213,ConsoleArt::Fog);
                Panel.Line(-6.62,.19,-5.13,.31,.261,Pixel,.061);
                for(int I=0;I<3;++I) Panel.Line(10.+.57*I,.33,10.21+.57*I,-.41,.252,ConsoleArt::Coral,.065);
                for(double U:{-3.54,8.41})
                {
                    M.Rod({22.48,U,82.74},{22.65,U,82.74},1.31,Screen,22);
                    ConsoleArt::FPanel WheelIcon{M,{22.42,U,82.74}};
                    WheelIcon.Circle(0.,0.,.97,.139,Active);
                    for(int K=0;K<5;++K)
                    {
                        const double A=UE_DOUBLE_PI*K/5.;
                        WheelIcon.Line(0.,0.,.811*FMath::Sin(A),.811*FMath::Cos(A),.142,ConsoleArt::Fog);
                    }
                }
                for(int I=0;I<12;++I)
                    Panel.Line(-16.+I*2.47,-4.83,-14.8+I*2.47,-4.83,.27,I==10?AccentLight:ConsoleArt::Fog);
            }
            if(Id==1) for(double U:{-9.,0.,9.})
            {
                M.Loft({{30.,4.,79.,84.,U},{40.,4.,79.,83.,U}},Hide,.4,12);
                M.Rod({30.,U,84.},{40.,U,81.},4.3,Black,18);
                M.Rod({29.5,U,84.},{30.,U,84.},3.7,Bright,18);
                M.Rod({29.,U,84.},{29.5,U,84.},3.43,Screen,18);
                InstrumentScale(M,{28.85,U,84.},2.97,15,Active);
                M.Line({28.8,U,84.},{28.8,U+U/6.,86.},-X,.245,Gold);
            }
            for(double U:{-8.,0.,8.})
            {
                if((Id==0 || Id==2)&&U==0.) continue;
                const double H=Id==2?58.:56.;
                M.Rod({21.,U,H},{26.,U,H},Id==1?2.68:2.15,Steel,16);
                M.Rod({20.,U,H},{21.,U,H},Id==1?2.41:1.93,Hide,16);
                ConsoleArt::Rotary(M,{19.96,U,H},Id==1?2.41:1.93,U==0.?0:U<0.?-1:1);
            }
            if(Id==0)
            {
                // A90's long recessed vent is above the radio switches.
                M.Loft({{22.,31.,72.,78.5,16.},{25.36,34.,71.,78.8,16.},
                        {30.,33.,71.,80.1,16.}},Black,.25,20);
                // Dimensions are visual estimates from the 2025 catalogue.
                M.Line({21.42,-14.8,75.35},{21.42,14.8,75.35},-X,5.1,Black);
                for(double H:{74.0,75.2,76.4})
                {
                    const FColor Slat(76,80,84,193);
                    M.Line({21.25,-14.5,H},{21.25,-2.3,H},-X,.36,Slat);
                    M.Line({21.25,2.3,H},{21.25,14.5,H},-X,.36,Slat);
                }
                // A shallow, framed hazard switch covers the central slats.
                M.Line({21.20,-1.9,73.8},{21.20,1.9,73.8},-X,.18,Steel);
                M.Line({21.20,-1.9,73.8},{21.20,-1.35,76.65},-X,.18,Steel);
                M.Line({21.20,1.9,73.8},{21.20,1.35,76.65},-X,.18,Steel);
                M.Line({21.20,-1.35,76.65},{21.20,1.35,76.65},-X,.18,Steel);
                M.Line({21.33,14.7,75.24},{21.33,47.,75.24},-X,.36,Steel);
                M.Line({21.37,14.7,77.62},{21.37,47.,77.62},-X,.19,Steel);
                M.Line({21.10,-.55,74.7},{21.10,0.,75.8},-X,.18,Ruby);
                M.Line({21.10,.55,74.7},{21.10,0.,75.8},-X,.18,Ruby);
                M.Line({21.10,-.55,74.7},{21.10,.55,74.7},-X,.18,Ruby);
            }
            if(Id==1)
            {
                for(double U:{-10.9,10.9})
                    M.Rod({22.87,U,62.15},{22.87,U,76.2},.86,Seat);
                M.Rod({22.67,-10.9,62.15},{22.67,10.9,62.15},.82,Seat);
            }
            for(int K=0;K<9;++K)
            {
                const double U=-10.+2.48*K;
                M.Loft({{20.7,.99,60.,61.6,U},{23.,1.04,60.,61.6,U}},Hide,.3,8);
                M.Line({20.57,U-.47,60.8},{20.57,U+.47,60.8},-X,.22,K==4?Ruby:Ice);
            }
            for(double U:{-59.,-7.,7.,57.})
            {
                if(Id==1 && FMath::Abs(U)>20.)
                {
                    M.Rod({22.,U,73.},{31.,U,73.},5.1,Hide,20);
                    M.Rod({21.8,U,73.},{28.,U,73.},4.34,Black,20);
                    for(int K=-2;K<=2;++K)
                    {
                        const double Span=3.88-.38*Sq(K);
                        M.Line({21.6,U-Span,73.+K*1.4},{21.6,U+Span,73.+K*1.4},-X,.37,Hide);
                    }
                    continue;
                }
                if(Id==0 && FMath::Abs(U)<20.) continue;
                const double A=Id==1 ? 80.94:Id==2?72.:75.;
                const double W=Id==2?6.8:Id==1?6.65:6.95;
                AirRegister(M,{Id==2?22.5:23.02,U,A},W,Id==2?2.9:2.53,
                    Id==2?U*.007:0.,Id==2?Steel:Hide);
            }
            // Legs rest in the footwell; RoadSuit joins them to each
            // family-specific upper body at the seated pelvis.
            for(double S:{-1.,1.})
            {
                M.Rod({-39.,-37.+S*8.,44.},{5.,-37.+S*10.,53.},8.,Fabric,12);
                M.Rod({5.,-37.+S*10.,53.},{47.,-37.+S*9.,24.},6.3,Fabric,10);
                M.Oval({49.,-37.+S*9.,24.},{11.,5.,5.},Black,10);
            }
        }
    };

#include "RoadNewCoupeArt.h"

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
    int32 Assemble(FBody& Body,int32 Family,FColor Paint,const FVector& MirrorBond,FCabin&& Cabin,double Pan=0.)
    {
        FSculptedShell Form;
        const FSculptBody& Shape=*Sculpted(Family);
        if(!Form.Unpack(Shape,Paint,Body.M,Body.Glass,Body.Stop,Body.Optics)) return INDEX_NONE;
        Body.PlatePos=Shape.Plate;
        CabinMirror(Body.M,MirrorBond,Family==RoadFamily::Charger?2:IsAdd4(Family)?5:Family);
        const int32 CabinStart=Body.M.P.Num();
        Cabin();
        Form.Tuck(Body.M,CabinStart,Pan);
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

bool FRoadCarGrid::Bind(UWorld* World,const TArray<FLinearColor>& Paint,bool bRain)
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
    Cars.SetNum(SimMaxCars);
    const bool StockFinish=FParse::Param(FCommandLine::Get(),TEXT("SimAppRoadStockFinish"));
    // The cooked trim path quantises to *linear* vertex bytes. The old
    // injection plastic (20 sRGB) was only two steps above actual black;
    // the G87 dash (35 sRGB) was four. Keep the recesses, illuminated ink,
    // metals and screen faces as they are, and separate these five swatches
    // in the cabin only. Preserve finish tags, even on the wheel and gloves.
    const auto FinishCabin=[&](FMesh& Mesh,int32 First)
    {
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
    };
    // Build the dense fixed topology once per family. Install takes a
    // private copy, so colours and registration can change between slots.
    double FinishSeconds=0.;
    const auto InstallFamily=[&](int Id,auto& Body,int32 CabinStart, TOptional<FVector> FrontPlate={})
    {
        if(CabinStart==INDEX_NONE) return false;
        const FSculptBody* Form=Sculpted(Id);
        RaceDriver::RoadSuit(Body.M,HeadMount(Id),RoadFamily::IsRightHandDrive(Id),IsHero(Id)||IsGm(Id)||IsEuro(Id)||IsAdd4(Id));
        if(IsGm(Id)||IsEuro(Id)||IsAdd4(Id)) DriverLegs(Body.M,Id);
        FMesh Controls=FamilySteering(Id);
        FinishCabin(Controls,0);
        static_assert(UE_ARRAY_COUNT(BodyBuck::Departure)==RoadFamily::Zr1);
        static_assert(UE_ARRAY_COUNT(BodyBuck::GlassFit)==RoadFamily::Zr1);
        // New body meshes have their wheelhouse and glazing clearances built in;
        // the archival shape adjustments belong only to the original nine.
        if(Id<RoadFamily::Zr1 && !Form) BodyBuck::Departure[Id].Form(Body.M,CabinStart);
        FinishCabin(Body.M,CabinStart);
        if(FParse::Param(FCommandLine::Get(),TEXT("SimAppRoadBounds")))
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
        for(int Index=0;Index<SimMaxCars;++Index)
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
            if(!FParse::Param(FCommandLine::Get(),TEXT("SimAppNoEmblems")))
            {
                if(Form) Emblems::Seated(Trim,*Form,Id);
                else Emblems::Add(Trim,Body.M,Id);
            }
            if(FrontPlate) Registration(Trim,FrontPlate.GetValue(),Index+1,true);
            Trim.Install(Owner,Surface);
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
            Car.Controls=Controls.Install(Owner,Surface);
            Car.Cluster=FamilyReadout(0,0,Id).Install(Owner,Surface);
            Car.Cluster->SetCastShadow(false);
            for(int K=0;K<2;++K)
                Car.Arms[K].Bind(Owner,Surface,K?1.:-1.,Colour,!ManualGearbox(Id));
            if(ManualGearbox(Id)) Car.Selector=SelectorMesh(Id).Install(Owner,Surface);
            for(int K=0;K<4;++K) {
                Car.Wheel[K]=Wheels[K].Install(Owner,Surface);
                Plate(WheelMirror[K],Plated,.10f,Car.Wheel[K].Get());
                Plate(WheelCast[K],Machined,.30f,Car.Wheel[K].Get());
                Car.Caliper[K]=Calipers[K].Install(Owner,Surface);
            }
            Owner->SetActorHiddenInGame(true);
        }
        return true;
    };

    // Both paths provide their own shell, glazing, lamps and suspension-aligned
    // rolling meshes. They only share the playback mounting and registration.
    for(int Id=0;Id<RoadSportRoster::FamilyCount;++Id)
    {
        const FColor BasePaint(255,255,255,74);
        if(Id<3)
        {
            FCoach Body(Id,BasePaint);
            if(!InstallFamily(Id,Body,Assemble(Body,Id,BasePaint,MirrorBond(Id),[&]{Body.Cabin();}))) return false;
        }
        else if(Id<RoadFamily::R8)
        {
            FNewCoach Body(Id,BasePaint);
            if(!InstallFamily(Id,Body,Assemble(Body,Id,BasePaint,MirrorBond(Id),[&]{Body.Cabin();}))) return false;
        }
        else if(IsHero(Id))
        {
            FHeroCoach Body;
            const HeroRoad::FCoachSkin Skin(HeroFor(Id),BasePaint);
            const int32 CabinStart=Assemble(Body,Id,BasePaint,MirrorBond(Id),[&]{
                if(Id==RoadFamily::R8) HeroRoad::EngineGlassBay(Body.M);
                HeroRoad::Cabin(Body.M,Skin);
            });
            if(!InstallFamily(Id,Body,CabinStart)) return false;
        }
        else if(IsGm(Id))
        {
            FGmRoadCoach Body(Id==RoadFamily::Zr1,BasePaint);
            const int32 CabinStart=Body.Build();
            if(!InstallFamily(Id,Body,CabinStart)) return false;
        }
        else if(IsEuro(Id))
        {
            FEuroCoach Body(Id==RoadFamily::Mc20,BasePaint);
            const int32 CabinStart=Body.Build();
            if(!InstallFamily(Id,Body,CabinStart)) return false;
        }
        else if(RoadFamily::IsRightHandDrive(Id))
        {
            FCivicGr86Coach Body(Id==RoadFamily::Civic,BasePaint);
            const int32 CabinStart=Body.Build();
            if(!InstallFamily(Id,Body,CabinStart)) return false;
        }
        else if(IsAdd4(Id))
        {
            FEuroCoach Body(true,BasePaint);
            const int32 CabinStart=Assemble(Body,Id,BasePaint,MirrorBond(Id),[&]{Add4Cabin(Body.M,Id);},16.);
            if(!InstallFamily(Id,Body,CabinStart)) return false;
        }
        else return false;
    }
    if(const auto& DumpDir=FSimAppOptions::Get().RoadMeshDump)
        FFileHelper::SaveStringToFile(FString::Printf(TEXT("finish_s=%.3f\n"),FinishSeconds),*(*DumpDir/TEXT("time.txt")));
    for(const auto& Car:Cars) if(!Car.Shell.IsValid()) return false;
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
                FParse::Param(FCommandLine::Get(),TEXT("SimAppGaragePhotoBrake"));
        }();
        const bool Lit=PhotoSubject!=INDEX_NONE ? bPhotoBrake && Index==PhotoSubject :
            FMath::Lerp(A.Pedals[Index].brake,B.Pedals[Index].brake,Alpha)>.02;
        if(Stop->IsVisible()!=Lit) Stop->SetVisibility(Lit);
    }
    if(auto* Flaps=Car.Flaps.Get())
    {
        // In the garage the car stands still; a photograph can ask for an opening.
        static const float PhotoPedal=[]{
            float V=0.f; FParse::Value(FCommandLine::Get(),TEXT("SimAppGaragePhotoThrottle="),V); return V;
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
    const FTransform Grip(FRotator(-14.,0.,FMath::Clamp(Steer*510.,-71.,71.)),GripAt);
    if(auto* Rim=Car.Controls.Get()) Rim->SetRelativeTransform(Grip);
    const bool Manual=RoadArt::ManualGearbox(Family);
    const auto Lever=Manual?RaceDriver::Manual(Recording,Frame,Alpha,Index):RaceDriver::FManual{};
    const auto Shift=Manual?RaceAnatomy::FShift{}:RaceDriver::Paddle(Recording,Frame,Alpha,Index);
    const FQuat Stroke(FVector::RightVector,.139*Lever.Stroke);
    const FVector Stem(-.44,0.,4.6);
    const FVector Knob=RoadArt::SelectorCentre(Family)+Stroke.RotateVector(Stem)-Stem;
    if(auto* Selector=Car.Selector.Get()) Selector->SetRelativeLocationAndRotation(Knob,Stroke);
    for(int K=0;K<2;++K)
    {
        const double S=K?1.:-1.;
        // Adjust to the actual recline and wheel station, not the outside
        // dimensions of the vehicle. The joint lives inside the shoulder pad.
        const FVector Shoulder=ShoulderAnchor+FVector(0.,S*ShoulderHalf,0.)+Cue.Shift*.3;
        const double Reach=K==(bRhd?0:1) ? Lever.Grip : 0.;
        const FVector Contact(Hero?-.75:0.,S*RimHalf,0.);
        Car.Arms[K].Pose(Grip,Contact,Shoulder,{-.27,S*(.67+.54*Reach),-1.},S,Upper,Fore,
            K==Shift.Side?Shift.Pull:0.,K==Shift.Side?Shift.Curl:0.,Reach,Knob);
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
