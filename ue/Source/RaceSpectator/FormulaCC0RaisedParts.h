#pragma once
#if !UE_BUILD_SHIPPING && WITH_EDITOR
#include "CC0FormulaProofData.h"
#include "FormulaCC0RaisedOrigin.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "HAL/FileManager.h"

namespace FormulaCC0RaisedParts
{
    // Measured per-component source nodes with explicit parametric topology,
    // not a prebuilt complete car. Separate actual neutral preview only.
    struct FSpec{const TCHAR* Name;uint32 NV,NI;uint64 FNV;const TCHAR* Material;int32 Pivot;};
    constexpr FSpec Specs[]={
        {TEXT("rail_outer"),14478,84672,0x4f936f24ae6ba345ull,TEXT("paint"),-1},
        {TEXT("rail_inner"),14478,84672,0x70a144fdd3c4aba7ull,TEXT("carbon"),-1},
        {TEXT("cowl_outer"),1808,10608,0x099e0a8e634d2e53ull,TEXT("paint"),-1},
        {TEXT("cowl_inner"),1824,10656,0x3cd0fcf0a14dc9c6ull,TEXT("carbon"),-1},
        {TEXT("cowl_rear_rim"),96,288,0x8fe18d9cec756041ull,TEXT("carbon"),-1},
        {TEXT("halo"),1344,8052,0xaddf013eaf2d570bull,TEXT("carbon"),-1},
        {TEXT("pillar"),410,2448,0x727acaa91d583a57ull,TEXT("carbon"),-1},
        {TEXT("seat_foam"),1838,11016,0x5d3d6fd58507b455ull,TEXT("foam"),-1},
        {TEXT("seat_shell"),1838,11016,0x0de76982220d1cbeull,TEXT("carbon"),-1},
        {TEXT("seat_support"),380,2232,0x76c03c9d8427fa48ull,TEXT("outsert"),-1},
        {TEXT("R_pedal_platform"),32,180,0x630b2d5fe12a6d63ull,TEXT("pedal_metal_or_pad"),-1},
        {TEXT("R_pedal_posts"),32,144,0x7cf95baff6072e1aull,TEXT("pedal_metal_or_pad"),-1},
        {TEXT("R_pedal_axle"),30,168,0x6242ce279d924d28ull,TEXT("pedal_metal_or_pad"),-1},
        {TEXT("R_pedal_link_local"),26,144,0x766e438d229680b0ull,TEXT("pedal_metal_or_pad"),0},
        {TEXT("R_pedal_lever_local"),16,72,0x9189baa8617feaf1ull,TEXT("pedal_metal_or_pad"),0},
        {TEXT("L_pedal_platform"),32,180,0xbf4a82caaf3f05fbull,TEXT("pedal_metal_or_pad"),-1},
        {TEXT("L_pedal_posts"),32,144,0xd53e9774e5145af0ull,TEXT("pedal_metal_or_pad"),-1},
        {TEXT("L_pedal_axle"),30,168,0x276fb07b10af39c0ull,TEXT("pedal_metal_or_pad"),-1},
        {TEXT("L_pedal_link_local"),26,144,0xbf515a5d9f4acf3aull,TEXT("pedal_metal_or_pad"),1},
        {TEXT("L_pedal_lever_local"),16,72,0x86b108e5d71bb021ull,TEXT("pedal_metal_or_pad"),1},
    };
    // Same first 20 source components except independently bounded terminal
    // rail surfaces. Original neutral package and its hashes remain intact.
    constexpr FSpec TerminalRails[]={
        {TEXT("rail_outer"),14478,84672,0xaf7dc9513a038635ull,TEXT("paint"),-1},
        {TEXT("rail_inner"),14478,84672,0xbe6fa45616a65b4cull,TEXT("carbon"),-1},
    };
    constexpr FSpec ClosureSpecs[]={
        {TEXT("intake_x37_bridge_R"),662,1974,0x2789d97015095581ull,TEXT("carbon"),-1},
        {TEXT("intake_x37_bridge_L"),664,1980,0x6943db46846daf0full,TEXT("carbon"),-1},
        {TEXT("column_shaft"),34,192,0xc163f6e772a31b95ull,TEXT("carbon"),-1},
        {TEXT("column_bearing"),34,192,0xf1834dbbf3cc8769ull,TEXT("outsert"),-1},
        {TEXT("column_stay_R"),26,144,0xa4397c2627593094ull,TEXT("outsert"),-1},
        {TEXT("column_stay_L"),26,144,0x8a4a972529c49dcbull,TEXT("outsert"),-1},
    };
    constexpr FSpec PressureRail={TEXT("rail_inner"),14478,84672,0x68bde0f32e691288ull,TEXT("carbon"),-1};
    constexpr FSpec PressureFoam={TEXT("seat_foam"),1838,11016,0x3402c6bb5e549eb4ull,TEXT("foam"),-1};
    inline bool Load(TArray<CC0FormulaProof::FInteriorSection>& Out,bool bClosure=false,bool bPressure=false)
    {
        if(bPressure&&!bClosure)return false;
        FString Root=FPaths::ConvertRelativePathToFull(FPaths::ProjectDir()/TEXT("../target"));
        const FString BaseName=TEXT("driver-redesign-20261229/official-base-human-cc0/formula-raised-neutral-parametric-parts");
        FString P=FPaths::ConvertRelativePathToFull(Root/(BaseName+(bPressure?TEXT("-closure-rail-terminal-pressure-union.fc0r"):(bClosure?TEXT("-closure-rail-terminal.fc0r"):TEXT(".fc0r")))));
        const int32 ExpectedBytes=bClosure?1892768:1839350;
        const uint64 ExpectedFNV=bPressure?0x06823871fe2c3b84ull:bClosure?0x6762776374ded2a8ull:0xa98ce3cb78a36f71ull;
        FPaths::NormalizeDirectoryName(Root);FPaths::CollapseRelativeDirectories(Root);FPaths::NormalizeFilename(P);FPaths::CollapseRelativeDirectories(P);
        TArray<uint8> B;if(!P.StartsWith(Root+TEXT("/"),ESearchCase::IgnoreCase)||IFileManager::Get().FileSize(*P)!=ExpectedBytes||
            !FFileHelper::LoadFileToArray(B,*P)||B.Num()!=ExpectedBytes)return false;
        uint64 H=0xcbf29ce484222325ull;FormulaCC0RaisedOrigin::Mix(H,B.GetData(),B.Num());
        if(H!=ExpectedFNV)return false;
        int64 At=0;
        auto Take=[&](void* D,int64 N){if(N<0||N>B.Num()-At)return false;FMemory::Memcpy(D,B.GetData()+At,N);At+=N;return true;};
        auto Read=[&](auto& V){return Take(&V,sizeof(V));};
        uint32 Magic=0,Version=0,Count=0;
        if(!Read(Magic)||!Read(Version)||!Read(Count)||Magic!=0x52304346u||Version!=1||Count!=UE_ARRAY_COUNT(Specs)+(bClosure?UE_ARRAY_COUNT(ClosureSpecs):0))return false;
        TArray<CC0FormulaProof::FInteriorSection> Parts;
        const FVector Pivots[]={FVector(115.7516941955609,-9.,21.2),FVector(115.75169678548855,9.,21.2)};
        for(uint32 Section=0;Section<Count;++Section)
        {
            const auto& S=bPressure&&Section==1?PressureRail:(bPressure&&Section==7?PressureFoam:(bClosure&&Section<UE_ARRAY_COUNT(TerminalRails)?TerminalRails[Section]:(Section<UE_ARRAY_COUNT(Specs)?Specs[Section]:ClosureSpecs[Section-UE_ARRAY_COUNT(Specs)])));
            uint32 NameBytes=0,NV=0,NI=0;uint64 Hash=0;
            if(!Read(NameBytes)||!Read(NV)||!Read(NI)||!Read(Hash)||NameBytes==0||NameBytes>40||NV!=S.NV||NI!=S.NI||NI%3||Hash!=S.FNV)return false;
            ANSICHAR Name[41]{};if(!Take(Name,NameBytes)||FString(ANSI_TO_TCHAR(Name))!=S.Name)return false;
            int64 Payload=int64(NV)*3*sizeof(double)+int64(NI)*sizeof(uint32);
            if(Payload>B.Num()-At)return false;
            uint64 Actual=0xcbf29ce484222325ull;FormulaCC0RaisedOrigin::Mix(Actual,B.GetData()+At,Payload);
            if(Actual!=S.FNV)return false;
            auto& D=Parts.AddDefaulted_GetRef();D.Name=FName(S.Name);D.MaterialRole=FName(S.Material);
            if(S.Pivot>=0)D.RelativePivot=Pivots[S.Pivot];
            D.Vertices.Reserve(NV);D.Indices.Reserve(NI);
            for(uint32 I=0;I<NV;++I)
            {
                double X,Y,Z;if(!Read(X)||!Read(Y)||!Read(Z)||!FMath::IsFinite(X)||!FMath::IsFinite(Y)||!FMath::IsFinite(Z)||
                   FMath::Max3(FMath::Abs(X),FMath::Abs(Y),FMath::Abs(Z))>1000.)return false;
                D.Vertices.Emplace(X,Y,Z);
            }
            for(uint32 I=0;I<NI;++I){uint32 J;if(!Read(J)||J>=NV)return false;D.Indices.Add(int32(J));}
        }
        if(At!=B.Num())return false;
        Out=MoveTemp(Parts);return true;
    }
    // Optional visible upper/lap fixed restraint source. No hidden sub or
    // complete six-point safety claim. Never included in ordinary diagnostics.
    constexpr FSpec FHRSpecs[]={
        {TEXT("shoulder_rear_R"),1029,5760,0xd16d81e57af43d48ull,TEXT("webbing"),-1},
        {TEXT("shoulder_rear_L"),1029,5760,0xbebab375ceb05785ull,TEXT("webbing"),-1},
        {TEXT("yoke_R"),3906,23424,0xaba43fe8765ef832ull,TEXT("carbon_padding"),-1},
        {TEXT("yoke_L"),3906,23424,0x6b2ed70f4710fd53ull,TEXT("carbon_padding"),-1},
        {TEXT("collar"),2762,16536,0x626420a926315ab2ull,TEXT("carbon_padding"),-1},
        {TEXT("wing_R"),882,5280,0x6859ecff970641d7ull,TEXT("carbon_padding"),-1},
        {TEXT("wing_L"),882,5280,0x13e398e9aa402ba2ull,TEXT("carbon_padding"),-1},
        {TEXT("post_plate_R"),257,1440,0x64ba48ec9af3b0b7ull,TEXT("alloy"),-1},
        {TEXT("post_R"),50,288,0x160187dbec2b9a1cull,TEXT("metal_dark"),-1},
        {TEXT("tether_R"),405,1920,0x0d2c31baf3bd6c91ull,TEXT("webbing"),-1},
        {TEXT("post_plate_L"),257,1440,0x7bc4f0a83ea98f77ull,TEXT("alloy"),-1},
        {TEXT("post_L"),50,288,0xbfe440ddbadebec5ull,TEXT("metal_dark"),-1},
        {TEXT("tether_L"),405,1920,0x593bf3241432f16bull,TEXT("webbing"),-1},
        {TEXT("rotary_buckle"),98,576,0x4f1c68bcf224426dull,TEXT("metal_dark"),-1},
        {TEXT("lap_R"),2205,12480,0x15cbd07658329499ull,TEXT("webbing"),-1},
        {TEXT("shoulder_front_R"),1911,10800,0x9fc27c6b4b559872ull,TEXT("webbing"),-1},
        {TEXT("lap_tongue_R"),462,2760,0x52f605cae6d58196ull,TEXT("metal_dark"),-1},
        {TEXT("shoulder_latch_R"),462,2760,0x3050a84b65ed3b19ull,TEXT("metal_dark"),-1},
        {TEXT("formula_receiver_R"),67,384,0x873587fcffe2ff8bull,TEXT("metal_dark"),-1},
        {TEXT("lap_L"),2205,12480,0x61f1dbf394d9162cull,TEXT("webbing"),-1},
        {TEXT("shoulder_front_L"),1911,10800,0x2a843b248df3c5f8ull,TEXT("webbing"),-1},
        {TEXT("lap_tongue_L"),462,2760,0x5a6d9315b4180b4dull,TEXT("metal_dark"),-1},
        {TEXT("shoulder_latch_L"),462,2760,0xc5b619535189f77bull,TEXT("metal_dark"),-1},
        {TEXT("formula_receiver_L"),67,384,0x8f2271e57b897a86ull,TEXT("metal_dark"),-1},
        {TEXT("shoulder_mount_R"),546,3264,0x4192c0abe766b591ull,TEXT("metal_dark"),-1},
        {TEXT("lap_mount_R"),546,3264,0x3df9bb4f0e76c4b3ull,TEXT("metal_dark"),-1},
        {TEXT("shoulder_mount_L"),546,3264,0xebe6e20f172252e6ull,TEXT("metal_dark"),-1},
        {TEXT("lap_mount_L"),546,3264,0x64c6c22e3b2d9c98ull,TEXT("metal_dark"),-1},
    };
    inline bool LoadVisibleFHR(TArray<CC0FormulaProof::FInteriorSection>& Out)
    {
        FString Root=FPaths::ConvertRelativePathToFull(FPaths::ProjectDir()/TEXT("../target"));
        FString P=FPaths::ConvertRelativePathToFull(Root/TEXT("driver-redesign-20261229/official-base-human-cc0/formula-raised-visible-fhr.fc0h"));
        const int32 ExpectedBytes=1339509;
        const uint64 ExpectedFNV=0xad9226600576986cull;
        FPaths::NormalizeDirectoryName(Root);FPaths::CollapseRelativeDirectories(Root);FPaths::NormalizeFilename(P);FPaths::CollapseRelativeDirectories(P);
        TArray<uint8> B;if(!P.StartsWith(Root+TEXT("/"),ESearchCase::IgnoreCase)||IFileManager::Get().FileSize(*P)!=ExpectedBytes||
            !FFileHelper::LoadFileToArray(B,*P)||B.Num()!=ExpectedBytes)return false;
        uint64 H=0xcbf29ce484222325ull;FormulaCC0RaisedOrigin::Mix(H,B.GetData(),B.Num());
        if(H!=ExpectedFNV)return false;
        int64 At=0;
        auto Take=[&](void* D,int64 N){if(N<0||N>B.Num()-At)return false;FMemory::Memcpy(D,B.GetData()+At,N);At+=N;return true;};
        auto Read=[&](auto& V){return Take(&V,sizeof(V));};
        uint32 Magic=0,Version=0,Count=0;
        if(!Read(Magic)||!Read(Version)||!Read(Count)||Magic!=0x48304346u||Version!=1||Count!=UE_ARRAY_COUNT(FHRSpecs))return false;
        TArray<CC0FormulaProof::FInteriorSection> Parts;
        for(uint32 Section=0;Section<Count;++Section)
        {
            const auto& S=FHRSpecs[Section];
            uint32 NameBytes=0,NV=0,NI=0;uint64 Hash=0;
            if(!Read(NameBytes)||!Read(NV)||!Read(NI)||!Read(Hash)||NameBytes==0||NameBytes>40||NV!=S.NV||NI!=S.NI||NI%3||Hash!=S.FNV)return false;
            ANSICHAR Name[41]{};if(!Take(Name,NameBytes)||FString(ANSI_TO_TCHAR(Name))!=S.Name)return false;
            int64 Payload=int64(NV)*3*sizeof(double)+int64(NI)*sizeof(uint32);
            if(Payload>B.Num()-At)return false;
            uint64 Actual=0xcbf29ce484222325ull;FormulaCC0RaisedOrigin::Mix(Actual,B.GetData()+At,Payload);
            if(Actual!=S.FNV)return false;
            auto& D=Parts.AddDefaulted_GetRef();D.Name=FName(S.Name);D.MaterialRole=FName(S.Material);
            D.Vertices.Reserve(NV);D.Indices.Reserve(NI);
            for(uint32 I=0;I<NV;++I)
            {
                double X,Y,Z;if(!Read(X)||!Read(Y)||!Read(Z)||!FMath::IsFinite(X)||!FMath::IsFinite(Y)||!FMath::IsFinite(Z)||
                   FMath::Max3(FMath::Abs(X),FMath::Abs(Y),FMath::Abs(Z))>1000.)return false;
                D.Vertices.Emplace(X,Y,Z);
            }
            for(uint32 I=0;I<NI;++I){uint32 J;if(!Read(J)||J>=NV)return false;D.Indices.Add(int32(J));}
        }
        if(At!=B.Num())return false;
        Out=MoveTemp(Parts);return true;
    }
    inline bool Replay(const FString& Sample,CC0FormulaProof::FReplayIdentity& ID)
    {
        if(Sample!=TEXT("neutral")&&Sample!=TEXT("closure")&&Sample!=TEXT("pedal")&&Sample!=TEXT("pedal-single"))return false;
        ID=CC0FormulaProof::FReplayIdentity{};
        ID.AssetObjectPath=TEXT("/Game/DriverRedesign20261229/OfficialCC0FormulaRaisedDiagnostic/DriverAdultOfficial.DriverAdultOfficial");
        ID.ReplayRelativePath=TEXT("driver-redesign-20261229/official-base-human-cc0/formula-raised-native-exact-replay.json");
        ID.ReplayFileFNV=0x1908c5d2080cb718ull;
        ID.ReplayAssetSHA=TEXT("09775468ee4beeb77686eb7c2f9fbb54db0426cc7dae489a038e96705197f6f7");
        ID.ReplayPoseSHA=TEXT("14807c337f174febf9ebb1d062e029150951afad02f87a522d57f42e4703b87b");
        ID.Sample=FName(TEXT("raised-neutral"));
        ID.CompleteMorphNames={FName(TEXT("CrestHipSeated15")),FName(TEXT("CrestBrakeDelta")),FName(TEXT("CrestGasDelta")),FName(TEXT("FormulaRaisedNeutral"))};
        ID.ActiveMorphWeights.Add(FName(TEXT("FormulaRaisedNeutral")),1.);
        return true;
    }
}
#endif
