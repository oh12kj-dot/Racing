#pragma once

#include "CoreMinimal.h"
#include "FormulaAx26Body.h"
#include "SpectatorBodyMesh.h"
#include "FormulaTeamOrigin.h"

// The single-seater of a real team, built from one table of measured values (FTeamBody).
// +X is the nose, +Y the right-hand side, Z=0 the road, centimetres from the axle midpoint.
// How the values were measured: docs/car-references/f1/MEASURE-F1.md. Included by FormulaGrid.cpp only.
namespace FormulaTeam
{
    using SpectatorBody::FMesh;
    using FormulaArt::Carbon;
    using FormulaArt::Inlet;

    // What a surface is finished in. Main is the colour the garage replaces.
    enum EFinish : int32 { Main, Accent, Dark, Weave, Black, Pattern, Extra, Extra2, FinishCount };

    // A closed section. Belt is the height of the widest point; the powers shape the part above and below it.
    struct FKey { double X,HalfWidth,Base,Top,Belt,Above,Below,Centre; };
    // Half a section as points (Y, Z) from the top centre line outwards and down.
    struct FRow { double X; TArray<FVector2D> Half; };
    // An aerofoil station: leading edge, chord, angle (radians, nose down positive) and thickness.
    struct FFoil { double Y,LeadX,LeadZ,Chord,Angle,Thick; };
    // One height of a thin upright plate.
    struct FLevel { double Z,Fore,Aft,Y; };
    struct FTube { FVector From,To; double Radius,Flat; EFinish Finish=Weave; };
    struct FSlab { FVector Corner[4]; double Thick; EFinish Finish; };
    enum EPart : int32 { Nose, Pod, Cover, Fin, FrontPlate, FrontFlap, RearFlap, Halo, RearPlate, FrontMain, RearMain, Airbox, Mirror, PartCount };
    // A painted area: a polygon seen from the side (X, Z) or from above (X, Y >= 0, mirrored).
    struct FArea { EPart Part; bool bFromAbove; EFinish Finish; TArray<FVector2D> Edge; };
    // A panel gap: a line seen from the side (X, Z).
    struct FGap { EPart Part; TArray<FVector2D> Line; };

    // The team's own mark: outlines painted into the surface. View 0 is the side (X, Z), 1 above (X, Y), 2 the front (Y, Z).
    // Side -1 is the left of the car, 1 the right, 0 both. Only and Except pick the paint it may cover (FinishCount: any).
    struct FMark { uint32 Parts; int32 View, Side; FColor Ink; int32 Only, Except; const int16* At; const int16* Ends; int32 Loops; };

    constexpr bool TeamMarks=true; // false builds every car without the makers' and teams' marks

    struct FTeamBody
    {
        FColor Finish[FinishCount];
        FVector Cockpit;                 // how far the driver, the wheel and the eye sit from the AX-26 ones
        FVector PipeRoot;                // where the tail pipe leaves the engine cover
        FVector Exhaust;                 // where the hot gas leaves
        TArray<FKey> NoseKeys, PodKeys, RailKeys, FloorKeys, KeelKeys, TailKeys;
        TArray<FRow> CoverRows;
        TArray<FVector2D> FinTop, FinFoot;
        FKey InletThroat; double PodSweep;
        FKey AirRim, AirThroat; double AirRake;
        TArray<FVector> HaloPath; FVector2D HaloTube;
        TArray<FVector2D> PillarFront, PillarBack; double PillarHalf;
        TArray<TArray<FFoil>> FrontFoils, RearFoils;
        TArray<FLevel> FrontPlate, RearPlate;
        TArray<FVector> FootOuter, FootInner;
        TArray<FTube> Tubes, MirroredTubes;
        TArray<FSlab> MirroredSlabs;
        FVector MirrorLow, MirrorHigh;
        double MirrorTilt=0.;            // rise per cm outwards
        bool bDarkMouth=true;            // the tunnel of the sidepod mouth is black up to the lip
        bool bPlainInside=false;         // the inner faces of the wing end plates keep the bare finish
        EFinish FrontInside=Weave;       // ... or, at the front, this colour
        double MirrorSweep=0.;           // forward per cm outwards
        EFinish RimEdge=Accent, HaloLine=Accent, HaloMain=Dark, MirrorBody=Dark, MirrorTop=Accent;
        double FinRake=3.;               // half of what the foot of the fin reaches behind its top
        TArray<FArea> Areas;
        TArray<FGap> Gaps;
        double NumberX; FColor NumberInk;
        FColor PlateInk=FormulaArt::White; double PlateNumberZ=81.; // the number on the rear wing plate
        const FMark* Marks=nullptr; int32 MarkCount=0;
    };

    // Monotone cubic through (X, V); X rises or falls all the way.
    template<typename FX,typename FV>
    double Curve(int32 Count,FX At,FV Value,double X)
    {
        const double Way=At(Count-1)>At(0) ? 1. : -1.;
        if(Way*(X-At(0))<=0.) return Value(0);
        if(Way*(X-At(Count-1))>=0.) return Value(Count-1);
        int32 J=0;
        while(J+2<Count && Way*(X-At(J+1))>0.) ++J;
        const auto Slope=[&](int32 K){ return (Value(K+1)-Value(K))/(At(K+1)-At(K)); };
        const auto Tangent=[&](int32 K)
        {
            if(K==0) return Slope(0);
            if(K==Count-1) return Slope(Count-2);
            const double A=Slope(K-1), B=Slope(K);
            return A*B<=0. ? 0. : 2.*A*B/(A+B);
        };
        const double H=At(J+1)-At(J), T=(X-At(J))/H, U=1.-T;
        return Value(J)*(1.+2.*T)*U*U+H*Tangent(J)*T*U*U+Value(J+1)*T*T*(3.-2.*T)-H*Tangent(J+1)*T*T*U;
    }

    inline FKey KeyAt(const TArray<FKey>& Keys,double X)
    {
        const auto Take=[&](double FKey::*Field){ return Curve(Keys.Num(),[&](int32 K){return Keys[K].X;},[&](int32 K){return Keys[K].*Field;},X); };
        return {X,Take(&FKey::HalfWidth),Take(&FKey::Base),Take(&FKey::Top),Take(&FKey::Belt),Take(&FKey::Above),Take(&FKey::Below),Take(&FKey::Centre)};
    }
    inline FVector OnKey(const FKey& Key,double A,double Side=1.)
    {
        const double C=FMath::Cos(A), S=FMath::Sin(A), Power=S>=0. ? Key.Above : Key.Below;
        return FVector(Key.X,Side*Key.Centre+Key.HalfWidth*FMesh::Round(C,Power),
            Key.Belt+(S>=0. ? Key.Top-Key.Belt : Key.Belt-Key.Base)*FMesh::Round(S,Power));
    }
    inline double TopAt(const TArray<FKey>& Keys,double X,double Y)
    {
        const FKey Key=KeyAt(Keys,X);
        const double U=FMath::Min(1.,FMath::Abs(Y-Key.Centre)/Key.HalfWidth);
        return Key.Belt+(Key.Top-Key.Belt)*FMath::Pow(1.-FMath::Pow(U,2./Key.Above),.5*Key.Above);
    }
    // The sections, faired lengthwise in steps of about Step cm.
    inline void Hull(FMesh& M,const TArray<FKey>& Keys,FColor Paint,double Step,int32 Sides,double Side=1.,bool bSeal=true)
    {
        const double From=Keys[0].X, To=Keys[Keys.Num()-1].X;
        const int32 Rows=FMath::Max(2,FMath::RoundToInt(FMath::Abs(To-From)/Step)+1);
        TArray<FKey> Fine;
        for(int32 J=0;J<Rows;++J) Fine.Add(KeyAt(Keys,From+(To-From)*J/(Rows-1)));
        M.Skin(Rows,Sides,[&](int32 J,double A){ return OnKey(Fine[J],A,Side); },Paint,bSeal);
    }

    // ---- paint and panel gaps: cut into the surface itself, so there is nothing to float or flicker ----

    inline bool Inside(const TArray<FVector2D>& Edge,FVector2D Q)
    {
        bool bInside=false;
        for(int32 K=0,L=Edge.Num()-1;K<Edge.Num();L=K++)
        {
            const FVector2D A=Edge[L], B=Edge[K];
            if((A.Y>Q.Y)!=(B.Y>Q.Y) && Q.X<A.X+(Q.Y-A.Y)*(B.X-A.X)/(B.Y-A.Y)) bInside=!bInside;
        }
        return bInside;
    }

    // Rounds a measured outline: gentle bends over their whole length, sharp corners by about a centimetre.
    inline TArray<FVector2D> Faired(const TArray<FVector2D>& Edge)
    {
        TArray<FVector2D> Now=Edge;
        for(int32 Pass=0;Pass<2;++Pass)
        {
            TArray<FVector2D> Next;
            const int32 Count=Now.Num();
            for(int32 K=0;K<Count;++K)
            {
                const FVector2D B=Now[K], A=Now[(K+Count-1)%Count]-B, C=Now[(K+1)%Count]-B;
                const double SA=FMath::Sqrt(A.X*A.X+A.Y*A.Y), SC=FMath::Sqrt(C.X*C.X+C.Y*C.Y);
                const bool bSharp=-(A.X*C.X+A.Y*C.Y)<.6*SA*SC;
                const double Reach=bSharp ? (Pass ? .3 : .9) : 1.e9;
                Next.Add(B+A*FMath::Min(.25,Reach/SA)); Next.Add(B+C*FMath::Min(.25,Reach/SC));
            }
            Now=Next;
        }
        return Now;
    }

    struct FCutter
    {
        FMesh& M;
        const TArray<FVector2D>& Edge;
        bool bFromAbove;
        FLinearColor Ink;
        TArray<int32> Out;
#if !UE_BUILD_SHIPPING
        TArray<uint32> OriginOut;
        uint32 OriginId=0;
        bool bOrigin=false;
#endif
        void Input(int32 I)
        {
#if !UE_BUILD_SHIPPING
            bOrigin=FormulaTeamOrigin::ReadFace(M,I/3,OriginId);
#endif
        }
        void Raw(int32 A,int32 B,int32 D)
        {
            Out.Append({A,B,D});
#if !UE_BUILD_SHIPPING
            if(bOrigin)OriginOut.Add(OriginId);
#endif
        }
        void Prefix(int32 First)
        {
            for(int32 K=0;K<First;K+=3){Input(K);Raw(M.I[K],M.I[K+1],M.I[K+2]);}
        }
        void ResetOutput()
        {
            Out.Reset();
#if !UE_BUILD_SHIPPING
            OriginOut.Reset();
#endif
        }
        void CommitOutput()
        {
#if !UE_BUILD_SHIPPING
            FormulaTeamOrigin::Commit(M,MoveTemp(OriginOut),Out.Num());
#endif
            M.I=Out;
        }

        FVector2D Flat(int32 V) const { const FVector P=M.P[V]; return bFromAbove ? FVector2D(P.X,FMath::Abs(P.Y)) : FVector2D(P.X,P.Z); }
        int32 Copy(int32 V) { const FVector P=M.P[V], N=M.N[V]; const FVector2D T=M.UV[V]; const FLinearColor C=M.C[V]; M.P.Add(P); M.N.Add(N); M.UV.Add(T); return M.C.Add(C); }
        int32 Between(int32 A,int32 B,double T)
        {
            const FVector P=M.P[A]*(1.-T)+M.P[B]*T, N=(M.N[A]*(1.-T)+M.N[B]*T).GetSafeNormal();
            const FVector2D U=M.UV[A]*(1.-T)+M.UV[B]*T;
            const FLinearColor C=M.C[A];
            M.P.Add(P); M.N.Add(N); M.UV.Add(U); return M.C.Add(C);
        }
        void Emit(int32 A,int32 B,int32 D,bool bInk)
        {
            if(bInk) for(int32* V:{&A,&B,&D}) { *V=Copy(*V); M.C[*V]=Ink; }
            Raw(A,B,D);
        }
        // Splits the triangle where a value that is linear over it passes zero; Then gets each piece.
        template<typename FThen>
        void Split(int32 A,int32 B,int32 D,double SA,double SB,double SD,FThen Then)
        {
            const double Zero=1.e-5, S[3]={SA,SB,SD}; const int32 V[3]={A,B,D};
            const int32 In=(SA<-Zero)+(SB<-Zero)+(SD<-Zero), Up=(SA>Zero)+(SB>Zero)+(SD>Zero);
            if(!In || !Up) { Then(A,B,D,In>0); return; }
            // One corner stands alone; a corner on the line goes with the larger side.
            const bool bAlone=In==1; int32 K=0;
            while(bAlone ? S[K]>=-Zero : S[K]<=Zero) ++K;
            const int32 P=V[K], Q=V[(K+1)%3], R=V[(K+2)%3];
            const double SQ=S[(K+1)%3], SR=S[(K+2)%3];
            const int32 PQ=FMath::Abs(SQ)<=Zero ? Q : Between(P,Q,S[K]/(S[K]-SQ)), PR=FMath::Abs(SR)<=Zero ? R : Between(P,R,S[K]/(S[K]-SR));
            Then(P,PQ,PR,bAlone);
            if(PQ!=Q) Then(PQ,Q,R,!bAlone);
            if(PR!=R) Then(PQ,R,PR,!bAlone);
        }
        // Cuts along every stretch of the outline that crosses the triangle, then asks which side each piece is on.
        void Cut(int32 A,int32 B,int32 D,int32 From)
        {
            const FVector2D Q[3]={Flat(A),Flat(B),Flat(D)};
            const auto Cross=[](FVector2D U,FVector2D V){ return U.X*V.Y-U.Y*V.X; };
            const double Area=Cross(Q[1]-Q[0],Q[2]-Q[0]);
            if(FMath::Abs(Area)>1.e-7) for(int32 K=From;K<Edge.Num();++K)
            {
                const FVector2D E=Edge[K], G=Edge[(K+1)%Edge.Num()]-E;
                const double Size=FMath::Sqrt(G.X*G.X+G.Y*G.Y);
                if(Size<1.e-6) continue;
                double S[3];
                for(int32 L=0;L<3;++L) S[L]=Cross(G,Q[L]-E)/Size;
                if(FMath::Min(S[0],FMath::Min(S[1],S[2]))>-1.e-4 || FMath::Max(S[0],FMath::Max(S[1],S[2]))<1.e-4) continue;
                double Low=0., High=1.;
                for(int32 L=0;L<3;++L)
                {
                    const FVector2D W=Q[(L+1)%3]-Q[L];
                    const double Way=Area>0. ? 1. : -1., At=Way*Cross(W,E-Q[L]), Rate=Way*Cross(W,G);
                    if(FMath::Abs(Rate)<1.e-12) { if(At<0.) High=-1.; }
                    else if(Rate>0.) Low=FMath::Max(Low,-At/Rate);
                    else High=FMath::Min(High,-At/Rate);
                }
                if((High-Low)*Size<1.e-4) continue;
                Split(A,B,D,S[0],S[1],S[2],[&](int32 U,int32 V,int32 W,bool){ Cut(U,V,W,K+1); });
                return;
            }
            Emit(A,B,D,Inside(Edge,(Q[0]+Q[1]+Q[2])*(1./3.)));
        }
    };

    // Colours the part of the triangles from First on that lies inside Edge. Only faces turned that way are painted.
    inline void Paint(FMesh& M,int32 First,const TArray<FVector2D>& Outline,bool bFromAbove,FColor Colour,bool bRound=true,int32 Side=0)
    {
        const TArray<FVector2D> Edge=bRound ? Faired(Outline) : Outline;
        FLinearColor Ink=FLinearColor::FromSRGBColor(Colour);
        Ink.A=Colour.A/255.f;
        double Low[2]={1.e30,1.e30}, High[2]={-1.e30,-1.e30};
        for(const FVector2D& Q:Edge)
        {
            Low[0]=FMath::Min(Low[0],Q.X); High[0]=FMath::Max(High[0],Q.X);
            Low[1]=FMath::Min(Low[1],Q.Y); High[1]=FMath::Max(High[1],Q.Y);
        }
        FCutter Cutter{M,Edge,bFromAbove,Ink};
        Cutter.Prefix(First);
        const int32 End=M.I.Num();
        for(int32 K=First;K<End;K+=3)
        {
            Cutter.Input(K);
            const int32 A=M.I[K], B=M.I[K+1], D=M.I[K+2];
            const FVector2D Q[3]={Cutter.Flat(A),Cutter.Flat(B),Cutter.Flat(D)};
            const FVector Turn=M.N[A]+M.N[B]+M.N[D];
            // Side: 1 only the faces that look away from the car, -1 only those that look in, 0 both the outside and the top.
            const double Away=Turn.Y*FMath::Sign(M.P[A].Y+M.P[B].Y+M.P[D].Y);
            const bool bFaces=bFromAbove ? FMath::Max(M.N[A].Z,FMath::Max(M.N[B].Z,M.N[D].Z))>.05 : Side<0 ? Away<-1. : Away>-.3 || (Turn.Z>.3 && Side==0);
            const bool bApart=FMath::Max(Q[0].X,FMath::Max(Q[1].X,Q[2].X))<Low[0] || FMath::Min(Q[0].X,FMath::Min(Q[1].X,Q[2].X))>High[0]
                || FMath::Max(Q[0].Y,FMath::Max(Q[1].Y,Q[2].Y))<Low[1] || FMath::Min(Q[0].Y,FMath::Min(Q[1].Y,Q[2].Y))>High[1];
            if(bApart || !bFaces) { Cutter.Raw(A,B,D); }
            else if(!bFromAbove) Cutter.Cut(A,B,D,0);
            // From above: each half of the car by itself, and only as far down as the surface still faces up.
            else Cutter.Split(A,B,D,M.P[A].Y,M.P[B].Y,M.P[D].Y,[&](int32 U,int32 V,int32 W,bool)
            {
                Cutter.Split(U,V,W,.05-M.N[U].Z,.05-M.N[V].Z,.05-M.N[W].Z,[&](int32 F,int32 G,int32 H,bool bUp)
                {
                    if(bUp) Cutter.Cut(F,G,H,0); else Cutter.Emit(F,G,H,false);
                });
            });
        }
        Cutter.CommitOutput();
    }

    // Paints a mark. Works like Paint, for several outlines at once: a point inside an odd number of them is ink.
    struct FMarkCutter
    {
        struct FEdge { FVector2D From,To; };
        FCutter Cutter;
        TArray<FEdge> Edges;
        int32 View;

        FVector2D Flat(int32 V) const { const FVector P=Cutter.M.P[V]; return View==0 ? FVector2D(P.X,P.Z) : View==1 ? FVector2D(P.X,P.Y) : FVector2D(P.Y,P.Z); }
        bool Inside(FVector2D Q) const
        {
            bool bInside=false;
            for(const FEdge& E:Edges) if((E.From.Y>Q.Y)!=(E.To.Y>Q.Y) && Q.X<E.From.X+(Q.Y-E.From.Y)*(E.To.X-E.From.X)/(E.To.Y-E.From.Y)) bInside=!bInside;
            return bInside;
        }
        // Near holds the edges that may still cross the triangle, from index First on.
        void Cut(int32 A,int32 B,int32 D,const TArray<int32>& Near,int32 First)
        {
            const FVector2D Q[3]={Flat(A),Flat(B),Flat(D)};
            const auto Cross=[](FVector2D U,FVector2D V){ return U.X*V.Y-U.Y*V.X; };
            const double Area=Cross(Q[1]-Q[0],Q[2]-Q[0]);
            if(FMath::Abs(Area)>1.e-7) for(int32 N=First;N<Near.Num();++N)
            {
                const FVector2D E=Edges[Near[N]].From, G=Edges[Near[N]].To-E;
                const double Size=FMath::Sqrt(G.X*G.X+G.Y*G.Y);
                if(Size<1.e-6) continue;
                double S[3];
                for(int32 L=0;L<3;++L) S[L]=Cross(G,Q[L]-E)/Size;
                if(FMath::Min(S[0],FMath::Min(S[1],S[2]))>-1.e-4 || FMath::Max(S[0],FMath::Max(S[1],S[2]))<1.e-4) continue;
                double Low=0., High=1.;
                for(int32 L=0;L<3;++L)
                {
                    const FVector2D W=Q[(L+1)%3]-Q[L];
                    const double Way=Area>0. ? 1. : -1., At=Way*Cross(W,E-Q[L]), Rate=Way*Cross(W,G);
                    if(FMath::Abs(Rate)<1.e-12) { if(At<0.) High=-1.; }
                    else if(Rate>0.) Low=FMath::Max(Low,-At/Rate);
                    else High=FMath::Min(High,-At/Rate);
                }
                if((High-Low)*Size<1.e-4) continue;
                Cutter.Split(A,B,D,S[0],S[1],S[2],[&](int32 U,int32 V,int32 W,bool){ Cut(U,V,W,Near,N+1); });
                return;
            }
            Cutter.Emit(A,B,D,Inside((Q[0]+Q[1]+Q[2])*(1./3.)));
        }
    };

    inline void PaintMark(FMesh& M,int32 First,const FMark& Mark,const FColor* Finishes)
    {
        const auto Linear=[](FColor C){ FLinearColor L=FLinearColor::FromSRGBColor(C); L.A=C.A/255.f; return L; };
        const TArray<FVector2D> None;
        FMarkCutter Tool{{M,None,false,Linear(Mark.Ink)},{},Mark.View};
        FVector2D Low(1.e30,1.e30), High(-1.e30,-1.e30);
        for(int32 L=0,K=0;L<Mark.Loops;++L)
        {
            const int32 Start=K, End=Mark.Ends[L];
            const auto Point=[&](int32 N){ return FVector2D(Mark.At[2*N]*.01,Mark.At[2*N+1]*.01); };
            for(;K<End;++K)
            {
                const FVector2D Q=Point(K);
                Tool.Edges.Add({Q,Point(K+1<End ? K+1 : Start)});
                Low.X=FMath::Min(Low.X,Q.X); Low.Y=FMath::Min(Low.Y,Q.Y); High.X=FMath::Max(High.X,Q.X); High.Y=FMath::Max(High.Y,Q.Y);
            }
        }
        const auto Same=[&](int32 V,int32 Finish)
        {
            const FLinearColor A=M.C[V], B=Linear(Finishes[Finish]);
            return FMath::Abs(A.R-B.R)+FMath::Abs(A.G-B.G)+FMath::Abs(A.B-B.B)+FMath::Abs(A.A-B.A)<1.e-4;
        };
        Tool.Cutter.Prefix(First);
        const int32 End=M.I.Num();
        for(int32 K=First;K<End;K+=3)
        {
            Tool.Cutter.Input(K);
            const int32 A=M.I[K], B=M.I[K+1], D=M.I[K+2];
            const FVector2D Q[3]={Tool.Flat(A),Tool.Flat(B),Tool.Flat(D)};
            const FVector2D Lo(FMath::Min(Q[0].X,FMath::Min(Q[1].X,Q[2].X)),FMath::Min(Q[0].Y,FMath::Min(Q[1].Y,Q[2].Y)));
            const FVector2D Hi(FMath::Max(Q[0].X,FMath::Max(Q[1].X,Q[2].X)),FMath::Max(Q[0].Y,FMath::Max(Q[1].Y,Q[2].Y)));
            const FVector Turn=M.N[A]+M.N[B]+M.N[D];
            const double Y=M.P[A].Y+M.P[B].Y+M.P[D].Y;
            const bool bFaces=Mark.View==1 ? Turn.Z>.15 : Mark.View==2 ? Turn.X>.05 : Turn.Y*FMath::Sign(Y)>.05 && Mark.Side*Y>=0.;
            const bool bApart=Hi.X<Low.X || Lo.X>High.X || Hi.Y<Low.Y || Lo.Y>High.Y;
            if(bApart || !bFaces || (Mark.Only!=FinishCount && !Same(A,Mark.Only)) || (Mark.Except!=FinishCount && Same(A,Mark.Except)))
            {
                Tool.Cutter.Raw(A,B,D);
                continue;
            }
            TArray<int32> Near;
            for(int32 N=0;N<Tool.Edges.Num();++N)
            {
                const auto& E=Tool.Edges[N];
                if(FMath::Max(E.From.X,E.To.X)>=Lo.X && FMath::Min(E.From.X,E.To.X)<=Hi.X && FMath::Max(E.From.Y,E.To.Y)>=Lo.Y && FMath::Min(E.From.Y,E.To.Y)<=Hi.Y) Near.Add(N);
            }
            Tool.Cut(A,B,D,Near,0);
        }
        Tool.Cutter.CommitOutput();
    }

    // How far Q is from the line, signed by the side it is on. Beyond the ends there is no groove.
    inline double FromLine(const TArray<FVector2D>& Line,FVector2D Q)
    {
        double Best=1.e30, Signed=1.e15;
        for(int32 K=0;K+1<Line.Num();++K)
        {
            const FVector2D A=Line[K], D=Line[K+1]-A, R=Q-A;
            const double Size=FMath::Sqrt(D.X*D.X+D.Y*D.Y), T=(R.X*D.X+R.Y*D.Y)/(Size*Size);
            if((K==0 && T<0.) || (K+2==Line.Num() && T>1.)) continue;
            const double C=FMath::Clamp(T,0.,1.), Far=FMath::Square(R.X-C*D.X)+FMath::Square(R.Y-C*D.Y);
            if(Far<Best) { Best=Far; Signed=(D.X*R.Y-D.Y*R.X)/Size; }
        }
        return Signed;
    }

    // A real groove along a line seen from the side: 3 mm wide unless measured, V-shaped, dark inside.
    // The surface is split at both rims and along the bottom, then the bottom is pressed in.
    inline void Groove(FMesh& M,int32 First,const TArray<FVector2D>& Line,double Width=.3,double Depth=.3)
    {
        FCutter Cutter{M,Line,false,FLinearColor()};
        const auto Flat=[&](int32 V){ return FromLine(Line,FVector2D(M.P[V].X,M.P[V].Z)); };
        for(double Level:{-.5*Width,0.,.5*Width})
        {
            Cutter.ResetOutput();
            for(int32 K=0;K<M.I.Num();K+=3)
            {
                Cutter.Input(K);
                int32 V[3]={M.I[K],M.I[K+1],M.I[K+2]};
                double S[3]={1.,1.,1.};
                if(K>=First) for(int32 L=0;L<3;++L) S[L]=Flat(V[L])-Level;
                const int32 In=(S[0]<-1.e-6)+(S[1]<-1.e-6)+(S[2]<-1.e-6), Up=(S[0]>1.e-6)+(S[1]>1.e-6)+(S[2]>1.e-6);
                if(!In || !Up || FMath::Max(S[0],FMath::Max(S[1],S[2]))>1.e6) { Cutter.Emit(V[0],V[1],V[2],false); continue; }
                int32 L=0;
                while((S[L]<-1.e-6)!=(In==1) || (In!=1 && S[L]<=1.e-6)) ++L;
                const int32 P=V[L], Q=V[(L+1)%3], R=V[(L+2)%3];
                const int32 PQ=Cutter.Between(P,Q,FMath::Clamp(S[L]/(S[L]-S[(L+1)%3]),0.,1.)), PR=Cutter.Between(P,R,FMath::Clamp(S[L]/(S[L]-S[(L+2)%3]),0.,1.));
                Cutter.Emit(P,PQ,PR,false); Cutter.Emit(PQ,Q,R,false); Cutter.Emit(PQ,R,PR,false);
            }
            Cutter.CommitOutput();
        }
        FLinearColor Ink=FLinearColor::FromSRGBColor(Inlet);
        Ink.A=Inlet.A/255.f;
        for(int32 K=First;K<M.I.Num();K+=3)
        {
            double S[3];
            for(int32 L=0;L<3;++L) S[L]=FMath::Abs(Flat(M.I[K+L]));
            if(FMath::Max(S[0],FMath::Max(S[1],S[2]))>.5*Width+1.e-3) continue;
            for(int32 L=0;L<3;++L)
            {
                const int32 V=Cutter.Copy(M.I[K+L]);
                M.C[V]=Ink; M.I[K+L]=V;
                if(S[L]<1.e-3) M.P[V]=M.P[V]-M.N[V]*Depth;
            }
        }
    }

    // Drops the vertices no triangle uses any more and joins equal ones.
    inline void Compact(FMesh& M)
    {
        int32 Size=1;
        while(Size<M.P.Num()*2) Size*=2;
        TArray<int32> Slot; Slot.Reserve(Size);
        for(int32 K=0;K<Size;++K) Slot.Add(-1);
        FMesh Out;
        Out.I.Reserve(M.I.Num());
        for(int32 V:M.I)
        {
            const FVector P=M.P[V], N=M.N[V]; const FLinearColor C=M.C[V];
            const auto Bits=[](double X){ return uint32(int64(FMath::RoundToInt(X*1000.))); };
            uint32 H=(Bits(P.X)*73856093u)^(Bits(P.Y)*19349663u)^(Bits(P.Z)*83492791u)^(Bits(N.X)*2654435761u)^(Bits(C.R)*40503u);
            H^=H>>15;
            for(;;++H)
            {
                int32& Entry=Slot[int32(H&uint32(Size-1))];
                if(Entry>=0)
                {
                    const FVector D=Out.P[Entry]-P, E=Out.N[Entry]-N; const FLinearColor& F=Out.C[Entry];
                    if(D.SizeSquared()<1.e-8 && E.SizeSquared()<1.e-6 && F.R==C.R && F.G==C.G && F.B==C.B && F.A==C.A) { Out.I.Add(Entry); break; }
                    continue;
                }
                Entry=Out.P.Add(P); Out.N.Add(N); Out.C.Add(C); Out.UV.Add(M.UV[V]);
                Out.I.Add(Entry);
                break;
            }
        }
        // Slivers left by the cuts have no area to draw.
        TArray<int32> Kept; Kept.Reserve(Out.I.Num());
#if !UE_BUILD_SHIPPING
        TArray<uint32> KeptOrigins;
#endif
        for(int32 K=0;K<Out.I.Num();K+=3)
        {
            const int32 A=Out.I[K], B=Out.I[K+1], D=Out.I[K+2];
            if(FVector::CrossProduct(Out.P[B]-Out.P[A],Out.P[D]-Out.P[A]).SizeSquared()<1.e-9) continue;
            Kept.Add(A); Kept.Add(B); Kept.Add(D);
#if !UE_BUILD_SHIPPING
            uint32 Id=0;if(FormulaTeamOrigin::ReadFace(M,K/3,Id))KeptOrigins.Add(Id);
#endif
        }
        Out.I=Kept;
#if !UE_BUILD_SHIPPING
        FormulaTeamOrigin::Commit(M,MoveTemp(KeptOrigins),Kept.Num());
#endif
        M=Out;
    }

    // ---- the parts ----

    inline void Slab(FMesh& M,const FVector (&Corner)[4],double Thick,FColor Colour,bool bMirror)
    {
        FVector P[8];
        const FVector Out=FVector::CrossProduct(Corner[1]-Corner[0],Corner[3]-Corner[0]).GetSafeNormal()*(.5*Thick);
        for(int32 K=0;K<4;++K) { P[K]=Corner[K]+Out; P[K+4]=Corner[K]-Out; }
        if(bMirror) for(FVector& Q:P) Q.Y=-Q.Y;
        const FVector Middle=(P[0]+P[2]+P[4]+P[6])*.25;
        const int32 Face[6][4]={{0,1,2,3},{4,5,6,7},{0,1,5,4},{1,2,6,5},{2,3,7,6},{3,0,4,7}};
        for(const auto& F:Face)
        {
            FVector N=FVector::CrossProduct(P[F[1]]-P[F[0]],P[F[3]]-P[F[0]]).GetSafeNormal();
            if(FVector::DotProduct(N,P[F[0]]+P[F[2]]-Middle*2.)<0.) N=-N;
            const int32 Start=M.P.Num();
            for(int32 K:F) M.Vertex(P[K],N,Colour);
            M.Tri(Start,Start+1,Start+2); M.Tri(Start,Start+2,Start+3);
        }
    }

    // A blade from tip to tip. Stations run from the centre line outwards on the right-hand side.
    inline void Blade(FMesh& M,const TArray<FFoil>& Half,FColor Colour,int32 Steps=24)
    {
        const double Tip=Half[Half.Num()-1].Y, Root=Half[0].Y;
        const auto Point=[&](double Y,double U,double Way)
        {
            const double Out=FMath::Abs(Y);
            const auto Take=[&](double FFoil::*Field){ return Curve(Half.Num(),[&](int32 K){return Half[K].Y;},[&](int32 K){return Half[K].*Field;},Out); };
            const double Chord=Take(&FFoil::Chord), Angle=Take(&FFoil::Angle);
            const double Up=-.28*Chord*U*(1.-U)+Way*Take(&FFoil::Thick)*2.*FMath::Sqrt(U*(1.-U))*(1.25-U), Along=Chord*U;
            return FVector(Take(&FFoil::LeadX)-Along*FMath::Cos(Angle)+Up*FMath::Sin(Angle),Y,
                Take(&FFoil::LeadZ)+Along*FMath::Sin(Angle)+Up*FMath::Cos(Angle));
        };
        // Upper and lower sheet. The upper side is hollow, so a skin that points away from its centre would turn inside out.
        const auto Draw=[&](double From,double To,int32 Rows)
        {
            for(double Way:{1.,-1.})
                M.Patch(13,Rows,[&](int32 J,int32 K){ return Point(FMath::Lerp(From,To,(Way>0. ? K : Rows-1-K)/double(Rows-1)),.5*(1.-FMath::Cos(PI*J/12.)),Way); },Colour);
        };
        if(Root<=0.) Draw(-Tip,Tip,2*Steps+1);
        else { Draw(Root,Tip,Steps+1); Draw(-Tip,-Root,Steps+1); }
    }

    inline void Plate(FMesh& M,const TArray<FLevel>& Levels,double Half,FColor Colour,double Side)
    {
        const double From=Levels[0].Z, To=Levels[Levels.Num()-1].Z;
        const int32 Rows=FMath::RoundToInt(FMath::Abs(To-From)/1.5)+2;
        M.Skin(Rows,40,[&](int32 J,double A)
        {
            const double Z=From+(To-From)*J/(Rows-1);
            const auto Take=[&](double FLevel::*Field){ return Curve(Levels.Num(),[&](int32 K){return Levels[K].Z;},[&](int32 K){return Levels[K].*Field;},Z); };
            const double Fore=Take(&FLevel::Fore), Aft=Take(&FLevel::Aft), C=FMath::Cos(A);
            return FVector(.5*(Fore+Aft)+.5*(Fore-Aft)*FMesh::Round(C,.8),
                Side*Take(&FLevel::Y)+Half*FMesh::Round(FMath::Sin(A),.35),Z);
        },Colour);
    }

    inline void BuildCover(FMesh& M,const FTeamBody& B)
    {
        const auto& R=B.CoverRows;
        const int32 Points=R[0].Half.Num(), Across=6*(Points-1);
        const double From=R[0].X, To=R[R.Num()-1].X;
        const int32 Rows=FMath::RoundToInt(FMath::Abs(To-From)/2.5)+1;
        TArray<FVector> Grid;
        for(int32 J=0;J<Rows;++J)
        {
            const double X=From+(To-From)*J/(Rows-1);
            TArray<FVector2D> Q;
            for(int32 K=0;K<Points;++K)
                Q.Add(FVector2D(Curve(R.Num(),[&](int32 L){return R[L].X;},[&](int32 L){return R[L].Half[K].X;},X),
                    Curve(R.Num(),[&](int32 L){return R[L].X;},[&](int32 L){return R[L].Half[K].Y;},X)));
            for(int32 K=-Across;K<=Across;++K)
            {
                const double U=double(FMath::Abs(K))/6.;
                const auto Index=[&](int32 L){return double(L);};
                Grid.Add(FVector(X,(K<0?-1.:1.)*Curve(Points,Index,[&](int32 L){return Q[L].X;},U),Curve(Points,Index,[&](int32 L){return Q[L].Y;},U)));
            }
        }
        const int32 Cols=2*Across+1;
        M.Patch(Rows,Cols,[&](int32 J,int32 K){ return Grid[J*Cols+K]; },B.Finish[Dark]);
    }

    inline void BuildFin(FMesh& M,const FTeamBody& B)
    {
        const auto Along=[&](const TArray<FVector2D>& L,double X){ return Curve(L.Num(),[&](int32 K){return L[K].X;},[&](int32 K){return L[K].Y;},X); };
        const double From=B.FinTop[0].X, To=B.FinTop[B.FinTop.Num()-1].X;
        M.Skin(33,20,[&](int32 J,double A)
        {
            const double X=From+(To-From)*J/32., Top=Along(B.FinTop,X), Foot=Along(B.FinFoot,X);
            const double S=FMesh::Round(FMath::Sin(A),.8), Z=.5*(Top+Foot)+.5*(Top-Foot)*S;
            return FVector(X-(J==32 ? B.FinRake*(1.-S) : 0.),.45*FMesh::Round(FMath::Cos(A),.5),Z);
        },B.Finish[Dark]);
    }

    // An artificial planar rear closure in the authored nose seals the
    // cockpit opening. Optional measured interior aperture keeps all exterior
    // longitudinal faces and the forward closure exactly as generated.
    // Opening = (half width, lower Z, upper Z) in cockpit-relative cm.
    inline void OpenRearNose(FMesh& M,const FKey& Rear,int32 First,const FVector& Opening,const FVector& D)
    {
        constexpr int32 Sides=64;
        const double Z0=Opening.Y+D.Z,Z1=Opening.Z+D.Z;
        const FVector C(Rear.X,0.,.5*(Z0+Z1));
        // The original closure is the only coplanar rear ring within this
        // generated range. Keep the outer vertices and all non-cap triangles.
        for(int32 K=M.I.Num()-3;K>=First;K-=3)
        {
            if(FMath::Abs(M.P[M.I[K]].X-Rear.X)<1.e-6&&
               FMath::Abs(M.P[M.I[K+1]].X-Rear.X)<1.e-6&&
               FMath::Abs(M.P[M.I[K+2]].X-Rear.X)<1.e-6)M.I.RemoveAt(K,3);
        }
        const int32 Start=M.P.Num();
        for(int32 J=0;J<Sides;++J)
        {
            const FVector V=OnKey(Rear,2.*PI*J/Sides),Dir=V-C;
            const double TY=FMath::Abs(Dir.Y)>1.e-9?Opening.X/FMath::Abs(Dir.Y):1.e9;
            const double TZ=FMath::Abs(Dir.Z)>1.e-9?.5*(Z1-Z0)/FMath::Abs(Dir.Z):1.e9;
            const double T=FMath::Min3(TY,TZ,1.-.8/Dir.Size());
            M.Vertex(V,-FormulaArt::X,FormulaArt::Carbon);
            M.Vertex(C+Dir*T,-FormulaArt::X,FormulaArt::Carbon);
        }
        for(int32 J=0;J<Sides;++J)
        {
            const int32 A=Start+2*J,B=Start+2*((J+1)%Sides);
            M.Tri(A,B,A+1);M.Tri(A+1,B,B+1);
        }
    }

    inline void BuildNoseAndCockpit(FMesh& M,const FTeamBody& B,FMesh* Interior=nullptr,const FVector* FootwellOpening=nullptr)
    {
        const int32 NoseStart=M.I.Num();
        Hull(M,B.NoseKeys,B.Finish[Main],3.2,64);
#if !UE_BUILD_SHIPPING
        FormulaTeamOrigin::AddRange(M,FormulaTeamOrigin::NoseHull,B.NoseKeys.Last().X,B.NoseKeys[0].X);
#endif
        if(FootwellOpening)OpenRearNose(M,B.NoseKeys.Last(),NoseStart,*FootwellOpening,B.Cockpit);
        const FVector D=B.Cockpit;
        // The well: floor, seat, headrest and belts sit where the driver sits.
        FMesh& Cushion=Interior?Interior[0]:M;
        FMesh& Back=Interior?Interior[1]:M;
        FMesh& UpperPad=Interior?Interior[2]:M;
        FMesh& Harness=Interior?Interior[3]:M;
        Cushion.Loft({{-26+D.X,18,16,36},{11+D.X,21,14,34},{54+D.X,20,14,38}},Inlet,.42);
        Back.Oval(FVector(-11,0,42)+D,{19,18,19},Carbon);
        Back.Oval(FVector(-13,0,49)+D,{12,17,10},Carbon);
        M.Rod(FVector(50,0,49)+D,FVector(35,0,55)+D,2.5,Carbon);
#if !UE_BUILD_SHIPPING
        FormulaTeamOrigin::AddRange(M,FormulaTeamOrigin::Column);
#endif
        for(double S:{-1.,1.})
        {
            const int32 First=M.I.Num();
            Hull(M,B.RailKeys,B.Finish[Dark],4.,28,S);
#if !UE_BUILD_SHIPPING
            FormulaTeamOrigin::AddRange(M,S<0?FormulaTeamOrigin::RailL:FormulaTeamOrigin::RailR);
#endif
            Paint(M,First,{{120,60},{120,90},{45,90},{33,69},{27,65.4},{21,62.5},{19,60}},false,B.Finish[Main]);
            UpperPad.Loft({{-29+D.X,5.2,54+D.Z,69+D.Z,18.2*S},{-8+D.X,4.6,54+D.Z,66+D.Z,19.6*S},{8+D.X,3.4,54+D.Z,61+D.Z,20.4*S}},Carbon);
            Back.Oval(FVector(-10.,13.1*S,49.6)+D,{6.9,5.25,6.13},FormulaArt::Cloth,18);
            Harness.Rod(FVector(-10,7*S,61)+D,FVector(10,5*S,35)+D,2.3,FormulaArt::Graphite,9,.56);
        }
    }

    inline void BuildAirbox(FMesh& M,const FTeamBody& B,const TFunctionRef<void(EPart,int32)>& Finish)
    {
        const FKey& R=B.AirRim;
        const auto Rim=[&](double Shrink,double Back,double A)
        {
            FKey K=R; K.HalfWidth-=Shrink; K.Top-=Shrink; K.Base+=Shrink;
            FVector P=OnKey(K,A);
            P.X-=Back+B.AirRake*(R.Top-P.Z)/(R.Top-R.Base);
            return P;
        };
        // Rolled lip: outside, edge, then the throat.
        const int32 First=M.I.Num();
        M.Skin(5,44,[&](int32 J,double A){ const double T=J/4.; return Rim(.9*(1.-FMath::Sin(.5*PI*T)),17.*T*T+.2,A); },B.Finish[Dark],false);
        Finish(Airbox,First);
        M.Patch(3,44,[&](int32 J,int32 K){ return Rim(.9+.4*J,-.3*(J==1)+.2,-2.*PI*K/44.); },B.Finish[B.RimEdge],true);
        M.Patch(4,44,[&](int32 J,int32 K){ return Rim(1.7+.8*J,.2+7.*J,-2.*PI*K/44.); },B.Finish[Black],true);
        const FKey& T=B.AirThroat;
        M.Loft({{T.X-2.5,T.HalfWidth,T.Base,T.Top},{T.X,T.HalfWidth,T.Base,T.Top}},Inlet,.72);
        for(double S:{-1.,1.}) M.Rod({R.X-7.-B.AirRake,5.4*S,R.Base+1.5},{R.X-5.,1.6*S,R.Top-1.5},.5,Carbon,10,.6);
        // On-board camera on its stalk.
        const double Top=R.Top;
        M.Loft({{R.X-23.,1.4,Top-2.,Top+8.},{R.X-15.,2.6,Top-2.,Top+8.4},{R.X-6.5,1.6,Top-2.5,Top+8.}},B.Finish[Dark],.7,20);
        M.Skin(9,16,[&](int32 J,double A)
        {
            const double Y=(J-4)*3.45, C=FMath::Cos(A);
            return FVector(R.X-13.-.045*Y*Y*.5+(C>0. ? 5.5 : 7.5)*C,Y,Top+9.4+1.5*FMath::Sin(A));
        },B.Finish[Dark]);
        // Three aerials: two tall ones side by side, a lower one behind them.
        for(int32 J=0;J<3;++J)
        {
            const double Y=(J-1)*4.2, X=R.X-(J==1 ? 19. : 13.5), H=J==1 ? 3.3 : 4.5;
            M.Loft({{X-1.8,.45,Top+10.,Top+10.+H*.8,Y},{X-.4,.75,Top+10.,Top+10.+H,Y},{X+1.8,.45,Top+10.,Top+10.+H*.55,Y}},B.Finish[Dark],.8,14);
        }
    }

    inline void BuildPods(FMesh& M,const FTeamBody& B,const TFunctionRef<void(EPart,int32)>& Finish)
    {
        const int32 First=M.I.Num();
        // The mouth is swept: the further out, the further back the lip.
        const double Front=B.PodKeys[0].X, Rear=B.PodKeys[B.PodKeys.Num()-1].X;
        const auto Back=[&](double A){ return B.PodSweep*FMath::Pow(.5+.5*FMesh::Round(FMath::Cos(A),.55),1.3); };
        const int32 Rows=FMath::RoundToInt((Front-Rear)/3.5)+1;
        for(double S:{-1.,1.}) { M.Skin(Rows,60,[&](int32 J,double A)
        {
            // Outside is at angle 0 on the right-hand side and at PI on the left.
            const double From=Front-Back(S>0. ? A : PI-A);
            return OnKey(KeyAt(B.PodKeys,From+(Rear-From)*J/(Rows-1)),A,S);
        },B.Finish[Dark],false);
#if !UE_BUILD_SHIPPING
        FormulaTeamOrigin::AddRange(M,S<0?FormulaTeamOrigin::PodL:FormulaTeamOrigin::PodR);
#endif
        }
        Finish(Pod,First);
        for(double S:{-1.,1.})
        {
            // The mouth: a rolled lip that turns into a dark tunnel. Its face leans back towards the floor.
            const FKey& T=B.InletThroat;
            const FKey Lip=KeyAt(B.PodKeys,B.PodKeys[0].X);
            const auto Lerp=[&](const FKey& P,const FKey& Q,double U){ return FKey{FMath::Lerp(P.X,Q.X,U),FMath::Lerp(P.HalfWidth,Q.HalfWidth,U),FMath::Lerp(P.Base,Q.Base,U),
                FMath::Lerp(P.Top,Q.Top,U),FMath::Lerp(P.Belt,Q.Belt,U),FMath::Lerp(P.Above,Q.Above,U),FMath::Lerp(P.Below,Q.Below,U),FMath::Lerp(P.Centre,Q.Centre,U)}; };
            M.Patch(4,60,[&](int32 J,int32 K){ const double A=-2.*PI*K/60., X=Lip.X-Back(S>0. ? A : PI-A);
                FKey At=KeyAt(B.PodKeys,X); const double In=1.5*J/3.;
                At.HalfWidth-=In; At.Top-=In; At.Base+=In;
                FVector P=OnKey(At,A,S); P.X+=1.1*FMath::Sin(PI*J/3.); return P; },B.Finish[Weave],true);
#if !UE_BUILD_SHIPPING
            FormulaTeamOrigin::AddRange(M,S<0?FormulaTeamOrigin::LipL:FormulaTeamOrigin::LipR);
#endif
            M.Patch(5,60,[&](int32 J,int32 K){ const double A=-2.*PI*K/60.;
                FKey At=KeyAt(B.PodKeys,Lip.X-Back(S>0. ? A : PI-A)); At.HalfWidth-=1.5; At.Top-=1.5; At.Base+=1.5;
                return OnKey(Lerp(At,T,J/4.),A,S); },B.bDarkMouth ? Inlet : Carbon,true);
#if !UE_BUILD_SHIPPING
            FormulaTeamOrigin::AddRange(M,S<0?FormulaTeamOrigin::ThroatL:FormulaTeamOrigin::ThroatR);
#endif
            Hull(M,{T,{T.X-2.5,T.HalfWidth,T.Base,T.Top,T.Belt,T.Above,T.Below,T.Centre}},Inlet,1.,40,S);
#if !UE_BUILD_SHIPPING
            FormulaTeamOrigin::AddRange(M,S<0?FormulaTeamOrigin::ThroatHullL:FormulaTeamOrigin::ThroatHullR);
#endif
        }
    }

    inline void BuildHalo(FMesh& M,const FTeamBody& B)
    {
        const auto& P=B.HaloPath;
        const auto Along=[&](double U)
        {
            const double A=FMath::Abs(U)*(P.Num()-1);
            const auto Index=[&](int32 K){return double(K);};
            return FVector(Curve(P.Num(),Index,[&](int32 K){return P[K].X;},A),(U<0?-1.:1.)*Curve(P.Num(),Index,[&](int32 K){return P[K].Y;},A),
                Curve(P.Num(),Index,[&](int32 K){return P[K].Z;},A));
        };
        const auto Ring=[&](double U,double A,double Grow)
        {
            const FVector T=(Along(FMath::Min(1.,U+.01))-Along(FMath::Max(-1.,U-.01))).GetSafeNormal();
            const FVector Out=FVector::CrossProduct(T,FormulaArt::Z).GetSafeNormal(), Up=FVector::CrossProduct(Out,T);
            return Along(U)+Out*((B.HaloTube.X+Grow)*FMesh::Round(FMath::Cos(A),.85))+Up*((B.HaloTube.Y+Grow)*FMesh::Round(FMath::Sin(A),.85));
        };
        M.Skin(61,22,[&](int32 J,double A){ return Ring((J-30)/30.,A,0.); },B.Finish[B.HaloMain]);
        // Accent line on the inner top edge of the front half.
        M.Patch(41,3,[&](int32 J,int32 K){ return Ring((J-20)*.62/20.,PI-.75-.28*K,.12); },B.Finish[B.HaloLine]);
        // Raised fairing around the crown.
        M.Skin(33,10,[&](int32 J,double A)
        {
            const double U=(J-16)*.56/16.;
            const FVector T=Ring(U,.5*PI,0.);
            const double E=1.-FMath::Pow(FMath::Abs(J-16)/16.,6.);
            return T+FVector(.4+(1.5*E+.1)*FMath::Cos(A),0.,.1+(.75*E+.05)*FMath::Sin(A));
        },Carbon);
        const int32 N=B.PillarFront.Num();
        M.Skin(17,24,[&](int32 J,double A)
        {
            const double U=J*(N-1)/16.;
            const auto Index=[&](int32 K){return double(K);};
            const auto Take=[&](const TArray<FVector2D>& L){ return FVector2D(Curve(N,Index,[&](int32 K){return L[K].X;},U),Curve(N,Index,[&](int32 K){return L[K].Y;},U)); };
            const FVector2D F=Take(B.PillarFront), R=Take(B.PillarBack);
            const double C=.5+.5*FMesh::Round(FMath::Cos(A),.9), T=double(J)/16.;
            const double Half=B.PillarHalf*(1.+3.*FMath::Pow(T,5.)+.45*FMath::Pow(1.-T,4.));
            return FVector(R.X+(F.X-R.X)*C,Half*FMath::Sin(A)*(.75+.5*(1.-C)),R.Y+(F.Y-R.Y)*C);
        },B.Finish[Dark]);
    }

    inline void BuildMirrors(FMesh& M,const FTeamBody& B)
    {
        const FVector L=B.MirrorLow, H=B.MirrorHigh;
        const double Mid=.5*(L.Y+H.Y), Half=.5*(H.Y-L.Y);
        const int32 First=M.P.Num();
        for(double S:{-1.,1.})
        {
            M.Loft({{L.X,Half-.5,L.Z+.4,H.Z-.4,S*Mid},{L.X+1.,Half,L.Z,H.Z,S*Mid},{H.X-4.,Half,L.Z,H.Z,S*Mid},
                {H.X-1.,Half-.7,L.Z+.6,H.Z-.7,S*Mid},{H.X,Half-2.2,L.Z+1.7,H.Z-1.9,S*Mid}},B.Finish[B.MirrorBody],.38,28);
            M.Loft({{L.X-.12,Half-1.2,L.Z+1.1,H.Z-1.1,S*Mid},{L.X+.2,Half-1.2,L.Z+1.1,H.Z-1.1,S*Mid}},FormulaArt::Glass,.42);
            M.Loft({{L.X+1.4,Half-1.2,H.Z-.7,H.Z+.12,S*Mid},{H.X-4.2,Half-1.2,H.Z-.7,H.Z+.12,S*Mid},{H.X-1.6,Half-2.,H.Z-1.5,H.Z-.55,S*Mid}},B.Finish[B.MirrorTop],.4);
        }
        for(int32 J=First;J<M.P.Num();++J) { const double Out=FMath::Abs(M.P[J].Y)-Mid; M.P[J].X+=B.MirrorSweep*Out; M.P[J].Z+=B.MirrorTilt*Out; }
    }

    inline void BuildFrontWing(FMesh& M,const FTeamBody& B,const TFunctionRef<void(EPart,int32)>& Finish)
    {
        for(int32 K=0;K<B.FrontFoils.Num();++K)
        {
            const int32 First=M.I.Num();
            Blade(M,B.FrontFoils[K],B.Finish[K ? Dark : Weave]);
            Finish(K ? FrontFlap : FrontMain,First);
        }
        for(double S:{-1.,1.})
        {
            const int32 First=M.I.Num();
            Plate(M,B.FrontPlate,.38,B.Finish[Dark],S);
            Finish(FrontPlate,First);
            // The foot outside the plate, with its rolled wave.
            const int32 N=B.FootOuter.Num();
            const auto Index=[&](int32 K){return double(K);};
            const auto Take=[&](const TArray<FVector>& L,double U){ return FVector(Curve(N,Index,[&](int32 K){return L[K].X;},U),
                Curve(N,Index,[&](int32 K){return L[K].Y;},U),Curve(N,Index,[&](int32 K){return L[K].Z;},U)); };
            for(double Way:{1.,-1.}) M.Patch(25,19,[&](int32 J,int32 K)
            {
                const double V=.5-.5*FMath::Cos(PI*(Way*S>0. ? 18-K : K)/18.), U=J*(N-1)/24.;
                const FVector F=Take(B.FootOuter,U), R=Take(B.FootInner,U);
                FVector P=F+(R-F)*V; P.Y*=S;
                P.Z+=Way*.9*FMath::Sqrt(V*(1.-V))+FMath::Pow(1.-J/24.,2.)*(4.6*FMath::Exp(-45.*FMath::Square(V-.3))-1.5*FMath::Exp(-40.*FMath::Square(V-.7)));
                return P;
            },B.Finish[Weave]);
        }
    }

    inline void BuildRearWing(FMesh& M,const FTeamBody& B,const TFunctionRef<void(EPart,int32)>& Finish)
    {
        for(int32 K=0;K<B.RearFoils.Num();++K)
        {
            const int32 First=M.I.Num();
            Blade(M,B.RearFoils[K],B.Finish[K ? Dark : Weave]);
            Finish(K ? RearFlap : RearMain,First);
        }
        const int32 First=M.I.Num();
        for(double S:{-1.,1.}) Plate(M,B.RearPlate,.42,B.Finish[Dark],S);
        Finish(RearPlate,First);
    }

    inline void BuildFloor(FMesh& M,const FTeamBody& B)
    {
        Hull(M,B.FloorKeys,B.Finish[Weave],8.,28);
#if !UE_BUILD_SHIPPING
        FormulaTeamOrigin::AddRange(M,FormulaTeamOrigin::Floor);
#endif
        Hull(M,B.KeelKeys,B.Finish[Weave],6.,32);
#if !UE_BUILD_SHIPPING
        FormulaTeamOrigin::AddRange(M,FormulaTeamOrigin::Keel);
#endif
        Hull(M,B.TailKeys,B.Finish[Weave],5.,28);
#if !UE_BUILD_SHIPPING
        FormulaTeamOrigin::AddRange(M,FormulaTeamOrigin::Tail);
#endif
        for(double K:{-40.,-21.,0.,21.,40.})
            M.Loft({{B.FloorKeys[B.FloorKeys.Num()-1].X-1.,.55,11,20,K},{-200,.85,6.5,17.5,K},{-181,.55,6,13,K}},B.Finish[Weave],.47,12);
        // Tail pipe and the rain light.
        const FVector E=B.Exhaust;
        M.Skin(2,36,[&](int32 J,double A){ return (J ? E+FVector(1,0,0) : B.PipeRoot)+FVector(0,4.7*FMath::Cos(A),4.7*FMath::Sin(A)); },FColor(104,99,101,150),false);
        M.Skin(2,36,[&](int32 J,double A){ return E+FVector(1.-1.5*J,4.75*FMath::Cos(A),4.75*FMath::Sin(A)); },FormulaArt::Alloy,false);
        const double Deep=E.Z+14.*(B.PipeRoot.Z-E.Z)/(B.PipeRoot.X-E.X);
        M.Mouth({E.X-.5,4.75,E.Z-4.75,E.Z+4.75},{E.X-.7,4.35,E.Z-4.35,E.Z+4.35},{E.X+14.,3.9,Deep-3.9,Deep+3.9},FormulaArt::Copper,1.);
        const FKey& T=B.TailKeys[B.TailKeys.Num()-1];
        M.Loft({{T.X-2.4,3.,T.Base+.6,T.Belt+6.},{T.X+.2,3.6,T.Base+.1,T.Belt+6.4}},Inlet,.4); // its back runs down to the lower corner
        for(int32 J=0;J<5;++J) M.Rod({T.X-2.5,-2.1,T.Belt-4.4+J*2.2},{T.X-2.5,2.1,T.Belt-4.4+J*2.2},.6,FColor(157,21,29,90));
    }

    // The race number, painted into the surface like the marks: on the nose, upright for a viewer in front of the car,
    // and on the outside of the rear wing plates.
    inline void PaintNumber(FMesh& M,int32 First,const FTeamBody& B,EPart Part,int32 ID)
    {
        const uint8 Digits[]={0x3f,6,0x5b,0x4f,0x66,0x6d,0x7d,7,0x7f,0x6f};
        const FVector2D Points[]={{-3,-6},{3,-6},{3,0},{3,6},{-3,6},{-3,0}};
        const bool bNose=Part==Nose;
        const double Half=bNose ? 1.05 : 1.15;
        const auto Stroke=[&](FVector2D From,FVector2D To,int32 Side)
        {
            const double X0=FMath::Min(From.X,To.X)-Half, X1=FMath::Max(From.X,To.X)+Half, Y0=FMath::Min(From.Y,To.Y)-Half, Y1=FMath::Max(From.Y,To.Y)+Half;
            const auto Unit=[](double V){ return int16(FMath::RoundToInt(V*100.)); };
            const int16 At[]={Unit(X0),Unit(Y0),Unit(X1),Unit(Y0),Unit(X1),Unit(Y1),Unit(X0),Unit(Y1)}, Ends[]={4};
            PaintMark(M,First,{1u<<Part,bNose ? 1 : 0,Side,bNose ? B.NumberInk : B.PlateInk,FinishCount,FinishCount,At,Ends,1},B.Finish);
        };
        for(int32 D=0;D<(ID>9?2:1);++D)
        {
            const double Offset=ID<10 ? 0. : D ? 4.2 : -4.2;
            const int32 N=ID>9 && !D ? ID/10 : ID%10;
            const auto OnNose=[&](int32 J){ return FVector2D(B.NumberX+Points[J].Y,-Points[J].X-Offset); };
            const auto OnPlate=[&](int32 J,double S){ return FVector2D(-222.+S*1.21*(Points[J].X+Offset),B.PlateNumberZ-Points[J].Y*1.1); };
            for(int32 J=0;J<7;++J) if(Digits[N]&(1<<J))
            {
                const int32 L=J==6?5:J, R=J==6?2:(J+1)%6;
                if(bNose) Stroke(OnNose(L),OnNose(R),0);
                else for(int32 S:{-1,1}) Stroke(OnPlate(L,S),OnPlate(R,S),S);
            }
        }
    }

    // The whole body. Replace stands in for the main colour in the garage.
    inline FMesh Chassis(const FTeamBody& Table,const FColor* Replace,int32 ID,FMesh* Interior=nullptr,const FVector* FootwellOpening=nullptr,FormulaTeamOrigin::FCapture* Origin=nullptr)
    {
        FTeamBody B=Table;
        if(Replace) { const uint8 Gloss=B.Finish[Main].A; B.Finish[Main]=*Replace; B.Finish[Main].A=Gloss; }
        FMesh M;
#if !UE_BUILD_SHIPPING
        // Exact *legacy* origin capture only. Candidate openings need distinct
        // authored origin semantics before enabling this mode.
        FormulaTeamOrigin::FScope CaptureScope(Origin,M);
        if(Origin&&(!Interior||FootwellOpening))Origin->bValid=false;
#endif
        const auto Finish=[&](EPart Part,int32 First)
        {
#if !UE_BUILD_SHIPPING
            const uint16 Kind=Part==Cover?FormulaTeamOrigin::Cover:Part==Fin?FormulaTeamOrigin::Fin:Part==Airbox?FormulaTeamOrigin::Airbox:Part==Halo?FormulaTeamOrigin::Halo:Part==Mirror?FormulaTeamOrigin::Mirrors:uint16(FormulaTeamOrigin::FinishBase+int32(Part));
            FormulaTeamOrigin::AddRange(M,Kind);
#endif
            for(const FArea& A:B.Areas) if(A.Part==Part) Paint(M,First,A.Edge,A.bFromAbove,B.Finish[A.Finish],A.Finish!=Pattern && A.Finish!=Black,B.bPlainInside && (Part==FrontPlate || Part==RearPlate) ? 1 : 0);
            if(Part==FrontPlate && B.FrontInside!=Weave) Paint(M,First,{{300,0},{300,100},{180,100},{180,0}},false,B.Finish[B.FrontInside],false,-1);
            if(TeamMarks) for(int32 K=0;K<B.MarkCount;++K) if(B.Marks[K].Parts&(1u<<Part)) PaintMark(M,First,B.Marks[K],B.Finish);
            if(Part==Nose || Part==RearPlate) PaintNumber(M,First,B,Part,ID);
            for(const FGap& G:B.Gaps) if(G.Part==Part) Groove(M,First,G.Line);
        };
        int32 First=M.I.Num();
        BuildNoseAndCockpit(M,B,Interior,FootwellOpening); Finish(Nose,First);
        BuildPods(M,B,Finish);
#if !UE_BUILD_SHIPPING
        FormulaTeamOrigin::AddRange(M,FormulaTeamOrigin::Protected);
#endif
        First=M.I.Num(); BuildCover(M,B); Finish(Cover,First);
        First=M.I.Num(); BuildFin(M,B); Finish(Fin,First);
        BuildAirbox(M,B,Finish);
#if !UE_BUILD_SHIPPING
        FormulaTeamOrigin::AddRange(M,FormulaTeamOrigin::Airbox);
#endif
        First=M.I.Num(); BuildHalo(M,B); Finish(Halo,First);
        First=M.I.Num(); BuildMirrors(M,B); Finish(Mirror,First);
        BuildFrontWing(M,B,Finish);
        BuildRearWing(M,B,Finish);
#if !UE_BUILD_SHIPPING
        FormulaTeamOrigin::AddRange(M,FormulaTeamOrigin::Protected);
#endif
        BuildFloor(M,B);
        for(const FTube& T:B.Tubes) M.Rod(T.From,T.To,T.Radius,B.Finish[T.Finish],14,T.Flat);
        for(double S:{-1.,1.})
        {
            for(const FTube& T:B.MirroredTubes) M.Rod(T.From*FVector(1,S,1),T.To*FVector(1,S,1),T.Radius,B.Finish[T.Finish],14,T.Flat);
            for(const FSlab& P:B.MirroredSlabs) Slab(M,P.Corner,P.Thick,B.Finish[P.Finish],S<0.);
        }
#if !UE_BUILD_SHIPPING
        FormulaTeamOrigin::AddRange(M,FormulaTeamOrigin::Protected);
#endif
        Compact(M);
        return M;
    }
}
