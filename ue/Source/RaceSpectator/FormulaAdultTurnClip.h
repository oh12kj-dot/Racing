#pragma once
#include "FormulaAdultGeometry.h"
#include <array>
#if !UE_BUILD_SHIPPING
// Inactive source-level diagnostic geometry building blocks. Calls must be
// restricted to explicitly measured AX26 rail/pod/nose/intake primitive ranges.
// Do not call on the complete chassis or on an ordinary bAdult/legacy mesh.
namespace FormulaAdultTurn
{
#include "FormulaAdultTurnData.inl"
    using FormulaAdultGeometry::FCorner;
    using SpectatorBody::FMesh;
    using FTriangle = std::array<FCorner,3>;
    using FSurface = TArray<std::array<FVector,3>>;

    inline double Demand(const FVector& P)
    {
        const double X=P.X+30.,Z=P.Z-15.;
        if(X<0||X>=87||Z<0||Z>=57)return 0.;
        const int32 I=FMath::FloorToInt(X),J=FMath::FloorToInt(Z);
        const double A=X-I,B=Z-J;
        return .001*((1-A)*(1-B)*TurnNeed[I][J]+A*(1-B)*TurnNeed[I+1][J]
          +(1-A)*B*TurnNeed[I][J+1]+A*B*TurnNeed[I+1][J+1]);
    }

    // Exact lateral exterior ray on the authored primitive reference faces,
    // collected before the older static relief. Not a smoothed width guess.
    inline double OuterAt(const FSurface& Exterior,double X,double Z)
    {
        double Out=0.;
        for(const auto& T:Exterior)
        {
            const FVector& A=T[0];const FVector B=T[1]-A,C=T[2]-A;
            if(X<FMath::Min3(T[0].X,T[1].X,T[2].X)-1.e-8||X>FMath::Max3(T[0].X,T[1].X,T[2].X)+1.e-8
                ||Z<FMath::Min3(T[0].Z,T[1].Z,T[2].Z)-1.e-8||Z>FMath::Max3(T[0].Z,T[1].Z,T[2].Z)+1.e-8)continue;
            const double D=B.X*C.Z-B.Z*C.X;
            if(FMath::Abs(D)<1.e-10)continue;
            const double U=((X-A.X)*C.Z-(Z-A.Z)*C.X)/D,V=(B.X*(Z-A.Z)-B.Z*(X-A.X))/D;
            if(U>=-1.e-7&&V>=-1.e-7&&U+V<=1.+1.e-7)
                Out=FMath::Max(Out,FMath::Abs(A.Y+U*B.Y+V*C.Y));
        }
        return Out;
    }

    inline FCorner Blend(const FCorner& A,const FCorner& B,double T)
    {
        return {FMath::Lerp(A.P,B.P,T),FMath::Lerp(A.N,B.N,T).GetSafeNormal(),
            FMath::Lerp(A.C,B.C,float(T)),FMath::Lerp(A.UV,B.UV,T)};
    }
    inline void SharedLip(FCorner& V)
    {
        if(V.P.X<20||V.P.X>38||V.P.Z<29||V.P.Z>55.1)return;
        // The actual native RFIT hit nine occurrences of these two
        // shared source vertices at +/-33 degrees. The sampled body maximum
        // 24.1019cm + .5 margin leaves 1.2cm to the adjacent outer 25.802.
        if(FMath::Abs(V.P.X-33.)<.001&&FMath::Abs(V.P.Z-54.4375)<.001
            &&FMath::Abs(FMath::Abs(V.P.Y)-23.2188)<.004)
        {V.P.Y=(V.P.Y<0?-1.:1.)*24.602;return;}
        const int32 X=FMath::RoundToInt(1000*V.P.X),Y=FMath::RoundToInt(1000*V.P.Y),Z=FMath::RoundToInt(1000*V.P.Z);
        for(const auto& Q:TurnLip)
            if(X==Q.X&&Y==Q.Y&&Z==Q.Z){V.P.Y=.001*Q.NewY;return;}
    }
    inline void Emit(FMesh& M,FTriangle T,bool bRecompute=true)
    {
        for(FCorner& Q:T)SharedLip(Q);
        const FVector Flat=FVector::CrossProduct(T[1].P-T[0].P,T[2].P-T[0].P).GetSafeNormal();
        if(Flat.IsNearlyZero())return;
        const int32 Base=M.P.Num();
        for(const auto& V:T)
        {
            M.P.Add(V.P);M.N.Add(bRecompute?(FVector::DotProduct(Flat,V.N)<0.?-Flat:Flat):V.N);
            M.C.Add(V.C);M.UV.Add(V.UV);
        }
        M.I.Append({Base,Base+1,Base+2});
    }
    inline void ClipOne(FMesh& M,FTriangle T,const FSurface& Outer)
    {
        double D[3];bool Changed=false;
        for(int32 I=0;I<3;++I)
        {
            const auto& V=T[I].P;D[I]=FMath::Abs(V.Y)-Demand(V);
            if(D[I]>=0)continue;
            const double Cap=OuterAt(Outer,V.X,V.Z);
            if(Cap<=0||FMath::Abs(V.Y)<Cap-.08)continue;
            const double Width=Demand(V)+1.2;
            // Only calibrated local outer lip changes are allowed.
            if(!(15<=V.X&&V.X<=52&&49<=V.Z&&V.Z<=58&&Width-Cap<=3.8))
            {Emit(M,T,false);return;}
            T[I].P.Y=(V.Y<0?-1.:1.)*FMath::Max(FMath::Abs(V.Y),Width);
            D[I]=FMath::Abs(T[I].P.Y)-Demand(T[I].P);Changed=true;
        }
        if(D[0]>=0&&D[1]>=0&&D[2]>=0){Emit(M,T,Changed);return;}
        TArray<FCorner,TInlineAllocator<4>> Poly;
        for(int32 I=0;I<3;++I)
        {
            const int32 J=(I+1)%3;
            if(D[I]>=0)Poly.Add(T[I]);
            if((D[I]<0&&D[J]>0)||(D[I]>0&&D[J]<0))Poly.Add(Blend(T[I],T[J],D[I]/(D[I]-D[J])));
        }
        for(int32 J=1;J+1<Poly.Num();++J)
        {FTriangle Q={Poly[0],Poly[J],Poly[J+1]};Emit(M,Q,true);}
    }
    // Local subdivision can generate thousands of tiny faces that never
    // changed geometry. Collapse a complete unchanged subtree to its original
    // triangle only if every emitted vertex lies on and inside that exact
    // source face and the pieces' total area equals it. No material remap:
    // the original corner attributes are restored. Partial cuts and displaced
    // lip vertices fail this test and remain explicitly represented.
    inline void CollapseEquivalent(FMesh& M,const FTriangle& T,int32 FirstVertex,int32 FirstIndex)
    {
        if(M.I.Num()-FirstIndex<=3)return;
        const FVector A=T[0].P,U=T[1].P-A,V=T[2].P-A,N=FVector::CrossProduct(U,V);
        const double Area=N.Size(),AA=U.SizeSquared(),BB=U|V,CC=V.SizeSquared(),Den=AA*CC-BB*BB;
        if(Area<1.e-7||Den<1.e-10)return;
        const FVector Unit=N/Area;
        double Sum=0.;
        for(int32 I=FirstIndex;I+2<M.I.Num();I+=3)
        {
            FVector P[3];
            for(int32 J=0;J<3;++J)
            {
                const FVector R=M.P[M.I[I+J]]-A;P[J]=R;
                const double RU=R|U,RV=R|V,X=(CC*RU-BB*RV)/Den,Y=(AA*RV-BB*RU)/Den;
                if(FMath::Abs(R|Unit)>.0001||X<-1.e-5||Y<-1.e-5||X+Y>1.+1.e-5)return;
            }
            Sum+=FVector::CrossProduct(P[1]-P[0],P[2]-P[0]).Size();
        }
        if(FMath::Abs(Sum-Area)>FMath::Max(.0004,Area*2.e-6))return;
        M.I.SetNum(FirstIndex);M.P.SetNum(FirstVertex);M.N.SetNum(FirstVertex);
        M.C.SetNum(FirstVertex);M.UV.SetNum(FirstVertex);
        Emit(M,T,false);
    }
    inline void Split(FMesh& M,const FTriangle& T,const FSurface& Outer,bool bLocal)
    {
        const double MaxEdge=FMath::Max3(FVector::Dist(T[0].P,T[1].P),FVector::Dist(T[1].P,T[2].P),FVector::Dist(T[2].P,T[0].P));
        if(!bLocal||MaxEdge<=2.){ClipOne(M,T,Outer);return;}
        const int32 FirstVertex=M.P.Num(),FirstIndex=M.I.Num();
        const auto A=Blend(T[0],T[1],.5),B=Blend(T[1],T[2],.5),C=Blend(T[2],T[0],.5);
        Split(M,FTriangle{T[0],A,C},Outer,true);Split(M,FTriangle{A,T[1],B},Outer,true);
        Split(M,FTriangle{C,B,T[2]},Outer,true);Split(M,FTriangle{A,B,C},Outer,true);
        CollapseEquivalent(M,T,FirstVertex,FirstIndex);
    }
    inline bool NearFootprint(const FTriangle& T)
    {
        FBox B(ForceInit);for(const auto& V:T)B+=V.P;
        if(B.Min.X<-35||B.Max.X>57||B.Min.Z<15)return false;
        for(const auto& V:T)if(FMath::Abs(V.P.Y)<.5)return false;
        const int32 X0=FMath::Max(0,FMath::FloorToInt(B.Min.X+30.)-2),X1=FMath::Min(87,FMath::CeilToInt(B.Max.X+30.)+2);
        const int32 Z0=FMath::Max(0,FMath::FloorToInt(B.Min.Z-15.)-2),Z1=FMath::Min(57,FMath::CeilToInt(B.Max.Z-15.)+2);
        for(int32 I=X0;I<=X1;++I)for(int32 J=Z0;J<=Z1;++J)if((TurnHitRows[I]>>J)&1ull)return true;
        return false;
    }
    // Subtract only the measured near-wheel upper nose volume. Each plane
    // splits one remaining polygon; the outside piece retains original
    // material/normal/UV, and only the final all-inside region is discarded.
    // This must run on the authored nose source range, never general bodywork.
    inline void CutControlOpening(FMesh& M,const FTriangle& T)
    {
        TArray<FCorner> Poly;for(const auto& V:T)Poly.Add(V);
        for(int32 Plane=0;Plane<5&&!Poly.IsEmpty();++Plane)
        {
            auto D=[Plane](const FVector& V)
            {
                switch(Plane){case 0:return V.X-47.;case 1:return 53.3-V.X;
                case 2:return V.Y+20.5;case 3:return 20.5-V.Y;default:return V.Z-42.5;}
            };
            bool Positive=false,Negative=false;
            for(const auto& V:Poly){Positive|=D(V.P)>0.;Negative|=D(V.P)<0.;}
            if(!Negative)continue;
            if(!Positive)
            {
                for(int32 J=1;J+1<Poly.Num();++J)Emit(M,FTriangle{Poly[0],Poly[J],Poly[J+1]},false);
                return;
            }
            TArray<FCorner> In,Out;
            for(int32 I=0;I<Poly.Num();++I)
            {
                const int32 J=(I+1)%Poly.Num();
                const double A=D(Poly[I].P),B=D(Poly[J].P);
                if(A>=0)In.Add(Poly[I]);if(A<=0)Out.Add(Poly[I]);
                if((A<0&&B>0)||(A>0&&B<0))
                {const auto Q=Blend(Poly[I],Poly[J],A/(A-B));In.Add(Q);Out.Add(Q);}
            }
            for(int32 J=1;J+1<Out.Num();++J)
                Emit(M,FTriangle{Out[0],Out[J],Out[J+1]},false);
            Poly=MoveTemp(In);
        }
    }
    inline void AppendRearRim53(FMesh& M,FColor Color)
    {
        // Exact interpolated authored nose station, retaining the same
        // parametric cross-section. Only inner closure changes.
        const FVector Centre(53.3,0.,31.2);
        const int32 Base=M.P.Num();
        for(int32 J=0;J<32;++J)
        {
            const double A=2.*PI*J/32.;
            const FVector O(53.3,26.3625*FMesh::Round(FMath::Cos(A),.55),
                 29.75625+22.54375*FMesh::Round(FMath::Sin(A),.55));
            const FVector D=O-Centre;
            const double H=FMath::Abs(D.Y)>1.e-9?19.1/FMath::Abs(D.Y):1.e9;
            const double V=FMath::Abs(D.Z)>1.e-9?11./FMath::Abs(D.Z):1.e9;
            const double T=FMath::Min3(H,V,1.-.8/D.Size());
            M.Vertex(O,FVector(-1,0,0),Color);
            M.Vertex(Centre+D*T,FVector(-1,0,0),Color);
        }
        for(int32 J=0;J<32;++J)
        {const int32 A=Base+2*J,B=Base+2*((J+1)%32);M.Tri(A,B,A+1);M.Tri(A+1,B,B+1);}
    }
    // Add only the new local liner material; the source body remains its
    // original mesh/material. 493 measured 2cm cells, no raw vehicle remesh.
    inline void AppendLiner(FMesh& M,FColor Color)
    {
        for(const auto& Cell:TurnLiner)for(int32 Sign:{-1,1})
        {
            const auto& Width=Sign<0?Cell.N:Cell.P;
            const FVector P[]={FVector(Cell.X,Sign*.001*Width[0],Cell.Z),FVector(Cell.X+2,Sign*.001*Width[1],Cell.Z),
                 FVector(Cell.X,Sign*.001*Width[2],Cell.Z+2),FVector(Cell.X+2,Sign*.001*Width[3],Cell.Z+2)};
            const FVector Normal(0,-Sign,0);const int32 Base=M.P.Num();
            for(const auto& V:P)M.Vertex(V,Normal,Color);
            if(Sign>0){M.Tri(Base,Base+1,Base+2);M.Tri(Base+2,Base+1,Base+3);}
            else{M.Tri(Base,Base+2,Base+1);M.Tri(Base+2,Base+3,Base+1);}
        }
    }
    enum class EPart:uint8 {Nose,Rail,LowerPod,UpperPod,Intake,Unowned,RearRim,Liner};
    struct FPartRange {int32 Start,End;EPart Part;};
    struct FContext
    {
        FSurface Outer;
        TArray<FPartRange> Parts;
        bool bVisualTurnPreview=false,bVisualSixPointPreview=false;
        // Explicit source-local lineage trace, unused by every old caller.
        // Per-output tags preserve source ownership through actual split/emit.
        bool bCaptureCC0Lineage=false;
        TArray<FTriangle> CapturedOriginal,CapturedRail;
        TArray<EPart> OutputTags;
        bool bCaptureTypedSource=false;
        TArray<int32> OutputSourceI0;
        void Capture(const FMesh& M,int32 First,EPart Source=EPart::Unowned)
        {
            for(int32 I=First;I+2<M.I.Num();I+=3)
            {
                Outer.Add(std::array<FVector,3>{M.P[M.I[I]],M.P[M.I[I+1]],M.P[M.I[I+2]]});
                if(bCaptureCC0Lineage)
                {
                    const auto T=Read(M,I);CapturedOriginal.Add(T);
                    if(Source==EPart::Rail)CapturedRail.Add(T);
                }
            }
        }
        void Mark(const FMesh& M,int32 First,EPart Part)
        {Parts.Add({First,M.I.Num(),Part});}
        static FTriangle Read(const FMesh& M,int32 I)
        {
            FTriangle T;
            for(int32 J=0;J<3;++J){const int32 V=M.I[I+J];T[J]={M.P[V],M.N[V],M.C[V],M.UV[V]};}
            return T;
        }
        void Apply(FMesh& M)
        {
            // The original body index order and vertices remain intact outside
            // these explicit authored primitive ranges. Never remesh external
            // bodywork, Halo, floor, suspension, wings or unrelated trims.
            FMesh New;TArray<int32> Original;
            TArray<EPart> RetainedTags,GeneratedTags;
            TArray<int32> RetainedSource,GeneratedSource;
            if(bCaptureCC0Lineage)OutputTags.Reset();
            if(bCaptureTypedSource)OutputSourceI0.Reset();
            const auto KeepTag=[&](EPart Tag,int32 Source){if(bCaptureCC0Lineage)RetainedTags.Add(Tag);if(bCaptureTypedSource)RetainedSource.Add(Source);};
            const auto EmitTags=[&](int32 Before,EPart Tag,int32 Source)
            {
                if(bCaptureCC0Lineage||bCaptureTypedSource)for(int32 J=Before;J<New.I.Num();J+=3)
                {if(bCaptureCC0Lineage)GeneratedTags.Add(Tag);if(bCaptureTypedSource)GeneratedSource.Add(Source);}
            };
            Swap(Original,M.I);
            auto ReadOriginal=[&](int32 I)
            {
                FTriangle T;
                for(int32 J=0;J<3;++J){const int32 V=Original[I+J];T[J]={M.P[V],M.N[V],M.C[V],M.UV[V]};}
                return T;
            };
            Parts.Sort([](const FPartRange& A,const FPartRange& B){return A.Start<B.Start;});
            int32 R=0;
            for(int32 I=0;I+2<Original.Num();I+=3)
            {
                while(R<Parts.Num()&&I>=Parts[R].End)++R;
                if(R>=Parts.Num()||I<Parts[R].Start){M.I.Append(Original.GetData()+I,3);KeepTag(EPart::Unowned,I);continue;}
                const auto& Part=Parts[R];const FTriangle T=ReadOriginal(I);
                if(Part.Part==EPart::Nose)
                {
                    if(FMath::Abs(T[0].P.X-47.)<1.e-6&&FMath::Abs(T[1].P.X-47.)<1.e-6&&FMath::Abs(T[2].P.X-47.)<1.e-6)
                        continue; // replaces only the previous artificial cap.
                    FBox B(ForceInit);for(const auto& V:T)B+=V.P;
                    if(B.Max.X>=47&&B.Min.X<=53.3&&B.Max.Y>=-20.5&&B.Min.Y<=20.5&&B.Max.Z>=42.5)
                    {
                        const int32 Before=New.I.Num();
                        FMesh Pieces;CutControlOpening(Pieces,T);
                        for(int32 K=0;K+2<Pieces.I.Num();K+=3)
                        {const auto Q=Read(Pieces,K);if(NearFootprint(Q))Split(New,Q,Outer,FMath::Max3(FVector::Dist(Q[0].P,Q[1].P),FVector::Dist(Q[1].P,Q[2].P),FVector::Dist(Q[2].P,Q[0].P))>4.);else Emit(New,Q,false);}
                        EmitTags(Before,Part.Part,I);continue;
                    }
                }
                if(NearFootprint(T))
                {
                    const int32 Before=New.I.Num();
                    Split(New,T,Outer,FMath::Max3(FVector::Dist(T[0].P,T[1].P),FVector::Dist(T[1].P,T[2].P),FVector::Dist(T[2].P,T[0].P))>4.);
                    EmitTags(Before,Part.Part,I);
                }
                else {M.I.Append(Original.GetData()+I,3);KeepTag(Part.Part,I);}
            }
            int32 Before=New.I.Num();AppendRearRim53(New,SpectatorBody::Carbon);EmitTags(Before,EPart::RearRim,INDEX_NONE);
            Before=New.I.Num();AppendLiner(New,SpectatorBody::Carbon);EmitTags(Before,EPart::Liner,INDEX_NONE);
            const int32 Base=M.P.Num();M.P.Append(New.P);M.N.Append(New.N);M.C.Append(New.C);M.UV.Append(New.UV);
            for(int32 I:New.I)M.I.Add(Base+I);
            if(bCaptureCC0Lineage)
            {
                OutputTags=MoveTemp(RetainedTags);OutputTags.Append(GeneratedTags);
            }
            if(bCaptureTypedSource){OutputSourceI0=MoveTemp(RetainedSource);OutputSourceI0.Append(GeneratedSource);}
        }
    };

}
#endif
