#include "RoadCarGrid.h"
#include "RoadSportRoster.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Misc/CommandLine.h"
#include "Misc/Parse.h"
#include "Engine/World.h"
#include "Engine/SceneCapture2D.h"
#include "Components/SceneCaptureComponent2D.h"
#include "Engine/TextureRenderTarget2D.h"
#include "Misc/FileHelper.h"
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
    // Nose and Tail locate the section planes, not the extremities:
    // include the projecting nose, valance, registration and roof scallops
    // when matching overall length and height to the simulation in cm.
    constexpr FShape Carspec[] = {
        {123.5,202.98,234.25,93.25,130.15,33.055,33.755, 51.,164.,-12.,70.,58., 64.6,81.5,88.,94.8,89.},
        {127.5,213.29,227.52,92.25,131.61,34.330,33.755, 57.,191.,-10.,77.,59., 61.,86.,93.,94.,88.},
        {135.95,236.46,253.61,95.8,139.71,34.330,35.130, 62.,183.,-8.,83.,61., 77.,91.,96.,100.,96.}
    };
    double Sat(double T) { return FMath::Clamp(T,0.,1.); }
    double Ease(double T) { T=Sat(T); return T*T*(3.-2.*T); }
    double Sq(double T) { return T*T; }
    double Bell(double T) { return FMath::Exp(-Sq(T)); }

    // A single die radius around a curved body. Work in the same (station,
    // lateral fraction, height fraction) coordinates on both sides of each
    // seam; do not weld nearby triangles across real bonnet/door shut lines.
    // X is in cm, Y and Z are fractions of the locally curved section.
    static void DressCorner(const FShape& D,int Family,double& Q,double& U,double& V)
    {
        struct FPress { double Front,Rear,Crown,Shoulder,Roll; };
        constexpr FPress Press[]={
            {13.4,16.1,.126,.100,.176}, // A90
            {14.3,12.2,.113,.096,.142}, // RZ34
            { 8.6, 8.8,.082,.071,.109}, // S650
            { 9.1, 9.6,.077,.076,.127}, // G87
            {21.5,18.5,.161,.105,.222}  // 982
        };
        const auto& Die=Press[Family];
        const bool Front=Q>0.;
        const double End=Front?D.Nose:D.Tail;
        const double Rx=Front?Die.Front:Die.Rear;
        const double Ry=FMath::Lerp(Die.Roll,Die.Shoulder,Ease((V-.58)/.35));
        // Do not shrink the tyre arch or rocker at the base of the opening.
        const double Rz=V>.5?Die.Crown:.075*Ease((FMath::Abs(Q)-D.Axle-41.)/18.);
        const double Fx=Sat(1.-(End-FMath::Abs(Q))/Rx);
        const double Fy=Sat(1.-(1.-FMath::Abs(U))/Ry);
        const double Fz=Rz>1.e-6?Sat(1.-FMath::Min(1.-V,V)/Rz):0.;
        const double Length2=Fx*Fx+Fy*Fy+Fz*Fz;
        if(Length2<=1.) return;
        const double Cut=1.-1./FMath::Sqrt(Length2);
        Q-=FMath::Sign(Q)*Rx*Fx*Cut;
        U-=FMath::Sign(U)*Ry*Fy*Cut;
        V+=(V>.5?-1.:1.)*Rz*Fz*Cut;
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

    template<typename Coach,typename F>
    static void PressPanel(Coach& Car,EPressFace Face,int Rows,int Cols,F Coord,FColor Colour,bool Loop=false)
    {
        auto& M=Car.M;
        const int Start=M.P.Num();
        for(int J=0;J<Rows;++J) for(int K=0;K<Cols;++K) {
            const FVector P=Coord(J,K);
            const double Q=P.X,U=P.Y,V=P.Z;
            FVector Along=FVector::ZeroVector,Across=Along,Height=Along,N=Along;
            if(Face!=EPressFace::End)
                Along=Car.Skin(FMath::Min(Q+.091,Car.D.Nose),U,V)-
                      Car.Skin(FMath::Max(Q-.091,-Car.D.Tail),U,V);
            if(Face!=EPressFace::Side)
                Across=Car.Skin(Q,FMath::Min(1.,U+.001),V)-Car.Skin(Q,FMath::Max(-1.,U-.001),V);
            if(Face!=EPressFace::Deck)
                Height=Car.Skin(Q,U,FMath::Min(1.,V+.0013))-Car.Skin(Q,U,FMath::Max(0.,V-.0013));
            if(Face==EPressFace::Deck) N=FVector::CrossProduct(Along,Across);
            if(Face==EPressFace::Side) N=FVector::CrossProduct(Height,Along)*FMath::Sign(U);
            if(Face==EPressFace::End) N=FVector::CrossProduct(Across,Height)*FMath::Sign(Q);
            M.Vertex(Car.Skin(Q,U,V),N.GetSafeNormal(),Colour);
        }
        for(int J=1;J<Rows;++J) for(int K=0;K<Cols-(Loop?0:1);++K){
            const int A=Start+J*Cols+K,B=Start+J*Cols+(K+1)%Cols;
            M.Tri(A-Cols,B-Cols,A); M.Tri(A,B-Cols,B);
        }
    }

    // Window ring stations picked in side elevation relative to the two
    // hubs. X runs forward in cm. Holding the post in vehicle coordinates
    // is important: a constant UV on a tapering roof leans it the wrong way.
    struct FSideForm
    {
        double Foot,Header,Post,Lean,Width,RearFoot,RearTip,RearTop,Bottom,Top;
    };
    constexpr FSideForm Windows[]={
        {26.,-14.,-68.,-5.8,3.9, -87.,-107.,-80.,.054,.801},
        {41., -9.,-63.,-7.8,8.4, -84.,-108.,-82.,.067,.838},
        {42., -9.,-65.,-7.2,4.6, -91.,-121.,-84.,.043,.840},
        {41., -3.,-58.,-6.5,5.4,-108.,-125.,-92.,.039,.864},
        {52.,  4.,-42.,-6.3,4.1, -68., -93.,-66.,.038,.847}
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
            const double Corner=Id==3?.35:Id==1?.54:.461;
            const double T=H<Corner?H/Corner:(1.-H)/(1.-Corner);
            const double Tail=FMath::Lerp(H<Corner?W.RearFoot:W.RearTop,W.RearTip,
                1.-FMath::Pow(1.-T,Id==3?1.81:1.29));
            const double Post=W.Post+W.Lean*H;
            const double Front=FMath::Lerp(W.Foot,W.Header,H)+3.78*H*(1.-H);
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
            },bGlass?Ice:Part==2?Black:Part==0?Return:Header);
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
                    const double A=Top?(Id==1?.044:.023):.026;
                    return Pane(Row(Top)+(Top?1.:-1.)*A*J,T)+Sign*.118*Y;
                },Id==1&&Top?Steel:Black);
            }
        }
        if(Id==1) {
            // The bright roof blade on the Z continues beyond the small
            // quarter glass, down to the black hatch surround.
            M.Patch(4,37,[&](int J,int K){
                const double T=K/36.,U=FMath::Lerp(Edge(1.,1),.015,T);
                const double H=FMath::Lerp(W.Top,.054,T)+J*.014*(1.-.58*T);
                return Pane(H,U)+Y*Sign*.35;
            },Steel);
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
        const FVector C=Bond-X*(Family==4?6.2:5.)-Z*(Family==0?6.4:7.7);
        const FVector Pad=Bond-X*.93-Z*1.32;
        M.Oval(Pad,{2.14,3.23,1.46},Black,12);
        M.Rod(Pad,C+Z*1.3,.82,Black,9);
        const auto Case=[&](int K,double R,double Depth){
            const double T=2.*UE_DOUBLE_PI*K/32.;
            const double U=FMesh::Round(FMath::Cos(T),.388),V=FMesh::Round(FMath::Sin(T),.388);
            return C+FVector(Depth-1.66*U+.18*V,11.74*R*U,(Family==4?3.19:3.27)*R*V);
        };
        M.Patch(6,32,[&](int J,int K){
            const double R[]={.06,.79,.987,1.,.961,.897};
            const double D[]={1.9,1.42,.68,-1.,-1.49,-1.43};
            return Case(K,R[J],D[J]);
        },Black,true);
        M.Patch(5,32,[&](int J,int K){
            return Case(K,.898-.215*J,-1.31-.05*J);
        },FColor(91,109,118,105),true);
        M.Rod(C-X*1.53,C+X*1.87,.83,Hide,12);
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
        Car.M.Patch(6,49,[&](int J,int K){
            const double H[]={1.,.76,.38,.21,.095,0.};
            const double Out[]={-.07,.58,1.84,2.65,2.88,2.72};
            return Ledge(K/48.,H[J],Out[J]);
        },Family==2?Hide:Car.Paint);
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
        {67.2,13.8,35.8,10.1,  .141,5.1}, // G87: high trunk lid between lights
        {47.6,11.6,21.2,10.3, -.097,4.9}  // 982: narrow central recess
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
        double Top(double Q) const
        {
            const bool Front=Q>0.;
            const double Peak=Front ? D.FenderZ : D.HaunchZ;
            const double At=FMath::Abs(Q);
            const double End=Front ? D.Nose : D.Tail;
            const double Ramp=Sat((At-D.Axle)/(End-D.Axle));
            const double Value=FMath::Lerp(D.BeltZ,Peak,Ease(At/D.Axle));
            const double Lip=Front ? 0. : Id==0 ? 1.1*Bell((Q+D.Tail-6.)/14.) :
                Id==1 ? 2.4*Bell((Q+D.Tail-5.)/14.) : 1.7*Bell((Q+D.Tail-9.)/23.);
            const double Fold=Front ? (Id==0 ? 1.24 : Id==1 ? 1.45 : 2.7) : 2.;
            return FMath::Lerp(Value,Front?D.NoseZ:D.TailZ,FMath::Pow(Ramp,Fold))+Lip;
        }
        FVector Skin(double Q,double U,double V=1.) const
        {
            DressCorner(D,Id,Q,U,V);
            return Section(Q,U,V);
        }
        FVector Section(double Q,double U,double V=1.) const
        {
            const bool Front=Q>0.;
            const double At=FMath::Abs(Q), T=FMath::Abs(U), E=Front?D.Nose:D.Tail;
            const double Run=E-D.Axle-41.;
            const double Travel=Sat((At-D.Axle-41.)/Run), Over=Ease(Travel);
            const double Arch=Bell((At-D.Axle)/60.);
            // Keep the slab sides distinct: the Supra waist is deeply cut,
            // the Z carries a continuous arch, and the fastback has a
            // pronounced upper crease over a separate lower kick.
            const double Hip=Id==0 ? 5.26 : Id==1 ? 3.0 : 2.61;
            const double Low=Sq(1.-V);
            const double Sweep=Sat((Q+D.Axle)/(2.*D.Axle));
            const double Sculpt=Id==0 ?
                -2.13*Bell((V-(.79-.61*Ease((Q+91.)/97.)))/.196)*Bell((Q+39.)/59.)
                +1.11*Bell((V-.18)/.135)*Bell((Q+20.)/64.) :
                Id==1 ? -.8*Bell((V-.43)/.25)*Bell((Q+20.)/72.)
                +1.66*Bell((V-.19)/.098)*Bell(Q/81.) :
                1.03*Bell((V-.812+.143*Sweep)/.084)*Bell((Q+10.)/130.)
                -1.18*Bell((V-.49)/.28)*Bell((Q+12.)/83.)+1.02*Bell((V-.22)/.092)
                +1.22*Arch*Bell((V-.731)/.195);
            const double Corner=(Front?(Id==0?3.98:2.6):(Id==2?3.19:5.04))*Sq(Travel);
            const double SideBreak=Id==0?1.15*Bell((V-.756)/.053)*Bell((Q+42.)/74.)-
                1.31*Bell((V-(.778-.643*Ease((Q+72.)/61.)))/.08)*Bell((Q+47.)/33.):
                Id==1?1.58*Bell((V-.747)/.104)*Bell(Q/98.)-1.1*Bell((V-.211)/.069)*Bell(Q/84.):
                1.36*Bell((V-.66-.052*Sweep)/.078)*Bell((Q-15.)/158.)-.93*Bell((V-.31)/.117)*Bell(Q/74.);
            const double W=(D.Width-Hip*(1.-Arch)-Over*(Id==2 ? 2. : 3.))
                *(1.-.061*Low-.047*Sq(Sq(Sq(V)))-.019*Bell((V-.43)/.23)*(1.-Arch)
                  +.011*Bell((V-.726)/.14)*(1.-Arch))+(Sculpt+SideBreak)*(1.-Over)-Corner*Sq(Sq(T));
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
                Id==0 ? 2.15*Bell((T-.818)/.147)*Bell((V-.611)/.125)
                    -1.57*Bell((T-.384)/.067)*Bell((V-.481)/.256):
                Id==1 ? -2.44*Bell((T-.833)/.034)*Bell((V-.276)/.228)
                    +1.96*Bell((T-.696)/.115)*Bell((V-.245)/.198):
                    2.34*Bell((V-.347-.184*Ease((T-.489)/.454))/.121)*Ease((T-.412)/.279)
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
                Id==0 ? 3.48*Bell((V-.57)/.158)*Bell((T-.64)/.26) :
                Id==1 ? 1.9*Bell((V-.62)/.16)*Bell((T-.58)/.3) :
                        3.49*Bell((V-.49)/.121)*Bell((T-.67)/.42)
                : (Id==0 ? 4.8 : 2.6)*Bell((V-.47)/.11);
            // Draw the headlamp ends back into the fender and lift
            // the shoulders away from the centre of the grille.
            const double BrowSweep=Front ? (Id==0 ? 6.8 : Id==1 ? 9.3 : 2.6)
                *Bell((V-.86)/.21)*Bell((T-.774)/.224) : 0.;
            const double LampWrap=(Front?(Id==0?9.7:Id==1?11.6:9.5):Id==0?9.1:Id==1?5.3:6.9)
                *Ease((T-.739)/.26)*Bell((V-.791)/.242);
            const double Break=Front?(Id==1?5.6*Bell((V-.361)/.207):Id==2?3.1*Bell((V-.46)/.17):2.7*Low)
                :(Id==2?8.35:Id==1?9.65:7.81)*Low+4.18*Sq(Sq(Sq(V)));
            const double EndTuck=Rolloff+4.*Low+4.*Sq(V)-Chin+Cove+BrowSweep+LampWrap+Break;
            // Sectioned faces of the fastback turn in at the trunk and
            // below the lower apron; the Z sill continues into a rounded
            // bumper rather than ending on a vertical extruded square.
            const double RearValance=Front ? 0. :
                (Id==2 ? 10.8*Bell((V-.665)/.188)*Bell(T/.65) + 3.1*Low*Sq(T) :
                 Id==1 ? 2.4*Bell((V-.72)/.15)*Bell(T/.81)+3.8*Low*Sq(T) :
                         3.1*Bell((V-.495)/.26)*Bell(T/.88)+3.9*Low*Sq(T));
            // Former smoothstep moved farther than a section advanced on
            // the short A90 nose: longitudinal rows reversed and the wing
            // turned inside out at the headlamp. Keep dX/dQ positive.
            const double Ax=Q+(Front?-1.:1.)*FMath::Pow(Travel,1.125)*
                DrawLimit(EndTuck+RearValance+Return,.831*Run);
            const double PowerBulge=Id==2 ? 3.5*Ease((.51-T)/.12)*Ease((D.Nose-Q)/36.) :
                Id==1 ? 4.1*Bell(T/.265) : 2.35*Bell(T/.27);
            const double Crown=(Id==0 ? 6.05 : 4.15)*Arch*Bell((T-.81)/.184)
                -5.*Sq(Sq(Sq(T))) + PowerBulge*Ease(Q/78.) + (Id==0 ? 1.27*Bell((T-.61)/.107)*Bell((Q-152.)/55.):0.);
            const double BrowLift=Front ? (Id==0?5.96:Id==1?5.77:1.12)
                *Over*Bell((T-.754)/.263) : 0.;
            const double DeckFall=Front ? 0. : (Id==2?1.2:Id==1?1.9:3.)*
                Over*Bell((T-.84)/.20);
            // The middle of the A90 liftback stands well above the outboard
            // lamp lenses. Carry this volume through the deck rather than
            // drawing a broad, straight lip across all the rear shoulders.
            const double HatchRise=Id==0 && !Front ? 11.41*Bell((Q+D.Tail-5.)/31.3)
                *(1.-Ease((T-.067)/.585)) : 0.;
            const double H=Top(Q)+Crown+BrowLift-DeckFall+HatchRise;
            const double Heel=Front?(Id==2?2.11:1.33)*Sq(Travel):
                Sq(Travel)*(1.26+(Id==2?10.6:Id==1?8.83:8.81)*Sq(T));
            const FVector P(Ax,U*W,FMath::Lerp(14.+Heel,H,V));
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
            // Hood, rear deck and shoulder strips terminate on the glazing.
            const auto Deck=[&](double L,double R,double U,double V,int32 Rows,int32 Cols) {
                PressPanel(*this,EPressFace::Deck,Rows,Cols,[&](int J,int K) {
                    return FVector(FMath::Lerp(R,L,double(J)/(Rows-1)),FMath::Lerp(U,V,double(K)/(Cols-1)),1.);
                },Paint);
            };
            Deck(-D.Tail,-D.Hatch,-1.,1.,21,49);
            if(Id!=2) Deck(D.Cowl,D.Nose,-1.,1.,42,49);
            else
            {
                // The S650 extractor interrupts the hood skin instead of
                // painting vents on a flat sheet. The real unit is shallow.
                const double L=D.Nose-69., R=L+20.7, U=.284;
                Deck(D.Cowl,L,-1.,1.,26,65);
                Deck(R,D.Nose,-1.,1.,29,65);
                Deck(L,R,-1.,-U,14,29);
                Deck(L,R,U,1.,14,29);
                M.Patch(9,27,[&](int J,int K){
                    return Skin(FMath::Lerp(R,L,J/8.),U*(K/13.-1.))-Z*(1.03+J*.19);
                },Inlet);
                for(double S:{-1.,1.}) M.Patch(4,25,[&](int J,int K){
                    return Skin(FMath::Lerp(R,L,(S>0. ? K:24-K)/24.),S*(U-.011*J/3.))-Z*(J*.68);
                },Black);
                for(double Q:{L,R}) M.Patch(4,27,[&](int J,int K){
                    return Skin(Q,U*(K/13.-1.))-Z*(J*.76);
                },Black);
                for(int J=0;J<5;++J) M.Patch(4,25,[&](int I,int K){
                    const double H=K/12.-1.;
                    return Skin(L+2.8+J*3.24+I*.56, .267*H)-Z*(.12+.52*I+.32*Sq(H));
                },FColor(47,49,52,151));
            }
            for(double S:{-1.,1.})
            {
                Deck(-D.Hatch,D.Cowl,S>0.?Opening:-1.,S>0.?1.:-Opening,58,7);
                const auto SidePanel=[&](auto At,int Count,bool Well,bool RearCorner=false) {
                    const auto SideAt=[&](int K,double V) {
                        const FVector2D Line=At(S>0.? K : Count-1-K);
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
                    PressPanel(*this,EPressFace::Side,22,Count,[&](int J,int K){return SideAt(K,1.-J/21.);},Paint);
                    if(!Well) return;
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
                const auto Straight=[&](double End) {
                    SidePanel([&](int K){return FVector2D(FMath::Lerp(Last,End,K/39.),14.);},
                        40,false,Last==-D.Tail);
                    Last=End;
                };
                for(double Axle:{-D.Axle,D.Axle})
                {
                    const double R=Axle<0.? D.RearR : D.FrontR;
                    const double Arc=R+3.65;
                    Straight(Axle-Arc-.28);
                    SidePanel([&](int K){
                        if(K==0||K==50) return FVector2D(Axle+(K?1.:-1.)*(Arc+.28),14.);
                        const double A=(K-1)*UE_DOUBLE_PI/48.;
                        return FVector2D(Axle-Arc*FMath::Cos(A),R+Arc*FMath::Sin(A)+ArchRise(A));
                    },51,true);
                    Last=Axle+Arc+.28;
                }
                Straight(D.Nose);
                // Tapered rocker, mirror foot seated in the upper door,
                // two-piece mirror shell and recessed reflective insert.
                SillLip(*this,Id,S);
                MirrorAssembly(M,Id,Skin(Windows[Id].Foot-1.,S,.961),S,Paint);
                const FVector Latch=Skin(Windows[Id].Post+7.,S,Id==1?.79:.829);
                if(Id==1) {
                    M.Oval(Latch,{3.8,1.25,7.9},Hide,14);
                    M.Rod(Latch+Y*S-Z*5.7+X*1.44,Latch+Y*S+Z*6.34-X*.97,1.65,Steel,12,.84);
                } else {
                    M.Oval(Latch,{8.5,1.2,2.},Black,12);
                    M.Oval(Latch+S*Y,{7.2,1.3,1.35},Paint,12);
                }
                for(double End:{-1.,1.})
                    M.Patch(2,36,[&](int J,int K){
                        const double U=K/35.;
                        const double Q=End<0.? Windows[Id].Post-3.-6.*FMath::Sin(U*UE_DOUBLE_PI)
                            +(Id==1?25.:Id==2?16.:20.)*Sq(1.-U):D.Cowl-4.*U;
                        return Skin(Q+.38*J,S,.105+.895*U)+S*Y*.24;
                    },Black);
                M.Patch(2,46,[&](int J,int K){
                    return Skin(FMath::Lerp(Windows[Id].Post-3.+(Id==1?25.:Id==2?16.:20.),D.Cowl,K/45.),S,.105+.0055*J)+S*Y*.25;
                },Black);
                if(Id==0)
                {
                    // A90 scallop tapers into the sill along the lower door.
                    M.Patch(4,41,[&](int J,int K){
                        const double T=K/40.,Width=.12+.94*(1.-T);
                        const double Q=-74.+14.*T+45.*Sq(T);
                        return Skin(Q+Width*J,S,.767-.629*T)+S*Y*(.231+.206*FMath::Sin(J*UE_DOUBLE_PI/3.));
                    },Black);
                    M.Patch(2,16,[&](int J,int K){
                        const double T=K/15.;
                        return Skin(54.+23.*T,S*(.694+.172*T+J*(.0022+.015*FMath::Sin(T*UE_DOUBLE_PI))))+.17*Z;
                    },Black);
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
                        return Skin(D.Axle+44.3-3.5*T+.48*K,S,.35+.167*T)+Y*S*.25;
                    },FColor(183,89,17,87));
                    M.Patch(17,4,[&](int J,int K){
                        const double T=J/16.;
                        return Skin(-D.Axle-45.6+4.1*T-.6*K,S,.271+.155*T)+Y*S*.32;
                    },Ruby);
                    if(S<0.) M.Patch(2,44,[&](int J,int K){
                        const double Theta=K*UE_DOUBLE_PI/22.;
                        const double Radius=7.98+.39*J;
                        const double Q=-D.Axle-45.6+Radius*FMath::Cos(Theta);
                        const double H=(84.3+Radius*FMath::Sin(Theta)-14.)/(Section(Q,S).Z-14.);
                        return Skin(Q,S,H)+S*Y*.27;
                    },Hide,true);
                }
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
                // The clamshell follows the wing on the Supra; the Nissan
                // seam tucks inward toward the nose, and the pony-car hood
                // runs almost straight beside its central power dome.
                const auto Hood=[&](double U) {
                    return Id==0?.851+.103*Ease(U):Id==1?.769-.249*U:.752-.103*U;
                };
                const double StopQ=D.Nose-(Id==0?3.1:Id==1?7.6:3.3);
                M.Patch(2,48,[&](int J,int K){
                    const double U=K/47.;
                    return Skin(FMath::Lerp(D.Cowl,StopQ,U),S*(Hood(U)+.005*J))+.17*Z;
                },FColor(37,39,41,165));
                M.Patch(2,49,[&](int J,int K){
                    const double U=K/48.;
                    const double Cut=Id==0 ? -8.82*Sq(1.-U) : (Id==1?4.21:1.1)*(1.-Sq(U));
                    return Skin(StopQ+Cut+J*.433,S*U*Hood(1.))+.163*Z;
                },FColor(39,42,45,164));
                for(double A:{-D.Axle,D.Axle}) {
                    // Bumper interface ends at the arch, not the ground.
                    M.Patch(2,16,[&](int J,int K){
                        const double U=K/15., V=(A>0.?.559:.514)+.126*U+.006*J;
                        const double R=A>0.?D.FrontR:D.RearR;
                        // Terminate on the *local* fender silhouette. Using
                        // the taller deck on the axle put the end of this
                        // seam inside the arch on a low A90 nose.
                        double ArchX=D.Axle+R;
                        for(int I=0;I<3;++I) {
                            const double H=Section(FMath::Sign(A)*ArchX,S).Z;
                            const double T=Sat((14.+(H-14.)*V-R)/(R+3.65));
                            ArchX=D.Axle+(R+3.65)*FMath::Sqrt(Sat(1.-Sq(T)));
                        }
                        const double Q=FMath::Sign(A)*FMath::Lerp(A>0.?D.Nose:D.Tail,ArchX+1.12,U);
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
            const auto Roof=[&](double T,double U) {
                // The windshield header and hatch header curve toward
                // the pillars. A flat end plane left a vertical cut into
                // the roof in side view, especially on the short coupe.
                const double Cross=Sq(U), Tip=2.*T-1.;
                const double Q=FMath::Lerp(-D.Crown,D.Brow,T)+Tip*(7.65*Cross-.81);
                const double Bubble=Id==0 ? 2.2*Bell(U/.23) : 0.;
                return FVector(Q,U*(D.Eave+2.*FMath::Sin(T*UE_DOUBLE_PI)),
                    D.Height-(4.32+1.73*Cross)*Sq(Tip)-3.08*Cross-1.98*Sq(Cross)-Bubble);
            };
            M.Patch(20,29,[&](int J,int K){return Roof(1.-J/19.,K/14.-1.);},RoofColour);
            M.Patch(15,23,[&](int J,int K){return Roof(J/14.,K/11.-1.)-Z*.84;},Fabric);
            for(double S:{-1.,1.})
            {
                const auto Rail=[&](double T,double Side) {
                    return Skin(FMath::Lerp(-D.Hatch,D.Cowl,T),Side*Opening);
                };
                const auto Wind=[&](double V,double U){
                    const FVector Foot=Skin(S>0.? D.Cowl : -D.Hatch,U*Opening);
                    const FVector TopPoint=Roof(S>0.?1.:0.,U);
                    const double Arch=(S>0.?4.87:Id==1?3.94:3.55)*4.*V*(1.-V);
                    return FMath::Lerp(Foot,TopPoint,V)+Z*Arch+X*(S*.74*(1.-Sq(U))*Arch);
                };
                const auto Pane=[&](double V,double T) {
                    const double Bow=FMath::Lerp(Id==1 ? 3.94:3.55,4.87,T)*4.*V*(1.-V);
                    return FMath::Lerp(Rail(T,S),Roof(T,S),V)+Z*Bow+
                        S*Y*(1.7*4.*V*(1.-V)*4.*T*(1.-T));
                };
                SideLight(M,Glass,Id,S,Paint,Pane);
                if(S>0.) CabinMirror(M,Wind(.959,0.),Id);
                // Let sheet metal frame the rear glazing. Without the return
                // the entire hatch reads as one glass bubble from the rear.
                const double Trim=S>0.?.963:Id==0?.789:Id==1?.852:.766;
                Glass.Patch(20,43,[&](int J,int K){return Wind(J/19.,S*Trim*(K/21.-1.));},Ice);
                BondedGlassMask(M,[&](double V,double U){return Wind(V,U*Trim);},S,
                    S<0.?.087:.047,S<0.?.084:.071);
                for(double Side:{-1.,1.})
                {
                    M.Patch(20,9,[&](int J,int K){
                        const double T=K/8.;
                        return Wind(J/19.,Side*FMath::Lerp(Trim,1.,T))+Z*(.69*4.*T*(1.-T));
                    },RoofColour);
                    for(int K=0;K<19;++K)
                        M.Rod(Wind(K/19.,Side*Trim),Wind((K+1)/19.,Side*Trim),.83,Black,6);
                }
                if(S<0.) for(int J=1;J<=9;++J)
                {
                    const double V=.024+J*.09;
                    M.Patch(2,27,[&](int R,int K){
                        return Wind(V+.0024*R,.94*Trim*(K/13.-1.))-Z*.17;
                    },FColor(94,70,54,175));
                }
                if(S>0.) for(double Side:{-1.,1.})
                {
                    const double U=Side*.43;
                    M.Rod(Wind(.006,U+.165),Wind(.056,U-.02),.66,Black,7);
                    for(int K=0;K<10;++K)
                        M.Rod(Wind(.056,U-.35+.07*K)+Z*.35,Wind(.056,U-.28+.07*K)+Z*.35,.46,Black,6);
                }
                for(double V:{0.,1.})
                {
                    for(int K=0;K<28;++K)
                    {
                        M.Rod(Wind(V,Trim*(K/14.-1.)),Wind(V,Trim*((K+1)/14.-1.)),V>0.?.53:.83,Black,6);
                    }
                }
                for(int J=0;J<13;++J)
                {
                    for(double T:{0.,1.})
                        M.Rod(Pane(J/13.,T),Pane((J+1)/13.,T),1.04,RoofColour,8);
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
            const auto Station=[&](double U,double V) {
                // The lower rear cladding wraps under the corners; only
                // displace interior rows so the sill and crown seams stay shut.
                const double T=FMath::Abs(U);
                if(Front) {
                    // The short A90 centre intake climbs up between the two
                    // narrow lamp tips. Carry the same lifted parting line
                    // under both lamps, not three identical low openings.
                    const double Lift=Id==0?.189*Ease((.443-T)/.236)+.037*Bell((T-.671)/.189):
                        Id==1?.086*Ease((.818-T)/.275):0.;
                    const double Joint=Id==1?.586:.531;
                    const double Rise=V<Joint?Ease(V/Joint):1.-Ease((V-Joint)/(Id==0?.326:.414));
                    return FVector(Q,U,V+Lift*Rise);
                }
                const double Base=Id==0?.3:Id==1?.305:.311;
                const double Joint=Id==0 ? .416-.021*Ease((T-.524)/.172) :
                    Id==1 ? .509-.087*Ease((T-.258)/.105) : .267+.086*Ease((T-.373)/.129);
                const double Turn=Id==0 ? Ease((T-.702)/.161) :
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
            enum EPort { Intake, Beam, Tail, Solid, Exhaust };
            const double LensPower=Front ? (Id==0?.483:Id==1?.941:.348) :
                Id==0?.553:Id==1?.318:.246;
            const auto Cell=[&](double Left,double Right,double Bottom,double TopV,EPort Type) {
                const double S=Left+Right>0.? 1.:-1.;
                const bool IsLight=Type==Beam || Type==Tail;
                const FColor Base=!Front && Bottom==0. ? Carbon :
                    !Front && Id==1 && Bottom>.6 && TopV<.97 ? Black:Paint;
                // Interpolate on the unpressed sheet, then turn the apron.
                // Interpolating two already displaced heights can fold a
                // thin triangle over itself at an outboard exhaust return.
                const auto Tile=[&](double H,double V) {
                    return FVector(Q,FMath::Lerp(Left,Right,.5+.5*H),FMath::Lerp(Bottom,TopV,.5+.5*V));
                };
                const auto Form=[&](const FVector& C){return Station(C.Y,C.Z);};
                if(Type==Solid) {
                    const bool Tooling=!Front && Bottom>0. && (Bottom<.55 || (Id==0 && Left*Right<0.));
                    const int Cols=Tooling?(Right-Left>1.1?113:43):Right-Left>1.1?57:25;
                    const int Rows=Tooling?33:15;
                    PressPanel(*this,EPressFace::End,Rows,Cols,[&](int J,int K){
                        return Form(Tile(Sign*(2.*K/(Cols-1)-1.),2.*J/(Rows-1)-1.));
                    },Base);
                    return;
                }
                const bool Outer=Left*Right>0.;
                const double Width=Type==Exhaust?(Id==2?.66:.34):IsLight?(Id==2?.921:Id==0?.957:.931):
                    Id==0 ? (Outer?.838:.891) : Id==2 ? (Outer?.841:Bottom>.01?.909:.866):.948;
                const double Height=Type==Exhaust?.58 : IsLight ?
                    (Id==0 ? (Front?.493:.397) : Id==1 ? (Front?.79:.748) : Front?.302:.694) :
                    Id==2 ? (Bottom>.01?.867:Outer?.758:.718) : Id==0?(Outer?.779:.918):.894;
                const auto Aperture=[&](double U,double V) {
                    const double Out=U*S;
                    if(Type==Tail && Id==0)
                    {
                        // Taper the inboard point and drop the outboard heel.
                        // Its lower tangent flows into the vertical corner vent.
                        const double Warp=.921*Out-(.141-.061*Sq(Out))*V;
                        const double Level=.079+.187*Out-.038*Sq(Out);
                        const double Span=.832+.252*Out+.128*Bell((Out-.36)/.481);
                        return Tile(S*Warp,Level+V*Height*Span);
                    }
                    if(Type==Tail && Id==2)
                    {
                        // Both edges turn with the three arrow-shaped blades.
                        const double Rake=.152-.263*FMath::Abs(V);
                        return Tile(S*(.834*Out+Rake),.061+.025*Out+V*Height*(1.-.104*Out));
                    }
                    if(Type==Beam)
                    {
                        if(Id==0) {
                            const double Level=.172*Out+.13+.067*Bell((Out-.071)/.591)-.163*Bell((Out+.879)/.301);
                            const double Warp=.927*Out+.063*V;
                            return Tile(S*Warp,Level+V*Height*(.837+.331*Out));
                        }
                        if(Id==1) {
                            const double Arc=.32*Out+.038+.093*Sq(Out);
                            return Tile(S*(.936*Out+.101*V),Arc+V*Height*(1.-.08*Sq(Out)));
                        }
                        return Tile(S*(.882*Out+.119*V),.286+.157*Out+V*Height*(1.-.123*Out));
                    }
                    const double Tilt=Type==Tail?.039*Out+.009:Type==Exhaust?-.135:
                        Id==2?(Bottom>.01?.006:Outer?-.034+.097*Out:-.118):
                        Id==0 && Outer?-.043:0.;
                    const double Taper=Type==Intake ? (Id==0 ? (Outer?1.-.034*V:1.-.135*V) :
                        Id==2 ? (Bottom>.01?1.-.113*V:Outer?1.-.036*V:1.-.172*V) : 1.):1.;
                    const double Bevel=Id==2 && Type==Intake ?
                        (Bottom>.01?.198:.145)*Ease((FMath::Abs(U)-.68)/.34):
                        Type==Intake&&Id==0&&Outer?.264*Ease((Out-.552)/.417):0.;
                    const double Edge=Type==Intake && Id==0 && Outer ? -.111*Out : 0.;
                    const double Offset=Type!=Intake || !Outer ? 0. : Id==0 ? -.137*V*S :
                        Id==2 ? .135*V*S:0.;
                    const double A=U*Width*Taper+Offset, B=V*(Height-Bevel)+Tilt+Edge;
                    // Keep the outer gasket in the same station as its optics.
                    return Tile(FMath::Clamp(A,-.994,.994),FMath::Clamp(B,-.994,.994));
                };
                const auto Inside=[&](double U,double V,double Depth) {
                    const FVector C=Form(Aperture(U,V));
                    return Skin(C.X,C.Y,C.Z)-Sign*X*Depth;
                };
                const double Power=Type==Exhaust ? (Id==2?.52:1.) :
                        IsLight ? LensPower :
                        Id==1?.16:Id==0?(Outer?.228:.170):Bottom>.01?.157:.236;
                constexpr int Slats=80;
                const auto Loop=[&](int K,int Row) {
                    const double A=Sign*2.*UE_DOUBLE_PI*K/Slats;
                    const double Scale=Row==2?1.:Row==3?.945:Row==4?.91:.0;
                    const double Dp=Row==2?.26:Row==3?1.:IsLight?6.4:Type==Exhaust?12.:10.;
                    return Inside(FMesh::Round(FMath::Cos(A),Power)*Scale,FMesh::Round(FMath::Sin(A),Power)*Scale,Dp);
                };
                // Interpolate on the die itself. Inferring the rim station
                // from its already formed Y,Z produced creases at the corners.
                PressPanel(*this,EPressFace::End,8,Slats,[&](int J,int K){
                    const double A=Sign*2.*UE_DOUBLE_PI*K/Slats;
                    const double C=FMath::Cos(A),B=FMath::Sin(A);
                    const double W=FMath::Max(FMath::Abs(C),FMath::Abs(B));
                    const FVector Rim=Aperture(FMesh::Round(C,Power),FMesh::Round(B,Power));
                    return Form(FMath::Lerp(Tile(C/W,B/W),Rim,J/7.));
                },Base,true);
                M.Patch(2,Slats,[&](int J,int K){
                    const double A=Sign*2.*UE_DOUBLE_PI*K/Slats;
                    return Inside(FMesh::Round(FMath::Cos(A),Power),FMesh::Round(FMath::Sin(A),Power),J*.26);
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
                    Optics.Lens(!Front,Sign*X,[&](double U,double V){return Inside(U,V,0.);},
                        LensPower,.26,Front?1.13:.74);
                    // A deep backplate with dark red return facets surrounds
                    // the narrower running/brake channels. No daylight emitters.
                    if(!Front) M.Patch(6,64,[&](int J,int K){
                        const double A=Sign*2.*UE_DOUBLE_PI*K/64., R=.931-.136*J;
                        return Inside(FMesh::Round(FMath::Cos(A),LensPower)*R,
                            FMesh::Round(FMath::Sin(A),LensPower)*R,4.11+.36*Sq(R));
                    },Id==2?FColor(66,17,24,58):FColor(87,11,22,66),true);
                    const auto Strip=[&](double U0,double V0,double U1,double V1,double R) {
                        // The running light is a separate insert; brake only
                        // brightens the rear channels, not the whole housing.
                        for(int K=0;K<5;++K)
                        {
                            const auto Pt=[&](double T,double Depth) {
                                return Inside(S*FMath::Lerp(U0,U1,T),FMath::Lerp(V0,V1,T),Depth);
                            };
                            M.Rod(Pt(K/5.,2.93),Pt((K+1)/5.,2.93),R,Front?Ice:Ruby,8);
                            if(!Front) Stop.Rod(Pt(K/5.,2.37),Pt((K+1)/5.,2.37),R*.89,Hot,8);
                        }
                    };
                    if(Front)
                    {
                        const int Count=Id==0?6:Id==1?1:3;
                        for(int K=0;K<Count;++K)
                        {
                            const double U=Count==1?.116*S:S*((K/double(Count-1)-.5)*(Id==0?.896:1.14)+(Id==0?.173:0.));
                            const FVector H=Inside(U,.073,Id==1?3.81:Id==2?2.84:2.39);
                            const double R=Id==1?4.18:Id==0?1.951+.167*U*S:2.15;
                            Optics.Projector(M,H,X+Y*S*(Id==1?.43:.36)+Z*.14,R);
                        }
                        if(Id==1)
                        {
                            // RZ34: unrelated upper and lower eyebrow arcs,
                            // dark projector shelf and amber outside return.
                            for(double Dir:{-1.,1.}) M.Patch(5,28,[&](int J,int K){
                                const double T=K/27.,W=J/2.-1.;
                                const double H=.04+.113*FMath::Sin(T*UE_DOUBLE_PI);
                                const double Arc=.251+.426*FMath::Sin((.071+.893*T)*UE_DOUBLE_PI);
                                const double U=Dir>0.?-.342+.983*T:-.587+1.085*T;
                                return Inside(S*U,Dir*(Arc+H*W),2.14+.277*Sq(W));
                            },Ice);
                            M.Patch(5,17,[&](int J,int K){
                                const double T=K/16.,V=J/2.-1.;
                                return Inside(S*(.613+.117*T+.072*V),-.28+.597*T,2.04+.26*Sq(V));
                            },FColor(178,103,31,126));
                        }
                        else if(Id==2)
                        {
                            for(double U:{-.56,0.,.56}) {
                                Strip(U-.183,.619,U+.173,.592,.76);
                                Strip(U-.183,.619,U-.116,-.204,.74);
                            }
                        }
                        else
                        {
                            Strip(-.824,-.242,.419,-.609,.633);
                            Strip(.419,-.609,.779,-.262,.71);
                            Strip(-.824,-.242,-.874,-.137,.566);
                            const FVector Tip=Aperture(S*.927,.067);
                            M.Patch(7,21,[&](int J,int K) {
                                const double T=K/20.,W=J/3.-1.;
                                const double U=FMath::Lerp(Tip.Y*S,.862,T)-.021*FMath::Sin(T*UE_DOUBLE_PI);
                                return At(S*(U+W*(.038-.029*T)),FMath::Lerp(Tip.Z,.405,T),-.391-.379*Sq(W));
                            },Black);
                        }
                    }
                    else if(Id==2) for(double U:{-.58,0.,.58}) {
                        // Three moulded chevrons, one broad bevelled face
                        // each. Twin glowing tubes used to read as six lines.
                        const auto Blade=[&](double T,double W,double Depth) {
                            const double H=.032-.038*FMath::Abs(T);
                            return Inside(S*(U+H+W*(.189-.012*Sq(T))),T*.862,Depth);
                        };
                        M.Patch(19,7,[&](int J,int K){
                            const double W=K/3.-1.;
                            return Blade(J/9.-1.,W,2.26+.77*Sq(W));
                        },Ruby);
                        Stop.Patch(19,7,[&](int J,int K){
                            const double W=.787*(K/3.-1.);
                            return Blade(.938*(J/9.-1.),W,1.88+.77*Sq(W));
                        },Hot);
                        for(double Edge:{-1.,1.}) M.Patch(19,3,[&](int J,int K){
                            return Blade(J/9.-1.,Edge*(1.+.044*K),3.03+.58*K);
                        },FColor(76,8,17,83));
                    }
                    else if(Id==1) {
                        // Two parallel rounded rectangles are hollow around a
                        // dark centre. The narrower inboard sections recede
                        // under the continuous black hatch moulding.
                        for(double V:{-.341,.341})
                        {
                            const auto Capsule=[&](double A,double B,double H,bool Inner) {
                                const auto Corners=[&](int K,double Size,double Depth) {
                                    const double T=2.*UE_DOUBLE_PI*K/40.;
                                    return Inside(S*(A+B*Size*FMesh::Round(FMath::Cos(T),.37)),
                                        V+H*Size*FMesh::Round(FMath::Sin(T),.53),Depth);
                                };
                                M.Patch(4,40,[&](int J,int K){
                                    const double R[]={1.,.968,.783,.754},Dp[]={3.51,2.64,2.64,3.3};
                                    return Corners(K,R[J],Dp[J]);
                                },Inner?FColor(117,16,31,57):Ruby,true);
                                if(!Inner) Stop.Patch(2,40,[&](int J,int K){
                                    return Corners(K,J?.928:.782,2.24);
                                },Hot,true);
                            };
                            Capsule(.224,.557,.216,false);
                            Capsule(-.593,.171,.157,true);
                        }
                    }
                    else {
                        // A90: the long needle points in, not out. A separate
                        // swept loop lives at the outer tip of the same lens.
                        Strip(-.819,.09,-.199,.132,.64);
                        const auto LightGuide=[&](int K,double H,double Depth) {
                            const double T=2.*UE_DOUBLE_PI*K/44.;
                            const double U=FMesh::Round(FMath::Cos(T),.623);
                            const double V=FMesh::Round(FMath::Sin(T),.761);
                            return Inside(S*(.292+H*(.511*U+.106*V)),
                                -.035+H*(.416*V-.115*U),Depth);
                        };
                        M.Patch(4,44,[&](int J,int K){
                            const double R[]={1.,.97,.689,.661},Dp[]={3.44,2.64,2.64,3.47};
                            return LightGuide(K,R[J],Dp[J]);
                        },Ruby,true);
                        Stop.Patch(2,44,[&](int J,int K){return LightGuide(K,J?.93:.712,2.26);},Hot,true);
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
                else if(Type==Intake)
                {
                    if(Id==2 && Bottom>.01)
                    {
                        for(double Side:{-1.,1.}) {
                            for(int K=0;K<6;++K) {
                                const double H=K/6.;
                                M.Rod(Inside(Side*(.55+.12*H),-.68+1.32*H,2.5),
                                    Inside(Side*(.57+.12*H),-.46+1.32*H,2.5),1.44,Hide,7);
                            }
                            M.Rod(Inside(Side*.55,-.68,2.5),Inside(Side*.83,-.55,2.5),1.1,Hide,7);
                        }
                    }
                    if(Id==1)
                    {
                        // Silver-edged folded upper cells and a separate dark
                        // lower radiator. Both follow the long curved mouth.
                        for(int I=-4;I<=4;++I) {
                            for(int J=0;J<4;++J) M.Patch(4,7,[&](int L,int K){
                                const double Depth[]={5.7,1.62,1.49,4.7};
                                const double HeightStep[]={-.051,-.041,.013,.049};
                                return Inside(.203*I+.097*(K/3.-1.),.022+.218*J+HeightStep[L],Depth[L]);
                            },FColor(103,106,110,122));
                            if(I!=4) M.Patch(4,15,[&](int L,int K){
                                const double U=(I+.5)*.203;
                                return Inside(U+.005*(L-1.5),-.816+.116*K,L==0||L==3?5.23:1.36);
                            },Black);
                        }
                        for(int J=0;J<3;++J) M.Patch(3,39,[&](int L,int K){
                            return Inside(.921*(K/19.-1.),-.722+.193*J+.035*L,L==1?2.45:4.29);
                        },Carbon);
                        M.Patch(3,41,[&](int L,int K){
                            return Inside(.922*(K/20.-1.),-.171+.046*L,L==1?1.72:3.95);
                        },Black);
                        M.Patch(4,9,[&](int L,int K){
                            return Inside(.175*(K/4.-1.),-.814+.216*L,1.14);
                        },Hide);
                    }
                    else
                    {
                        // Staggered open cells, not the same ladder grille
                        // stretched over every inlet. One folded wall per
                        // edge keeps the radiator visible through the grille.
                        const bool Hex=Id==2;
                        const int Rows=Hex ? (Bottom>.01?9:5) : (Outer?15:19);
                        const int Cols=Hex ? (Bottom>.01?23:Outer?7:17) : (Outer?8:11);
                        const double H=1.673/Rows,W=1.776/Cols;
                        const double Dp=Hex ? (Bottom>.01?3.31:4.41):4.51;
                        for(int J=0;J<Rows;++J) for(int K=0;K<Cols-(J%2);++K)
                        {
                            const double U=W*(K-.5*(Cols-1-J%2)),V=H*(J-.5*(Rows-1));
                            if(FMath::Abs(U)>.72 && FMath::Abs(V)>.64) continue;
                            // Do not average a front normal with the
                            // nearly perpendicular inside of the cell.
                            for(int BandIndex=0;BandIndex<2;++BandIndex)
                                M.Patch(2,Hex?6:4,[&](int L,int N){
                                    const double A=UE_DOUBLE_PI*(.5+N*(Hex?1./3.:.5));
                                    const int Step=BandIndex+L;
                                    const double HScale=(Hex?.656:.968)*(Step?.824:1.);
                                    const double WScale=(Hex?.569:.489)*(Step?.856:1.);
                                    return Inside(U+W*WScale*FMath::Cos(A),V+H*HScale*FMath::Sin(A),
                                        Dp+(Step==0?.12:Step==1?0.:1.47));
                                },BandIndex?Black:Hex?FColor(43,46,50,129):FColor(39,42,47,142),true);
                        }
                    }
                }
            };
            const double Band=Front ? Id==2?.367:Id==1?.586:.531 : Id==2?.542:Id==1?.65:.608;
            const double TopBand=Id==1 && !Front?.9:1.;
            const double Split=Front?(Id==0?.339:Id==1?.625:.562):Id==0?.408:Id==1?.36:.47;
            const double Centre=Front?(Id==0?.248:Id==1?.407:.609):Id==0?.258:Id==1?.306:.467;
            const double Lower=Front ? Band : Id==0?.300:Id==1?.305:.311;
            Cell(-Split,Split,0.,Lower,Front?Intake:Solid);
            if(!Front) Cell(-1.,1.,Lower,Band,Solid);
            Cell(-Centre,Centre,Band,TopBand,Front && Id==2 ? Intake:Solid);
            if(TopBand<1.) Cell(-1.,1.,TopBand,1.,Solid);
            for(double S:{-1.,1.})
            {
                Cell(S>0.?Split:-1.,S>0.?1.:-Split,0.,Lower,!Front?Exhaust:Id==1?Solid:Intake);
                Cell(S>0.?Centre:-1.,S>0.?1.:-Centre,Band,TopBand,Front?Beam:Tail);
            }
            if(Front)
            {
                // The splitter grows out of the chin centre and rolls back
                // before each side wall. Keep the front reference plane.
                M.Patch(6,63,[&](int J,int K) {
                    const double U=K/31.-1.;
                    const double Sill=Ease((1.-FMath::Abs(U))/.138);
                    const double Raise=Id==0?.055*Ease((FMath::Abs(U)-.461)/.317):
                        Id==2?.049*Ease((FMath::Abs(U)-.445)/.188):.006;
                    const double Depth[]={.11,.613,1.98,2.22,1.46,-2.09};
                    const double H[]={1.42,.941,.04,-1.83,-2.29,-2.31};
                    return At(U,.008+Raise*(1.-Ease(J/3.)),-Depth[J]*Sill)+Z*(H[J]*(.045+.955*Sill));
                },Black);
                if(Id==2) for(double S:{-1.,1.}) {
                    // A short side-facing intake with a rigid sill under
                    // its throat, not a dark diagonal line across the nose.
                    M.Patch(5,19,[&](int J,int K) {
                        const double T=K/18.,W=J/2.-1.;
                        const double A=.923-.022*T+.011*W;
                        return At(S*A,.049+.235*T,-.36-.21*(1.-Sq(W)));
                    },Black);
                }
                return;
            }
            // Raised deck roll, plate carrier, reflector blades and a
            // shaped lower valance. Keep the two exhaust bores uncapped.
            // Curl the painted deck into the tail instead of putting a
            // dead-straight extruded blade over the entire upper panel.
            M.Patch(7,55,[&](int J,int K){
                const double U=.928*(K/27.-1.), V=J/6., Wrap=1.-.947*Sq(Sq(U/.928));
                const double Rise=Id==0?1.15:Id==1?2.63:2.08;
                return Skin(Q+(11.55-11.72*V)*Wrap,U)+Z*((.091+Rise*FMath::Sin(V*UE_DOUBLE_PI))*Wrap);
            },Paint);
            if(Id==0) {
                // End the liftback cut at the inboard point of the lamp.
                for(double S:{-1.,1.}) M.Patch(2,24,[&](int J,int K){
                    const double U=.295*K/23.;
                    const double Cut=.75+.056*Ease((U-.067)/.278);
                    return At(U*S,Cut+.0051*J,-.28);
                },Hide);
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
                    const double U=.536*(K/39.-1.);
                    const double Level=.551+.062*Ease((FMath::Abs(U)-.352)/.184);
                    return At(U,Level+J*.0036,-.33);
                },Hide);
                // The upper brow casts shade over the V-shaped boot face.
                // Let it end at the outer lamp, not across the rear quarter.
                M.Patch(7,81,[&](int J,int K){
                    const double U=.934*(K/40.-1.);
                    const double R[]={.925,.945,.953,.962,.965,.973,.985};
                    const double Dp[]={-.12,-.92,-1.81,-2.27,-2.33,-1.88,-.13};
                    return At(U,R[J]-.022*Sq(U),Dp[J]*(1.-.94*Sq(Sq(U/.934))));
                },Black);
            }
            PlatePos=PlateSeat(M,D,Id);
            // Undertrays are not interchangeable: the A90 has a short
            // central light in a tall cut-out, the Z a continuous low
            // bridge and the S650 a splayed return round a long clear lens.
            const double Bed=Id==0?.405:Id==1?.352:.457;
            M.Patch(14,51,[&](int J,int K) {
                const double T=K/25.-1.,V=J/13.;
                const double High=Id==0?.236-.114*Ease((FMath::Abs(T)-.66)/.32):
                    Id==1?.104-.043*Sq(Sq(T)):.182-.128*Ease((FMath::Abs(T)-.757)/.239);
                const double Roll=1.-Ease((FMath::Abs(T)-.706)/.294);
                return At(T*Bed,High*V,-.38-1.06*Sq(1.-V)*Roll)-Z*((Id==1?1.4:2.63)*Sq(1.-V)*Roll);
            },Inlet);
            if(Id==0) {
                // Unlit reverse/fog pod: individual elements behind the
                // dark bezel. Do not emit a permanent solid red rectangle.
                M.Patch(9,33,[&](int J,int K) {
                    const double U=K/16.-1.,V=J/8.;
                    return At(U*(.064+.047*V),.109+.125*V,-1.61-.25*FMath::Sin(UE_DOUBLE_PI*V));
                },Black);
                for(int J=0;J<4;++J) for(int K=-2;K<=2;++K) {
                    const FVector C=At((.022+.003*J)*K,.132+.026*J,-1.95);
                    M.Rod(C+.18*X,C-.19*X,.6,J<2?FColor(96,21,26,53):Steel,8,.86);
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
                        return At(S*((Id==2?.556:.516)+(L?.019:.0)+(Id==2?(L?.234:.272):(L?.169:.207))*U),
                            (Id==2?.274-.028*Sq(U):.255-.006*Sq(U))+(V*2.-1.)*W,
                            (L?-1.2:-.59)-.27*FMath::Sin(V*UE_DOUBLE_PI));
                    },L?Ruby:Black);
                }
                if(Id==0) {
                    // The pronounced diagonal kick terminates inside the
                    // tailpipe, never across the circular opening.
                    M.Patch(13,7,[&](int J,int K){
                        const double T=J/12.,V=K/6.;
                        return At(S*(.263+.126*T+.043*V),.025+.226*T,
                            -.71-2.44*FMath::Sin(V*UE_DOUBLE_PI)*(1.-Sq(T)))-3.*Z*Sq(1.-T);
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
        }

        void Cabin()
        {
            const FColor Seat=Id==1 ? FColor(45,79,123,190) : Id==2 ? FColor(104,42,47,183) : Hide;
            const FColor Upholstery=Id==0?FColor(57,59,63,222):Id==1?FColor(33,44,65,218):FColor(76,40,46,214);
            // Open footwells, parcel shelf behind the seats, padded door liners.
            M.Loft({{-106.,53.,15.,78.},{-91.,58.,15.,77.},{-83.,63.,17.,69.}},Fabric,.24,16);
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
                M.Rod({5.,0.,45.},{4.,0.,55.},1.42,Steel);
                M.Oval({4.,0.,56.},{3.,3.,3.2},Black);
                M.Oval({3.5,0.,58.6},{1.8,1.95,.51},Steel);
                M.Line({2.61,-1.5,59.1},{2.61,1.5,59.1},Z,.19,Black);
                for(double U:{-1.1,0.,1.1}) M.Line({2.41,U,59.1},{4.56,U,59.1},Z,.17,Black);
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
            // Three distinct display formats, informed by the LHD road
            // interiors. Original iconography; no duplicated OEM bitmaps.
            const auto Ink=[&](double U,double A,double V,double B,double W,FColor C) {
                M.Line({22.55,U,PanelZ+A},{22.55,V,PanelZ+B},-X,W,C);
            };
            const FColor Low(66,90,110,19),Active(153,181,198,19),AccentLight(182,82,37,19);
            if(Id==0) {
                // Wide horizontal menu with one selected orange row.
                for(int K=0;K<5;++K) {
                    const double V=2.82-K*1.39;
                    const FColor C=K==1?AccentLight:Low;
                    Ink(-11.,V,-10.21,V,.52,C);
                    Ink(-9.6,V,-4.08+K*.618,V,.237,K==1?Active:C);
                    Ink(8.45,V,9.22,V,.18,C);
                }
                Ink(-11.,.81,10.54,.81,.129,AccentLight);
                Ink(-11.,2.09,10.54,2.09,.129,AccentLight);
            }
            else if(Id==1) {
                // Recessed 4x2 system tiles and separate physical encoders.
                for(int J=0;J<2;++J) for(int K=0;K<4;++K){
                    const double U=-6.34+K*4.15,V=2.14-4.19*J;
                    const FColor C=K==1&&J==0?Gold:K==0?Pixel:Active;
                    for(int I=0;I<3;++I)
                        Ink(U-.73+.65*I,V-.41,U-.73+.65*I,V+.26+.34*((I+J+K)%3),.29,C);
                    Ink(U-1.,V-1.18,U+1.,V-1.18,.131,Low);
                }
                for(double S:{-1.,1.}){
                    M.Rod({22.,S*9.,67.3},{23.,S*9.,67.3},1.18,Steel,14);
                    M.Rod({21.71,S*9.,67.3},{22.1,S*9.,67.3},.94,Black,14);
                }
            }
            else {
                // Side elevation on the fastback's drive-settings page.
                for(int J=0;J<5;++J) {
                    const double V=4.09-J*1.68;
                    Ink(-16.,V,-15.24,V,.47,J==2?Gold:Low);
                    Ink(-14.79,V,-10.+J*.41,V,.231,J==2?Active:Low);
                }
                const FVector2D Outline[]={{-7.,-.84},{-6.7,.63},{-2.2,1.16},{.94,2.68},
                    {4.32,2.63},{9.85,.79},{11.9,.61},{11.7,-1.39},{-6.9,-1.39}};
                for(int K=0;K<8;++K) Ink(Outline[K].X,Outline[K].Y,Outline[K+1].X,Outline[K+1].Y,.213,Active);
                for(double U:{-3.54,8.41}) {
                    M.Rod({22.42,U,82.74},{22.65,U,82.74},1.31,Low,16);
                    M.Rod({22.36,U,82.74},{22.48,U,82.74},.86,Screen,16);
                }
                for(int I=0;I<12;++I) Ink(-16.+I*2.47,-4.83,-14.8+I*2.47,-4.83,.27,I==10?AccentLight:Low);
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
                M.Line({19.92,U-.33,H+.77},{19.92,U+.33,H+.77},-X,.164,Ice);
            }
            if(Id==0)
            {
                // A90's long recessed vent is above the radio switches.
                M.Loft({{22.,31.,72.,78.5,16.},{25.36,34.,71.,78.8,16.},
                        {30.,33.,71.,80.1,16.}},Black,.25,20);
                for(double U:{-7.93,7.93})
                    AirRegister(M,{21.42,U,75.35},6.93,2.36,0.,Hide);
                M.Line({21.33,14.7,75.24},{21.33,47.,75.24},-X,.36,Steel);
                M.Line({21.37,14.7,77.62},{21.37,47.,77.62},-X,.19,Steel);
                M.Line({21.21,-.79,74.7},{21.21,0.,76.23},-X,.25,AccentLight);
                M.Line({21.21,.79,74.7},{21.21,0.,76.23},-X,.25,AccentLight);
                M.Line({21.21,-.79,74.7},{21.21,.79,74.7},-X,.22,AccentLight);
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
            // Driver, restrained torso and fixed upper arms. Forearms and
            // gloved hands reach the rotating wheel at playback time.
            M.Oval({-38.,-37.,64.},{12.,18.,27.},Fabric);
            M.Rod({-42.,-37.,82.},{-42.,-37.,Id==2?103.:97.},6.,Hide);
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

#include "RoadNewCoupeArt.h"

#include "RoadRunningGear.h"

    // The wheel, switch packs and gloved hands move as a unit. The
    // forearm ends inside the cuff and follows the recorded rack motion.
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
            // Palm, a rolled cuff, curved knuckles and individually bent
            // fingertips. Thumb passes over the inner swell of the rim.
            M.Loft({{-7.28,3.1,-3.26,3.3,16.18*S},{-5.62,3.44,-3.63,3.67,16.31*S},
                    {-3.6,3.61,-4.17,4.04,16.55*S},{-2.11,3.63,-4.14,4.19,16.78*S},
                    {-.36,2.26,-4.,4.04,17.76*S}},Fabric,.76,16);
            M.Loft({{-7.64,3.27,-3.43,3.42,16.16*S},{-6.31,3.56,-3.63,3.62,16.28*S}},
                    Black,.78,14);
            for(int Finger=0;Finger<4;++Finger) {
                const double H=2.91-1.91*Finger;
                M.Skin(12,8,[&](int J,double A) {
                    const double T=-.83+J*.313;
                    const double R=2.63+.91*FMath::Cos(A);
                    return FVector(FMath::Sin(T)*R,S*(16.74+R*FMath::Cos(T)),
                        H+.889*FMath::Sin(A)+.14*FMath::Sin(T));
                },Finger?Fabric:Hide);
            }
            M.Rod({-3.91,S*15.27,-.17},{-2.63,S*13.81,3.22},1.37,Fabric,12);
            M.Oval({-2.41,S*13.89,3.31},{1.31,1.51,1.57},Fabric,12);
            M.Line({-5.88,S*14.22,.36},{-4.91,S*14.23,1.84},-S*Y,.245,Thread);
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
}

// Private experiment. Created only for a scripted ROAD run with explicit
// -RenderOffscreen -SimAppRoadMirrorProbe. No Widget or HUD overlays.
struct FRoadMirrorProbe
{
    using FMesh=SpectatorBody::FMesh;
    struct FInsert
    {
        FMesh Mirror;
        FVector Origin=FVector::ZeroVector, Direction=FVector::ZeroVector;
        double Fov=0.,Clip=0.;
        bool IsReady() const { return Fov>1.; }

        void Read(FMesh& Original,double Side,FVector Eye)
        {
            // The cabin/trim colour splitter hasn't run yet. Pick only the
            // known silvered face (five rings and a centre) for this QA build.
            FLinearColor Silver=FLinearColor::FromSRGBColor(FColor(84,108,127,118));
            Silver.A=118.f/255.f;
            int32 Start=INDEX_NONE;
            for(int32 I=0;I<Original.P.Num();++I)
            {
                if(Original.P[I].Y*Side<65. || !Original.C[I].Equals(Silver,1.e-5f)) continue;
                if(Start==INDEX_NONE) Start=I;
                if(I-Start!=Mirror.P.Num()) return;
                Mirror.Vertex(Original.P[I],Original.N[I],FColor::White);
            }
            const int32 Last=Mirror.P.Num()-1;
            if(Last!=160 && Last!=560) return;
            for(int32 I=0;I<Original.I.Num();I+=3)
            {
                const int32 A=Original.I[I]-Start,B=Original.I[I+1]-Start,C=Original.I[I+2]-Start;
                if(A>=0 && A<=Last && B>=0 && B<=Last && C>=0 && C<=Last) Mirror.I.Append({A,B,C});
            }
            if(Mirror.I.Num()!=27*(Last/5)) return;
            const FVector Center=Mirror.P[Last];
            // Read the optical axis from opposite equatorial points. The
            // silver insert has different widths on the S650 and 982.
            const FVector Span=Mirror.P[0]-Mirror.P[Last/10];
            // V2: the rounded rectangle only defines the bezel, not the figure
            // of the reflecting glass. Fit the actual aperture to a sphere with
            // a 130 cm radius (a reference, not a measured OEM value) and a
            // small upward pitch. The active and stock surfaces share the rim.
            const int32 Bezel=Start-Last/5;
            if(Bezel<0 || FMath::Abs(Span.Y)<.001) return;
            for(int32 I=0;I<Last/5;++I)
                if(!Mirror.P[I].Equals(Original.P[Bezel+I],.001)) return;
            constexpr double Radius=130.;
            const FVector Axis=FVector(-1.,Span.X/Span.Y,.046).GetSafeNormal();
            const FVector Ball=Center-Radius*Axis;
            for(int32 I=0;I<=Last;++I)
            {
                FVector& Pt=Mirror.P[I];
                const double B=Radius*Radius-FMath::Square(Pt.Y-Ball.Y)-FMath::Square(Pt.Z-Ball.Z);
                if(B<1.) return;
                Pt.X=Ball.X-FMath::Sqrt(B);
                Mirror.N[I]=(Pt-Ball)/Radius;
                Original.P[Start+I]=Pt;
                Original.N[Start+I]=Mirror.N[I];
                if(I<Last/5) Original.P[Bezel+I]=Pt;
            }
            const auto Ray=[&](int32 I){
                const FVector R=(Mirror.P[I]-Eye).GetSafeNormal(),N=Mirror.N[I];
                return R-2.*FVector::DotProduct(R,N)*N;
            };
            Direction=Ray(Last);
            const FQuat Basis=Direction.Rotation().Quaternion();
            double Numerator=0.,Denominator=0.,Extent=.04,FarEdge=0.;
            for(int32 I=0;I<=Last;++I)
            {
                const FVector V=Basis.UnrotateVector(Ray(I));
                const FVector P=Basis.UnrotateVector(Mirror.P[I]-Center);
                if(V.X<.4) return;
                const FVector2D A(V.Y/V.X,V.Z/V.X);
                // Least-squares apparent eye on the centre ray. Exact for
                // planar glass; the curved face uses per-vertex reflection
                // directions and a single approximation for near parallax.
                const double Q=A.X*A.X+A.Y*A.Y;
                Numerator+=P.Y*A.X+P.Z*A.Y-P.X*Q;
                Denominator+=Q;
                FarEdge=FMath::Max(FarEdge,P.X);
                Extent=FMath::Max(Extent,FMath::Max(FMath::Abs(A.X),FMath::Abs(A.Y)));
                Mirror.UV[I]=A;
            }
            if(Denominator<1.e-6 || Extent>.98) return;
            const double VirtualDistance=FMath::Clamp(Numerator/Denominator,8.,150.);
            Origin=Center-Direction*VirtualDistance;
            Clip=VirtualDistance+FarEdge+7.5;
            Extent*=1.034;
            Fov=FMath::RadiansToDegrees(2.*FMath::Atan(Extent));
            for(int32 I=0;I<=Last;++I)
            {
                const FVector2D A=Mirror.UV[I];
                Mirror.UV[I]=FVector2D(.5+.5*A.X/Extent,.5-.5*A.Y/Extent);
                Mirror.P[I]+=Mirror.N[I]*.039;
            }
        }
    };
    // Private V3 experiment. Keep each real car pose, colour and body, but
    // collapse subpixel detail on traffic at least eight metres behind the
    // reflective face. Only the test mirror sees these stand-ins. The hero
    // car and close passing cars keep their full geometry.
    struct FTrafficLOD
    {
        FMesh Coat,Trim;
        void Build(const FMesh& Body,const FMesh& Glass,int32 End,int32 Family)
        {
            // One common position reduction avoids holes between paint and
            // an adjoining trim batch. Normals and colours stay per batch.
            const auto Reduce=[&](const FMesh& M,int32 Count,bool Glazed)
            {
                TMap<FIntVector,int32> Cells;
                TArray<FVector> Means; TArray<int32> Div,Indices;
                const double Cm=Glazed?6.:5.5;
                for(int32 I=0;I<Count;++I)
                {
                    const FVector P=M.P[I]/Cm;
                    const FIntVector K(FMath::RoundToInt(P.X),FMath::RoundToInt(P.Y),FMath::RoundToInt(P.Z));
                    const int32* Found=Cells.Find(K);
                    const int32 T=Found?*Found:Means.Num();
                    if(!Found) {Cells.Add(K,T);Means.Add(FVector::ZeroVector);Div.Add(0);}
                    Means[T]+=M.P[I]; ++Div[T]; Indices.Add(T);
                }
                for(int32 I=0;I<Means.Num();++I) Means[I]/=double(Div[I]);
                TMap<int32,int32> Map;
                for(int32 J=0;J<M.I.Num();J+=3)
                {
                    const int32 A=M.I[J],B=M.I[J+1],C=M.I[J+2];
                    if(A>=Count || B>=Count || C>=Count) continue;
                    if(Indices[A]==Indices[B] || Indices[B]==Indices[C] || Indices[A]==Indices[C]) continue;
                    const bool Painted=!Glazed && FMath::Abs(M.C[A].A-74.f/255.f)<.001f
                        && FMath::Abs(M.C[B].A-74.f/255.f)<.001f && FMath::Abs(M.C[C].A-74.f/255.f)<.001f;
                    FMesh& Out=Painted?Coat:Trim;
                    for(int32 V:{A,B,C})
                    {
                        const int32 Key=Indices[V]*2+int32(Painted);
                        if(const auto* Prev=Map.Find(Key)) {Out.I.Add(*Prev);continue;}
                        const int32 New=Out.P.Num();
                        Map.Add(Key,New);
                        Out.Vertex(Means[Indices[V]],M.N[V],FColor(37,47,57,132));
                        if(!Glazed) Out.C[New]=M.C[V];
                        Out.I.Add(New);
                    }
                }
            };
            Reduce(Body,End,false);
            Reduce(Glass,Glass.P.Num(),true);
            const RoadArt::FShape& Shape=Family<3?RoadArt::Carspec[Family]:RoadArt::NewDimensions[Family-3];
            constexpr double HalfTrack[][2]={{79.75,79.5},{77.75,78.25},{79.4,82.15},{80.85,80.25},{76.35,76.75}};
            for(int32 K=0;K<4;++K)
            {
                const double S=K&1?1.:-1.;
                const RoadArt::FRoadAxle Axle(Family,K<2,S);
                const FVector Centre((K<2?1.:-1.)*Shape.Axle,S*HalfTrack[Family][K/2],Axle.Radius);
                Trim.Ring(Centre,Axle.Radius,Axle.Half-.2,RoadArt::Rubber,18);
                Trim.Ring(Centre+Axle.Axis*Axle.Half,Axle.Bead,.37,RoadArt::Steel,16);
                Trim.Ring(Centre+Axle.Axis*(Axle.Half+.51),Axle.Bead-2.,.24,RoadArt::Hide,16);
            }
        }
    };
    FTrafficLOD Reduced[5];
    struct FTrafficSlot
    {
        TWeakObjectPtr<AActor> Original;
        TWeakObjectPtr<UMaterialInterface> Coat;
        TWeakObjectPtr<UProceduralMeshComponent> Low;
    };
    FTrafficSlot Traffic[SimMaxCars];
    TWeakObjectPtr<UMaterialInterface> Surface;
    int32 LodBuilt=0,LodFreed=0,LodMax=0;
    void SetTraffic(USceneCaptureComponent2D* Camera,FVector Mount,FQuat Rotation,const TArray<FTransform>& Bodies)
    {
        Camera->HiddenActors.Reset();
        int32 Drawn=0;
        for(int32 I=0;I<SimMaxCars;++I)
        {
            auto& T=Traffic[I];
            if(!Bodies.IsValidIndex(I) || !T.Original.IsValid() || !T.Coat.IsValid() || !Surface.IsValid()) continue;
            const FVector Q=Rotation.UnrotateVector(Bodies[I].TransformPosition(FVector(0.,0.,65.))-Mount);
            const bool Far=I!=Car && !T.Original->IsHidden() && Q.X>=840. && Q.X<7000. &&
                FMath::Abs(Q.Y)<Q.X*.34+365. && FMath::Abs(Q.Z)<Q.X*.34+365.;
            if(!Far) { if(T.Low.IsValid()) T.Low->SetVisibility(false);continue; }
            if(!T.Low.IsValid())
            {
                auto& L=Reduced[RoadSportRoster::FamilyBySlot(I)];
                if(L.Coat.P.IsEmpty() || L.Trim.P.IsEmpty()) {++Errors; continue;}
                auto* Part=NewObject<UProceduralMeshComponent>(Rig.Get());
                Rig->AddInstanceComponent(Part);
                Part->SetupAttachment(Rig->GetRootComponent());
                Part->SetAbsolute(true,true,true);
                Part->SetMobility(EComponentMobility::Movable);
                Part->SetCanEverAffectNavigation(false);
                Part->SetCollisionEnabled(ECollisionEnabled::NoCollision);
                Part->SetGenerateOverlapEvents(false);
                Part->SetVisibleInSceneCaptureOnly(true);
                Part->SetCastShadow(false);
                Part->SetVisibleInRayTracing(false);
                Part->SetAffectDistanceFieldLighting(false);
                Part->SetAffectDynamicIndirectLighting(false);
                Part->RegisterComponent();
                const auto Add=[&](int32 Idx,const FMesh& M,UMaterialInterface* Mat)
                {
                    Part->SetMaterial(Idx,Mat);
                    Part->CreateMeshSection_LinearColor(Idx,M.P,M.I,M.N,M.UV,M.C,{},false,false);
                };
                Add(0,L.Coat,T.Coat.Get());Add(1,L.Trim,Surface.Get());
                T.Low=Part; ++LodBuilt;
            }
            T.Low->SetWorldTransform(Bodies[I]);
            T.Low->SetVisibility(true);
            Camera->HiddenActors.Add(T.Original.Get());
            ++Drawn;
        }
        LodMax=FMath::Max(LodMax,Drawn);
    }
    FInsert Faces[5][2];
    TWeakObjectPtr<ASceneCapture2D> Rig;
    TWeakObjectPtr<UProceduralMeshComponent> Mesh;
    TWeakObjectPtr<UMaterialInstanceDynamic> Film;
    int32 Car=INDEX_NONE,SideIndex=INDEX_NONE,Captures[2]={0,0},Started=0,Closed=0,Errors=0;
    int64 LastFrame=-1,Age=0,MaxAge=0;
    double LastTime=-1.,FastestPeriod=.076;
    FString Audit,ReportPath;
    float Reflectance=.66f;
    int32 Pixels=224;

    FRoadMirrorProbe()
    {
        FParse::Value(FCommandLine::Get(),TEXT("SimAppRoadMirrorReport="),ReportPath);
        FParse::Value(FCommandLine::Get(),TEXT("SimAppMirrorReflectance="),Reflectance);
        FParse::Value(FCommandLine::Get(),TEXT("SimAppMirrorPixels="),Pixels);
        float Hz=16.f;
        FParse::Value(FCommandLine::Get(),TEXT("SimAppMirrorHz="),Hz);
        FastestPeriod=1./FMath::Clamp(Hz,8.f,60.f);
        Pixels=FMath::Clamp(Pixels,96,448);
        Reflectance=FMath::Clamp(Reflectance,.10f,.99f);
        Audit+=FString::Printf(TEXT("v3 linear-hdr pixels=%d period=%.5f rho=%.3f\n"),Pixels,FastestPeriod,Reflectance);
    }
    void Cache(FMesh& M,int32 Family,FVector Eye)
    {
        for(int32 Side=0;Side<2;++Side)
        {
            auto& Face=Faces[Family][Side];
            Face.Read(M,Side?1.:-1.,Eye);
            if(!Face.IsReady()) ++Errors;
            Audit+=FString::Printf(TEXT("family=%d side=%d vertices=%d cam=%s ray=%s fov=%.3f clip=%.3f\n"),
                Family,Side,Face.Mirror.P.Num(),*Face.Origin.ToString(),*Face.Direction.ToString(),Face.Fov,Face.Clip);
        }
    }
    FString State() const
    {
        return FString::Printf(TEXT(" lod=%d/%d lodMax=%d mir_car=%d side=%d captures=%d/%d age=%lld maxage=%lld sessions=%d/%d mesh=%d film=%d rig=%d errors=%d"),
            LodBuilt,LodFreed,LodMax,Car,SideIndex,Captures[0],Captures[1],Age,MaxAge,Started,Closed,Mesh.IsValid(),Film.IsValid(),Rig.IsValid(),Errors);
    }
    void Close()
    {
        if(Rig.IsValid()) for(auto& T:Traffic) if(auto* L=T.Low.Get())
        {
            L->SetVisibility(false);
            L->SetMaterial(0,nullptr); L->SetMaterial(1,nullptr);
            Rig->RemoveInstanceComponent(L);
            L->DestroyComponent();
            T.Low.Reset(); ++LodFreed;
        }
        if(auto* Part=Mesh.Get())
        {
            Part->SetVisibility(false);
            Part->SetMaterial(0,nullptr);
            if(auto* Owner=Part->GetOwner()) Owner->RemoveInstanceComponent(Part);
            Part->DestroyComponent();
        }
        if(auto* MID=Film.Get()) MID->SetTextureParameterValue(TEXT("SlateUI"),nullptr);
        if(auto* Actor=Rig.Get())
        {
            if(auto* Camera=Actor->GetCaptureComponent2D())
            {
                auto* Target=Camera->TextureTarget.Get();
                Camera->TextureTarget=nullptr;
                if(Target) Target->ReleaseResource();
            }
            Actor->Destroy();
            ++Closed;
        }
        Mesh.Reset(); Film.Reset(); Rig.Reset();
        LastFrame=-1; Age=0; Car=SideIndex=INDEX_NONE;
    }
    bool Open(UWorld* World,AActor* Owner,const FInsert& Face)
    {
        if(!World || !Owner || !Face.IsReady()) return false;
        auto* Source=LoadObject<UMaterialInterface>(nullptr,
            TEXT("/Engine/EngineMaterials/Widget3DPassThrough_Opaque.Widget3DPassThrough_Opaque"));
        if(!Source) return false;
        auto* Actor=World->SpawnActor<ASceneCapture2D>();
        if(!Actor) return false;
        Rig=Actor; ++Started;
        auto* Cam=Actor->GetCaptureComponent2D();
        if(!Cam) return false;
        Cam->bCaptureEveryFrame=false;
        Cam->bCaptureOnMovement=false;
        Cam->bAlwaysPersistRenderingState=true;
        Cam->CaptureSource=SCS_SceneColorHDRNoAlpha;
        Cam->ShowFlags.SetPostProcessing(false);
        Cam->ShowFlags.SetAntiAliasing(false);
        Cam->ShowFlags.SetVolumetricLightmap(false);
        Cam->ShowFlags.SetAmbientCubemap(false);
        Cam->ShowFlags.SetNaniteMeshes(false);
        Cam->ShowFlags.SetContactShadows(false);
        Cam->ShowFlags.SetLightFunctions(false);
        Cam->ShowFlags.SetParticles(false);
        Cam->MaxViewDistanceOverride=6500.f;
        Cam->LODDistanceFactor=3.5f;
        Cam->FOVAngle=float(Face.Fov);
        Cam->bOverride_CustomNearClippingPlane=true;
        Cam->CustomNearClippingPlane=float(Face.Clip);
        Cam->ShowFlags.SetDynamicShadows(false);
        Cam->ShowFlags.SetMotionBlur(false);
        Cam->ShowFlags.SetEyeAdaptation(false);
        Cam->ShowFlags.SetBloom(false);
        Cam->ShowFlags.SetScreenSpaceReflections(false);
        Cam->ShowFlags.SetAmbientOcclusion(false);
        Cam->ShowFlags.SetVolumetricFog(false);
        Cam->PostProcessSettings.bOverride_DynamicGlobalIlluminationMethod=true;
        Cam->PostProcessSettings.DynamicGlobalIlluminationMethod=EDynamicGlobalIlluminationMethod::None;
        Cam->PostProcessSettings.bOverride_ReflectionMethod=true;
        Cam->PostProcessSettings.ReflectionMethod=EReflectionMethod::None;
        Cam->PostProcessBlendWeight=1.f;
        auto* RT=NewObject<UTextureRenderTarget2D>(Actor);
        RT->ClearColor=FLinearColor(.049f,.062f,.083f,1.f);
        RT->InitCustomFormat(Pixels,Pixels,PF_FloatR11G11B10,true);
        RT->UpdateResourceImmediate(true);
        Cam->TextureTarget=RT;
        auto* MID=UMaterialInstanceDynamic::Create(Source,Actor);
        if(!MID) return false;
        Film=MID;
        MID->SetTextureParameterValue(TEXT("SlateUI"),RT);
        MID->SetVectorParameterValue(TEXT("TintColorAndOpacity"),FLinearColor(Reflectance*.965f,Reflectance,Reflectance*1.038f,1.f));
        MID->SetScalarParameterValue(TEXT("OpacityFromTexture"),0.f);
        Mesh=Face.Mirror.Install(Owner,MID);
        if(!Mesh.IsValid()) return false;
        Mesh->SetCastShadow(false);
        Cam->HideComponent(Mesh.Get());
        return true;
    }
    void Update(UWorld* World,AActor* Owner,int32 Slot,int32 Family,const TArray<FTransform>& Bodies,
        FVector Eye,FRotator Look,int64 Frame)
    {
        if(!Owner || !Bodies.IsValidIndex(Slot) || Errors) { Close();return; }
        const auto& Body=Bodies[Slot];
        const FQuat Local=Body.InverseTransformRotation(Look.Quaternion());
        const FVector Origin=Body.InverseTransformPosition(Eye);
        const int32 Which=Local.GetForwardVector().Y>0.?1:0;
        auto& Face=Faces[Family][Which];
        if(!Face.IsReady()) {Close();return;}
        const FVector D=Local.UnrotateVector(Face.Mirror.P.Last()-Origin);
        // Explicit side glance. Do not render both mirrors, a sliver of
        // a mirror at the frame edge, or unused views while facing forward.
        if(D.X<25. || FMath::Abs(D.Y)>.392*D.X || FMath::Abs(D.Z)>.255*D.X)
        {Close();return;}
        if(Slot!=Car || Which!=SideIndex || !Mesh.IsValid() || !Rig.IsValid() || !Film.IsValid())
        {
            Close();
            if(!Open(World,Owner,Face)) {++Errors; Close();return;}
            Car=Slot;SideIndex=Which;
        }
        const double Now=FPlatformTime::Seconds();
        Age=Frame-LastFrame;
        if(LastFrame>=0 && Age>=0 && (Age==0 || (Age<6 && Now-LastTime<FastestPeriod)))
        { MaxAge=FMath::Max(MaxAge,Age);return; }
        const FQuat Rotation=Body.TransformRotation(Face.Direction.Rotation().Quaternion());
        const FVector Mount=Body.TransformPosition(Face.Origin);
        Rig->SetActorLocationAndRotation(Mount,Rotation);
        SetTraffic(Rig->GetCaptureComponent2D(),Mount,Rotation,Bodies);
        Rig->GetCaptureComponent2D()->CaptureSceneDeferred();
        ++Captures[Which]; LastFrame=Frame; LastTime=Now; Age=0;
        if(!ReportPath.IsEmpty() && Captures[0]+Captures[1]<700)
        {
            int32 Nearby=INDEX_NONE;
            double Best=1.e9;
            FVector Rel=FVector::ZeroVector;
            for(int32 J=0;J<Bodies.Num();++J)
            {
                if(J==Slot) continue;
                const FVector Q=Rotation.UnrotateVector(Bodies[J].TransformPosition(FVector(0.,0.,66.))-Mount);
                if(Q.X>120. && Q.X<8400. && Q.X<Best && FMath::Abs(Q.Y)<.28*Q.X+85. && FMath::Abs(Q.Z)<.28*Q.X+70.)
                { Best=Q.X; Rel=Q; Nearby=J; }
            }
            Audit+=FString::Printf(TEXT("shot=%d side=%d tick=%lld wall=%.4f near=%d target=%s\n"),
                Slot,Which,Frame,Now,Nearby,*Rel.ToString());
        }
    }
    void Stop()
    {
        Close();
        if(!ReportPath.IsEmpty()) FFileHelper::SaveStringToFile(Audit+State()+TEXT("\n"),*ReportPath,
            FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM);
    }
};

void FRoadCarGrid::ProbeTick(UWorld* World,int32 Slot,const TArray<FTransform>& Bodies,FVector Eye,FRotator Look,int64 Frame)
{
    if(!Probe) return;
    if(!Cars.IsValidIndex(Slot) || !Cars[Slot].Shell.IsValid()) { Probe->Close();return; }
    Probe->Update(World,Cars[Slot].Shell->GetOwner(),Slot,RoadSportRoster::FamilyBySlot(Slot),Bodies,Eye,Look,Frame);
}
void FRoadCarGrid::ProbeStop()
{
    if(Probe) Probe->Stop();
    Probe.Reset();
}
FString FRoadCarGrid::ProbeReport() const
{
    return Probe?Probe->State():FString();
}

bool FRoadCarGrid::Bind(UWorld* World,const TArray<FLinearColor>& Paint)
{
    using namespace RoadArt;
    auto* Surface=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_GT3CabinStable.M_GT3CabinStable"));
    auto* Glazing=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_RoadLaminatedGlass.M_RoadLaminatedGlass"));
    auto* PaintMaster=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/M_RoadAutoCoat.M_RoadAutoCoat"));
    // Use the existing cooked optical shaders only on the physical
    // covers and silvered bowls, not on the dashboard or body glass.
    auto* FrontCover=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/CarEffects/M_GT3OpticPolycarbonate.M_GT3OpticPolycarbonate"));
    auto* RearCover=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/CarEffects/M_GT3OpticGarnet.M_GT3OpticGarnet"));
    auto* Reflector=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/CarEffects/M_GT3OpticReflector.M_GT3OpticReflector"));
    if(!World || !Surface || !Glazing || !PaintMaster || Cars.Num()) return false;
    Cars.SetNum(SimMaxCars);
    if(FParse::Param(FCommandLine::Get(),TEXT("RenderOffscreen")) &&
       FParse::Param(FCommandLine::Get(),TEXT("SimAppRoadMirrorProbe")) &&
       !FParse::Param(FCommandLine::Get(),TEXT("NullRHI")))
        Probe=MakeShared<FRoadMirrorProbe>();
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
    FMesh Arm;
    Arm.Loft({{0.,5.,-5.,5.},{11.,4.5,-4.5,4.5},{20.,3.35,-3.35,3.35}},Fabric,.95,12);
    FinishCabin(Arm,0);
    // Build the dense fixed topology once per family. Install takes a
    // private copy, so colours and registration can change between slots.
    const auto InstallFamily=[&](int Id,auto& Body,int32 CabinStart)
    {
        if(Probe)
        {
            auto& L=Probe->Reduced[Id];
            L.Build(Body.M,Body.Glass,CabinStart,Id);
            Probe->Surface=Surface;
            Probe->Audit+=FString::Printf(TEXT("family=%d liteTris=%d\n"),Id,(L.Coat.I.Num()+L.Trim.I.Num())/3);
            for(int32 I=0;I<SimMaxCars;++I) if(RoadSportRoster::FamilyBySlot(I)==Id)
            {
                FVector Eye,Target;
                if(View(I,true,Eye,Target)) Probe->Cache(Body.M,Id,Eye);
                break;
            }
        }
        FMesh Controls=Steering(Id);
        FinishCabin(Controls,0);
        FinishCabin(Body.M,CabinStart);
        // Use the opaque PBR paint already cooked with the app. A single
        // alpha tag separates exterior body panels from lamps and cabin trim;
        // the latter keep the original readable textured material.
        FMesh Panels, Trim;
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
        const int32 Start=Trim.P.Num(),StartI=Trim.I.Num();
        FMesh Wheels[4],Calipers[4];
        for(int K=0;K<4;++K) {
            const FRoadAxle Axle(Id,K<2,(K&1)?1.:-1.);
            Wheels[K]=Axle.RollingMesh();
            Calipers[K]=Axle.BrakeCaliper();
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
            Car.Shell=Panels.Install(Owner,PaintFinish);
            if(Probe)
            {
                Probe->Traffic[Index].Original=Owner;
                Probe->Traffic[Index].Coat=PaintFinish;
            }
            Registration(Trim,Body.PlatePos,Index+1);
            if(Id==3) Registration(Trim,Body.Skin(Body.D.Nose,0.,.426)+X*2.37,Index+1,true);
            Trim.Install(Owner,Surface);
            Trim.P.SetNum(Start,EAllowShrinking::No);
            Trim.N.SetNum(Start,EAllowShrinking::No);
            Trim.C.SetNum(Start,EAllowShrinking::No);
            Trim.UV.SetNum(Start,EAllowShrinking::No);
            Trim.I.SetNum(StartI,EAllowShrinking::No);
            // Only exterior, near-vertical glazing sees this attenuation.
            // Eye positions inside the cabin keep their existing transmission.
            auto* WindowFilm=UMaterialInstanceDynamic::Create(Glazing,Owner);
            if(!WindowFilm) return false;
            WindowFilm->SetScalarParameterValue(TEXT("SideGlassOpacity"),Id==1||Id==3?.486f:.461f);
            Body.Glass.Install(Owner,WindowFilm)->SetCastShadow(false);
            Body.Optics.Polycarbonate.Install(Owner,FrontCover?FrontCover:Glazing)->SetCastShadow(false);
            Body.Optics.Garnet.Install(Owner,RearCover?RearCover:Glazing)->SetCastShadow(false);
            Body.Optics.Reflectors.Install(Owner,Reflector?Reflector:Surface)->SetCastShadow(false);
            Car.Stop=Body.Stop.Install(Owner,Surface);
            Car.Stop->SetCastShadow(false);
            Car.Helm=Helmet(Colour).Install(Owner,Surface);
            Car.Controls=Controls.Install(Owner,Surface);
            Car.Cluster=Readout(0,0,Id).Install(Owner,Surface);
            Car.Cluster->SetCastShadow(false);
            for(auto& Part:Car.Arm) Part=Arm.Install(Owner,Surface);
            for(int K=0;K<4;++K) {
                Car.Wheel[K]=Wheels[K].Install(Owner,Surface);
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
            Body.Shell();
            Body.Canopy();
            Body.Face(true);
            Body.Face(false);
            const int32 CabinStart=Body.M.P.Num();
            Body.Cabin();
            if(!InstallFamily(Id,Body,CabinStart)) return false;
        }
        else
        {
            FNewCoach Body(Id,BasePaint);
            const int32 CabinStart=Body.Build();
            if(!InstallFamily(Id,Body,CabinStart)) return false;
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
        const bool Lit=FMath::Lerp(A.Pedals[Index].brake,B.Pedals[Index].brake,Alpha)>.02;
        if(Stop->IsVisible()!=Lit) Stop->SetVisibility(Lit);
    }
    const int Family=RoadSportRoster::FamilyBySlot(Index);
    if(auto* Helm=Car.Helm.Get())
        Helm->SetRelativeLocationAndRotation({-42.,-37.,Family==2||Family==3?108.:102.},FRotator(-3.,FMath::Clamp(Steer*72.,-15.,15.),0.));
    const FTransform Grip(FRotator(-14.,0.,FMath::Clamp(Steer*510.,-71.,71.)),FVector(6.,-37.,74.));
    if(auto* Rim=Car.Controls.Get()) Rim->SetRelativeTransform(Grip);
    for(int K=0;K<2;++K) if(auto* Arm=Car.Arm[K].Get())
    {
        const double S=K?1.:-1.;
        const FVector Elbow(-16.,-37.+S*20.,62.);
        const FVector Reach=Grip.TransformPosition({-5.83,S*16.28,0.})-Elbow;
        Arm->SetRelativeTransform(FTransform(Reach.Rotation(),Elbow,FVector(Reach.Length()/20.,1.,1.)));
    }
    const int Gear=Alpha<.5 ? A.Gear[Index] : B.Gear[Index];
    const int RPM=FMath::Clamp(FMath::RoundToInt(FMath::Lerp(A.EngineRpm[Index],B.EngineRpm[Index],Alpha)/410.),0,18);
    const int Read=Gear*32+RPM;
    if(Read!=Car.LastReadout && Car.Cluster.IsValid())
    {
        const auto M=RoadArt::Readout(Gear,RPM,Family);
        Car.Cluster->UpdateMeshSection_LinearColor(0,M.P,M.N,M.UV,M.C,{},false);
        Car.LastReadout=Read;
    }
}

bool FRoadCarGrid::View(int32 Index,bool bPassenger,FVector& Eye,FVector& Target)
{
    if(Index<0 || Index>=SimMaxCars) return false;
    static constexpr double EyeHeight[]={105.,105.,111.,111.,105.};
    static_assert(UE_ARRAY_COUNT(EyeHeight)==RoadSportRoster::FamilyCount);
    Eye=FVector(bPassenger?-39.:-24.,bPassenger?37.:-37.,EyeHeight[RoadSportRoster::FamilyBySlot(Index)]);
    Target=FVector(320.,bPassenger?19.:-37.,66.);
    return true;
}
