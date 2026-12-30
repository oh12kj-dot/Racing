#pragma once
#if !UE_BUILD_SHIPPING && WITH_EDITOR
#include "SpectatorBodyMesh.h"
#include "CC0FormulaProofData.h"
#include "FormulaCC0RaisedOrigin.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "HAL/FileManager.h"

// Private exact-source measured wheel and two mounted column sections.
// No default binding, no product asset, no driving/physics effect.
namespace FormulaCC0PhotoWheel
{
    inline bool Load(SpectatorBody::FMesh& Wheel,TArray<CC0FormulaProof::FInteriorSection>& Columns)
    {
        FString Root=FPaths::ConvertRelativePathToFull(FPaths::ProjectDir()/TEXT("../target"));
        FString Path=FPaths::ConvertRelativePathToFull(Root/TEXT("driver-redesign-20261229/official-base-human-cc0/real-f1-wheel-reference/photo-metrology-wheel-private-matte.fwv"));
        FPaths::NormalizeDirectoryName(Root);FPaths::CollapseRelativeDirectories(Root);FPaths::NormalizeFilename(Path);FPaths::CollapseRelativeDirectories(Path);
        constexpr int32 Bytes=3097234;
        constexpr uint64 Identity=0x18047f386cbd53dcull;
        TArray<uint8> B;
        if(!Path.StartsWith(Root+TEXT("/"),ESearchCase::IgnoreCase)||IFileManager::Get().FileSize(*Path)!=Bytes||!FFileHelper::LoadFileToArray(B,*Path)||B.Num()!=Bytes)return false;
        uint64 H=0xcbf29ce484222325ull;FormulaCC0RaisedOrigin::Mix(H,B.GetData(),B.Num());if(H!=Identity)return false;
        int64 At=0;
        auto Take=[&](void* D,int64 N){if(N<0||N>B.Num()-At)return false;FMemory::Memcpy(D,B.GetData()+At,N);At+=N;return true;};
        auto Read=[&](auto& V){return Take(&V,sizeof(V));};
        uint32 Magic=0,Version=0,NT=0,NC=0;
        if(!Read(Magic)||!Read(Version)||!Read(NT)||!Read(NC)||Magic!=0x31565746u||Version!=1||NT!=20872||NC!=2)return false;
        SpectatorBody::FMesh M;M.P.Reserve(NT*3);M.N.Reserve(NT*3);M.C.Reserve(NT*3);M.UV.Reserve(NT*3);M.I.Reserve(NT*3);
        for(uint32 I=0;I<NT;++I)
        {
            FVector P[3],N[3];
            for(int32 J=0;J<3;++J)
            {
                double PX,PY,PZ,NX,NY,NZ;
                if(!Read(PX)||!Read(PY)||!Read(PZ)||!Read(NX)||!Read(NY)||!Read(NZ))return false;
                P[J]=FVector(PX,PY,PZ);N[J]=FVector(NX,NY,NZ);
                if(P[J].ContainsNaN()||N[J].ContainsNaN()||P[J].GetAbsMax()>50.||FMath::Abs(N[J].SizeSquared()-1.)>1.e-6)return false;
            }
            uint8 R,G,Bl,A;if(!Read(R)||!Read(G)||!Read(Bl)||!Read(A))return false;
            const int32 Base=M.P.Num();
            for(int32 J=0;J<3;++J)M.Vertex(P[J],N[J],FColor(R,G,Bl,A));
            M.Tri(Base,Base+1,Base+2);
        }
        if(M.I.Num()!=int32(NT*3))return false;
        const TCHAR* Names[]={TEXT("column_shaft"),TEXT("column_bearing")};const uint32 Vs[]={58,112},Is[]={336,672};
        TArray<CC0FormulaProof::FInteriorSection> Parts;
        for(uint32 K=0;K<NC;++K)
        {
            uint32 Len,NV,NI;if(!Read(Len)||!Read(NV)||!Read(NI)||Len==0||Len>40||NV!=Vs[K]||NI!=Is[K])return false;
            ANSICHAR Name[41]{};if(!Take(Name,Len)||FString(ANSI_TO_TCHAR(Name))!=Names[K])return false;
            auto& C=Parts.AddDefaulted_GetRef();C.Name=FName(Names[K]);C.MaterialRole=FName(K==0?TEXT("carbon"):TEXT("outsert"));
            C.Vertices.Reserve(NV);C.Indices.Reserve(NI);
            for(uint32 I=0;I<NV;++I)
            {
                double X,Y,Z;if(!Read(X)||!Read(Y)||!Read(Z))return false;
                FVector V(X,Y,Z);if(V.ContainsNaN()||V.GetAbsMax()>100.)return false;C.Vertices.Add(V);
            }
            for(uint32 I=0;I<NI;++I){uint32 J;if(!Read(J)||J>=NV)return false;C.Indices.Add(int32(J));}
        }
        if(At!=B.Num())return false;
        Wheel=MoveTemp(M);Columns=MoveTemp(Parts);return true;
    }
}
#endif
