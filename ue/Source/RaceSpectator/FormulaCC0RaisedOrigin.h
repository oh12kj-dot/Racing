#pragma once
#include "OfficialDriverRuntime.h"
#include "CoreMinimal.h"
#include "SpectatorBodyMesh.h"

// Native typed source origin for the raise-operator Development candidate.
// This captures only source data. It never edits or installs a mesh.
namespace FormulaCC0RaisedOrigin
{
    enum class ERole:uint8
    {
        NoseHull,Cowl,LowerPod,UpperPod,IntakeLip,IntakeInner,
        Rail,Liner,LegacyCushion,LegacyBack,LegacyShoulder,LegacyHarness,Column,
        HaloRearRod,HaloRing,HaloPillar,HaloAccent,RollLight,
        RearTub,EngineCover,DorsalTrim,AirboxLip,AirboxSkin,AirboxMouth,
        AirboxBrace,RollSupport,RollAccent
    };
    enum class EKind:uint8 { Loft,Rod,Skin,Mouth,Patch,Oval,Group };
    struct FRange
    {
        ERole Role;
        EKind Kind;
        int32 Side,FirstIndex,IndexCount,FirstVertex,VertexCount;
        uint64 PositionFNV=0,AttributeFNV=0;
        // Source-native parameter tuple; Loft: power,sides then section
        // rows (X,width,base,top,centre). Other types explicit source values.
        TArray<double> Parameters;
    };
    inline void Mix(uint64& H,const void* Data,SIZE_T Count)
    {
        const auto* B=static_cast<const uint8*>(Data);
        for(SIZE_T I=0;I<Count;++I){H^=B[I];H*=0x100000001b3ull;}
    }
    inline bool Hash(const SpectatorBody::FMesh& M,int32 First,int32 Count,uint64& Position,uint64& Attribute)
    {
        Position=Attribute=0xcbf29ce484222325ull;
        if(First<0||Count<=0||First%3||Count%3||First+Count>M.I.Num())return false;
        for(int32 J=First;J<First+Count;++J)
        {
            const int32 I=M.I[J];
            if(!M.P.IsValidIndex(I)||!M.N.IsValidIndex(I)||!M.C.IsValidIndex(I)||!M.UV.IsValidIndex(I))return false;
            const auto P=M.P[I],N=M.N[I];const auto UV=M.UV[I];const auto C=M.C[I];
            if(P.ContainsNaN()||N.ContainsNaN()||!FMath::IsFinite(UV.X)||!FMath::IsFinite(UV.Y)||!FMath::IsFinite(C.R)||!FMath::IsFinite(C.G)||!FMath::IsFinite(C.B)||!FMath::IsFinite(C.A))return false;
            const float X[]={float(P.X),float(P.Y),float(P.Z)},RGBA[]={C.R,C.G,C.B,C.A};
            const double Normal[]={N.X,N.Y,N.Z},Texture[]={UV.X,UV.Y};
            Mix(Position,X,sizeof(X));Mix(Attribute,&I,sizeof(I));Mix(Attribute,Normal,sizeof(Normal));Mix(Attribute,RGBA,sizeof(RGBA));Mix(Attribute,Texture,sizeof(Texture));
        }
        return true;
    }
    struct FContext
    {
        TArray<FRange> Ranges;
        bool bInvalid=false,bTurnTypedOnly=false;
        void Record(const SpectatorBody::FMesh& M,ERole Role,EKind Kind,int32 Side,int32 I0,int32 V0,TArray<double> Parameters)
        {
            if(bTurnTypedOnly&&(Role==ERole::NoseHull||Role==ERole::Rail||Role==ERole::LowerPod||Role==ERole::UpperPod||Role==ERole::IntakeLip))return;
            FRange R{Role,Kind,Side,I0,M.I.Num()-I0,V0,M.P.Num()-V0,0,0,MoveTemp(Parameters)};
            if(R.VertexCount<=0||!Hash(M,R.FirstIndex,R.IndexCount,R.PositionFNV,R.AttributeFNV)){bInvalid=true;return;}
            for(int32 I=R.FirstIndex;I<R.FirstIndex+R.IndexCount;++I)
                if(M.I[I]<R.FirstVertex||M.I[I]>=R.FirstVertex+R.VertexCount){bInvalid=true;return;}
            for(const auto& Prev:Ranges)
                if((R.FirstIndex<Prev.FirstIndex+Prev.IndexCount&&Prev.FirstIndex<R.FirstIndex+R.IndexCount)||
                   (R.Role==Prev.Role&&R.Side==Prev.Side)){bInvalid=true;return;}
            Ranges.Add(MoveTemp(R));
        }
        bool Verify(const SpectatorBody::FMesh& M)const
        {
            if(bInvalid||Ranges.IsEmpty())return false;
            for(const auto& R:Ranges)
            {
                uint64 P,A;if(!Hash(M,R.FirstIndex,R.IndexCount,P,A)||P!=R.PositionFNV||A!=R.AttributeFNV)return false;
            }
            return true;
        }
    };
}
