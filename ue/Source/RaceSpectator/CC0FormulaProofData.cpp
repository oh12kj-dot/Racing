#include "CC0FormulaProofData.h"
#include "Components/PoseableMeshComponent.h"
#include "Engine/SkeletalMesh.h"
#include "Animation/MorphTarget.h"
#include "GameFramework/Actor.h"
#include "Dom/JsonObject.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "HAL/FileManager.h"
#include "Rendering/SkeletalMeshRenderData.h"
#include "SkeletalRenderPublic.h"
#include "Serialization/BufferArchive.h"
#include "Materials/MaterialInterface.h"

namespace CC0FormulaProof
{
    namespace
    {
        uint64 FNV(const uint8* P,int64 N)
        {
            uint64 H=14695981039346656037ull;
            for(int64 I=0;I<N;++I){H^=uint64(P[I]);H*=1099511628211ull;}
            return H;
        }
        const FString Dir=TEXT("driver-redesign-20261229/official-base-human-cc0/formula-cc0-supported-neutral-native-design/");
        bool ReadPrivate(const FString& Relative,uint64 Expected,int64 Max,TArray<uint8>& Bytes)
        {
            FString Root=OfficialDriverRuntime::DataRoot();
            FPaths::NormalizeDirectoryName(Root);FPaths::CollapseRelativeDirectories(Root);
            FString Path=FPaths::ConvertRelativePathToFull(Root/Relative);
            FPaths::NormalizeFilename(Path);FPaths::CollapseRelativeDirectories(Path);
            if(Expected==0||!Path.StartsWith(Root+TEXT("/"),ESearchCase::IgnoreCase))return false;
            const int64 Size=IFileManager::Get().FileSize(*Path);
            return Size>0&&Size<=Max&&FFileHelper::LoadFileToArray(Bytes,*Path)&&Bytes.Num()==Size&&FNV(Bytes.GetData(),Size)==Expected;
        }
        struct FCursor
        {
            const TArray<uint8>& Data;int64 At=0;
            bool Take(void* Out,int64 N)
            {
                if(N<0||At<0||N>Data.Num()-At)return false;
                FMemory::Memcpy(Out,Data.GetData()+At,N);At+=N;return true;
            }
            template<typename T> bool Read(T& Value){return Take(&Value,sizeof(T));}
        };
        struct FSpec { const TCHAR* Name;uint32 NV,NI;uint64 FNV;const TCHAR* Material;int32 PivotSide; };
        constexpr FSpec Specs[]={
            {TEXT("seat_foam"),1770,10632,0x411e5502fb5d18a9ull,TEXT("foam"),-1},
            {TEXT("seat_carbon"),1770,10632,0x026e93948e9fb4d0ull,TEXT("carbon"),-1},
            {TEXT("seat_outserts"),480,2832,0xafc8c9db90ec02f3ull,TEXT("outsert"),-1},
            {TEXT("anti_sub_R"),6783,38208,0xdb54ca452a17c516ull,TEXT("webbing"),-1},
            {TEXT("anti_sub_L"),6783,38208,0xec93d7c46a04533aull,TEXT("webbing"),-1},
            {TEXT("R_pedal_platform"),32,180,0x6166673b1a7468cbull,TEXT("pedal_metal_or_pad"),-1},
            {TEXT("R_pedal_posts"),32,144,0x3c088dd4c09a3f17ull,TEXT("pedal_metal_or_pad"),-1},
            {TEXT("R_pedal_axle"),30,168,0x614706e58522c1f0ull,TEXT("pedal_metal_or_pad"),-1},
            {TEXT("R_pedal_link_local"),26,144,0x2bc467da4be1c2d0ull,TEXT("pedal_metal_or_pad"),0},
            {TEXT("R_pedal_lever_local"),16,72,0x4903ef16ac0a2e71ull,TEXT("pedal_metal_or_pad"),0},
            {TEXT("L_pedal_platform"),32,180,0x2d186ffd80ae3c3full,TEXT("pedal_metal_or_pad"),-1},
            {TEXT("L_pedal_posts"),32,144,0xfd0310802dbfd696ull,TEXT("pedal_metal_or_pad"),-1},
            {TEXT("L_pedal_axle"),30,168,0xffc1c55e945ce738ull,TEXT("pedal_metal_or_pad"),-1},
            {TEXT("L_pedal_link_local"),26,144,0xc542b02fdc87261aull,TEXT("pedal_metal_or_pad"),1},
            {TEXT("L_pedal_lever_local"),16,72,0x3e2b3d5421a5f3a1ull,TEXT("pedal_metal_or_pad"),1}
        };
        const FVector Pivots[]={FVector(119.7516941955609,-9.,21.2),FVector(119.75169678548855,9.,21.2)};
        bool Vec(const TArray<TSharedPtr<FJsonValue>>& A,FVector& V)
        {
            if(A.Num()!=3)return false;
            for(int32 I=0;I<3;++I)
            {
                double X=0.;if(!A[I].IsValid()||!A[I]->TryGetNumber(X)||!FMath::IsFinite(X)||FMath::Abs(X)>1000.)return false;
                V[I]=X;
            }
            return true;
        }
        FVector Reflect(const FVector& V,double S){return FVector(V.X,S*V.Y,V.Z);}
        bool Delta(const FJsonObject& O,double S,FQuat& Out)
        {
            const TArray<TSharedPtr<FJsonValue>>* A=nullptr;
            if(!O.TryGetArrayField(TEXT("rotation_from_reference"),A)||!A||A->Num()!=3)return false;
            FVector Row[3];
            for(int32 I=0;I<3;++I)
            {
                const TArray<TSharedPtr<FJsonValue>>* V=nullptr;
                if(!(*A)[I]->TryGetArray(V)||!V||!Vec(*V,Row[I]))return false;
            }
            const FVector X(Row[0].X,S*Row[1].X,Row[2].X),Y(S*Row[0].Y,Row[1].Y,S*Row[2].Y),Z(Row[0].Z,S*Row[1].Z,Row[2].Z);
            if(FMath::Abs(X.SizeSquared()-1.)>1.e-5||FMath::Abs(Y.SizeSquared()-1.)>1.e-5||FMath::Abs(Z.SizeSquared()-1.)>1.e-5||
               FMath::Abs(X.Dot(Y))>1.e-5||FMath::Abs(Y.Dot(Z))>1.e-5||FMath::Abs(Z.Dot(X))>1.e-5||
               FVector::CrossProduct(X,Y).Dot(Z)<.99999)return false;
            Out=FQuat(FMatrix(FPlane(X,0.),FPlane(Y,0.),FPlane(Z,0.),FPlane(0.,0.,0.,1.))).GetNormalized();
            return !Out.ContainsNaN();
        }
    }

    bool LoadNeutralInterior(TArray<FInteriorSection>& Sections)
    {
        TArray<uint8> B;if(!ReadPrivate(Dir+TEXT("FormulaCC0NeutralInterior.fc0g"),0xb75ff4b0fddb4f28ull,2*1024*1024,B)||B.Num()!=836825)return false;
        FCursor C{B};uint32 Magic=0,Version=0,Count=0;
        if(!C.Read(Magic)||!C.Read(Version)||!C.Read(Count)||Magic!=0x47304346u||Version!=1||Count!=UE_ARRAY_COUNT(Specs))return false;
        TArray<FInteriorSection> Result;Result.Reserve(Count);
        for(const auto& S:Specs)
        {
            uint32 NameBytes=0,NV=0,NI=0;uint64 Hash=0;
            if(!C.Read(NameBytes)||!C.Read(NV)||!C.Read(NI)||!C.Read(Hash)||NameBytes==0||NameBytes>40||
               NV!=S.NV||NI!=S.NI||NI%3||Hash!=S.FNV)return false;
            ANSICHAR Name[41]{};if(!C.Take(Name,NameBytes)||FString(ANSI_TO_TCHAR(Name))!=S.Name)return false;
            const int64 NPayload=int64(NV)*3*sizeof(double)+int64(NI)*sizeof(uint32);
            if(NPayload>B.Num()-C.At||FNV(B.GetData()+C.At,NPayload)!=S.FNV)return false;
            auto& D=Result.AddDefaulted_GetRef();D.Name=FName(S.Name);D.MaterialRole=FName(S.Material);
            if(S.PivotSide>=0)D.RelativePivot=Pivots[S.PivotSide];
            D.Vertices.Reserve(NV);D.Indices.Reserve(NI);
            for(uint32 I=0;I<NV;++I)
            {
                double X,Y,Z;if(!C.Read(X)||!C.Read(Y)||!C.Read(Z)||!FMath::IsFinite(X)||!FMath::IsFinite(Y)||!FMath::IsFinite(Z)||
                  FMath::Max3(FMath::Abs(X),FMath::Abs(Y),FMath::Abs(Z))>1000.)return false;
                D.Vertices.Emplace(X,Y,Z);
            }
            for(uint32 I=0;I<NI;++I){uint32 J;if(!C.Read(J)||J>=NV)return false;D.Indices.Add(int32(J));}
        }
        if(C.At!=B.Num())return false;
        Sections=MoveTemp(Result);
        UE_LOG(LogTemp,Display,TEXT("CC0FormulaNeutralInterior exact FC0G verified sections=%d bytes=%d"),Sections.Num(),B.Num());
        return true;
    }

    bool LoadSignedExactIdentity(const FString& Sample,FReplayIdentity& ID,double& Degrees)
    {
        // Source key, not rounded degrees. Only the 33 frozen measured samples.
        bool bLeft=Sample.StartsWith(TEXT("left")),bRight=Sample.StartsWith(TEXT("right"));
        int32 K=0;
        if(Sample!=TEXT("neutral"))
        {
            if(!bLeft&&!bRight)return false;
            const FString Tail=Sample.Mid(bLeft?4:5);
            if(Tail.Len()!=2||!Tail.IsNumeric())return false;
            K=FCString::Atoi(*Tail);if(K<1||K>16)return false;
        }
        ID=FReplayIdentity{};
        ID.AssetObjectPath=TEXT("/Game/DriverRedesign20261229/OfficialCC0FormulaSignedDiagnostic/DriverAdultOfficial.DriverAdultOfficial");
        ID.ReplayRelativePath=TEXT("driver-redesign-20261229/official-base-human-cc0/formula-signed-native-exact-replay.json");
        ID.ReplayFileFNV=0x615e2d0c51dbe9c3ull;
        ID.ReplayAssetSHA=TEXT("71df90d23c903bcf97e89a5fec8ea416078301f96b68c575281fafcd4a08858b");
        ID.ReplayPoseSHA=TEXT("1ff320de5ddd74b891447b7064ba122ce4c71d896b03130207125bcb95a660a1");
        ID.Sample=FName(*Sample);
        TArray<uint8> B;if(!ReadPrivate(ID.ReplayRelativePath,ID.ReplayFileFNV,512*1024,B)||B.Num()!=491708)return false;
        FString Text;FFileHelper::BufferToString(Text,B.GetData(),B.Num());
        TSharedPtr<FJsonObject> Root;
        if(!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Text),Root)||!Root.IsValid())return false;
        bool Exact=false,Continuous=true;
        if(!Root->TryGetBoolField(TEXT("diagnostic_exact_samples_only"),Exact)||!Exact||
           !Root->TryGetBoolField(TEXT("continuous_motion_passed"),Continuous)||Continuous)return false;
        const TArray<TSharedPtr<FJsonValue>>* Names=nullptr;
        const TSharedPtr<FJsonObject> *Samples=nullptr,*Entry=nullptr,*Weights=nullptr;
        if(!Root->TryGetArrayField(TEXT("complete_morph_names"),Names)||Names->Num()!=37||
           !Root->TryGetObjectField(TEXT("samples"),Samples)||(*Samples)->Values.Num()!=33||
           !(*Samples)->TryGetObjectField(Sample,Entry)||!(*Entry)->TryGetObjectField(TEXT("active_morphs"),Weights)||
           !(*Entry)->TryGetNumberField(TEXT("degrees"),Degrees)||!FMath::IsFinite(Degrees)||Degrees!=(bLeft?-1.:1.)*33.*K/16.)return false;
        for(const auto& V:*Names)
        {
            FString N;if(!V->TryGetString(N)||N.IsEmpty()||ID.CompleteMorphNames.Contains(FName(*N)))return false;
            ID.CompleteMorphNames.Add(FName(*N));
        }
        if((*Weights)->Values.Num()!=(K?3:2))return false;
        for(const auto& Pair:(*Weights)->Values)
        {
            double V=0.;if(!Pair.Value->TryGetNumber(V)||V!=1.||!ID.CompleteMorphNames.Contains(FName(*Pair.Key)))return false;
            ID.ActiveMorphWeights.Add(FName(*Pair.Key),V);
        }
        if(!ID.ActiveMorphWeights.Contains(FName(TEXT("FormulaHipSeatedNeutral")))||!ID.ActiveMorphWeights.Contains(FName(TEXT("FormulaUpperNeutral"))))return false;
        // Signed name is the exact assembled sample mapping, not a generated
        // geometric or interpolated pose; no other class target may activate.
        for(const auto& Pair:ID.ActiveMorphWeights)
            if(!Pair.Key.ToString().StartsWith(TEXT("Formula")))return false;
        return true;
    }

#if !UE_BUILD_SHIPPING && WITH_EDITOR
    bool FExactReplay::WriteNativeSkin(const FString& Path) const
    {
        auto* C=Mesh.Get();if(!C||!C->GetAttachParent())return false;
        const FString Root=FPaths::ConvertRelativePathToFull(FPaths::ProjectDir()/TEXT("../target"));
        FString Full=FPaths::ConvertRelativePathToFull(Path),Target=Root;
        FPaths::NormalizeFilename(Full);FPaths::CollapseRelativeDirectories(Full);FPaths::NormalizeDirectoryName(Target);FPaths::CollapseRelativeDirectories(Target);
        if(!Full.StartsWith(Target+TEXT("/"),ESearchCase::IgnoreCase))return false;
        const auto* MeshAsset=Cast<USkeletalMesh>(C->GetSkinnedAsset());const auto* Data=MeshAsset?MeshAsset->GetResourceForRendering():nullptr;
        if(!Data||Data->LODRenderData.IsEmpty())return false;
        const auto& L=Data->LODRenderData[0];TArray<FFinalSkinVertex> Vertices;C->GetCPUSkinnedVertices(Vertices,0);
        TArray<uint32> Indices;L.MultiSizeIndexContainer.GetIndexBuffer(Indices);
        if(Vertices.Num()!=L.GetNumVertices()||Indices.Num()!=(IsAngleDriven()?32990:33444)*3)return false;
        const FTransform Frame=C->GetAttachParent()->GetComponentTransform(),Model=C->GetComponentTransform();
        if(!Frame.GetScale3D().Equals(FVector::OneVector,.0001)||!Model.GetScale3D().GetAbs().Equals(FVector::OneVector,.0001))return false;
        FBufferArchive A;uint32 Magic=0x304f4343,Version=1;int32 NV=Vertices.Num(),NI=Indices.Num();A<<Magic;A<<Version;A<<NV;A<<NI;
        for(const auto& V:Vertices)
        {
            const FVector P=Frame.InverseTransformPosition(Model.TransformPosition(FVector(V.Position)));
            if(P.ContainsNaN())return false;float X=float(P.X),Y=float(P.Y),Z=float(P.Z);A<<X;A<<Y;A<<Z;
        }
        for(uint32 I:Indices){if(I>=uint32(NV))return false;A<<I;}
        return FFileHelper::SaveArrayToFile(A,*Full);
    }

#else
    bool FExactReplay::WriteNativeSkin(const FString&) const{return false;}
#endif
    UPoseableMeshComponent* FExactReplay::Get() const{return Mesh.Get();}
    void FExactReplay::SetVisible(bool bVisible){if(auto* C=Mesh.Get())C->SetVisibility(bVisible);}
    void FExactReplay::Remove(){if(auto* C=Mesh.Get())C->DestroyComponent();Mesh.Reset();AngleSamples.Reset();for(int32 I=0;I<2;++I){PaddleIndices[I].Reset();PaddleLocal[I].Reset();}}
    // Private interpolation between actual recorded steering pose samples.
    // Never extrapolate beyond the measured corridor. Source hands turn with
    // the actual wheel; small intermediate arm interpolation is visual only.
#else
    bool FExactReplay::WriteNativeSkin(const FString&) const{return false;}
#endif

    bool FExactReplay::ApplyRecordedAngle(double Degrees,int32 ShiftSide,double Curl,double HeadYaw)
    {
        auto* C=Mesh.Get();const auto* A=C?Cast<USkeletalMesh>(C->GetSkinnedAsset()):nullptr;
        if(!A||!IsAngleDriven()||!FMath::IsFinite(Degrees)||
            Degrees<AngleSamples[0].Degrees-.02||Degrees>AngleSamples.Last().Degrees+.02)return false;
        Degrees=FMath::Clamp(Degrees,AngleSamples[0].Degrees,AngleSamples.Last().Degrees);
        int32 H=1;while(H<AngleSamples.Num()-1&&AngleSamples[H].Degrees<Degrees)++H;
        const auto& L=AngleSamples[H-1];const auto& U=AngleSamples[H];
        const double T=FMath::Clamp((Degrees-L.Degrees)/FMath::Max(1.e-9,U.Degrees-L.Degrees),0.,1.);
        const auto& R=A->GetRefSkeleton();
        if(R.GetRawBoneNum()!=50||C->BoneSpaceTransforms.Num()!=50)return false;
        // Work in component space then convert once to local transforms.
        FTransform Desired[50];
        for(int32 I=0;I<50;++I)
        {
            Desired[I]=FTransform(FQuat::Slerp(L.Component[I].GetRotation(),U.Component[I].GetRotation(),T).GetNormalized(),
                FMath::Lerp(L.Component[I].GetLocation(),U.Component[I].GetLocation(),T),FVector::OneVector);
            if(Desired[I].ContainsNaN())return false;
        }
        // Explicit visual yaw-only diagnostic; no FHR/G-force product claim.
        // Preserve the approved head/neck length and neutral arm/hand transforms.
        if(!FMath::IsFinite(HeadYaw)||FMath::Abs(HeadYaw)>17.01)return false;
        if(FMath::Abs(HeadYaw)>1.e-8)
        {
            const int32 Neck=R.FindRawBoneIndex(FName(TEXT("neck"))),Head=R.FindRawBoneIndex(FName(TEXT("head")));
            if(Neck<0||Head<0||R.GetRawParentIndex(Head)!=Neck)return false;
            const FVector V=Desired[Head].GetLocation()-Desired[Neck].GetLocation();
            if(V.IsNearlyZero())return false;
            const FQuat NQ(V.GetSafeNormal(),FMath::DegreesToRadians(.25*HeadYaw));
            const FQuat HQ(FVector::UpVector,FMath::DegreesToRadians(HeadYaw));
            Desired[Neck].SetRotation((NQ*Desired[Neck].GetRotation()).GetNormalized());
            Desired[Head].SetLocation(Desired[Neck].GetLocation()+NQ.RotateVector(V));
            Desired[Head].SetRotation((HQ*Desired[Head].GetRotation()).GetNormalized());
        }
        for(int32 I=0;I<50;++I)
        {
            const int32 P=R.GetRawParentIndex(I);
            C->BoneSpaceTransforms[I]=P==INDEX_NONE?Desired[I]:Desired[I].GetRelativeTransform(Desired[P]);
        }
        if(ShiftSide>=0&&ShiftSide<2&&FMath::IsFinite(Curl)&&Curl>0.&&PaddleLocal[ShiftSide].Num()==3)
        {
            Curl=FMath::Clamp(Curl,0.,1.);
            for(int32 J=0;J<3;++J)
            {
                const int32 I=PaddleIndices[ShiftSide][J];const FTransform Old=C->BoneSpaceTransforms[I],New=PaddleLocal[ShiftSide][J];
                C->BoneSpaceTransforms[I]=FTransform(FQuat::Slerp(Old.GetRotation(),New.GetRotation(),Curl).GetNormalized(),
                    FMath::Lerp(Old.GetLocation(),New.GetLocation(),Curl),FVector::OneVector);
            }
        }
        C->MarkRefreshTransformDirty();C->RefreshBoneTransforms();C->MarkRenderDynamicDataDirty();
        return true;
    }
    bool FExactReplay::BindHidden(USceneComponent* Parent,USkeletalMesh* Asset,const FReplayIdentity& ID)
    {
        Remove();MaxRefErrorCm=MaxBoneReadbackCm=0.;ImportY=1.;
        if(!IsValid(Parent)||!Parent->GetOwner()||!Asset||Asset->GetPathName()!=ID.AssetObjectPath||
           !Parent->GetComponentScale().Equals(FVector::OneVector,.0001))return false;
        TArray<uint8> B;if(!ReadPrivate(ID.ReplayRelativePath,ID.ReplayFileFNV,512*1024,B))return false;
        FString Text;FFileHelper::BufferToString(Text,B.GetData(),B.Num());if(Text.IsEmpty())return false;
        TSharedPtr<FJsonObject> Root;if(!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Text),Root)||!Root.IsValid())return false;
        FString AssetSHA,PoseSHA;
        if(!Root->TryGetStringField(TEXT("asset_sha256"),AssetSHA)||AssetSHA!=ID.ReplayAssetSHA||
           !Root->TryGetStringField(TEXT("source_pose_sha256"),PoseSHA)||PoseSHA!=ID.ReplayPoseSHA)return false;
        const TArray<TSharedPtr<FJsonValue>> *Names=nullptr,*Parents=nullptr,*Rest=nullptr;
        const TSharedPtr<FJsonObject> *Samples=nullptr,*Sample=nullptr,*Pose=nullptr;
        if(!Root->TryGetArrayField(TEXT("bone_names"),Names)||!Root->TryGetArrayField(TEXT("parents"),Parents)||!Root->TryGetArrayField(TEXT("rest_positions_cm"),Rest)||
           Names->Num()!=50||Parents->Num()!=50||Rest->Num()!=50||!Root->TryGetObjectField(TEXT("samples"),Samples)||
           !(*Samples)->TryGetObjectField(ID.Sample.ToString(),Sample)||!(*Sample)->TryGetObjectField(TEXT("pose"),Pose)||(*Pose)->Values.Num()!=50)return false;
        const auto& R=Asset->GetRefSkeleton();if(R.GetRawBoneNum()!=50)return false;
        TArray<int32> SourceIndex;SourceIndex.Init(INDEX_NONE,50);
        TArray<FVector> SourceRest;SourceRest.SetNum(50);
        TArray<FTransform> Ref,Desired,Local;Ref.SetNum(50);Desired.SetNum(50);Local.SetNum(50);
        for(int32 I=0;I<50;++I)
        {
            FString Name,ParentName;const TArray<TSharedPtr<FJsonValue>>* V=nullptr;
            if(!(*Names)[I]->TryGetString(Name)||!(*Parents)[I]->TryGetString(ParentName)||!(*Rest)[I]->TryGetArray(V)||!V)return false;
            const int32 J=R.FindRawBoneIndex(FName(*Name));
            if(J<0||J>=50||SourceIndex[J]!=INDEX_NONE||!Vec(*V,SourceRest[J]))return false;
            SourceIndex[J]=I;const int32 P=R.GetRawParentIndex(J);
            if((P==INDEX_NONE&&!ParentName.IsEmpty())||(P!=INDEX_NONE&&R.GetRawRefBoneInfo()[P].Name!=FName(*ParentName)))return false;
        }
        double Plus=0.,Minus=0.;
        for(int32 I=0;I<50;++I)
        {
            const int32 P=R.GetRawParentIndex(I);const FTransform T=R.GetRawRefBonePose()[I];
            if(P>=I||SourceIndex[I]==INDEX_NONE||T.ContainsNaN()||!T.GetScale3D().Equals(FVector::OneVector,.0001))return false;
            Ref[I]=P==INDEX_NONE?T:T*Ref[P];
            Plus=FMath::Max(Plus,FVector::Distance(Ref[I].GetLocation(),SourceRest[I]));
            Minus=FMath::Max(Minus,FVector::Distance(Ref[I].GetLocation(),Reflect(SourceRest[I],-1.)));
        }
        ImportY=Plus<Minus?1.:-1.;MaxRefErrorCm=FMath::Min(Plus,Minus);if(MaxRefErrorCm>.05)return false;
        for(int32 I=0;I<50;++I)
        {
            FString Name;(*Names)[SourceIndex[I]]->TryGetString(Name);const TSharedPtr<FJsonObject>* E=nullptr;
            const TArray<TSharedPtr<FJsonValue>>* V=nullptr;FVector Pos;FQuat Q;
            if(!(*Pose)->TryGetObjectField(Name,E)||!E||!(*E)->TryGetArrayField(TEXT("position_cm"),V)||!V||!Vec(*V,Pos)||!Delta(**E,ImportY,Q))return false;
            Desired[I]=FTransform((Q*Ref[I].GetRotation()).GetNormalized(),Reflect(Pos,ImportY),FVector::OneVector);
            const int32 P=R.GetRawParentIndex(I);Local[I]=P==INDEX_NONE?Desired[I]:Desired[I].GetRelativeTransform(Desired[P]);
            if(Local[I].ContainsNaN())return false;
        }
        TArray<FAngleSample> Parsed;TArray<int32> ParsedIndex[2];TArray<FTransform> ParsedPaddle[2];
        if(ID.bAngleDrive)
        {
            if((*Samples)->Values.Num()<2||(*Samples)->Values.Num()>120)return false;
            for(const auto& Pair:(*Samples)->Values)
            {
                const auto Obj=Pair.Value->AsObject();
                const TSharedPtr<FJsonObject>* Poses=nullptr;
                double Degrees=0.;
                if(!Obj.IsValid()||!Obj->TryGetNumberField(TEXT("degrees"),Degrees)||!FMath::IsFinite(Degrees)||
                    FMath::Abs(Degrees)>66.||!Obj->TryGetObjectField(TEXT("pose"),Poses)||(*Poses)->Values.Num()!=50)return false;
                auto& S=Parsed.AddDefaulted_GetRef();S.Degrees=Degrees;S.Component.SetNum(50);
                for(int32 I=0;I<50;++I)
                {
                    FString Name;(*Names)[SourceIndex[I]]->TryGetString(Name);const TSharedPtr<FJsonObject>* E=nullptr;
                    const TArray<TSharedPtr<FJsonValue>>* V=nullptr;FVector Pos;FQuat Q;
                    if(!(*Poses)->TryGetObjectField(Name,E)||!E||!(*E)->TryGetArrayField(TEXT("position_cm"),V)||!V||
                        !Vec(*V,Pos)||!Delta(**E,ImportY,Q))return false;
                    S.Component[I]=FTransform((Q*Ref[I].GetRotation()).GetNormalized(),Reflect(Pos,ImportY),FVector::OneVector);
                }
            }
            Parsed.Sort([](const FAngleSample& A,const FAngleSample& B){return A.Degrees<B.Degrees;});
            const TSharedPtr<FJsonObject>* Paddles=nullptr;
            if(Root->TryGetObjectField(TEXT("paddle"),Paddles))
            {
                for(int32 Side=0;Side<2;++Side)
                {
                    const TSharedPtr<FJsonObject>* PS=nullptr;
                    if(!(*Paddles)->TryGetObjectField(FString::FromInt(Side),PS)||(*PS)->Values.Num()!=4)return false;
                    const TCHAR* Suffix=Side?TEXT("R"):TEXT("L");
                    FTransform Previous;int32 PreviousID=INDEX_NONE;
                    for(int32 J=0;J<4;++J)
                    {
                        const FString Name=J==0?FString::Printf(TEXT("hand_%s"),Suffix):FString::Printf(TEXT("finger_3_%d_%s"),J,Suffix);
                        const int32 I=R.FindRawBoneIndex(FName(*Name));const TSharedPtr<FJsonObject>* E=nullptr;
                        const TArray<TSharedPtr<FJsonValue>>* V=nullptr;FVector Pos;FQuat Q;
                        if(I<0||I>=50||!(*PS)->TryGetObjectField(Name,E)||!E||!(*E)->TryGetArrayField(TEXT("position_cm"),V)||!V||
                            !Vec(*V,Pos)||!Delta(**E,ImportY,Q))return false;
                        const FTransform D((Q*Ref[I].GetRotation()).GetNormalized(),Reflect(Pos,ImportY),FVector::OneVector);
                        if(J>0)
                        {
                            if(R.GetRawParentIndex(I)!=PreviousID)return false;
                            ParsedIndex[Side].Add(I);ParsedPaddle[Side].Add(D.GetRelativeTransform(Previous));
                        }
                        Previous=D;PreviousID=I;
                    }
                }
            }
        }
        // Complete exact inventory, not a second per-class avatar or unordered
        // index assumption. All unrequested morphs are explicitly zero.
        const auto& Morphs=Asset->GetMorphTargets();if(Morphs.Num()!=ID.CompleteMorphNames.Num()||Morphs.IsEmpty())return false;
        TArray<float> Weights;Weights.Init(0.f,Morphs.Num());TSet<FName> Seen;
        for(int32 I=0;I<Morphs.Num();++I)
        {
            if(!Morphs[I])return false;const FName N=Morphs[I]->GetFName();
            if(Seen.Contains(N)||!ID.CompleteMorphNames.Contains(N))return false;Seen.Add(N);
            if(const auto* W=ID.ActiveMorphWeights.Find(N))
            {
                if(!FMath::IsFinite(*W)||*W<0.||*W>1.)return false;
                Weights[I]=float(*W);
            }
        }
        for(const auto& Pair:ID.ActiveMorphWeights)if(!Seen.Contains(Pair.Key))return false;
        auto* Owner=Parent->GetOwner();auto* C=NewObject<UPoseableMeshComponent>(Owner);Owner->AddInstanceComponent(C);
        C->SetupAttachment(Parent);C->SetRelativeTransform(FTransform(FQuat::Identity,FVector::ZeroVector,FVector(1.,ImportY,1.)));
        C->SetSkinnedAssetAndUpdate(Asset);C->SetCollisionEnabled(ECollisionEnabled::NoCollision);C->SetGenerateOverlapEvents(false);C->SetCastShadow(false);
        C->SetForcedLOD(OfficialDriverRuntime::Enabled()?0:1);C->SetVisibility(false);C->RegisterComponent();
        if(C->BoneSpaceTransforms.Num()!=50){C->DestroyComponent();return false;}
        C->BoneSpaceTransforms=Local;C->MorphTargetWeights=Weights;C->ActiveMorphTargets.Reset();
        for(int32 I=0;I<Morphs.Num();++I)if(Weights[I]>0.)C->ActiveMorphTargets.Add(Morphs[I].Get(),I);
        C->MarkRefreshTransformDirty();C->RefreshBoneTransforms();C->MarkRenderDynamicDataDirty();
        const auto& Read=C->GetComponentSpaceTransforms();if(Read.Num()!=50){C->DestroyComponent();return false;}
        for(int32 I=0;I<50;++I)
        {
            MaxBoneReadbackCm=FMath::Max(MaxBoneReadbackCm,FVector::Distance(Read[I].GetLocation(),Desired[I].GetLocation()));
            if(Read[I].ContainsNaN()||Read[I].GetRotation().AngularDistance(Desired[I].GetRotation())>.001){C->DestroyComponent();return false;}
        }
        if(MaxBoneReadbackCm>.01){C->DestroyComponent();return false;}
        if(ID.bAngleDrive)
        {
            // Light diagnostic glove material makes the accepted grip visible
            // against the black wheel. Does not mutate the source asset.
            auto* White=LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/DriverRedesign20261229/TextileProof/Materials/Boot_Suede_WhiteCandidate.Boot_Suede_WhiteCandidate"));
            if(White&&C->GetNumMaterials()==8)C->SetMaterial(3,White);
        }
        Mesh=C;AngleSamples=MoveTemp(Parsed);for(int32 I=0;I<2;++I){PaddleIndices[I]=MoveTemp(ParsedIndex[I]);PaddleLocal[I]=MoveTemp(ParsedPaddle[I]);}UE_LOG(LogTemp,Display,TEXT("CC0Formula replay hidden sample=%s ref_cm=%.9f bone_cm=%.9f active=%d"),*ID.Sample.ToString(),MaxRefErrorCm,MaxBoneReadbackCm,C->ActiveMorphTargets.Num());
        return true;
    }
}
