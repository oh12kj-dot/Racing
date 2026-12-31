#pragma once
#include "OfficialDriverRuntime.h"
// Development-only exact raw-face lineage for FormulaTeam procedural geometry.
// No modification to P/N/UV/C/I; optional export only, no persistent global state.
#include "CoreMinimal.h"
#include "SpectatorBodyMesh.h"
namespace FormulaTeamOrigin
{
struct FCapture;
using FMesh=SpectatorBody::FMesh;
enum EKind:uint16
{
    Protected=1,NoseHull=10,NoseRearCap=11,NoseFrontCap=12,Column=13,
    RailL=20,RailR=21,PodL=30,PodR=31,LipL=32,LipR=33,ThroatL=34,ThroatR=35,ThroatHullL=36,ThroatHullR=37,
    Cover=40,Fin=41,Airbox=42,Halo=43,Mirrors=44,Floor=45,Keel=46,Tail=47,
    FinishBase=60, // EPart ordinal follows, protected from adult changes
    SeatCushion=100,SeatBack=101,UpperPad=102,Harness=103,Wheel=104
};
struct FRawFace { uint16 Kind=0; FVector P[3]; };
struct FCapture
{
    const FMesh* Owner=nullptr;
    TArray<FRawFace> Raw;
    TArray<uint32> Face; // final triangle -> pre-paint raw face ordinal
    bool bValid=true;
};
inline thread_local FCapture* Active=nullptr;
struct FScope
{
    FCapture* Prev;
    FScope(FCapture* C,const FMesh& M):Prev(Active){Active=C;if(C){*C=FCapture{};C->Owner=&M;}}
    ~FScope(){Active=Prev;}
};
inline FCapture* For(const FMesh& M){return Active&&Active->Owner==&M&&Active->bValid?Active:nullptr;}
inline void AddRange(const FMesh& M,uint16 Kind,double RearX=0.,double FrontX=0.)
{
    auto* C=For(M);if(!C)return;
    if(M.I.Num()%3||C->Face.Num()*3>M.I.Num()){C->bValid=false;return;}
    for(int32 K=C->Face.Num()*3;K<M.I.Num();K+=3)
    {
        FRawFace F;F.Kind=Kind;
        bool Rear=true,Front=true;
        for(int J=0;J<3;++J){F.P[J]=M.P[M.I[K+J]];Rear&=FMath::Abs(F.P[J].X-RearX)<1.e-6;Front&=FMath::Abs(F.P[J].X-FrontX)<1.e-6;}
        if(Kind==NoseHull)F.Kind=Rear?NoseRearCap:Front?NoseFrontCap:NoseHull;
        C->Face.Add(uint32(C->Raw.Add(F)));
    }
}
inline bool ReadFace(const FMesh& M,int32 I,uint32& Id)
{
    auto* C=For(M);if(!C)return false;
    if(!C->Face.IsValidIndex(I)||C->Face.Num()*3!=M.I.Num()){C->bValid=false;return false;}
    Id=C->Face[I];return true;
}
inline void Commit(const FMesh& M,TArray<uint32>&& Out,int32 Indexes)
{
    auto* C=For(M);if(!C)return;
    if(Out.Num()*3!=Indexes){C->bValid=false;return;}
    C->Face=MoveTemp(Out);
}

}
