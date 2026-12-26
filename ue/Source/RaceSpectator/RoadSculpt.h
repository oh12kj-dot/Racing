#pragma once

// Included inside RoadArt after RoadGlassSeat.h/RoadBodyFinish.h. Road bodies
// modelled offline against calibrated photographs (tools/road_sculpt) and baked
// as one quantised half car. This file only unpacks, mirrors and colours them.
struct FSculptBadge { FVector P,U,V,N; double W,H; double Rise[63]; };
struct FSculptBody
{
    const uint64* Packed; int32 PackedBytes,RawBytes;
    const FSculptBadge* Badges; int32 BadgeCount;
    const double (*Lamps)[4]; int32 LampCount;
    int32 MirrorStyle; FVector Mirror; FVector Plate;
};
namespace Emblems
{
    // Photographed bodies carry the emblem seats that were cast on their own skin.
    inline void Seated(FMesh& Trim,const FSculptBody& Form,int Family)
    {
        for(int32 K=0;K<Form.BadgeCount;++K)
        {
            const FSculptBadge& B=Form.Badges[K];
            FSeat Seat;Seat.W=B.W;Seat.Ht=B.H;Seat.Follow=true;
            for(int I=0;I<FSeat::NU;++I) for(int J=0;J<FSeat::NV;++J) Seat.H[I][J]=B.Rise[I*FSeat::NV+J];
            if(Family<RoadSportRoster::Ferrari)
            {
                Draw(Trim,*Brand[Family],B.P+B.N*.12,B.U,B.V,B.N,B.W,Seat);
                continue;
            }
            // In the order in which each body's badges were cast.
            static const EmblemData::FDef* const Marks[][3]={
                {&EmblemData::FerrariNose,&EmblemData::FerrariHorse,&EmblemData::FerrariShield},
                {&EmblemData::McLarenNose,&EmblemData::McLarenWord,&EmblemData::McLarenWord},
                {&EmblemData::LamboShield,&EmblemData::LamboScript,&EmblemData::LamboScript},
                {&EmblemData::ChargerRT,&EmblemData::ChargerScript,&EmblemData::ChargerTail}};
            const auto& Mark=*Marks[Family-RoadSportRoster::Ferrari][FMath::Min(K,2)];
            Draw(Trim,Mark,B.P+B.N*.12,B.U,B.V,B.N,B.W,Seat);
            if(FMath::Abs(B.P.Y)<20.) continue;
            // A side badge is stored once; the other side gets it unmirrored.
            FSeat Other=Seat;
            for(int I=0;I<FSeat::NU;++I) for(int J=0;J<FSeat::NV;++J) Other.H[I][J]=Seat.H[FSeat::NU-1-I][J];
            const FVector Flip(1.,-1.,1.);
            Draw(Trim,Mark,(B.P+B.N*.12)*Flip,-B.U*Flip,B.V*Flip,B.N*Flip,B.W,Other);
        }
    }
}
#include "RoadSculptZr1.inl"
#include "RoadSculptCamaro.inl"
#include "RoadSculptGr86.inl"
#include "RoadSculptCivic.inl"
#include "RoadSculptDb11.inl"
#include "RoadSculptMc20.inl"
#include "RoadSculptCayman.inl"
#include "RoadSculptSupra.inl"
#include "RoadSculptZ.inl"
#include "RoadSculptMustang.inl"
#include "RoadSculptM2.inl"
#include "RoadSculptR8.inl"
#include "RoadSculptGtr.inl"
#include "RoadSculptF296.inl"
#include "RoadSculptLt765.inl"
#include "RoadSculptRevuelto.inl"
#include "RoadSculptCharger70.inl"

struct FSculptedShell
{
    // Highest and widest skin on a 2 cm raster, for keeping cabin trim inside.
    static constexpr int NX=260,NY=60,NZ=70; static constexpr double Cell=2.;
    inline static const FColor Amber{214,112,26,70};
    TArray<float> Top,Side;

    static int32 At(int I,int J,int N) {return FMath::Clamp(I,0,NX-1)*N+FMath::Clamp(J,0,N-1);}
    template<class F> static void Raster(const FVector2D (&P)[3],F Put)
    {
        const double D=(P[1].X-P[0].X)*(P[2].Y-P[0].Y)-(P[2].X-P[0].X)*(P[1].Y-P[0].Y);
        if(FMath::Abs(D)<1.e-6) return;
        const int I0=FMath::FloorToInt(FMath::Min3(P[0].X,P[1].X,P[2].X)),I1=FMath::CeilToInt(FMath::Max3(P[0].X,P[1].X,P[2].X));
        const int J0=FMath::FloorToInt(FMath::Min3(P[0].Y,P[1].Y,P[2].Y)),J1=FMath::CeilToInt(FMath::Max3(P[0].Y,P[1].Y,P[2].Y));
        for(int I=I0;I<=I1;++I) for(int J=J0;J<=J1;++J)
        {
            const double B=((I-P[0].X)*(P[2].Y-P[0].Y)-(P[2].X-P[0].X)*(J-P[0].Y))/D;
            const double C=((P[1].X-P[0].X)*(J-P[0].Y)-(I-P[0].X)*(P[1].Y-P[0].Y))/D;
            if(B>=-.02&&C>=-.02&&B+C<=1.02) Put(I,J,1.-B-C,B,C);
        }
    }
    void Cover(const FVector& A,const FVector& B,const FVector& C)
    {
        const FVector V[3]={A,B,C};
        FVector2D P[3];
        for(int K=0;K<3;++K) P[K]={V[K].X/Cell+NX/2,V[K].Y/Cell};
        Raster(P,[&](int I,int J,double S,double T,double U){
            if(I<0||I>=NX||J<0||J>=NY) return;
            float& H=Top[At(I,J,NY)];H=FMath::Max(H,float(S*A.Z+T*B.Z+U*C.Z));
        });
        for(int K=0;K<3;++K) P[K]={V[K].X/Cell+NX/2,V[K].Z/Cell};
        Raster(P,[&](int I,int J,double S,double T,double U){
            if(I<0||I>=NX||J<0||J>=NZ) return;
            float& W=Side[At(I,J,NZ)];W=FMath::Max(W,float(S*A.Y+T*B.Y+U*C.Y));
        });
    }
    // Raster read between its cells (a nearest-cell read left the trim in steps); empty cells do not count.
    static double Between(const TArray<float>& Grid,double I,double J,int N)
    {
        const int I0=FMath::FloorToInt(I),J0=FMath::FloorToInt(J);double Sum=0.,All=0.;
        for(int A=0;A<2;++A) for(int B=0;B<2;++B)
        {
            const double Share=(A?I-I0:1.-I+I0)*(B?J-J0:1.-J+J0),V=Grid[At(I0+A,J0+B,N)];
            if(V>1.) {Sum+=Share*V;All+=Share;}
        }
        return All>1.e-6?Sum/All:0.;
    }
    // Pull trim that was fitted to the previous body back under the new skin,
    // and lift anything that would hang below the floor pan.
    void Tuck(FMesh& M,int32 First,double Pan=0.,double Clear=2.2) const
    {
        for(int32 K=First;K<M.P.Num();++K)
        {
            FVector& P=M.P[K];
            P.Z=FMath::Max(P.Z,Pan);
            const double I=P.X/Cell+NX/2;
            if(I<0.||I>=NX) continue;
            const double W=Between(Side,I,P.Z/Cell,NZ);
            if(W>1.&&FMath::Abs(P.Y)>W-Clear) P.Y=FMath::Sign(P.Y)*(W-Clear);
            const double H=Between(Top,I,FMath::Abs(P.Y)/Cell,NY);
            if(H>1.&&P.Z>H-Clear) P.Z=H-Clear;
        }
    }

    // The sculpted bodies carry their parked wipers in the one-off parts. In a wet race the
    // working ones are drawn instead: drop every loose part that lies across the windscreen.
    static void LiftWipers(const FMesh& Glass,const TArray<double> (&P)[3],TArray<int32>& I)
    {
        FBox All(Glass.P);
        TSet<int32> Pane;
        for(int32 K=0;K+2<Glass.I.Num();K+=3)
        {
            const FVector V[3]={Glass.P[Glass.I[K]],Glass.P[Glass.I[K+1]],Glass.P[Glass.I[K+2]]};
            const FVector N=FVector::CrossProduct(V[1]-V[0],V[2]-V[0]).GetSafeNormal();
            if(FMath::Abs(N.X)<.24||FMath::Abs(N.Y)>.75||FMath::Max3(V[0].X,V[1].X,V[2].X)<All.GetCenter().X+8.) continue;
            FVector2D Q[3];
            for(int A=0;A<3;++A) Q[A]={V[A].X/Cell+NX/2,V[A].Y/Cell+NY};
            // Parked blades rest at the foot of the screen, partly on the cowl: 12 cm further forward.
            Raster(Q,[&](int A,int B,double,double,double){for(int F=0;F<=6;++F) Pane.Add((A+F)*1024+B);});
        }
        TArray<int32> Root;Root.SetNumUninitialized(P[0].Num());
        for(int32 K=0;K<Root.Num();++K) Root[K]=K;
        const auto Find=[&](int32 K){while(Root[K]!=K) K=Root[K]=Root[Root[K]];return K;};
        for(int32 K=0;K+2<I.Num();K+=3) {Root[Find(I[K+1])]=Find(I[K]);Root[Find(I[K+2])]=Find(I[K]);}
        TMap<int32,FIntPoint> Over;TMap<int32,FBox> Size;
        for(int32 K=0;K<Root.Num();++K)
        {
            const int32 R=Find(K);
            FIntPoint& C=Over.FindOrAdd(R,FIntPoint(0,0));++C.Y;
            C.X+=Pane.Contains(FMath::RoundToInt(P[0][K]/Cell+NX/2)*1024+FMath::RoundToInt(P[1][K]/Cell+NY));
            Size.FindOrAdd(R,FBox(ForceInit))+=FVector(P[0][K],P[1][K],P[2][K]);
        }
        TArray<int32> Kept;Kept.Reserve(I.Num());
        for(int32 K=0;K+2<I.Num();K+=3)
        {
            const int32 R=Find(I[K]);const FIntPoint C=Over[R];
            if(C.X*5>=C.Y&&Size[R].GetSize().Size()>5.&&Size[R].GetSize().Size()<115.) continue;
            Kept.Append({I[K],I[K+1],I[K+2]});
        }
        UE_LOG(LogTemp,Display,TEXT("SIMAPP course_vfx parked_wipers removed=%d of %d"),(I.Num()-Kept.Num())/3,I.Num()/3);
        I=MoveTemp(Kept);
    }

    bool Unpack(const FSculptBody& S,FColor Paint,FMesh& M,FMesh& Glass,FMesh& Stop,FOpticalHardware& Optics,FColor Accent=Amber)
    {
        TArray<uint8> Raw;Raw.SetNumUninitialized(S.RawBytes);
        if(!FCompression::UncompressMemory(NAME_Zlib,Raw.GetData(),S.RawBytes,S.Packed,S.PackedBytes)) return false;
        Top.Init(0.f,NX*NY);Side.Init(0.f,NX*NZ);
        const uint8* At0=Raw.GetData();
        const auto Shorts=[&](TArray<double>& Out,int32 N,double Unit){
            Out.SetNumUninitialized(N);int16 Sum=0;
            for(int32 K=0;K<N;++K)
            {
                const uint16 Zig=uint16(At0[K]|(At0[N+K]<<8));
                Sum=int16(uint16(Sum)+uint16((Zig>>1)^uint16(-int32(Zig&1))));
                Out[K]=Sum*Unit;
            }
            At0+=2*N;
        };
        // Same order as ORDER in tools/road_sculpt/export.py. Vertex alpha is
        // the finish: 74 body paint, 215 weave, 240 cloth, 19 self-lit.
        struct FFinish { FMesh* To; FColor C; };
        const FFinish Finish[]={{&M,Paint},{&M,Black},{&M,FColor(15,17,20,96)},{&M,Carbon},{&M,FColor(25,26,29,226)},
            {&M,FColor(32,35,39,150)},{&M,Inlet},{&M,FColor(7,8,10,235)},{&M,FColor(24,27,31,104)},{&M,Steel},
            {&M,FColor(226,234,243,19)},{&M,FColor(150,14,20,60)},{&M,Accent},{&M,Hide},{&M,FColor(178,22,30,105)},
            {&Glass,Ice},{&Optics.Polycarbonate,Ice},{&Optics.Garnet,FColor(105,43,51,64)},{&Stop,Hot},
            {&M,FColor(74,150,214,90)},{&M,FColor(18,40,112,90)},{&M,FColor(118,121,126,96)}};
        TArray<double> P[3],N[2];TArray<int32> I;
        for(int32 Pass=0;Pass<2;++Pass) for(int32 F=0;F<UE_ARRAY_COUNT(Finish);++F)
        {
            int32 Count[2];FMemory::Memcpy(Count,At0,8);At0+=8;
            const int32 NV=Count[0],NI=3*Count[1];
            if(!NV) continue;
            for(auto& A:P) Shorts(A,NV,.01);
            for(auto& A:N) Shorts(A,NV,1./8191.);
            I.SetNumUninitialized(NI);
            int32 Sum=0;
            for(int32 K=0;K<NI;++K)
            {
                const uint32 Zig=At0[K]|(At0[NI+K]<<8)|(At0[2*NI+K]<<16)|(uint32(At0[3*NI+K])<<24);
                Sum+=int32(Zig>>1)^-int32(Zig&1);I[K]=Sum;
            }
            At0+=4*NI;
            if(Pass&&(F==1||F==9)&&BodyBuck::bWorkingWipers) LiftWipers(Glass,P,I);
            FMesh& Out=*Finish[F].To;
            for(double Hand:{1.,-1.})
            {
                if(Pass&&Hand<0.) break; // lettering is stored once, already placed
                const int32 Base=Out.P.Num();
                for(int32 K=0;K<NV;++K)
                {
                    FVector Nm(N[0][K],N[1][K],1.-FMath::Abs(N[0][K])-FMath::Abs(N[1][K]));
                    if(Nm.Z<0.)
                    {
                        const double A=Nm.X,B=Nm.Y;
                        Nm.X=(1.-FMath::Abs(B))*(A<0.?-1.:1.);Nm.Y=(1.-FMath::Abs(A))*(B<0.?-1.:1.);
                    }
                    Nm.Y*=Hand;
                    Out.Vertex({P[0][K],Hand*P[1][K],P[2][K]},Nm.GetSafeNormal(),Finish[F].C);
                }
                for(int32 K=0;K<I.Num();K+=3)
                    if(Hand>0.) Out.I.Append({Base+I[K],Base+I[K+2],Base+I[K+1]});
                    else Out.I.Append({Base+I[K],Base+I[K+1],Base+I[K+2]});
                // The outer skin is paint, glass and the black roof or bonnet.
                if(!Pass&&Hand>0.&&(F==0||F==2||F==4||F==15)) for(int32 K=0;K<NI;K+=3)
                    Cover(Out.P[Base+I[K]],Out.P[Base+I[K+1]],Out.P[Base+I[K+2]]);
            }
        }
        for(int32 K=0;K<S.LampCount;++K) for(double Hand:{1.,-1.})
            Optics.Projector(M,{S.Lamps[K][0]-1.,Hand*S.Lamps[K][1],S.Lamps[K][2]-1.6},FVector(.93,.12*Hand,.12),S.Lamps[K][3]);
        if(S.MirrorStyle>=0) for(double Hand:{1.,-1.}) MirrorAssembly(M,S.MirrorStyle,{S.Mirror.X,Hand*S.Mirror.Y,S.Mirror.Z},Hand,Paint);
        return At0==Raw.GetData()+Raw.Num();
    }
};
