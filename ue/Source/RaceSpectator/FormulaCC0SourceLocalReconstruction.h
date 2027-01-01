#pragma once
// Target-only Development diagnostic proposal. No product source include yet.
// Source-specific FContext output tags and actual ROI FNV are mandatory.
#include "FormulaAdultTurnClip.h"
#if !UE_BUILD_SHIPPING
namespace FormulaCC0SourceLocal
{
    using FMesh=SpectatorBody::FMesh;
    using FCorner=FormulaAdultGeometry::FCorner;
    using FTri=FormulaAdultTurn::FTriangle;
    using FPoly=TArray<FCorner>;
    enum class ETag:uint8 { Unowned,Rail,Nose,LowerPod,UpperPod,Intake,RearRim,Liner };
    enum class EStage:uint8 { Inner,Cap,Cavity,Elbow };
    #include "FormulaCC0SourceLocalData.inl"
    struct FWork
    {
        FTri T;
        ETag Tag=ETag::Unowned;
        int32 Roi=INDEX_NONE, I0=INDEX_NONE;
        uint64 Fingerprint=0;
        bool bOriginal=false,bChanged=false;
    };
    struct FWall
    {
        FTri T;
        double A=0,B=0,C=0; // Y=A*X+B*Z+C
        double Orientation=1.;
        int32 Side=1;
    };
    inline void Mix(uint64& H,const void* Bytes,SIZE_T Count)
    {
        const uint8* B=static_cast<const uint8*>(Bytes);
        for(SIZE_T I=0;I<Count;++I){H^=B[I];H*=0x100000001b3ull;}
    }
    inline void MixTri(uint64& H,const FTri& T)
    {
        for(const auto& V:T){const float Q[]={float(V.P.X),float(V.P.Y),float(V.P.Z)};Mix(H,Q,sizeof(Q));}
    }
    inline uint64 FaceHash(const FTri& T){uint64 H=0xcbf29ce484222325ull;MixTri(H,T);return H;}
    inline FVector Canonical(const FVector& P){return FVector(float(P.X),float(P.Y),float(P.Z));}
    inline FTri CanonicalTri(FTri T){for(auto& V:T)V.P=Canonical(V.P);return T;}
    // Same sorted position key as the offline original-face protection;
    // no ownership inference from geometry alone.
    inline uint64 OriginalKey(const FTri& T)
    {
        TArray<FIntVector,TInlineAllocator<3>> A;
        for(const auto& V:T){const auto P=Canonical(V.P);A.Add(FIntVector(FMath::RoundToInt(P.X*1.e4),FMath::RoundToInt(P.Y*1.e4),FMath::RoundToInt(P.Z*1.e4)));}
        A.Sort([](const FIntVector& X,const FIntVector& Y){return X.X!=Y.X?X.X<Y.X:X.Y!=Y.Y?X.Y<Y.Y:X.Z<Y.Z;});
        uint64 H=0xcbf29ce484222325ull;for(const auto& X:A){const int32 Q[]={X.X,X.Y,X.Z};Mix(H,Q,sizeof(Q));}return H;
    }
    inline bool SamePoint(const FVector& A,const FVector& B){return FVector::DistSquared(A,B)<1.e-16;}
    inline FCorner Blend(const FCorner& A,const FCorner& B,double T)
    {
        // No SharedLip reapplication: this is post-Apply source geometry.
        return {FMath::Lerp(A.P,B.P,T),FMath::Lerp(A.N,B.N,T).GetSafeNormal(),FMath::Lerp(A.C,B.C,float(T)),FMath::Lerp(A.UV,B.UV,T)};
    }
    template<class F> inline FPoly Clip(const FPoly& P,F Dist,bool bPositive=true,double Eps=1.e-9)
    {
        FPoly R;if(P.Num()<3)return R;
        for(int32 I=0;I<P.Num();++I)
        {
            const auto& A=P[I];const auto& B=P[(I+1)%P.Num()];const double X=(bPositive?1.:-1.)*Dist(A.P),Y=(bPositive?1.:-1.)*Dist(B.P);
            if(X>=-Eps)R.Add(A);
            if((X>Eps&&Y<-Eps)||(X<-Eps&&Y>Eps))R.Add(Blend(A,B,X/(X-Y)));
        }
        FPoly Clean;for(const auto& A:R)if(Clean.IsEmpty()||!SamePoint(Clean.Last().P,A.P))Clean.Add(A);
        if(Clean.Num()>2&&SamePoint(Clean[0].P,Clean.Last().P))Clean.Pop();
        if(Clean.Num()<3)Clean.Reset();return Clean;
    }
    inline FPoly Polygon(const FTri& T){FPoly P;for(const auto& V:T)P.Add(V);return P;}
    inline double Cross2(double X,double Y,double U,double V){return X*V-Y*U;}
    inline double XZArea(const FPoly& P)
    {
        double A=0;for(int32 I=0;I<P.Num();++I){const auto X=P[I].P,Y=P[(I+1)%P.Num()].P;A+=Cross2(X.X,X.Z,Y.X,Y.Z);}return FMath::Abs(A)*.5;
    }
    inline double Area(const FPoly& P)
    {
        double A=0;for(int32 I=1;I+1<P.Num();++I)A+=FVector::CrossProduct(P[I].P-P[0].P,P[I+1].P-P[0].P).Size()*.5;return A;
    }
    inline void EmitPoly(const FWork& W,const FPoly& P,TArray<FWork>& Out)
    {
        for(int32 I=1;I+1<P.Num();++I)
        {
            if(FVector::CrossProduct(P[I].P-P[0].P,P[I+1].P-P[0].P).Size()<2.e-9)continue;
            FWork Q=W;Q.T={P[0],P[I],P[I+1]};Q.bChanged=true;Out.Add(MoveTemp(Q));
        }
    }
    template<SIZE_T N> inline bool Contains(const FRootPermit(&A)[N],int32 Ord,uint64 Hash)
    {
        int32 Lo=0,Hi=int32(N);while(Lo<Hi){int32 M=(Lo+Hi)/2;if(A[M].RoiOrdinal<uint32(Ord))Lo=M+1;else Hi=M;}
        return Lo<int32(N)&&A[Lo].RoiOrdinal==uint32(Ord)&&A[Lo].OrderedSourceF32==Hash;
    }
    inline bool Permit(const FWork& W,EStage Stage,bool& bError)
    {
        if(W.Roi==INDEX_NONE)return false;
        bool b=false;
        switch(Stage)
        {
          case EStage::Inner:b=Contains(InnerGridPermits,W.Roi,W.Fingerprint);break;
          case EStage::Cap:b=Contains(LinerCapPermits,W.Roi,W.Fingerprint);break;
          case EStage::Cavity:b=Contains(NoseCavityPermits,W.Roi,W.Fingerprint);break;
          case EStage::Elbow:b=Contains(LowerLipPermits,W.Roi,W.Fingerprint);break;
        }
        if(!b)return false;
        const bool Owned=Stage==EStage::Cap?(W.Tag==ETag::Liner):Stage==EStage::Elbow?(W.Tag==ETag::Rail):
          Stage==EStage::Cavity?(W.Tag==ETag::Rail||W.Tag==ETag::Nose||W.Tag==ETag::RearRim||W.Tag==ETag::Liner):
          (W.Tag!=ETag::Unowned);
        if(!Owned||W.bOriginal){bError=true;return false;}return true;
    }
    inline double OuterAt(const TArray<FTri>& Exterior,double X,double Z,int32 Side)
    {
        double Out=0.;for(const auto& T:Exterior)
        {
            const FVector A=T[0].P,U=T[1].P-A,V=T[2].P-A;
            const double D=Cross2(U.X,U.Z,V.X,V.Z);if(FMath::Abs(D)<1.e-10)continue;
            const double U0=Cross2(X-A.X,Z-A.Z,V.X,V.Z)/D,V0=Cross2(U.X,U.Z,X-A.X,Z-A.Z)/D;
            if(U0>=-1.e-8&&V0>=-1.e-8&&U0+V0<=1.+1.e-8)Out=FMath::Max(Out,Side*(A.Y+U0*U.Y+V0*V.Y));
        }return Out;
    }
    template<SIZE_T N> inline double Node(const FWidthNode(&Nodes)[N],int32 I,int32 J,int32 Side)
    {for(const auto& V:Nodes)if(V.X==I&&V.Z==J)return Side>0?V.Positive:V.Negative;return 0.;}
    template<SIZE_T N> inline double Width(const FWidthNode(&Nodes)[N],double Step,const FVector& P)
    {
        const int32 I=FMath::FloorToInt(P.X/Step+1.e-10),J=FMath::FloorToInt(P.Z/Step+1.e-10),S=P.Y>0?1:-1;
        const double U=P.X/Step-I,V=P.Z/Step-J;
        const double A=Node(Nodes,I,J,S),B=Node(Nodes,I+1,J,S),C=Node(Nodes,I,J+1,S),D=Node(Nodes,I+1,J+1,S);
        return U+V<=1.? (1.-U-V)*A+U*B+V*C : (U+V-1.)*D+(1.-V)*B+(1.-U)*C;
    }
    template<class F> inline void Split(TArray<FPoly>& In,F Dist)
    {
        TArray<FPoly> New;
        for(const auto& P:In)
        {
            bool Pos=false,Neg=false;for(const auto& V:P){const double D=Dist(V.P);Pos|=D>1.e-8;Neg|=D<-1.e-8;}
            if(Pos&&Neg){auto A=Clip(P,Dist,false);auto B=Clip(P,Dist,true);if(!A.IsEmpty())New.Add(MoveTemp(A));if(!B.IsEmpty())New.Add(MoveTemp(B));}
            else New.Add(P);
        }In=MoveTemp(New);
    }
    template<SIZE_T N> inline void Grid(const FWork& W,const FWidthNode(&Nodes)[N],double Step,const TArray<FTri>& RailOuter,const TSet<uint64>& ProtectedVertices,TArray<FWork>& Out)
    {
        FBox Box(ForceInit);for(const auto& V:W.T)Box+=V.P;
        TArray<FPoly> P{Polygon(W.T)};const int32 X0=FMath::FloorToInt(Box.Min.X/Step+1.e-10),X1=FMath::FloorToInt(Box.Max.X/Step+1.e-10);
        const int32 Z0=FMath::FloorToInt(Box.Min.Z/Step+1.e-10),Z1=FMath::FloorToInt(Box.Max.Z/Step+1.e-10);
        for(int32 X=X0+1;X<=X1;++X)Split(P,[=](const FVector& V){return V.X-Step*X;});
        for(int32 Z=Z0+1;Z<=Z1;++Z)Split(P,[=](const FVector& V){return V.Z-Step*Z;});
        TArray<FPoly> Pieces;
        for(const auto& Q:P)
        {
            FVector C(0);for(const auto& V:Q)C+=V.P;C/=Q.Num();
            const int32 I=FMath::FloorToInt(C.X/Step+1.e-10),J=FMath::FloorToInt(C.Z/Step+1.e-10);
            TArray<FPoly> One{Q};Split(One,[=](const FVector& V){return V.X+V.Z-Step*(I+J+1);});Pieces.Append(One);
        }
        bool Changed=false;TArray<FWork> Local;
        for(auto Q:Pieces)
        {
            for(auto& V:Q)
            {
                const int32 Side=V.P.Y>0?1:-1;const double Need=Width(Nodes,Step,V.P);
                if(FMath::Abs(V.P.Y)>=Need-1.e-7)continue;
                const FVector C=Canonical(V.P);uint64 Key=0xcbf29ce484222325ull;const int32 K[]={FMath::RoundToInt(C.X*1.e6),FMath::RoundToInt(C.Y*1.e6),FMath::RoundToInt(C.Z*1.e6)};Mix(Key,K,sizeof(K));
                if(ProtectedVertices.Contains(Key))continue;
                const double Outer=OuterAt(RailOuter,V.P.X,V.P.Z,Side);
                if(Outer<=0.||Need>Outer-1.2)continue; // source wall cap, no arbitrary outward expansion
                V.P.Y=Side*Need;Changed=true;
            }EmitPoly(W,Q,Local);
        }
        if(Changed)Out.Append(Local);else Out.Add(W);
    }
    inline bool PlaneY(const FTri& T,double& A,double& B,double& C)
    {
        const FVector X=T[0].P,U=T[1].P-X,V=T[2].P-X;const double D=Cross2(U.X,U.Z,V.X,V.Z);
        if(FMath::Abs(D)<1.e-10)return false;A=Cross2(U.Y,U.Z,V.Y,V.Z)/D;B=Cross2(U.X,U.Y,V.X,V.Y)/D;C=X.Y-A*X.X-B*X.Z;return true;
    }
    inline TArray<FWall> ExteriorWalls(const TArray<FTri>& Rail)
    {
        TArray<FWall> R;
        for(const auto& T:Rail)
        {
            FWall W;W.T=T;if(!PlaneY(T,W.A,W.B,W.C))continue;
            const FVector P=(T[0].P+T[1].P+T[2].P)/3.;W.Side=P.Y>0?1:-1;
            if(FMath::Abs(FMath::Abs(P.Y)-OuterAt(Rail,P.X,P.Z,W.Side))>.03)continue;
            const FVector U=T[1].P-T[0].P,V=T[2].P-T[0].P;W.Orientation=Cross2(U.X,U.Z,V.X,V.Z)>0?1.:-1.;R.Add(W);
        }return R;
    }
    inline void Cap(const FWork& W,const TArray<FWall>& Walls,TArray<FWork>& Out)
    {
        const int32 S=W.T[0].P.Y>0?1:-1;const FPoly Original=Polygon(W.T);const double A0=XZArea(Original);
        if(A0<1.e-9){Out.Add(W);return;}
        bool Changed=false;double Cover=0.;TArray<FWork> Local;
        for(const auto& Plane:Walls)
        {
            if(Plane.Side!=S)continue;FPoly Q=Original;
            for(int32 I=0;I<3&&!Q.IsEmpty();++I)
            {
                const FVector A=Plane.T[I].P,B=Plane.T[(I+1)%3].P,U=B-A;
                Q=Clip(Q,[=](const FVector& V){return Plane.Orientation*Cross2(U.X,U.Z,V.X-A.X,V.Z-A.Z);});
            }
            if(Q.IsEmpty()||XZArea(Q)<1.e-12)continue;Cover+=XZArea(Q);
            const auto Diff=[=](const FVector& P){return S*(P.Y-(Plane.A*P.X+Plane.B*P.Z+Plane.C-S*1.2));};
            auto In=Clip(Q,Diff,false);auto Cut=Clip(Q,Diff,true);
            if(XZArea(In)>1.e-12)EmitPoly(W,In,Local);
            if(XZArea(Cut)>1.e-12)
            {
                for(auto& V:Cut){if(Diff(V.P)>1.e-8)Changed=true;V.P.Y=Plane.A*V.P.X+Plane.B*V.P.Z+Plane.C-S*1.2;}
                EmitPoly(W,Cut,Local);
            }
        }
        if(Changed&&FMath::Abs(Cover-A0)<=FMath::Max(.00005,A0*1.e-4))Out.Append(Local);
        else Out.Add(W); // never invent source exterior coverage
    }
    template<SIZE_T N> inline bool SubtractCell(const FPoly& Poly,const FPlaneRow(&Planes)[N],TArray<FPoly>& Out)
    {
        auto Dist=[](const FPlaneRow& H,const FVector& V){return H.A*V.X+H.B*V.Y+H.C*V.Z+H.D;};
        FPoly In=Poly;
        for(const auto& H:Planes){In=Clip(In,[=](const FVector& V){return Dist(H,V);},false,1.e-8);if(In.IsEmpty()){Out.Add(Poly);return false;}}
        if(Area(In)<5.e-10){Out.Add(Poly);return false;}
        FPoly Rem=Poly;for(const auto& H:Planes)
        {
            if(Rem.IsEmpty())break;double Max=0.;for(const auto& V:Rem)Max=FMath::Max(Max,FMath::Abs(Dist(H,V.P)));if(Max<1.e-8)continue;
            auto A=Clip(Rem,[=](const FVector& V){return Dist(H,V);},true,1.e-8);
            if(Area(A)>5.e-10)Out.Add(MoveTemp(A));Rem=Clip(Rem,[=](const FVector& V){return Dist(H,V);},false,1.e-8);
        }return true;
    }
    inline void Cavity(const FWork& W,TArray<FWork>& Out)
    {
        TArray<FPoly> A;bool Changed=SubtractCell(Polygon(W.T),NoseCell0,A);TArray<FPoly>B;
        for(const auto& Q:A)Changed|=SubtractCell(Q,NoseCell1,B);
        if(!Changed){Out.Add(W);return;}for(const auto& Q:B)EmitPoly(W,Q,Out);
    }
    inline uint64 RoiHash(const TArray<FWork>& Work,int32& Count)
    {uint64 H=0xcbf29ce484222325ull;Count=0;for(const auto& V:Work)if(V.Roi!=INDEX_NONE){MixTri(H,V.T);++Count;}return H;}
    // Failure-only lineage: exact input and output ordered ROI triangles.
    // FCLG v1: magic/version/stage/input count/output count/root count,
    // row = root ordinal, native I0, semantic tag, flags, source FNV, face FNV, 9 f32.
    // Final root summaries = ordinal, input/output counts, input/output ordered FNVs.
    inline bool DumpFailure(const FString& Path,int32 Stage,const TArray<FWork>& In,const TArray<FWork>& Out)
    {
        if(Path.IsEmpty())return false;
        int32 InCount=0,OutCount=0,Roots=0;
        for(const auto& W:In)if(W.Roi!=INDEX_NONE){++InCount;Roots=FMath::Max(Roots,W.Roi+1);}
        for(const auto& W:Out)if(W.Roi!=INDEX_NONE){if(W.Roi>=Roots)return false;++OutCount;}
        struct FRoot { int32 In=0,Out=0;uint64 InHash=0xcbf29ce484222325ull,OutHash=0xcbf29ce484222325ull; };
        TArray<FRoot> Summary;Summary.SetNum(Roots);
        FBufferArchive A;uint32 Magic=0x474c4346,Version=1;A<<Magic;A<<Version;A<<Stage;A<<InCount;A<<OutCount;A<<Roots;
        auto Write=[&](const TArray<FWork>& Rows,bool bInput)
        {
            for(const auto& W:Rows)if(W.Roi!=INDEX_NONE)
            {
                int32 Ord=W.Roi,I0=W.I0;uint32 Tag=uint32(W.Tag),Flags=(W.bOriginal?1u:0u)|(W.bChanged?2u:0u);
                uint64 Source=W.Fingerprint,Face=FaceHash(W.T);
                A<<Ord;A<<I0;A<<Tag;A<<Flags;A<<Source;A<<Face;
                for(const auto& V:W.T){float X=V.P.X,Y=V.P.Y,Z=V.P.Z;A<<X;A<<Y;A<<Z;}
                auto& R=Summary[Ord];
                if(bInput){++R.In;MixTri(R.InHash,W.T);}else{++R.Out;MixTri(R.OutHash,W.T);}
            }
        };
        Write(In,true);Write(Out,false);
        for(int32 I=0;I<Roots;++I){auto& R=Summary[I];int32 Ord=I;A<<Ord;A<<R.In;A<<R.Out;A<<R.InHash;A<<R.OutHash;}
        return FFileHelper::SaveArrayToFile(A,*Path);
    }
    inline void MixAttribute(uint64& Hash,const FTri& T)
    {
        for(const auto& V:T)
        {
            const double N[]={V.N.X,V.N.Y,V.N.Z},UV[]={V.UV.X,V.UV.Y};
            const float C[]={V.C.R,V.C.G,V.C.B,V.C.A};
            Mix(Hash,N,sizeof(N));Mix(Hash,C,sizeof(C));Mix(Hash,UV,sizeof(UV));
        }
    }
    // Attribute companion retains exact normals, linear vertex colors and
    // UVs for every permitted source root. Non-permitted attributes are
    // compared in-memory via ordered hashes below. Mesh uses one material.
    inline bool DumpShadowAttributes(const FString& Path,int32 Stage,const TArray<FWork>& In,const TArray<FWork>& Out)
    {
        TSet<int32> Permitted;bool Error=false;
        for(const auto& W:In)if(Permit(W,EStage(Stage),Error))Permitted.Add(W.I0);
        if(Error)return false;
        int32 InCount=0,OutCount=0;
        for(const auto& W:In)InCount+=Permitted.Contains(W.I0)?1:0;
        for(const auto& W:Out)OutCount+=Permitted.Contains(W.I0)?1:0;
        FBufferArchive A;uint32 Magic=0x414c4346,Version=1;A<<Magic;A<<Version;A<<Stage;A<<InCount;A<<OutCount;
        auto Write=[&](const TArray<FWork>& Rows)
        {
            int32 Ordinal=0;
            for(const auto& W:Rows)if(W.Roi!=INDEX_NONE)
            {
                if(Permitted.Contains(W.I0))
                {
                    int32 Roi=W.Roi,I0=W.I0;A<<Ordinal;A<<Roi;A<<I0;
                    for(const auto& V:W.T)
                    {
                        double NX=V.N.X,NY=V.N.Y,NZ=V.N.Z,U=V.UV.X,VV=V.UV.Y;
                        float R=V.C.R,G=V.C.G,B=V.C.B,Alpha=V.C.A;
                        A<<NX;A<<NY;A<<NZ;A<<R;A<<G;A<<B;A<<Alpha;A<<U;A<<VV;
                    }
                }
                ++Ordinal;
            }
        };
        Write(In);Write(Out);
        return FFileHelper::SaveArrayToFile(A,*Path);
    }
    // Shadow-only verification retains every source root/semantic identity.
    // A missing root can be valid only for an explicitly permitted cavity
    // subtraction; all original, unowned and out-of-ROI triangles stay exact.
    inline bool ShadowLineageValid(const TArray<FWork>& In,const TArray<FWork>& Out,EStage Stage)
    {
        struct FRoot { const FWork* Representative=nullptr; int32 Input=0,Output=0;bool bMutable=false;uint64 Before=0xcbf29ce484222325ull,After=0xcbf29ce484222325ull; };
        TMap<int32,FRoot> Roots;Roots.Reserve(In.Num());
        bool Error=false;
        for(const auto& W:In)
        {
            auto& R=Roots.FindOrAdd(W.I0);
            if(!R.Representative){R.Representative=&W;R.bMutable=Permit(W,Stage,Error);}
            else if(W.Roi!=R.Representative->Roi||W.Tag!=R.Representative->Tag||W.Fingerprint!=R.Representative->Fingerprint)return false;
            ++R.Input;MixTri(R.Before,W.T);MixAttribute(R.Before,W.T);
        }
        if(Error)return false;
        for(const auto& W:Out)
        {
            auto* R=Roots.Find(W.I0);
            if(!R||W.Roi!=R->Representative->Roi||W.Tag!=R->Representative->Tag||
                W.Fingerprint!=R->Representative->Fingerprint||W.bOriginal!=R->Representative->bOriginal)return false;
            ++R->Output;MixTri(R->After,W.T);MixAttribute(R->After,W.T);
        }
        for(const auto& KV:Roots)
        {
            const auto& R=KV.Value;
            if(!R.bMutable&&(R.Input!=R.Output||R.Before!=R.After))return false;
            if(R.Output==0&&Stage!=EStage::Cavity)return false;
        }
        return true;
    }
    // Integrator passes exact source-capture original triangles + typed
    // output tags (one per full mesh triangle) and same Near export box.
    // Does not mutate M unless all ordered-stage identifiers match.
    inline bool Apply(FMesh& M,const TArray<ETag>& Tags,const TArray<FTri>& CapturedOriginal,const TArray<FTri>& CapturedRail,FBox Near,const FString& FailurePrefix,bool bShadowOnly,TArray<int32>* OutputParentI0=nullptr)
    {
        if(Tags.Num()!=M.I.Num()/3||M.I.Num()%3||CapturedRail.Num()!=576)return false;
        TSet<uint64> Protected,ProtectedV;for(const auto& T:CapturedOriginal)Protected.Add(OriginalKey(T));
        TArray<FTri> Rail;for(const auto& T:CapturedRail)Rail.Add(CanonicalTri(T));
        const auto Walls=ExteriorWalls(Rail);if(Walls.Num()!=240)return false;
        TArray<FWork> Work;Work.Reserve(M.I.Num()/3+6500);int32 Roi=0;
        for(int32 I=0;I<M.I.Num();I+=3)
        {
            FWork W;W.I0=I;W.Tag=Tags[I/3];FBox B(ForceInit);
            const auto Raw=FormulaAdultTurn::FContext::Read(M,I);
            for(const auto& V:Raw)B+=V.P;
            W.T=Raw;
            if(Near.Intersect(B)){W.T=CanonicalTri(Raw);W.Roi=Roi++;W.Fingerprint=FaceHash(W.T);W.bOriginal=Protected.Contains(OriginalKey(W.T));if(W.bOriginal)for(const auto& V:W.T){const FVector C=Canonical(V.P);uint64 Key=0xcbf29ce484222325ull;const int32 K[]={FMath::RoundToInt(C.X*1.e6),FMath::RoundToInt(C.Y*1.e6),FMath::RoundToInt(C.Z*1.e6)};Mix(Key,K,sizeof(K));ProtectedV.Add(Key);}}
            Work.Add(W);
        }
        int32 Count=0;if(RoiHash(Work,Count)!=ExpectedInputRoiFNV||Count!=65229)return false;
        const EStage Stages[]={EStage::Inner,EStage::Cap,EStage::Cavity,EStage::Elbow};
        // Independently verified native identities, all four shadow stages.
        // Stage0 equivalent redundant partition; stage1 closes an offline
        // microscopic gap; stage2 preserves exact original protected faces;
        // stage3 applies measured Rail-only correction. Geometry, attributes
        // and actual 33 frozen pose local clearance independently verified.
        const uint64 Expected[]={0x76aba358eeae5b66ull,0xcf14e6a47c971f2bull,0x393a6255875301ceull,0xd7f73cc519bb7a26ull};
        const int32 ExpectedCount[]={71453,73081,70108,70710};
        for(int32 K=0;K<4;++K)
        {
            TArray<FWork> Out;Out.Reserve(Work.Num()+6500);bool Error=false;
            for(const auto& W:Work)
            {
                if(!Permit(W,Stages[K],Error)){Out.Add(W);continue;}
                switch(Stages[K]){case EStage::Inner:Grid(W,InnerGridNodes,2.,Rail,ProtectedV,Out);break;case EStage::Cap:Cap(W,Walls,Out);break;case EStage::Cavity:Cavity(W,Out);break;case EStage::Elbow:Grid(W,LowerLipNodes,1.,Rail,ProtectedV,Out);break;}
            }
            const uint64 Actual=RoiHash(Out,Count);
            UE_LOG(LogTemp,Display,TEXT("FormulaCC0SourceLocal stage=%d count=%d expected=%d hash=%016llx expected_hash=%016llx tags_ok=%d"),K,Count,ExpectedCount[K],Actual,Expected[K],Error?0:1);
            if(bShadowOnly)
            {
                // Reuse exact already captured native geometry for stages0..2.
                // Stage2 original-root permit bug is removed; geometry
                // previously produced with the rejected permits must not
                // change. Collect its previously unavailable corner attrs.
                const uint64 Observed[]={0x76aba358eeae5b66ull,0xcf14e6a47c971f2bull,0x393a6255875301ceull};
                const int32 ObservedCount[]={71453,73081,70108};
                const bool Known=K<3&&Count==ObservedCount[K]&&Actual==Observed[K];
                const bool LineageOK=!Error&&ShadowLineageValid(Work,Out,Stages[K]);
                const bool Dumped=Known||DumpFailure(FailurePrefix+FString::Printf(TEXT(".stage%d.lineage.bin"),K),K,Work,Out);
                const bool Attributes=LineageOK&&((K<2&&Known)||DumpShadowAttributes(FailurePrefix+FString::Printf(TEXT(".stage%d.attributes.bin"),K),K,Work,Out));
                UE_LOG(LogTemp,Display,TEXT("FormulaCC0SourceLocal SHADOW stage=%d lineage_ok=%d dumped=%d attributes=%d reused_geometry=%d; never installed"),K,LineageOK?1:0,Dumped?1:0,Attributes?1:0,Known?1:0);
                if(!LineageOK||!Dumped||!Attributes||(K<3&&!Known))return false;
                Work=MoveTemp(Out);continue;
            }
            if(Error||Actual!=Expected[K]||Count!=ExpectedCount[K])
            {
                const bool Dumped=!FailurePrefix.IsEmpty()&&DumpFailure(FailurePrefix+FString::Printf(TEXT(".stage%d.lineage.bin"),K),K,Work,Out);
                UE_LOG(LogTemp,Display,TEXT("FormulaCC0SourceLocal failed stage=%d lineage_dump=%d"),K,Dumped?1:0);
                return false;
            }
            Work=MoveTemp(Out);
        }
        if(bShadowOnly){UE_LOG(LogTemp,Display,TEXT("FormulaCC0SourceLocal SHADOW complete 4 stages; candidate not installed"));return false;}
        // Preserve original untouched index and vertex attributes exactly.
        TArray<int32> Original;Swap(Original,M.I);M.I.Reserve(Work.Num()*3);
        if(OutputParentI0){OutputParentI0->Reset();OutputParentI0->Reserve(Work.Num());}
        for(const auto& W:Work)
        {
            if(OutputParentI0)OutputParentI0->Add(W.I0);
            if(!W.bChanged){M.I.Append(Original.GetData()+W.I0,3);continue;}
            const FVector Flat=FVector::CrossProduct(W.T[1].P-W.T[0].P,W.T[2].P-W.T[0].P).GetSafeNormal();
            const int32 B=M.P.Num();for(const auto& V:W.T)
            {M.P.Add(V.P);M.N.Add(FVector::DotProduct(Flat,V.N)<0.?-Flat:Flat);M.C.Add(V.C);M.UV.Add(V.UV);}
            M.I.Append({B,B+1,B+2});
        }return true;
    }
}
#endif

