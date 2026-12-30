#include "CC0DriverReplayDiagnostic.h"
#if !UE_BUILD_SHIPPING
#include "Components/PoseableMeshComponent.h"
#include "Components/StaticMeshComponent.h"
#include "Engine/SkeletalMesh.h"
#include "Animation/MorphTarget.h"
#include "GameFramework/Actor.h"
#include "Dom/JsonObject.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "Rendering/SkeletalMeshRenderData.h"
#include "SkeletalRenderPublic.h"
#include "Serialization/BufferArchive.h"
#include "DriverLODMetadata.h"
#include "Misc/CommandLine.h"
#include "Misc/Parse.h"

namespace
{
#if WITH_EDITOR
    // Explicit private duplicated asset, no regeneration, mutation or product
    // binding. Real render-buffer and per-morph sparse deltas, not settings only.
    bool ReportCC0LOD(USkeletalMesh* Original)
    {
        auto* Proof=LoadObject<USkeletalMesh>(nullptr,TEXT("/Game/DriverRedesign20261229/OfficialCC0FinalLODProof/DriverAdultOfficialLODProof.DriverAdultOfficialLODProof"));
        const auto* D=Proof?Proof->GetResourceForRendering():nullptr;
        const auto* O=Original?Original->GetResourceForRendering():nullptr;
        if(!D||!O||D->LODRenderData.Num()!=3||O->LODRenderData.Num()!=1)
        {UE_LOG(LogTemp,Error,TEXT("CC0LODNative missing or invalid LOD counts"));return false;}
        const bool Base=DriverLODMetadata::BaseEqual(Original,Proof);
        bool Materials=Original->GetMaterials().Num()==Proof->GetMaterials().Num();
        if(Materials)for(int32 I=0;I<Original->GetMaterials().Num();++I)
        {
            const auto& A=Original->GetMaterials()[I];const auto& B=Proof->GetMaterials()[I];
            Materials&=A.MaterialSlotName==B.MaterialSlotName&&A.MaterialInterface==B.MaterialInterface;
        }
        bool OK=Base&&Materials&&Proof->GetRefSkeleton().GetNum()==50;
        const int32 Limits[]={33444,9800,1900};
        const double Screen[]={-1.,.19,.055},Hysteresis[]={-1.,.02,.01};
        int32 Last=MAX_int32;
        UE_LOG(LogTemp,Display,TEXT("CC0LODNative base_equal=%d materials_equal=%d bones=%d"),Base?1:0,Materials?1:0,Proof->GetRefSkeleton().GetNum());
        for(int32 L=0;L<3;++L)
        {
            const auto& R=D->LODRenderData[L];const auto* Info=Proof->GetLODInfo(L);
            int32 Tri=0;FString Sections;
            for(const auto& S:R.RenderSections){Tri+=S.NumTriangles;Sections+=FString::Printf(TEXT("%d:%d,"),int32(S.MaterialIndex),int32(S.NumTriangles));}
            const bool SizeOK=Tri>0&&Tri<=Limits[L]&&Tri<Last&&(L!=0||Tri==Limits[0])&&
                (L==0||(Info&&FMath::Abs(Info->ScreenSize.Default-Screen[L])<1.e-6&&FMath::Abs(Info->LODHysteresis-Hysteresis[L])<1.e-6));
            Last=Tri;OK&=SizeOK;
            UE_LOG(LogTemp,Display,TEXT("CC0LODNative lod=%d triangles=%d vertices=%u screen=%.8f hysteresis=%.8f sections=%s size_ok=%d"),
                L,Tri,R.GetNumVertices(),Info?Info->ScreenSize.Default:-1.,Info?Info->LODHysteresis:-1.,*Sections,SizeOK?1:0);
        }
        const TCHAR* Names[]={TEXT("CrestHipSeated15"),TEXT("CrestBrakeDelta"),TEXT("CrestGasDelta")};
        const auto Find=[](USkeletalMesh* M,const FName& Name)->UMorphTarget*
        {
            for(const auto& T:M->GetMorphTargets())if(T&&T->GetFName()==Name)return T.Get();
            return nullptr;
        };
        OK&=Original->GetMorphTargets().Num()==3&&Proof->GetMorphTargets().Num()==3;
        for(const TCHAR* Name:Names)
        {
            auto* A=Find(Original,FName(Name));auto* B=Find(Proof,FName(Name));
            if(!A||!B){OK=false;UE_LOG(LogTemp,Error,TEXT("CC0LODNative morph missing %s"),Name);continue;}
            const auto X=A->GetMorphTargetDeltas(0),Y=B->GetMorphTargetDeltas(0);
            bool Equal=X.Num()==Y.Num()&&X.Num()>0;
            if(Equal)for(int32 I=0;I<X.Num();++I)
                if(X[I].SourceIdx!=Y[I].SourceIdx||X[I].PositionDelta!=Y[I].PositionDelta||X[I].TangentZDelta!=Y[I].TangentZDelta){Equal=false;break;}
            OK&=Equal;
            for(int32 L=0;L<3;++L)
            {
                const int32 Count=B->GetNumDeltasForLOD(L);
                const auto Deltas=B->GetMorphTargetDeltas(L);
                bool Valid=Count>0&&B->HasDataForLOD(L)&&Deltas.Num()==Count;
                for(const auto& Delta:Deltas)
                    if(Delta.SourceIdx>=D->LODRenderData[L].GetNumVertices()||Delta.PositionDelta.ContainsNaN()||Delta.TangentZDelta.ContainsNaN()){Valid=false;break;}
                OK&=Valid;
                UE_LOG(LogTemp,Display,TEXT("CC0LODNative morph=%s lod=%d deltas=%d has=%d valid=%d lod0_exact=%d"),
                    Name,L,Count,B->HasDataForLOD(L)?1:0,Valid?1:0,Equal?1:0);
            }
        }
        UE_LOG(LogTemp,Display,TEXT("CC0LODNative final_pass=%d"),OK?1:0);
        return OK;
    }
#endif
    bool Vec(const TArray<TSharedPtr<FJsonValue>>& A,FVector& V)
    {
        if(A.Num()!=3)return false;
        for(int32 I=0;I<3;++I)
        {
            double X=0.;
            if(!A[I].IsValid()||!A[I]->TryGetNumber(X)||!FMath::IsFinite(X))return false;
            V[I]=X;
        }
        return true;
    }
    bool ReadVec(const FJsonObject& O,const TCHAR* Key,FVector& Out)
    {
        const TArray<TSharedPtr<FJsonValue>>* A=nullptr;
        return O.TryGetArrayField(Key,A)&&A&&Vec(*A,Out);
    }
    FVector Reflect(const FVector& V,double YSign){return FVector(V.X,YSign*V.Y,V.Z);}
    bool Delta(const FJsonObject& O,double YSign,FQuat& Out)
    {
        const TArray<TSharedPtr<FJsonValue>>* A=nullptr;
        if(!O.TryGetArrayField(TEXT("rotation_from_reference"),A)||!A||A->Num()!=3)return false;
        FVector Rows[3];
        for(int32 I=0;I<3;++I)
        {
            const TArray<TSharedPtr<FJsonValue>>* Row=nullptr;
            if(!(*A)[I]->TryGetArray(Row)||!Row||!Vec(*Row,Rows[I]))return false;
        }
        // JSON rotations are column-vector left-applied; UE FMatrix rows are
        // basis vectors. Conjugate by actual measured import parity S R S.
        const FVector X(Rows[0].X,YSign*Rows[1].X,Rows[2].X);
        const FVector Y(YSign*Rows[0].Y,Rows[1].Y,YSign*Rows[2].Y);
        const FVector Z(Rows[0].Z,YSign*Rows[1].Z,Rows[2].Z);
        if(FMath::Abs(X.SizeSquared()-1.)>1.e-5||FMath::Abs(Y.SizeSquared()-1.)>1.e-5||
           FMath::Abs(Z.SizeSquared()-1.)>1.e-5||FMath::Abs(X.Dot(Y))>1.e-5||
           FMath::Abs(Y.Dot(Z))>1.e-5||FMath::Abs(Z.Dot(X))>1.e-5||
           FVector::CrossProduct(X,Y).Dot(Z)<.99999)return false;
        const FMatrix M(FPlane(X,0.),FPlane(Y,0.),FPlane(Z,0.),FPlane(0.,0.,0.,1.));
        Out=FQuat(M).GetNormalized();
        return !Out.ContainsNaN();
    }
}
#if WITH_EDITOR
void ReportCC0PrivateLOD()
{
    // V9 final proof duplicate. Independent of the replay binding.
    auto* Original=LoadObject<USkeletalMesh>(nullptr,TEXT("/Game/DriverRedesign20261229/OfficialCC0Final/DriverAdultOfficial.DriverAdultOfficial"));
    ReportCC0LOD(Original);
}
#endif
UPoseableMeshComponent* FCC0DriverReplayDiagnostic::Get() const {return Mesh.Get();}
bool FCC0DriverReplayDiagnostic::WriteNativeSkin(const FString& Path) const
{
    auto* C=Mesh.Get();
    if(!C||!C->GetAttachParent())return false;
    FString Full=FPaths::ConvertRelativePathToFull(Path);FPaths::NormalizeFilename(Full);FPaths::CollapseRelativeDirectories(Full);
    FString Root=FPaths::ConvertRelativePathToFull(FPaths::ProjectDir()/TEXT("../target"));
    FPaths::NormalizeDirectoryName(Root);FPaths::CollapseRelativeDirectories(Root);
    if(!Full.StartsWith(Root+TEXT("/"),ESearchCase::IgnoreCase))return false;
    const auto* Asset=Cast<USkeletalMesh>(C->GetSkinnedAsset());
    const auto* Data=Asset?Asset->GetResourceForRendering():nullptr;
    if(!Data||Data->LODRenderData.IsEmpty())return false;
    const auto& LOD=Data->LODRenderData[0];
    TArray<FFinalSkinVertex> Vertices;C->GetCPUSkinnedVertices(Vertices,0);
    TArray<uint32> Indices;LOD.MultiSizeIndexContainer.GetIndexBuffer(Indices);
    if(Vertices.Num()!=21486||Indices.IsEmpty()||Indices.Num()%3)return false;
    FBufferArchive A;
    uint32 Magic=0x304F4343,Version=1;int32 NV=Vertices.Num(),NI=Indices.Num();
    A<<Magic;A<<Version;A<<NV;A<<NI;
    const FTransform Model=C->GetComponentTransform(),Mount=C->GetAttachParent()->GetComponentTransform();
    // Actual post-ReadModelProfiles frame, not the pre-Bind inverse wheelbase
    // correction. A product-mode non-unit parent invalidates physical cm.
    const FVector Scale=Mount.GetScale3D();
    UE_LOG(LogTemp,Display,TEXT("CC0 native actual parent scale=%s model_scale=%s"),*Scale.ToString(),*Model.GetScale3D().ToString());
    if(!Scale.Equals(FVector::OneVector,.0001)||!Model.GetScale3D().GetAbs().Equals(FVector::OneVector,.0001))return false;
    for(const auto& V:Vertices)
    {
        const FVector P=Mount.InverseTransformPosition(Model.TransformPosition(FVector(V.Position)));
        if(P.ContainsNaN())return false;
        float X=float(P.X),Y=float(P.Y),Z=float(P.Z);A<<X;A<<Y;A<<Z;
    }
    for(uint32 I:Indices){if(I>=uint32(NV))return false;A<<I;}
    const bool bOK=FFileHelper::SaveArrayToFile(A,*Full);
    UE_LOG(LogTemp,Display,TEXT("CC0 native CPU skin morph-aware vertices=%d indices=%d active=%d saved=%d path=%s"),
        NV,NI,C->ActiveMorphTargets.Num(),bOK?1:0,*Full);
    return bOK;
}
void FCC0DriverReplayDiagnostic::Remove()
{
    if(auto* C=Mesh.Get())C->DestroyComponent();
    Mesh.Reset();
}
bool FCC0DriverReplayDiagnostic::Bind(UStaticMeshComponent* VehicleParent,const FString& Sample)
{
    Remove();Brake=Gas=MaxBoneReadbackCm=MaxRefErrorCm=0.;
    if(!IsValid(VehicleParent)||!VehicleParent->GetOwner())return false;
    if(Sample!=TEXT("neutral")&&Sample!=TEXT("brake")&&Sample!=TEXT("gas")&&
       Sample!=TEXT("brake_mid")&&Sample!=TEXT("gas_mid")&&Sample!=TEXT("overlap1532"))return false;
    const FString Path=FPaths::ConvertRelativePathToFull(FPaths::ProjectDir()/TEXT("../target/driver-redesign-20261229/official-base-human-cc0/cc0-crest-native-diagnostic-replay.json"));
    FString Text;
    if(!FFileHelper::LoadFileToString(Text,*Path)||Text.Len()>512*1024)return false;
    TSharedPtr<FJsonObject> Root;
    if(!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Text),Root)||!Root.IsValid())return false;
    FString SourceId,PoseId;
    if(!Root->TryGetStringField(TEXT("asset_sha256"),SourceId)||
       SourceId!=TEXT("6c505106016803bd5c8a074efa955703ea82213ef24bf35683671632ca5a1240")||
       !Root->TryGetStringField(TEXT("source_pose_sha256"),PoseId)||
       PoseId!=TEXT("15992d126335f44df5e12dc98138cdd09cf6dfa002622c61c0dcf96ececda64c"))return false;
    const TArray<TSharedPtr<FJsonValue>> *Names=nullptr,*Parents=nullptr,*Rest=nullptr;
    const TSharedPtr<FJsonObject> *Samples=nullptr,*Selected=nullptr,*Pose=nullptr;
    if(!Root->TryGetArrayField(TEXT("bone_names"),Names)||!Root->TryGetArrayField(TEXT("parents"),Parents)||
       !Root->TryGetArrayField(TEXT("rest_positions_cm"),Rest)||Names->Num()!=50||Parents->Num()!=50||Rest->Num()!=50||
       !Root->TryGetObjectField(TEXT("samples"),Samples)||!(*Samples)->TryGetObjectField(Sample,Selected)||
       !(*Selected)->TryGetObjectField(TEXT("pose"),Pose)||(*Pose)->Values.Num()!=50||
       !(*Selected)->TryGetNumberField(TEXT("pressure_brake"),Brake)||!(*Selected)->TryGetNumberField(TEXT("pressure_gas"),Gas)||
       !FMath::IsFinite(Brake)||!FMath::IsFinite(Gas)||Brake<0.||Gas<0.||Brake>1.||Gas>1.)return false;
    USkeletalMesh* Asset=LoadObject<USkeletalMesh>(nullptr,TEXT("/Game/DriverRedesign20261229/OfficialCC0Final/DriverAdultOfficial.DriverAdultOfficial"));
    if(!Asset)return false;
    const auto& R=Asset->GetRefSkeleton();const int32 N=R.GetRawBoneNum();
    if(N!=50)return false;
    TArray<FTransform> Ref,Desired,Local;Ref.SetNum(N);Desired.SetNum(N);Local.SetNum(N);
    TArray<int32> SourceIndex;SourceIndex.Init(INDEX_NONE,N);
    TArray<FVector> SourceRest;SourceRest.SetNum(N);
    for(int32 I=0;I<N;++I)
    {
        FString Name,Parent;
        const TArray<TSharedPtr<FJsonValue>>* RV=nullptr;
        if(!(*Names)[I]->TryGetString(Name)||!(*Parents)[I]->TryGetString(Parent)||
           !(*Rest)[I]->TryGetArray(RV)||!RV)return false;
        const int32 B=R.FindRawBoneIndex(FName(*Name));
        if(B<0||B>=N||SourceIndex[B]!=INDEX_NONE||!Vec(*RV,SourceRest[B]))return false;
        SourceIndex[B]=I;
        const int32 P=R.GetRawParentIndex(B);
        if((P==INDEX_NONE&&!Parent.IsEmpty())||(P!=INDEX_NONE&&R.GetRawRefBoneInfo()[P].Name!=FName(*Parent)))return false;
    }
    double ErrorPlus=0.,ErrorMinus=0.;
    for(int32 B=0;B<N;++B)
    {
        if(SourceIndex[B]==INDEX_NONE)return false;
        const int32 P=R.GetRawParentIndex(B);
        if(P>=B)return false;
        const FTransform T=R.GetRawRefBonePose()[B];
        if(T.ContainsNaN()||!T.GetScale3D().Equals(FVector::OneVector,.0001))return false;
        Ref[B]=P==INDEX_NONE?T:T*Ref[P];
        ErrorPlus=FMath::Max(ErrorPlus,FVector::Distance(Ref[B].GetTranslation(),SourceRest[B]));
        ErrorMinus=FMath::Max(ErrorMinus,FVector::Distance(Ref[B].GetTranslation(),Reflect(SourceRest[B],-1.)));
    }
    const double YSign=ErrorPlus<ErrorMinus?1.:-1.;
    MaxRefErrorCm=FMath::Min(ErrorPlus,ErrorMinus);
    if(MaxRefErrorCm>.05)return false; // never guess a different import frame
    for(int32 B=0;B<N;++B)
    {
        FString Name;
        (*Names)[SourceIndex[B]]->TryGetString(Name);
        const TSharedPtr<FJsonObject>* Entry=nullptr;FVector Position;FQuat D;
        if(!(*Pose)->TryGetObjectField(Name,Entry)||!Entry||!ReadVec(**Entry,TEXT("position_cm"),Position)||!Delta(**Entry,YSign,D))return false;
        // Delta left-multiplies the imported component rest orientation, so
        // importer-specific bone-local axis choices cancel from skinning.
        Desired[B]=FTransform((D*Ref[B].GetRotation()).GetNormalized(),Reflect(Position,YSign),FVector::OneVector);
        const int32 P=R.GetRawParentIndex(B);
        Local[B]=P==INDEX_NONE?Desired[B]:Desired[B].GetRelativeTransform(Desired[P]);
        if(Local[B].ContainsNaN())return false;
    }
    int32 Neutral=INDEX_NONE,BrakeIndex=INDEX_NONE,GasIndex=INDEX_NONE;
    const auto& Morphs=Asset->GetMorphTargets();
    if(Morphs.Num()!=3)return false;
    for(int32 I=0;I<Morphs.Num();++I)
    {
        if(!Morphs[I])return false;
        const FName Name=Morphs[I]->GetFName();
        if(Name==FName(TEXT("CrestHipSeated15")))Neutral=I;
        else if(Name==FName(TEXT("CrestBrakeDelta")))BrakeIndex=I;
        else if(Name==FName(TEXT("CrestGasDelta")))GasIndex=I;
        else return false;
    }
    if(Neutral==INDEX_NONE||BrakeIndex==INDEX_NONE||GasIndex==INDEX_NONE)return false;
    auto* Owner=VehicleParent->GetOwner();auto* C=NewObject<UPoseableMeshComponent>(Owner);
    Owner->AddInstanceComponent(C);C->SetupAttachment(VehicleParent);
    C->SetRelativeTransform(FTransform(FQuat::Identity,FVector::ZeroVector,FVector(1.,YSign,1.)));
    C->SetSkinnedAssetAndUpdate(Asset);C->SetCollisionEnabled(ECollisionEnabled::NoCollision);
    C->SetGenerateOverlapEvents(false);C->SetCastShadow(false);C->SetForcedLOD(1);
    C->SetVisibility(false);C->RegisterComponent();
    if(C->BoneSpaceTransforms.Num()!=N){C->DestroyComponent();return false;}
    // UE 5.8 UPoseableMeshComponent::RefreshBoneTransforms fills component
    // transforms and marks render data dirty; SendRenderDynamicData passes
    // ActiveMorphTargets + MorphTargetWeights to MeshObject::Update.
    C->BoneSpaceTransforms=Local;C->MorphTargetWeights.Init(0.f,Morphs.Num());C->ActiveMorphTargets.Reset();
    const auto Activate=[&](int32 I,double Value)
    {
        C->MorphTargetWeights[I]=static_cast<float>(Value);
        if(Value>0.)C->ActiveMorphTargets.Add(Morphs[I].Get(),I);
    };
    Activate(Neutral,1.);Activate(BrakeIndex,Brake);Activate(GasIndex,Gas);
    C->MarkRefreshTransformDirty();C->RefreshBoneTransforms();C->MarkRenderDynamicDataDirty();
    const auto& Read=C->GetComponentSpaceTransforms();
    if(Read.Num()!=N){C->DestroyComponent();return false;}
    for(int32 B=0;B<N;++B)
    {
        MaxBoneReadbackCm=FMath::Max(MaxBoneReadbackCm,FVector::Distance(Read[B].GetLocation(),Desired[B].GetLocation()));
        if(Read[B].ContainsNaN()||Read[B].GetRotation().AngularDistance(Desired[B].GetRotation())>.001)
        {C->DestroyComponent();return false;}
    }
    if(MaxBoneReadbackCm>.01){C->DestroyComponent();return false;}
    Mesh=C;C->SetVisibility(true);
    UE_LOG(LogTemp,Display,TEXT("CC0DriverReplayDiagnostic sample=%s brake=%.9f gas=%.9f import_y=%g ref_cm=%.9f bone_cm=%.9f morph_active=%d"),
        *Sample,Brake,Gas,YSign,MaxRefErrorCm,MaxBoneReadbackCm,C->ActiveMorphTargets.Num());
    return true;
}
#endif
