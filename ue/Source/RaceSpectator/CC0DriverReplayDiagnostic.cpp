#include "CC0DriverReplayDiagnostic.h"
#include "OfficialDriverRuntime.h"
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
#include "Materials/MaterialInstanceConstant.h"

namespace
{
#if WITH_EDITOR
    // Explicit private duplicated asset, no regeneration, mutation or product
    // binding. Real render-buffer and per-morph sparse deltas, not settings only.
    bool ReportCC0LOD(USkeletalMesh* Original,bool bFormulaGrip=false)
    {
        auto* Proof=LoadObject<USkeletalMesh>(nullptr,bFormulaGrip?TEXT("/Game/DriverRedesign20261229/OfficialCC0FormulaGripV2LODProof/DriverAdultOfficialLODProof.DriverAdultOfficialLODProof"):TEXT("/Game/DriverRedesign20261229/OfficialCC0FinalLODProof/DriverAdultOfficialLODProof.DriverAdultOfficialLODProof"));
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
        const int32 Limits[]={bFormulaGrip?32990:33444,9800,1900};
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
        const TCHAR* Names[]={TEXT("CrestHipSeated15"),TEXT("CrestBrakeDelta"),TEXT("CrestGasDelta"),TEXT("FormulaRaisedNeutral")};
        const auto Find=[](USkeletalMesh* M,const FName& Name)->UMorphTarget*
        {
            for(const auto& T:M->GetMorphTargets())if(T&&T->GetFName()==Name)return T.Get();
            return nullptr;
        };
        const int32 ExpectedMorphs=bFormulaGrip?4:3;
        OK&=Original->GetMorphTargets().Num()==ExpectedMorphs&&Proof->GetMorphTargets().Num()==ExpectedMorphs;
        for(int32 M=0;M<ExpectedMorphs;++M)
        {
            const TCHAR* Name=Names[M];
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
    struct FCC0PedalBaseline
    {
        TArray<FTransform> Neutral,TeamGrip;
        double ImportY=1.;
        bool bTeamPreview=false;int64 LastPreviewFrame=INDEX_NONE;
        FVector TeamWheel=FVector::ZeroVector,TeamScale=FVector::ZeroVector;
        int32 Morph[3]={INDEX_NONE,INDEX_NONE,INDEX_NONE};
    };
    // Explicit QA only; one bound sample actor, never a product allocation.
    TMap<TWeakObjectPtr<UPoseableMeshComponent>,FCC0PedalBaseline> PedalBaselines;
    struct FCrestPedalCalibration
    {
        FVector Heel;
        double First,ThetaFirst,ThetaMid,ThetaFull,Lift;
    };
    // Exact prior neutral, observed overlap1532, .5 and 1.0 physical
    // shoe-to-finite-pedal contacts. Additional 14 independent pressures all
    // signed gap -0.0451..-0.05946 cm and actual whole-pedal crossings 0.
    const FCrestPedalCalibration PedalCalibration[]={
        {FVector(28.582420263973543,-39.045866108982736,11.767729076203784),.08959248667298866,.9493344824973905,4.594342126357637,8.98989682795857,.10907497042707553},
        {FVector(28.583797970820875,-17.928445911351034,11.768883345562932),.16778764493053,2.3934864167260477,6.795328931309805,13.345866790908763,.10792070106792756}
    };
    // Explicit private material-only A/B. No USkeletalMesh asset mutation,
    // no product/default material substitution, no geometry or helmet change.
    bool ApplyCC0MaterialProof(UPoseableMeshComponent* C,USkeletalMesh* Asset,const FString& Variant)
    {
        if(!C||!Asset||(Variant!=TEXT("white")))return false;
        if(Asset->GetPathName()!=TEXT("/Game/DriverRedesign20261229/OfficialCC0Final/DriverAdultOfficial.DriverAdultOfficial"))return false;
        const TCHAR* OriginalNames[]={TEXT("Graphite_Aramid"),TEXT("Scarlet_Aramid"),TEXT("Helmet_Trim"),TEXT("Glove_Leather"),
                                      TEXT("Boot_Suede"),TEXT("Boot_Rubber"),TEXT("Helmet_Ceramic"),TEXT("Dark_Visor")};
        const auto& Materials=Asset->GetMaterials();
        if(Materials.Num()!=8||C->GetNumMaterials()!=8)return false;
        const FString OriginalFolder=TEXT("/Game/DriverRedesign20261229/OfficialCC0Final/single-178-clothed-official-revised-v9/Materials/");
        for(int32 I=0;I<8;++I)
        {
            const auto& M=Materials[I];auto* Current=C->GetMaterial(I);
            const FString Expected=OriginalFolder+OriginalNames[I]+TEXT(".")+OriginalNames[I];
            if(M.MaterialSlotName!=FName(OriginalNames[I])||!Current||Current!=M.MaterialInterface||Current->GetPathName()!=Expected)
            {
                UE_LOG(LogTemp,Error,TEXT("CC0MaterialProof original mismatch slot=%d expected=%s actual=%s"),I,*Expected,Current?*Current->GetPathName():TEXT("null"));
                return false;
            }
        }
        // Private generated MIC paths pinned after actual asset import.
        const FString Folder=TEXT("/Game/DriverRedesign20261229/TextileProof/Materials/");
        const TCHAR* NewNames[]={TEXT("Graphite_Aramid_MatteCandidate"),TEXT("Scarlet_Aramid_MatteCandidate"),TEXT("Boot_Suede_WhiteCandidate"),
                                TEXT("Boot_Rubber_WhiteCandidate")};
        const int32 Slots[]={0,1,4,5};
        UMaterialInterface* Old[4]{};UMaterialInstanceConstant* New[4]{};
        // Load all 4 before touching any instance override. Exact path
        // and expected material-instance type, not arbitrary user content.
        for(int32 I=0;I<4;++I)
        {
            Old[I]=C->GetMaterial(Slots[I]);
            const FString Path=Folder+NewNames[I]+TEXT(".")+NewNames[I];
            New[I]=LoadObject<UMaterialInstanceConstant>(nullptr,*Path);
            if(!New[I]||New[I]->GetPathName()!=Path)
            {
                UE_LOG(LogTemp,Error,TEXT("CC0MaterialProof replacement missing variant=%s slot=%d asset=%s; originals retained"),*Variant,Slots[I],*Path);
                return false;
            }
        }
        for(int32 I=0;I<4;++I)C->SetMaterial(Slots[I],New[I]);
        bool OK=true;
        for(int32 I=0;I<4;++I)OK&=C->GetMaterial(Slots[I])==New[I];
        for(int32 I:{2,3,6,7})OK&=C->GetMaterial(I)==Materials[I].MaterialInterface;
        if(!OK)
        {
            for(int32 I=0;I<4;++I)C->SetMaterial(Slots[I],Old[I]);
            UE_LOG(LogTemp,Error,TEXT("CC0MaterialProof atomic rollback variant=%s"),*Variant);return false;
        }
        for(int32 I=0;I<4;++I)
            UE_LOG(LogTemp,Display,TEXT("CC0MaterialProof variant=%s slot=%d old=%s new=%s"),*Variant,Slots[I],*Old[I]->GetPathName(),*New[I]->GetPathName());
        UE_LOG(LogTemp,Display,TEXT("CC0MaterialProof final_pass=1 variant=%s slots=0,1,4,5 untouched=2,3,6,7"),*Variant);
        return true;
    }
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
    const bool bGrip=FParse::Param(FCommandLine::Get(),TEXT("SimAppCC0FormulaGripLODProof"));
    auto* Original=LoadObject<USkeletalMesh>(nullptr,bGrip?TEXT("/Game/DriverRedesign20261229/OfficialCC0FormulaApprovedGripV2Diagnostic/DriverAdultOfficial.DriverAdultOfficial"):TEXT("/Game/DriverRedesign20261229/OfficialCC0Final/DriverAdultOfficial.DriverAdultOfficial"));
    ReportCC0LOD(Original,bGrip);
}
#endif
UPoseableMeshComponent* FCC0DriverReplayDiagnostic::Get() const {return Mesh.Get();}
#if !UE_BUILD_SHIPPING && WITH_EDITOR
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
    if(Vertices.Num()!=LOD.GetNumVertices()||Indices.Num()!=(OfficialDriverRuntime::Enabled()?32990:33444)*3)return false;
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
#else
bool FCC0DriverReplayDiagnostic::WriteNativeSkin(const FString&) const{return false;}
#endif

void FCC0DriverReplayDiagnostic::Remove()
{
    if(auto* C=Mesh.Get()){PedalBaselines.Remove(TWeakObjectPtr<UPoseableMeshComponent>(C));C->DestroyComponent();}
    Mesh.Reset();
}
bool FCC0DriverReplayDiagnostic::Bind(UStaticMeshComponent* VehicleParent,const FString& Sample)
{
    Remove();Brake=Gas=MaxBoneReadbackCm=MaxRefErrorCm=0.;
    if(!IsValid(VehicleParent)||!VehicleParent->GetOwner())return false;
    if(Sample!=TEXT("neutral")&&Sample!=TEXT("brake")&&Sample!=TEXT("gas")&&
       Sample!=TEXT("brake_mid")&&Sample!=TEXT("gas_mid")&&Sample!=TEXT("overlap1532"))return false;
    const bool bConnected=OfficialDriverRuntime::Enabled();
    const FString Path=OfficialDriverRuntime::DataRoot()/(bConnected?TEXT("driver-redesign-20261229/official-base-human-cc0/cc0-crest-connected-hand-replay.json"):TEXT("driver-redesign-20261229/official-base-human-cc0/cc0-crest-native-diagnostic-replay.json"));
    FString Text;
    if(!FFileHelper::LoadFileToString(Text,*Path)||Text.Len()>512*1024)return false;
    TSharedPtr<FJsonObject> Root;
    if(!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Text),Root)||!Root.IsValid())return false;
    FString SourceId,PoseId;
    if(!Root->TryGetStringField(TEXT("asset_sha256"),SourceId)||
       SourceId!=(bConnected?TEXT("d9a627867973c550f444f169ec4ef47d8c97010640e5949fd767bf56c9bb9c82"):TEXT("6c505106016803bd5c8a074efa955703ea82213ef24bf35683671632ca5a1240"))||
       !Root->TryGetStringField(TEXT("source_pose_sha256"),PoseId)||
       PoseId!=(bConnected?TEXT("85563e41c756a5baa9495089ad31178c5bc41b9fc33a4232bb2eab2dae09e258"):TEXT("15992d126335f44df5e12dc98138cdd09cf6dfa002622c61c0dcf96ececda64c")))return false;
    const TArray<TSharedPtr<FJsonValue>> *Names=nullptr,*Parents=nullptr,*Rest=nullptr;
    const TSharedPtr<FJsonObject> *Samples=nullptr,*Selected=nullptr,*Pose=nullptr;
    if(!Root->TryGetArrayField(TEXT("bone_names"),Names)||!Root->TryGetArrayField(TEXT("parents"),Parents)||
       !Root->TryGetArrayField(TEXT("rest_positions_cm"),Rest)||Names->Num()!=50||Parents->Num()!=50||Rest->Num()!=50||
       !Root->TryGetObjectField(TEXT("samples"),Samples)||!(*Samples)->TryGetObjectField(Sample,Selected)||
       !(*Selected)->TryGetObjectField(TEXT("pose"),Pose)||(*Pose)->Values.Num()!=50||
       !(*Selected)->TryGetNumberField(TEXT("pressure_brake"),Brake)||!(*Selected)->TryGetNumberField(TEXT("pressure_gas"),Gas)||
       !FMath::IsFinite(Brake)||!FMath::IsFinite(Gas)||Brake<0.||Gas<0.||Brake>1.||Gas>1.)return false;
    const bool bTeamPreview=OfficialDriverRuntime::Enabled()||FParse::Param(FCommandLine::Get(),TEXT("SimAppGT3OfficialAdultPreview"));
    USkeletalMesh* Asset=LoadObject<USkeletalMesh>(nullptr,bConnected?TEXT("/Game/DriverRedesign20261229/OfficialCC0FormulaGripV2LODProof/DriverAdultOfficialLODProof.DriverAdultOfficialLODProof"):bTeamPreview?TEXT("/Game/DriverRedesign20261229/OfficialCC0FinalLODProof/DriverAdultOfficialLODProof.DriverAdultOfficialLODProof"):TEXT("/Game/DriverRedesign20261229/OfficialCC0Final/DriverAdultOfficial.DriverAdultOfficial"));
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
    if(Morphs.Num()!=(bConnected?4:3))return false;
    for(int32 I=0;I<Morphs.Num();++I)
    {
        if(!Morphs[I])return false;
        const FName Name=Morphs[I]->GetFName();
        if(Name==FName(TEXT("CrestHipSeated15")))Neutral=I;
        else if(Name==FName(TEXT("CrestBrakeDelta")))BrakeIndex=I;
        else if(Name==FName(TEXT("CrestGasDelta")))GasIndex=I;
        else if(bConnected&&Name==FName(TEXT("FormulaRaisedNeutral")))continue;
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
    FString MaterialVariant;
    if(FParse::Value(FCommandLine::Get(),TEXT("SimAppCC0MaterialProof="),MaterialVariant)&&
       !ApplyCC0MaterialProof(C,Asset,MaterialVariant))
        UE_LOG(LogTemp,Error,TEXT("CC0MaterialProof final_pass=0 variant=%s; original sample materials retained"),*MaterialVariant);
    Mesh=C;C->SetVisibility(true);
    if(Sample==TEXT("neutral"))
    {
        // Cache the immutable measured absolute neutral pose, not the last
        // frame. A seek therefore produces the same limb transforms.
        for(auto It=PedalBaselines.CreateIterator();It;++It)if(!It.Key().IsValid())It.RemoveCurrent();
        auto& Base=PedalBaselines.FindOrAdd(TWeakObjectPtr<UPoseableMeshComponent>(C));
        Base.Neutral=Desired;Base.ImportY=YSign;Base.bTeamPreview=bTeamPreview;
        Base.Morph[0]=Neutral;Base.Morph[1]=BrakeIndex;Base.Morph[2]=GasIndex;
    }
    UE_LOG(LogTemp,Display,TEXT("CC0DriverReplayDiagnostic sample=%s brake=%.9f gas=%.9f import_y=%g ref_cm=%.9f bone_cm=%.9f morph_active=%d"),
        *Sample,Brake,Gas,YSign,MaxRefErrorCm,MaxBoneReadbackCm,C->ActiveMorphTargets.Num());
    return true;
}
// Explicit continuous pedal-only render proof; immutable recorded input,
// fixed neutral upper body/rim. Do not claim steering or full driver motion.
bool ApplyCC0RecordedPedals(FCC0DriverReplayDiagnostic& Replay,double Brake,double Gas,int64 Frame,double Alpha)
{
    auto* C=Replay.Get();if(!C)return false;
    const auto* Base=PedalBaselines.Find(TWeakObjectPtr<UPoseableMeshComponent>(C));
    const auto* Asset=Cast<USkeletalMesh>(C->GetSkinnedAsset());
    if(!Base||!Asset||Base->Neutral.Num()!=50||!FMath::IsFinite(Brake)||!FMath::IsFinite(Gas)||
       Brake<0.||Brake>1.||Gas<0.||Gas>1.)return false;
    const auto& R=Asset->GetRefSkeleton();const auto& Morphs=Asset->GetMorphTargets();
    TArray<FTransform> Desired=Base->Neutral,Local;Local.SetNum(50);
    const double Input[]={Brake,Gas};
    double LegError=0.,HeelAngle[2]{},KneeAngle[2]{};
    for(int32 I=0;I<2;++I)
    {
        const TCHAR* Side=I==0?TEXT("R"):TEXT("L");
        const int32 HId=R.FindRawBoneIndex(FName(*FString::Printf(TEXT("thigh_%s"),Side)));
        const int32 KId=R.FindRawBoneIndex(FName(*FString::Printf(TEXT("shin_%s"),Side)));
        const int32 AId=R.FindRawBoneIndex(FName(*FString::Printf(TEXT("foot_%s"),Side)));
        if(HId<0||KId<0||AId<0)return false;
        const auto& Cal=PedalCalibration[I];
        const double U=Input[I];
        const double Theta=U<=Cal.First?Cal.ThetaFirst*U/Cal.First:
            U<=.5?FMath::Lerp(Cal.ThetaFirst,Cal.ThetaMid,(U-Cal.First)/(.5-Cal.First)):
            FMath::Lerp(Cal.ThetaMid,Cal.ThetaFull,(U-.5)/.5);
        const double DZ=Cal.Lift*FMath::Min(1.,U/Cal.First);
        // Heel-rock contact rotation and tiny continuous sole support relief.
        // Conjugation of a Y rotation by reflection of Y leaves it unchanged.
        const FQuat Rock(FVector::RightVector,FMath::DegreesToRadians(Theta));
        const FVector Heel=Reflect(Cal.Heel,Base->ImportY);
        const FVector H=Base->Neutral[HId].GetLocation(),K0=Base->Neutral[KId].GetLocation(),A0=Base->Neutral[AId].GetLocation();
        const FVector A=Heel+Rock.RotateVector(A0-Heel)+FVector(0.,0.,DZ);
        const double L1=FVector::Distance(H,K0),L2=FVector::Distance(K0,A0),D=FVector::Distance(H,A);
        if(FMath::Abs(L1-40.75463876798)>.001||FMath::Abs(L2-43.63945902506)>.001||D<=FMath::Abs(L1-L2)||D>=L1+L2)return false;
        const FVector Axis=(A-H)/D;
        const double Along=(L1*L1-L2*L2+D*D)/(2.*D);
        const FVector Center=H+Along*Axis,Projected=K0-Center-Axis*FVector::DotProduct(K0-Center,Axis);
        const double RadiusSq=L1*L1-Along*Along;
        if(RadiusSq<=0.||Projected.IsNearlyZero())return false;
        const FVector K=Center+FMath::Sqrt(RadiusSq)*Projected.GetSafeNormal();
        const auto Transport=[&](int32 Id,const FVector& Old,const FVector& New,const FVector& Position)
        {
            const FQuat Q=FQuat::FindBetweenNormals(Old.GetSafeNormal(),New.GetSafeNormal());
            Desired[Id]=FTransform((Q*Base->Neutral[Id].GetRotation()).GetNormalized(),Position,FVector::OneVector);
        };
        Transport(HId,K0-H,K-H,H);
        Transport(KId,A0-K0,A-K,K);
        Desired[AId]=FTransform((Rock*Base->Neutral[AId].GetRotation()).GetNormalized(),A,FVector::OneVector);
        LegError=FMath::Max3(LegError,FMath::Abs(FVector::Distance(H,K)-L1),FMath::Abs(FVector::Distance(K,A)-L2));
        HeelAngle[I]=Theta;
        KneeAngle[I]=FMath::RadiansToDegrees(FMath::Acos(FMath::Clamp(FVector::DotProduct((H-K).GetSafeNormal(),(A-K).GetSafeNormal()),-1.,1.)));
        if(KneeAngle[I]<20.||KneeAngle[I]>160.||LegError>.001)return false;
    }
    for(int32 I=0;I<50;++I)
    {
        const int32 P=R.GetRawParentIndex(I);
        Local[I]=P==INDEX_NONE?Desired[I]:Desired[I].GetRelativeTransform(Desired[P]);
        if(Local[I].ContainsNaN())return false;
    }
    C->BoneSpaceTransforms=Local;C->MorphTargetWeights.Init(0.f,Morphs.Num());C->ActiveMorphTargets.Reset();
    const double Values[]={1.,Brake,Gas};
    for(int32 I=0;I<3;++I)
    {
        const int32 M=Base->Morph[I];if(!Morphs.IsValidIndex(M)||!Morphs[M])return false;
        C->MorphTargetWeights[M]=float(Values[I]);if(Values[I]>0.)C->ActiveMorphTargets.Add(Morphs[M].Get(),M);
    }
    C->MarkRefreshTransformDirty();C->RefreshBoneTransforms();C->MarkRenderDynamicDataDirty();
    const auto& Read=C->GetComponentSpaceTransforms();if(Read.Num()!=50)return false;
    double MaxError=0.;
    for(int32 I=0;I<50;++I)
    {
        MaxError=FMath::Max(MaxError,FVector::Distance(Read[I].GetLocation(),Desired[I].GetLocation()));
        if(Read[I].ContainsNaN()||Read[I].GetRotation().AngularDistance(Desired[I].GetRotation())>.001)return false;
    }
    if(MaxError>.01)return false;
    Replay.Brake=Brake;Replay.Gas=Gas;Replay.MaxBoneReadbackCm=MaxError;
    C->SetVisibility(true);
    if(!Base->bTeamPreview)UE_LOG(LogTemp,Display,TEXT("CC0PedalRecorded frame=%lld alpha=%.9f brake=%.9f gas=%.9f heelR=%.9f heelL=%.9f kneeR=%.9f kneeL=%.9f leg_cm=%.9f bone_cm=%.9f morphs=%d"),
        Frame,Alpha,Brake,Gas,HeelAngle[0],HeelAngle[1],KneeAngle[0],KneeAngle[1],LegError,MaxError,C->ActiveMorphTargets.Num());
    return true;
}
// Private all-style preview. Neutral source is exact Crest V9, then transformed
// rigidly into each car's actual wheel station with true world-size compensation.
bool ConfigureCC0GT3TeamPreview(FCC0DriverReplayDiagnostic& Replay,UStaticMeshComponent* Parent,const FVector& Wheel,int32 Style)
{
    auto* C=Replay.Get();auto* B=PedalBaselines.Find(TWeakObjectPtr<UPoseableMeshComponent>(C));if(!C||!B||!Parent)return false;
    if(OfficialDriverRuntime::Enabled())
    {
        // Per-style native wheel fits of the SAME connected glove. Leave the
        // neutral upper arm chain immutable; actual steering solves true lengths.
        static TSharedPtr<FJsonObject> Cache;
        if(!Cache.IsValid())
        {
            const FString Path=OfficialDriverRuntime::DataRoot()/TEXT("driver-redesign-20261229/official-base-human-cc0/gt3-connected-hand-style-profiles.json");
            FString Text;TSharedPtr<FJsonObject> Read;FString Id,Source;
            if(!FFileHelper::LoadFileToString(Text,*Path)||Text.Len()>128*1024||!FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Text),Read)||!Read.IsValid()||
               !Read->TryGetStringField(TEXT("source_pose_sha256"),Id)||Id!=TEXT("3399b15268781fc48216c30c5009f189b0b0df2903d706efb106a376086530d1")||
               !Read->TryGetStringField(TEXT("asset_sha256"),Source)||Source!=TEXT("d9a627867973c550f444f169ec4ef47d8c97010640e5949fd767bf56c9bb9c82"))return false;
            Cache=Read;
        }
        const TArray<TSharedPtr<FJsonValue>>* Styles=nullptr;const TSharedPtr<FJsonObject>* Pick=nullptr;const TSharedPtr<FJsonObject>* Pose=nullptr;
        if(!Cache->TryGetArrayField(TEXT("styles"),Styles)||Styles->Num()!=5||!Styles->IsValidIndex(Style)||!(*Styles)[Style]->TryGetObject(Pick)||!Pick||
           !(*Pick)->TryGetObjectField(TEXT("pose"),Pose)||(*Pose)->Values.Num()!=32)return false;
        const auto* Asset=Cast<USkeletalMesh>(C->GetSkinnedAsset());if(!Asset)return false;
        const auto& R=Asset->GetRefSkeleton();TArray<FTransform> Ref;Ref.SetNum(50);
        for(int32 I=0;I<50;++I){const int32 P=R.GetRawParentIndex(I);Ref[I]=P<0?R.GetRawRefBonePose()[I]:R.GetRawRefBonePose()[I]*Ref[P];}
        B->TeamGrip=B->Neutral;
        for(const auto& Pair:(*Pose)->Values)
        {
            const FString Name(*Pair.Key);const int32 I=R.FindRawBoneIndex(FName(*Name));const TSharedPtr<FJsonObject> V=Pair.Value->AsObject();FQuat Q;FVector P;
            if(I<0||!V.IsValid()||!(Name.StartsWith(TEXT("hand_"))||Name.StartsWith(TEXT("finger_"))||Name.StartsWith(TEXT("thumb_")))||!ReadVec(*V,TEXT("position_cm"),P)||!Delta(*V,B->ImportY,Q))return false;
            B->TeamGrip[I]=FTransform((Q*Ref[I].GetRotation()).GetNormalized(),Reflect(P,B->ImportY),FVector::OneVector);
        }
        UE_LOG(LogTemp,Display,TEXT("GT3OfficialConnectedGrip source style=%d calibrated=1"),Style);
    }
    const FVector S=Parent->GetComponentScale();if(S.ContainsNaN()||S.GetAbsMin()<.1)return false;
    const FVector SourceWheel(-.6614020855206522,-28.494998931884766,87.4316486673666);
    // The source mount may be pre-scaled at Bind and normalized by model
    // profile setup before playback. Reconcile the actual resulting frame.
    B->TeamWheel=Wheel;B->TeamScale=S;
    const FVector Inv(1./S.X,1./S.Y,1./S.Z);
    C->SetRelativeTransform(FTransform(FQuat::Identity,Wheel-SourceWheel*Inv,FVector(Inv.X,B->ImportY*Inv.Y,Inv.Z)));
    B->bTeamPreview=true;C->SetForcedLOD(0);C->SetVisibility(true);return true;
}
FVector CC0GT3TeamPoint(FCC0DriverReplayDiagnostic& Replay,const FVector& Point)
{
    auto* C=Replay.Get();auto* B=PedalBaselines.Find(TWeakObjectPtr<UPoseableMeshComponent>(C));
    return C&&B?C->GetRelativeTransform().TransformPosition(Reflect(Point,B->ImportY)):Point;
}
bool ApplyCC0GT3TeamMotion(FCC0DriverReplayDiagnostic& Replay,double Brake,double Gas,const FQuat& WheelQ,double HeadYaw,int32 ShiftSide,double ShiftPull,int64 Frame,double Alpha)
{
    auto* C=Replay.Get();auto* B=PedalBaselines.Find(TWeakObjectPtr<UPoseableMeshComponent>(C));const auto* Asset=C?Cast<USkeletalMesh>(C->GetSkinnedAsset()):nullptr;
    if(!C||!B||!Asset||!B->bTeamPreview||!C->GetAttachParent())return false;
    const FVector ParentScale=C->GetAttachParent()->GetComponentScale();if(ParentScale.ContainsNaN()||ParentScale.GetAbsMin()<.1)return false;
    if(!ParentScale.Equals(B->TeamScale,1.e-6))
    {
        const FVector Inv(1./ParentScale.X,1./ParentScale.Y,1./ParentScale.Z),SourceWheel(-.6614020855206522,-28.494998931884766,87.4316486673666);
        C->SetRelativeTransform(FTransform(FQuat::Identity,B->TeamWheel-SourceWheel*Inv,FVector(Inv.X,B->ImportY*Inv.Y,Inv.Z)));
        B->TeamScale=ParentScale;
    }
    if(!ApplyCC0RecordedPedals(Replay,Brake,Gas,Frame,Alpha))return false;
    if(!C||!B||!Asset||!B->bTeamPreview)return false;
    const auto& R=Asset->GetRefSkeleton();auto Pose=C->GetComponentSpaceTransforms();TArray<FTransform> Local;Local.SetNum(50);
    if(Pose.Num()!=50)return false;
    const auto Mirror=[&](const FQuat& Q){return B->ImportY>0.?Q:FQuat(-Q.X,Q.Y,-Q.Z,Q.W);};
    const auto Id=[&](const TCHAR* Name){return R.FindRawBoneIndex(FName(Name));};
    const FVector W=Reflect(FVector(-.6614020855206522,-28.494998931884766,87.4316486673666),B->ImportY);
    const FQuat Turn=Mirror(WheelQ);
    double MaxError=0.;
    for(int32 Side=0;Side<2;++Side)
    {
        const TCHAR* S=Side?TEXT("L"):TEXT("R");
        const auto Bone=[&](const TCHAR* N){return Id(*FString::Printf(TEXT("%s_%s"),N,S));};
        const int32 U=Bone(TEXT("upperarm")),L=Bone(TEXT("forearm")),H=Bone(TEXT("hand"));
        if(U<0||L<0||H<0)return false;
        const FVector Shoulder0=B->Neutral[U].GetLocation(),Elbow0=B->Neutral[L].GetLocation(),Wrist0=B->Neutral[H].GetLocation();
        const bool bFitted=B->TeamGrip.Num()==50;
        const FVector GripWrist=bFitted?B->TeamGrip[H].GetLocation():Wrist0;
        const FVector Wrist=W+Turn.RotateVector(GripWrist-W);
        const double L1=FVector::Dist(Shoulder0,Elbow0),L2=FVector::Dist(Elbow0,Wrist0);FVector Shoulder=Shoulder0;
        FQuat Protraction=FQuat::Identity;
        // A real clavicle rotates about the chest, preserving both arm lengths.
        // Exact full steering source screen requires at most 14.51 degrees.
        if(bFitted&&FVector::Dist(Shoulder,Wrist)>L1+L2-1.2)
        {
            const int32 Cl=Bone(TEXT("clavicle"));if(Cl<0)return false;
            const FVector Pivot=B->Neutral[Cl].GetLocation(),A=Shoulder0-Pivot,V=Wrist-Pivot;
            const double R0=A.Size(),R1=V.Size(),Limit=L1+L2-1.2;if(R0<.1||R1<.1)return false;
            const FVector U0=A/R0,U1=V/R1;const double Theta=FMath::Acos(FMath::Clamp(U0.Dot(U1),-1.,1.));
            const double Target=FMath::Acos(FMath::Clamp((R0*R0+R1*R1-Limit*Limit)/(2.*R0*R1),-1.,1.));
            const double Needed=FMath::Max(0.,Theta-Target);if(Needed>FMath::DegreesToRadians(18.))return false;
            const FVector Ax=U0.Cross(U1).GetSafeNormal();if(Needed>1.e-6&&Ax.IsNearlyZero())return false;
            Protraction=Needed>1.e-6?FQuat(Ax,Needed):FQuat::Identity;
            Shoulder=Pivot+Protraction.RotateVector(A);Pose[Cl]=FTransform(Protraction*B->Neutral[Cl].GetRotation(),Pivot,FVector::OneVector);
        }
        const double D=FVector::Dist(Shoulder,Wrist);
        if(D<=FMath::Abs(L1-L2)+.01||D>=L1+L2-.01)return false;
        const FVector Axis=(Wrist-Shoulder)/D;
        const double A=(L1*L1-L2*L2+D*D)/(2.*D),R2=L1*L1-A*A;if(R2<=0.)return false;
        const FVector ElbowSeed=Protraction.RotateVector(Elbow0-Shoulder0);
        const FVector Projected=ElbowSeed-Axis*FVector::DotProduct(ElbowSeed,Axis);if(Projected.IsNearlyZero())return false;
        const FVector Elbow=Shoulder+A*Axis+FMath::Sqrt(R2)*Projected.GetSafeNormal();
        const auto Aim=[&](int32 I,const FVector& From,const FVector& To,const FVector& Pos)
        {Pose[I]=FTransform((FQuat::FindBetweenNormals(From.GetSafeNormal(),To.GetSafeNormal())*B->Neutral[I].GetRotation()).GetNormalized(),Pos,FVector::OneVector);};
        Aim(U,Elbow0-Shoulder0,Elbow-Shoulder,Shoulder);Aim(L,Wrist0-Elbow0,Wrist-Elbow,Elbow);
        for(int32 I=0;I<50;++I)
        {
            int32 P=I;while(P>=0&&P!=H)P=R.GetRawParentIndex(P);if(P!=H)continue;
            const auto& N=bFitted?B->TeamGrip[I]:B->Neutral[I];Pose[I]=FTransform((Turn*N.GetRotation()).GetNormalized(),W+Turn.RotateVector(N.GetLocation()-W),FVector::OneVector);
            if(Side==ShiftSide&&ShiftPull>0.&&R.GetRawRefBoneInfo()[I].Name.ToString().Contains(TEXT("finger_2_3")))
            {
                const FQuat Curl(Turn.RotateVector(FVector::UpVector),FMath::DegreesToRadians((Side?1.:-1.)*B->ImportY*12.*FMath::Clamp(ShiftPull,0.,1.)));
                Pose[I].SetRotation((Curl*Pose[I].GetRotation()).GetNormalized());
            }
        }
        MaxError=FMath::Max3(MaxError,FMath::Abs(FVector::Dist(Shoulder,Elbow)-L1),FMath::Abs(FVector::Dist(Elbow,Wrist)-L2));
    }
    const int32 Neck=Id(TEXT("neck")),Head=Id(TEXT("head"));if(Neck<0||Head<0)return false;
    const FQuat Gaze=Mirror(FQuat(FVector::UpVector,FMath::DegreesToRadians(FMath::Clamp(HeadYaw,-15.,15.))));
    const FVector NeckP=B->Neutral[Neck].GetLocation();
    for(int32 I=0;I<50;++I){int32 P=I;while(P>=0&&P!=Neck)P=R.GetRawParentIndex(P);if(P==Neck){const auto& N=B->Neutral[I];Pose[I]=FTransform((Gaze*N.GetRotation()).GetNormalized(),NeckP+Gaze.RotateVector(N.GetLocation()-NeckP),FVector::OneVector);}}
    for(int32 I=0;I<50;++I){const int32 P=R.GetRawParentIndex(I);Local[I]=P<0?Pose[I]:Pose[I].GetRelativeTransform(Pose[P]);if(Local[I].ContainsNaN())return false;}
    C->BoneSpaceTransforms=Local;C->MarkRefreshTransformDirty();C->RefreshBoneTransforms();C->MarkRenderDynamicDataDirty();
    if(!OfficialDriverRuntime::Enabled()&&B->LastPreviewFrame!=Frame&&(Frame%60==0||Frame==402||Frame==428||Frame==885))
    {B->LastPreviewFrame=Frame;UE_LOG(LogTemp,Display,TEXT("GT3OfficialAdult motion frame=%lld brake=%.5f gas=%.5f shift=%d pull=%.5f gaze=%.3f arm_length_error=%.8f"),Frame,Brake,Gas,ShiftSide,ShiftPull,HeadYaw,MaxError);}
    return MaxError<.001;
}
