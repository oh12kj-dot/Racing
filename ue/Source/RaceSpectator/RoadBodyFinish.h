// Included inside RoadArt. Work on the assembled painted shell, after every
// panel has been emitted, so all thirteen coachworks share one treatment.
#pragma once
#include "SimAppOptions.h"
namespace BodyFinish
{
    // QA only: "-SimAppRoadMeshDump=<dir>" writes little-endian
    // int32 NP, NI; double P[NP*3], N[NP*3]; float C[NP*4]; int32 I[NI].
    inline void Dump(const FMesh& M,int32 Family,const TCHAR* Part)
    {
        const auto& Dir=FSimAppOptions::Get().RoadMeshDump;
        if(!Dir) return;
        TArray<uint8> Out;
        const auto Put=[&](const void* Data,int64 Size){Out.Append(static_cast<const uint8*>(Data),Size);};
        const int32 Count[]={M.P.Num(),M.I.Num()};
        Put(Count,sizeof(Count));
        Put(M.P.GetData(),M.P.Num()*sizeof(FVector));
        Put(M.N.GetData(),M.N.Num()*sizeof(FVector));
        Put(M.C.GetData(),M.C.Num()*sizeof(FLinearColor));
        Put(M.I.GetData(),M.I.Num()*sizeof(int32));
        FFileHelper::SaveArrayToFile(Out,*FString::Printf(TEXT("%s/%02d_%s.bin"),**Dir,Family,Part));
    }

    // Boundary edges of the painted sheets, with a coarse spatial index.
    struct FSeams
    {
        TArray<int32> Part;          // connected sheet per vertex
        TArray<FIntPoint> Edge;      // open edges
        TArray<int32> Open;          // vertices on an open edge
        TArray<TArray<int32>> Near;  // mesh neighbours per vertex
        TBitArray<> IsOpen;
        TMap<FIntVector,TArray<int32>> Cell;
        static constexpr double Size=3.;
        static FIntVector Key(const FVector& P)
        {
            return {FMath::FloorToInt32(P.X/Size),FMath::FloorToInt32(P.Y/Size),FMath::FloorToInt32(P.Z/Size)};
        }
        template<class Use>
        FSeams(const FMesh& M,Use Take)
        {
            const int32 N=M.P.Num();
            Part.SetNumUninitialized(N); Near.SetNum(N);
            for(int32 I=0;I<N;++I) Part[I]=I;
            const auto Root=[&](int32 V){while(Part[V]!=V){Part[V]=Part[Part[V]];V=Part[V];}return V;};
            TMap<uint64,int32> Count;
            for(int32 T=0;T+2<M.I.Num();T+=3)
            {
                if(!Take(M.I[T])||!Take(M.I[T+1])||!Take(M.I[T+2])) continue;
                for(int32 K=0;K<3;++K)
                {
                    const int32 A=M.I[T+K],B=M.I[T+(K+1)%3];
                    ++Count.FindOrAdd(uint64(FMath::Min(A,B))<<32|uint32(FMath::Max(A,B)));
                    Near[A].AddUnique(B); Near[B].AddUnique(A);
                    const int32 Ra=Root(A),Rb=Root(B);
                    if(Ra!=Rb) Part[FMath::Max(Ra,Rb)]=FMath::Min(Ra,Rb);
                }
            }
            for(int32 I=0;I<N;++I) Part[I]=Root(I);
            TBitArray<> Seen(false,N);
            for(const auto& E:Count) if(E.Value==1)
            {
                const int32 A=int32(E.Key>>32),B=int32(E.Key&0xffffffffu),Id=Edge.Add({A,B});
                for(int32 V:{A,B}) if(!Seen[V]) {Seen[V]=true;Open.Add(V);}
                const int32 Steps=1+int32((M.P[B]-M.P[A]).Size()/(.5*Size));
                for(int32 K=0;K<=Steps;++K) Cell.FindOrAdd(Key(FMath::Lerp(M.P[A],M.P[B],K/double(Steps)))).AddUnique(Id);
            }
            Open.Sort(); IsOpen=Seen;
        }
        // Visit every open edge of another sheet within Range of vertex V.
        template<class Visit>
        void Around(const FMesh& M,int32 V,double Range,Visit Do) const
        {
            const FVector P=M.P[V];
            const FIntVector Lo=Key(P-FVector(Range)),Hi=Key(P+FVector(Range));
            TArray<int32,TInlineAllocator<32>> Done;
            for(int32 Xc=Lo.X;Xc<=Hi.X;++Xc) for(int32 Yc=Lo.Y;Yc<=Hi.Y;++Yc) for(int32 Zc=Lo.Z;Zc<=Hi.Z;++Zc)
                if(const auto* List=Cell.Find({Xc,Yc,Zc})) for(int32 Id:*List)
                {
                    const FIntPoint E=Edge[Id];
                    if(Part[E.X]==Part[V]||Done.Contains(Id)) continue;
                    Done.Add(Id);
                    const FVector A=M.P[E.X],D=M.P[E.Y]-A;
                    const double T=Sat(FVector::DotProduct(P-A,D)/FMath::Max(1.e-9,D.SizeSquared()));
                    const FVector Q=A+T*D;
                    const double Dist=(Q-P).Size();
                    if(Dist<=Range) Do(E,T,Q,Dist);
                }
        }
    };

    inline void Snap(FMesh& M)
    {
        const FSeams S(M,[](int32){return true;});
        for(int32 V:S.Open)
        {
            double Best=.30; FVector To=M.P[V];
            S.Around(M,V,.30,[&](FIntPoint E,double T,const FVector& Q,double Dist){
                if(Dist<Best&&S.Part[E.X]<S.Part[V]&&
                    FVector::DotProduct(FMath::Lerp(M.N[E.X],M.N[E.Y],T),M.N[V])>.5) {Best=Dist;To=Q;}
            });
            M.P[V]=To;
        }
    }

    // Give both sides of a joint the same vertices: insert the neighbour's
    // points into each open edge. Otherwise a finely sampled edge bows away
    // from the chords of a coarse one and daylight shows between them.
    inline void Zip(FMesh& M,double Reach)
    {
        const FSeams S(M,[](int32){return true;});
        TMap<uint64,TArray<TPair<double,int32>>> Insert;
        const auto Name=[](int32 A,int32 B){return uint64(FMath::Min(A,B))<<32|uint32(FMath::Max(A,B));};
        for(int32 V:S.Open)
            S.Around(M,V,Reach,[&](FIntPoint E,double T,const FVector&,double){
                const FVector D=M.P[E.Y]-M.P[E.X];
                const double L=D.Size();
                if(T*L<.05||(1.-T)*L<.05) return;
                if(FVector::DotProduct(FMath::Lerp(M.N[E.X],M.N[E.Y],T),M.N[V])<.5) return;
                // Only a joint that runs along this edge, not one crossing it.
                bool Along=false;
                for(int32 W:S.Near[V]) if(S.IsOpen[W]) Along|=FMath::Abs(FVector::DotProduct((M.P[W]-M.P[V]).GetSafeNormal(),D/L))>.8;
                if(Along) Insert.FindOrAdd(Name(E.X,E.Y)).Add({E.X<E.Y?T:1.-T,V});
            });
        TArray<int32> Out; Out.Reserve(M.I.Num()*5/4);
        for(int32 T=0;T+2<M.I.Num();T+=3)
        {
            TArray<int32,TInlineAllocator<24>> Loop; int32 Split=0,Last=0;
            for(int32 K=0;K<3;++K)
            {
                const int32 A=M.I[T+K],B=M.I[T+(K+1)%3];
                Loop.Add(A);
                auto* List=Insert.Find(Name(A,B));
                if(!List) continue;
                ++Split;Last=K;
                List->Sort([](const auto& L,const auto& R){return L.Key<R.Key;});
                double Prev=-1.;
                TArray<int32,TInlineAllocator<16>> Added;
                for(const auto& Item:*List)
                {
                    if(Item.Key-Prev<1.e-4) continue;
                    Prev=Item.Key;
                    const double F=A<B?Item.Key:1.-Item.Key;
                    const FVector N=FMath::Lerp(M.N[A],M.N[B],F).GetSafeNormal();
                    const FVector2D Uv=FMath::Lerp(M.UV[A],M.UV[B],F);
                    const FLinearColor Tint=M.C[A];
                    // Meet a neighbour that touches; pulling the edge across a
                    // wider step would saw-tooth it. Caulk bridges those.
                    const FVector On=FMath::Lerp(M.P[A],M.P[B],F);
                    const FVector At=(M.P[Item.Value]-On).SizeSquared()<.0064?M.P[Item.Value]:On;
                    Added.Add(M.P.Add(At));M.N.Add(N);M.UV.Add(Uv);M.C.Add(Tint);
                }
                if(A>B) Algo::Reverse(Added);
                Loop.Append(Added);
            }
            if(!Split) {Out.Append({M.I[T],M.I[T+1],M.I[T+2]});continue;}
            if(Split==1)
            {
                // Fan from the corner opposite the divided side.
                const int32 Apex=M.I[T+(Last+2)%3],Start=Loop.Find(Apex),Count=Loop.Num();
                for(int32 K=1;K+1<Count;++K) Out.Append({Apex,Loop[(Start+K)%Count],Loop[(Start+K+1)%Count]});
                continue;
            }
            const int32 A=M.I[T],B=M.I[T+1],C=M.I[T+2];
            const FVector Pm=(M.P[A]+M.P[B]+M.P[C])/3.,Nm=(M.N[A]+M.N[B]+M.N[C]).GetSafeNormal();
            const FVector2D Um=(M.UV[A]+M.UV[B]+M.UV[C])/3.; const FLinearColor Cm=M.C[A];
            const int32 Mid=M.P.Add(Pm);M.N.Add(Nm);M.UV.Add(Um);M.C.Add(Cm);
            for(int32 K=0;K<Loop.Num();++K) Out.Append({Mid,Loop[K],Loop[(K+1)%Loop.Num()]});
        }
        M.I=MoveTemp(Out);
    }

    // Neighbouring sheets do not always reach each other: slits of up to a
    // couple of centimetres show the dark interior as black darts. Bridge
    // them with a strip of the same paint. Openings are wider, or are holes
    // in one sheet, and stay open.
    // Lamp tips lie in such slits; anything within a centimetre of one stays.
    template<class... Lamps>
    inline void Caulk(FMesh& M,const Lamps&... Lamp)
    {
        TSet<FIntVector> Lit;
        const auto Bin=[](const FVector& P){return FIntVector(FMath::FloorToInt32(P.X),FMath::FloorToInt32(P.Y),FMath::FloorToInt32(P.Z));};
        const auto Mark=[&](const FMesh& L){
            for(int32 T=0;T+2<L.I.Num();T+=3)
            {
                const FVector &A=L.P[L.I[T]],&B=L.P[L.I[T+1]],&C=L.P[L.I[T+2]];
                const int32 Count=FMath::Clamp(int32(FMath::Max3((B-A).Size(),(C-A).Size(),(C-B).Size())/.7)+1,1,40);
                for(int32 I=0;I<=Count;++I) for(int32 J=0;J+I<=Count;++J) Lit.Add(Bin(A+(B-A)*(I/double(Count))+(C-A)*(J/double(Count))));
            }
        };
        (Mark(Lamp),...);
        const auto Near=[&](const FVector& P){
            const FIntVector K=Bin(P);
            for(int32 A=-1;A<=1;++A) for(int32 B=-1;B<=1;++B) for(int32 C=-1;C<=1;++C) if(Lit.Contains(K+FIntVector(A,B,C))) return true;
            return false;
        };
        const FSeams S(M,[](int32){return true;});
        struct FLand {bool Ok=false; FVector P,N; int32 Part=-1; double Dist=0.;};
        TMap<int32,FLand> Land;
        for(int32 V:S.Open)
        {
            FLand Best; Best.Dist=1.8;
            S.Around(M,V,1.8,[&](FIntPoint E,double T,const FVector& Q,double Dist){
                const FVector N=FMath::Lerp(M.N[E.X],M.N[E.Y],T).GetSafeNormal();
                if(Dist>=Best.Dist||FVector::DotProduct(N,M.N[V])<.7) return;
                Best={true,Q,N,S.Part[E.X],Dist};
            });
            Land.Add(V,Best);
        }
        int32 Strips=0;
        for(const FIntPoint& E:S.Edge)
        {
            const FLand &A=Land[E.X],&B=Land[E.Y];
            if(!A.Ok||!B.Ok||A.Part!=B.Part||FMath::Max(A.Dist,B.Dist)<.05) continue;
            const double L=(M.P[E.Y]-M.P[E.X]).Size();
            if((A.P-B.P).Size()>2.*L+.6) continue;
            if(Near(M.P[E.X])||Near(M.P[E.Y])||Near((A.P+B.P)*.5)) continue;
            const FVector Out=(M.N[E.X]+M.N[E.Y]+A.N+B.N).GetSafeNormal();
            const int32 F=M.P.Num();
            for(const FLand* Q:{&A,&B})
            {
                const int32 From=Q==&A?E.X:E.Y;
                M.P.Add(Q->P);M.N.Add(Q->N);M.UV.Add(FVector2D(M.UV[From]));M.C.Add(FLinearColor(M.C[From]));
            }
            const auto Face=[&](int32 I,int32 J,int32 K){
                const FVector Geo=-FVector::CrossProduct(M.P[J]-M.P[I],M.P[K]-M.P[I]);
                if(Geo.SizeSquared()<1.e-8) return;
                if(FVector::DotProduct(Geo,Out)<0.) Swap(J,K);
                M.I.Append({I,J,K});
            };
            Face(E.X,E.Y,F);Face(E.Y,F+1,F);++Strips;
        }
        UE_LOG(LogTemp,Display,TEXT("BodyFinish caulk: %d strips"),Strips);
    }

    // The shell is pressed as separate sheets with their own sampling. Close
    // hairline steps between them and give both sides of a flush joint one
    // normal, eased back into each sheet; a real fold (over 38 degrees) stays.
    template<class... Lamps>
    inline void Blend(FMesh& M,const Lamps&... Lamp)
    {
        Snap(M);
        Zip(M,.32);
        Caulk(M,Lamp...);
        const FSeams S(M,[](int32){return true;});
        const TArray<FVector> Before=M.N;
        TBitArray<> Joint(false,M.P.Num());
        for(int32 Pass=0;Pass<3;++Pass)
        {
            const TArray<FVector> Old=M.N;
            for(int32 V:S.Open)
            {
                FVector Sum=Old[V];
                S.Around(M,V,.06,[&](FIntPoint E,double T,const FVector&,double){
                    const FVector N=FMath::Lerp(Old[E.X],Old[E.Y],T).GetSafeNormal();
                    if(FVector::DotProduct(N,Before[V])>.788) {Sum+=N;Joint[V]=true;}
                });
                M.N[V]=Sum.GetSafeNormal();
            }
        }
        TArray<FVector> Shift; Shift.SetNumZeroed(M.P.Num());
        for(int32 V:S.Open) if(Joint[V]) Shift[V]=M.N[V]-Before[V];
        for(int32 Pass=0;Pass<8;++Pass)
        {
            const TArray<FVector> Old=Shift;
            for(int32 V=0;V<M.P.Num();++V)
            {
                if(Joint[V]||S.Near[V].IsEmpty()) continue;
                FVector Sum=FVector::ZeroVector;
                for(int32 W:S.Near[V]) Sum+=Old[W];
                Shift[V]=.92*Sum/double(S.Near[V].Num());
            }
        }
        for(int32 V=0;V<M.P.Num();++V) M.N[V]=(Before[V]+Shift[V]).GetSafeNormal();
    }

    // Shut lines are short flat strips. Where the painted triangles are
    // coarser than the curve they were laid on, parts sink below the paint and
    // the line breaks into dots. Seat every corner on the finished sheet.
    inline void SeatLines(FMesh& Trim,const FMesh& Paint)
    {
        constexpr double Size=4.;
        const auto Key=[](const FVector& P){return FIntVector(FMath::FloorToInt32(P.X/Size),FMath::FloorToInt32(P.Y/Size),FMath::FloorToInt32(P.Z/Size));};
        TMap<FIntVector,TArray<int32>> Cell;
        for(int32 T=0;T+2<Paint.I.Num();T+=3)
        {
            FBox Box(ForceInit);
            for(int32 K=0;K<3;++K) Box+=Paint.P[Paint.I[T+K]];
            const FIntVector A=Key(Box.Min-FVector(.5)),B=Key(Box.Max+FVector(.5));
            for(int32 Xc=A.X;Xc<=B.X;++Xc) for(int32 Yc=A.Y;Yc<=B.Y;++Yc) for(int32 Zc=A.Z;Zc<=B.Z;++Zc)
                Cell.FindOrAdd({Xc,Yc,Zc}).Add(T);
        }
        // FMesh::Line emits exactly six indices over four fresh vertices.
        for(int32 I=0;I+5<Trim.I.Num();)
        {
            int32 Lo=MAX_int32,Hi=0;
            for(int32 K=0;K<6;++K) {Lo=FMath::Min(Lo,Trim.I[I+K]);Hi=FMath::Max(Hi,Trim.I[I+K]);}
            const FLinearColor& C=Trim.C[Lo];
            const bool Quad=Hi==Lo+3&&Trim.N[Lo].Equals(Trim.N[Hi],1.e-9)&&Trim.N[Lo].Equals(Trim.N[Lo+1],1.e-9)&&FMath::Max3(C.R,C.G,C.B)<.03f;
            if(!Quad) {I+=3;continue;}
            // Height of the paint over each corner, measured along the strip's
            // own normal so that a neighbouring panel cannot pull it sideways.
            const FVector N=Trim.N[Lo];
            double Lift[4],Most=-1.e9,Least=1.e9,Sum=0.; int32 Hits=0;
            for(int32 K=0;K<4;++K)
            {
                const FVector P=Trim.P[Lo+K];
                Lift[K]=-1.e9;
                if(const auto* List=Cell.Find(Key(P))) for(int32 T:*List)
                {
                    const FVector& A=Paint.P[Paint.I[T]]; const FVector& B=Paint.P[Paint.I[T+1]]; const FVector& D=Paint.P[Paint.I[T+2]];
                    const FVector Face=FVector::CrossProduct(B-A,D-A);
                    const double Along=FVector::DotProduct(Face,N);
                    if(FMath::Abs(Along)<.3*Face.Size()||Face.SizeSquared()<1.e-12) continue;
                    const double H=FVector::DotProduct(A-P,Face)/Along;
                    if(H<-.5||H>1.1) continue;
                    const FVector Q=P+H*N;
                    if((FMath::ClosestPointOnTriangleToPoint(Q,A,B,D)-Q).SizeSquared()>1.e-6) continue;
                    Lift[K]=FMath::Max(Lift[K],H+.12);
                }
                if(Lift[K]<-1.e8) continue;
                ++Hits;Sum+=Lift[K];Most=FMath::Max(Most,Lift[K]);Least=FMath::Min(Least,Lift[K]);
            }
            // A line already proud of the paint stays as it was drawn.
            if(Hits>=2&&Most>.07&&Most-Least<.9)
                for(int32 K=0;K<4;++K) Trim.P[Lo+K]+=N*FMath::Max(0.,Lift[K]<-1.e8?Sum/Hits:Lift[K]);
            I+=6;
        }
    }

    // A lamp element mirrored without reversing its columns faces into the
    // car and is culled. Turn each open rear element towards the viewer.
    template<class Use>
    inline void FaceRear(FMesh& M,Use Take)
    {
        TArray<int32> Part; Part.SetNumUninitialized(M.P.Num());
        for(int32 I=0;I<Part.Num();++I) Part[I]=I;
        const auto Root=[&](int32 V){while(Part[V]!=V){Part[V]=Part[Part[V]];V=Part[V];}return V;};
        for(int32 T=0;T+2<M.I.Num();T+=3) for(int32 K=1;K<3;++K)
        {
            const int32 A=Root(M.I[T]),B=Root(M.I[T+K]);
            Part[FMath::Max(A,B)]=FMath::Min(A,B);
        }
        TMap<int32,FVector2D> Area; // rear, front
        for(int32 T=0;T+2<M.I.Num();T+=3)
        {
            const int32 A=M.I[T],B=M.I[T+1],C=M.I[T+2];
            if(!Take(A)) continue;
            const FVector N=FVector::CrossProduct(M.P[B]-M.P[A],M.P[C]-M.P[A]);
            auto& Sum=Area.FindOrAdd(Root(A),FVector2D::ZeroVector);
            (N.X>0.?Sum.X:Sum.Y)+=FMath::Abs(N.X);
        }
        const auto Wrong=[&](int32 V){const auto* A=Area.Find(Root(V));return A&&A->Y>1.6*A->X;};
        for(int32 T=0;T+2<M.I.Num();T+=3) if(Wrong(M.I[T])) Swap(M.I[T+1],M.I[T+2]);
        for(int32 V=0;V<M.P.Num();++V) if(Wrong(V)) M.N[V]=-M.N[V];
    }

    // Roll the hard folds of an assembled nose or tail to a real sheet-metal
    // radius. Lamps, grilles and trim follow the paint they are fitted to.
    template<class Zone,class... Parts>
    inline void Roll(FMesh& M,int32 End,Zone Weight,int32 Passes,Parts&... Others)
    {
        const auto IsPaint=[&](int32 V){return V<End&&FMath::Abs(M.C[V].A-74.f/255.f)<.001f;};
        const FSeams S(M,IsPaint);
        // Weld coincident joints so that a fold between two sheets is one row.
        TArray<int32> Weld; Weld.SetNumUninitialized(M.P.Num());
        for(int32 I=0;I<Weld.Num();++I) Weld[I]=I;
        const auto Root=[&](int32 V){while(Weld[V]!=V){Weld[V]=Weld[Weld[V]];V=Weld[V];}return V;};
        struct FTee {int32 V,A,B; double T;};
        TArray<FTee> Tees;
        for(int32 V:S.Open)
        {
            FTee Tee{V,-1,-1,0.}; double Best=.12; bool Same=false;
            S.Around(M,V,.12,[&](FIntPoint E,double T,const FVector&,double Dist){
                for(int32 W:{E.X,E.Y}) if((M.P[W]-M.P[V]).SizeSquared()<.0016)
                {
                    const int32 A=Root(V),B=Root(W); Weld[FMath::Max(A,B)]=FMath::Min(A,B); Same=true;
                }
                if(Dist<Best) {Best=Dist;Tee={V,E.X,E.Y,T};}
            });
            if(!Same&&Tee.A>=0) Tees.Add(Tee);
        }
        TArray<int32> Active; TArray<double> W; W.SetNumZeroed(M.P.Num());
        TMap<int32,TArray<int32>> Ring;
        const auto Link=[&](int32 A,int32 B){const int32 Ra=Root(A),Rb=Root(B);if(Ra!=Rb) Ring.FindOrAdd(Ra).AddUnique(Rb);};
        for(int32 V=0;V<M.P.Num();++V) if(!S.Near[V].IsEmpty())
        {
            const double K=Weight(M.P[V]);
            if(K<=0.) continue;
            W[Root(V)]=FMath::Max(W[Root(V)],K);
            for(int32 N:S.Near[V]) Link(V,N);
        }
        for(const FTee& T:Tees) if(W[Root(T.V)]>0.) {Link(T.V,T.A);Link(T.V,T.B);Link(T.A,T.V);Link(T.B,T.V);}
        Ring.GetKeys(Active); Active.Sort();
        const TArray<FVector> Start=M.P;
        // One facing per welded point, area weighted over all its sheets.
        const auto Facing=[&](TArray<FVector>& Out){
            Out.Init(FVector::ZeroVector,M.P.Num());
            for(int32 T=0;T+2<M.I.Num();T+=3)
            {
                const int32 A=M.I[T],B=M.I[T+1],C=M.I[T+2];
                if(!IsPaint(A)||!IsPaint(B)||!IsPaint(C)) continue;
                const FVector N=-FVector::CrossProduct(M.P[B]-M.P[A],M.P[C]-M.P[A]);
                for(int32 V:{A,B,C}) Out[Root(V)]+=N;
            }
            for(auto& N:Out) N=N.GetSafeNormal();
        };
        TArray<FVector> N; Facing(N);
        TArray<FVector> Next=M.P;
        for(int32 Pass=0;Pass<Passes;++Pass)
        {
            for(int32 V:Active)
            {
                FVector Sum=FVector::ZeroVector; double Total=0.;
                for(int32 R:Ring[V]) {const double K=1./FMath::Max(.25,(M.P[R]-M.P[V]).Size());Sum+=K*M.P[R];Total+=K;}
                const FVector D=Sum/Total-M.P[V];
                Next[V]=M.P[V]+N[V]*(.5*W[V]*FVector::DotProduct(D,N[V]));
            }
            for(int32 V:Active) M.P[V]=Next[V];
            if(Pass%10==9) Facing(N);
        }
        for(int32 V=0;V<M.P.Num();++V) if(IsPaint(V)&&Root(V)!=V) M.P[V]=Start[V]+(M.P[Root(V)]-Start[Root(V)]);
        for(const FTee& T:Tees) if(W[Root(T.V)]>0.) M.P[T.V]=FMath::Lerp(M.P[T.A],M.P[T.B],T.T);
        Facing(N);
        for(const FTee& T:Tees) if(W[Root(T.V)]>0.) N[Root(T.V)]=FMath::Lerp(N[Root(T.A)],N[Root(T.B)],T.T).GetSafeNormal();
        TMap<FIntVector,TArray<int32>> Cell; constexpr double Size=6.;
        const auto Key=[](const FVector& P){return FIntVector(FMath::FloorToInt32(P.X/Size),FMath::FloorToInt32(P.Y/Size),FMath::FloorToInt32(P.Z/Size));};
        double Largest=0.;
        for(int32 V=0;V<M.P.Num();++V) if(IsPaint(V)&&!S.Near[V].IsEmpty()&&Weight(Start[V])>0.)
        {
            const double Moved=(M.P[V]-Start[V]).Size(); Largest=FMath::Max(Largest,Moved);
            M.N[V]=FMath::Lerp(M.N[V],N[Root(V)],Sat(Moved/.08)).GetSafeNormal();
            Cell.FindOrAdd(Key(Start[V])).Add(V);
        }
        const auto Follow=[&](FMesh& Part,int32 Count,bool Own){
            for(int32 I=0;I<Count;++I)
            {
                if(Own&&IsPaint(I)&&!S.Near[I].IsEmpty()) continue;
                const FVector P=Part.P[I];
                if(Weight(P)<=0.) continue;
                const FIntVector C=Key(P); FVector Sum=FVector::ZeroVector; double Total=0.;
                for(int32 Xc=-1;Xc<=1;++Xc) for(int32 Yc=-1;Yc<=1;++Yc) for(int32 Zc=-1;Zc<=1;++Zc)
                    if(const auto* List=Cell.Find(C+FIntVector(Xc,Yc,Zc))) for(int32 V:*List)
                    {
                        const double D=(Start[V]-P).SizeSquared();
                        if(D<36.) {const double K=Sq(1.-D/36.)/(D+.01);Sum+=K*(M.P[V]-Start[V]);Total+=K;}
                    }
                if(Total>0.) Part.P[I]+=Sum/Total;
            }
        };
        Follow(M,End,true);
        (Follow(Others,Others.P.Num(),false),...);
        UE_LOG(LogTemp,Display,TEXT("BodyFinish roll: %d points, largest move %.2f cm"),Active.Num(),Largest);
    }
}
