// Badges, panel seams, side lights and small fittings that the coach builders share. Dimensions in cm.
// Included inside RoadArt (RoadCarGrid.cpp), after the headers above it there.
#pragma once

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
