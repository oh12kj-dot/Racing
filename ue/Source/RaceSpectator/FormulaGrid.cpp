#include "FormulaGrid.h"
#include "RaceLineup.h"
#include "PitCrewPlayback.h"

#include "Engine/World.h"
#include "GameFramework/Actor.h"
#include "Materials/MaterialInterface.h"
#include "ProceduralMeshComponent.h"
#include "SimCoords.h"
#include "DriverPlayback.h"
#include "FormulaRoster.h"
#include "FormulaAx26Body.h"
#include "FormulaPaddleDiagnosticArt.h"
#include "FormulaTeamBody.h"
#include "FormulaMarks.h"
#include "FormulaMCL40.h"
#include "FormulaRB22.h"
#include "FormulaSF26.h"
#include "FormulaFW48.h"
#include "FormulaVCARB03.h"
#include "FormulaAMR26.h"
#include "FormulaVF26.h"
#include "FormulaR26.h"
#include "FormulaA526.h"
#include "FormulaMAC26.h"
#include "FormulaW17.h"
#include "SimAppOptions.h"
#include "Engine/SkeletalMesh.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "Serialization/BufferArchive.h"
#include "FormulaCC0RaisedParts.h"
#include "FormulaCC0RaisedPedals.h"
#include "FormulaCC0PhotoWheel.h"
#include "FormulaCC0ApprovedGrip.h"
#include "FormulaTeamRBProof.h"
#include "Components/PointLightComponent.h"
#include "Misc/CommandLine.h"
#include "Misc/Parse.h"
#include "Misc/App.h"
#if !UE_BUILD_SHIPPING && WITH_EDITOR
#include "FormulaCC0SourceLocalReconstruction.h"
#include "HumanDriverV2QA.h"
#endif

namespace
{
    void OfficialF1Report(const FString& Text)
    {
        if(!OfficialDriverRuntime::Enabled()||!FParse::Param(FCommandLine::Get(),TEXT("SimAppOfficialReport")))return;
        FString Root;if(!FParse::Value(FCommandLine::Get(),TEXT("UserDir="),Root)||Root.IsEmpty())return;
        const FString Path=FPaths::ConvertRelativePathToFull(Root)/TEXT("official-f1-report.txt");
        FFileHelper::SaveStringToFile(Text+LINE_TERMINATOR,*Path,FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,&IFileManager::Get(),FILEWRITE_Append);
    }

    // Explicit packaged-source witness, only for the known Racing Bulls mismatch.
    // File is task-local under the explicitly supplied UserDir.
    void CaptureOfficialRB2(int32 Slot,const FVector& D,const SpectatorBody::FMesh& M,const FormulaTeamOrigin::FCapture& Origin)
    {
        if((Slot!=10&&Slot!=11)||!OfficialDriverRuntime::Enabled()||!FParse::Param(FCommandLine::Get(),TEXT("SimAppOfficialCaptureSource")))return;
        FString Root;if(!FParse::Value(FCommandLine::Get(),TEXT("UserDir="),Root)||Root.IsEmpty()||!Origin.bValid||Origin.Face.Num()*3!=M.I.Num())return;
        FBufferArchive A;uint32 Magic=0x31534252,Version=1;int32 S=Slot,NR=Origin.Raw.Num(),NF=Origin.Face.Num();
        A<<Magic<<Version<<S<<NR<<NF;
        for(int32 I=0;I<NR;++I){const auto& R=Origin.Raw[I];uint16 Kind=R.Kind;A<<Kind;for(const FVector& P:R.P){FVector Local=P-D;A<<Local;}}
        for(int32 I=0;I<NF;++I){uint32 R=Origin.Face[I];A<<R;for(int J=0;J<3;++J){FVector Local=M.P[M.I[3*I+J]]-D;A<<Local;}}
        const FString Path=FPaths::ConvertRelativePathToFull(Root)/FString::Printf(TEXT("official-rb2-source-%d.bin"),Slot);
        FFileHelper::SaveArrayToFile(A,*Path);
    }
    /** The measured body of the slot's team; null: the AX-26. */
    const FormulaTeam::FTeamBody* TeamBody(int32 Slot)
    {
        if(!FormulaRoster::Find(Slot)) return nullptr;
        switch(Slot/2)
        {
        case FormulaRoster::Mercedes: return &FormulaTeam::W17();
        case FormulaRoster::McLaren: return &FormulaTeam::MCL40();
        case FormulaRoster::RedBull: return &FormulaTeam::RB22();
        case FormulaRoster::Ferrari: return &FormulaTeam::SF26();
        case FormulaRoster::Williams: return &FormulaTeam::FW48();
        case FormulaRoster::RacingBulls: return &FormulaTeam::VCARB03();
        case FormulaRoster::AstonMartin: return &FormulaTeam::AMR26();
        case FormulaRoster::Haas: return &FormulaTeam::VF26();
        case FormulaRoster::Audi: return &FormulaTeam::R26();
        case FormulaRoster::Alpine: return &FormulaTeam::A526();
        case FormulaRoster::Cadillac: return &FormulaTeam::MAC26();
        default: return nullptr;
        }
    }

    // Actual source ray screen (cc0_formula_halo_eye_opening.py): minimum six
    // degrees of unobstructed elevation below the central ring from the adult
    // optical origin. This is a visual fit, not homologation or structural CAD.
    // Retain the original tube cross section at the crown, rear attachments,
    // front pillar base, livery and exact native shadow ancestry.
    bool ApplyOfficialHaloEyeOpening(SpectatorBody::FMesh& M,const SpectatorBody::FMesh& Source,const FormulaTeamOrigin::FCapture& O,const FormulaTeam::FTeamBody& B,int32 Slot)
    {
        static constexpr double LiftCm[]={3.4,2.4,4.5,3.3,2.3,5.0,4.4,4.0,3.3,3.7,.6};
        if(Slot<0||Slot>=22||B.HaloPath.Num()<2||B.PillarFront.IsEmpty()||B.PillarBack.IsEmpty()||M.P.Num()!=Source.P.Num()||M.N.Num()!=M.P.Num()||O.Face.Num()*3!=Source.I.Num())return false;
        TBitArray<> Halo(false,M.P.Num()),Other(false,M.P.Num());
        for(int32 I=0;I<O.Face.Num();++I)
        {
            if(!O.Raw.IsValidIndex(O.Face[I]))return false;
            auto& Mask=O.Raw[O.Face[I]].Kind==FormulaTeamOrigin::Halo?Halo:Other;
            for(int32 J=0;J<3;++J){const int32 V=Source.I[3*I+J];if(!M.P.IsValidIndex(V))return false;Mask[V]=true;}
        }
        for(int32 I=0;I<M.P.Num();++I)if(Halo[I]&&Other[I])return false;
        const double FX=B.HaloPath[0].X,RX=B.HaloPath.Last().X+5.,ZFull=B.HaloPath[0].Z-B.HaloTube.Y-.4;
        const double Base=FMath::Max(B.PillarFront[0].Y,B.PillarBack[0].Y)+1.,Lift=LiftCm[Slot/2];
        if(FX-7.<=RX||ZFull<=Base)return false;
        const auto Smooth=[](double A){A=FMath::Clamp(A,0.,1.);return A*A*(3.-2.*A);};
        const auto Dz=[&](double X,double Z){return Lift*Smooth((X-RX)/(FX-7.-RX))*Smooth((Z-Base)/(ZFull-Base));};
        int32 Changed=0;constexpr double E=.001;
        for(int32 I=0;I<M.P.Num();++I)if(Halo[I])
        {
            FVector& P=M.P[I];FVector& N=M.N[I];const double Delta=Dz(P.X,P.Z);if(Delta<=0.)continue;
            const double DX=(Dz(P.X+E,P.Z)-Dz(P.X-E,P.Z))/(2.*E),DZ=(Dz(P.X,P.Z+E)-Dz(P.X,P.Z-E))/(2.*E);
            const double NZ=N.Z/(1.+DZ);N=FVector(N.X-DX*NZ,N.Y,NZ).GetSafeNormal();P.Z+=Delta;++Changed;
        }
        UE_LOG(LogTemp,Display,TEXT("FormulaOfficialHalo eye_opening slot=%d lift_cm=%.1f changed=%d mounts_fixed=1"),Slot,Lift,Changed);
        return Changed>0;
    }
    /** The driver, the steering wheel and the eye move as one piece; the AX-26 is the reference. */
    FVector Seat(int32 Slot)
    {
        const auto* Body=TeamBody(Slot);
        return Body ? Body->Cockpit : FVector::ZeroVector;
    }

#if !UE_BUILD_SHIPPING && WITH_EDITOR
    bool ExportCC0RaisedOrigin(int32 Slot,FColor Livery,FColor Trim,const FormulaArt::FMesh& Ordinary,const FormulaArt::FMesh& Wheel)
    {
        FString Report;
        if(!FParse::Param(FCommandLine::Get(),TEXT("SimAppFormulaCC0OriginProof"))||
            !FSimAppOptions::Get().GT3CockpitReport.Read(Report)||!Report.EndsWith(TEXT("formula-cc0-raised-origin-qa")))return false;
        FString Root=FPaths::ConvertRelativePathToFull(FPaths::ProjectDir()/TEXT("../target")),Full=FPaths::ConvertRelativePathToFull(Report+TEXT(".bin"));
        FPaths::NormalizeDirectoryName(Root);FPaths::CollapseRelativeDirectories(Root);FPaths::NormalizeFilename(Full);FPaths::CollapseRelativeDirectories(Full);
        if(!Full.StartsWith(Root+TEXT("/"),ESearchCase::IgnoreCase)||Slot!=22||!Seat(Slot).IsNearlyZero())return false;
        FormulaCC0RaisedOrigin::FContext Origin;
        const auto Captured=FormulaArt::Chassis(Livery,Trim,Slot+1,nullptr,false,nullptr,&Origin);
        uint64 Pos=0,Attr=0,OrdPos=0,OrdAttr=0,WheelPos=0,WheelAttr=0;
        if(!Origin.Verify(Captured)||Captured.I!=Ordinary.I||Captured.P!=Ordinary.P||Captured.N!=Ordinary.N||Captured.UV!=Ordinary.UV||Captured.C!=Ordinary.C||
            !FormulaCC0RaisedOrigin::Hash(Captured,0,Captured.I.Num(),Pos,Attr)||
            !FormulaCC0RaisedOrigin::Hash(Ordinary,0,Ordinary.I.Num(),OrdPos,OrdAttr)||Pos!=OrdPos||Attr!=OrdAttr||
            !FormulaCC0RaisedOrigin::Hash(Wheel,0,Wheel.I.Num(),WheelPos,WheelAttr))
        {
            UE_LOG(LogTemp,Error,TEXT("CC0Formula raised origin exact ordinary source mismatch; no export"));return false;
        }
        // F C R O / v1. Whole exact ordinary mesh plus typed source slices;
        // no candidate geometry install. Wheel mesh is original local source.
        FBufferArchive A;uint32 Magic=0x4f524346,Version=1;int32 RangeCount=Origin.Ranges.Num();
        A<<Magic;A<<Version;A<<Slot;A<<RangeCount;A<<Pos;A<<Attr;A<<WheelPos;A<<WheelAttr;
        for(const auto& R:Origin.Ranges)
        {
            uint32 Role=uint32(R.Role),Kind=uint32(R.Kind);int32 Side=R.Side,I0=R.FirstIndex,IC=R.IndexCount,V0=R.FirstVertex,VC=R.VertexCount,PC=R.Parameters.Num();
            uint64 PF=R.PositionFNV,AF=R.AttributeFNV;
            A<<Role;A<<Kind;A<<Side;A<<I0;A<<IC;A<<V0;A<<VC;A<<PF;A<<AF;A<<PC;
            for(double P:R.Parameters)A<<P;
        }
        auto WriteMesh=[&](const FormulaArt::FMesh& M)
        {
            int32 NV=M.P.Num(),NI=M.I.Num();
            if(M.N.Num()!=NV||M.C.Num()!=NV||M.UV.Num()!=NV)return false;
            A<<NV;A<<NI;
            for(int32 I=0;I<NV;++I)
            {
                double X=M.P[I].X,Y=M.P[I].Y,Z=M.P[I].Z,NX=M.N[I].X,NY=M.N[I].Y,NZ=M.N[I].Z,U=M.UV[I].X,V=M.UV[I].Y;
                float R=M.C[I].R,G=M.C[I].G,B=M.C[I].B,Alpha=M.C[I].A;
                A<<X;A<<Y;A<<Z;A<<NX;A<<NY;A<<NZ;A<<U;A<<V;A<<R;A<<G;A<<B;A<<Alpha;
            }
            for(int32 I:M.I)A<<I;
            return true;
        };
        const bool Saved=WriteMesh(Captured)&&WriteMesh(Wheel)&&FFileHelper::SaveArrayToFile(A,*Full);
        UE_LOG(LogTemp,Display,TEXT("CC0Formula raised source origin slot=%d ranges=%d ordinary_faces=%d hash=%016llx attr=%016llx wheel_faces=%d wheel_hash=%016llx saved=%d; legacy retained"),
            Slot,RangeCount,Captured.I.Num()/3,Pos,Attr,Wheel.I.Num()/3,WheelPos,Saved?1:0);
        return Saved;
    }
    bool BuildCC0SignedCabin(int32 Slot,FColor Livery,FColor Trim,const FormulaArt::FMesh& Wheel,FormulaArt::FMesh& Out,
                             FormulaCC0RaisedOrigin::FContext* RaisedOrigin=nullptr,TArray<int32>* RaisedParent=nullptr,
                             TArray<FormulaAdultTurn::EPart>* RaisedTags=nullptr)
    {
        using namespace FormulaCC0SourceLocal;
        const FTransform Neutral(FRotator(9.,0.,0.),FVector(44.,0.,56.8));
        uint64 Hash=0xcbf29ce484222325ull;
        for(int32 I:Wheel.I)
        {
            if(!Wheel.P.IsValidIndex(I))return false;
            const FVector V=Neutral.TransformPosition(Wheel.P[I]);const float P[]={float(V.X),float(V.Y),float(V.Z)};
            Mix(Hash,P,sizeof(P));
        }
        if(Wheel.I.Num()!=4714*3||Hash!=0x2ab8963e8e77d70bull)
        {
            UE_LOG(LogTemp,Error,TEXT("CC0Formula wheel source guard slot=%d faces=%d hash=%016llx"),Slot,Wheel.I.Num()/3,Hash);return false;
        }
        FormulaArt::FMesh Interior[4];FormulaAdultTurn::FContext Turn;
        Turn.bCaptureCC0Lineage=true; // identical prior turn RFIT flags, no old seat or harness inside structural part
        if(RaisedOrigin){RaisedOrigin->bTurnTypedOnly=true;Turn.bCaptureTypedSource=true;}
        auto Candidate=FormulaArt::Chassis(Livery,Trim,Slot+1,Interior,true,&Turn,RaisedOrigin);
        if(RaisedOrigin&&(RaisedOrigin->bInvalid||Turn.OutputSourceI0.Num()!=Candidate.I.Num()/3||!RaisedParent||!RaisedTags))return false;
        if(Turn.OutputTags.Num()!=Candidate.I.Num()/3||Turn.CapturedRail.Num()!=576)
        {
            UE_LOG(LogTemp,Error,TEXT("CC0Formula lineage guard slot=%d faces=%d tags=%d raw_rail=%d"),Slot,Candidate.I.Num()/3,Turn.OutputTags.Num(),Turn.CapturedRail.Num());return false;
        }
        TArray<ETag> Tags;Tags.Reserve(Turn.OutputTags.Num());
        for(auto Tag:Turn.OutputTags)
        {
            switch(Tag)
            {
            case FormulaAdultTurn::EPart::Rail:Tags.Add(ETag::Rail);break;
            case FormulaAdultTurn::EPart::Nose:Tags.Add(ETag::Nose);break;
            case FormulaAdultTurn::EPart::LowerPod:Tags.Add(ETag::LowerPod);break;
            case FormulaAdultTurn::EPart::UpperPod:Tags.Add(ETag::UpperPod);break;
            case FormulaAdultTurn::EPart::Intake:Tags.Add(ETag::Intake);break;
            case FormulaAdultTurn::EPart::RearRim:Tags.Add(ETag::RearRim);break;
            case FormulaAdultTurn::EPart::Liner:Tags.Add(ETag::Liner);break;
            default:Tags.Add(ETag::Unowned);break;
            }
        }
        // Use source-local exact clipping on a copy of actual source topology,
        // never install an offline hard mesh dump or waive any stage hash.
        FString FailurePrefix,Report;
        if(FSimAppOptions::Get().GT3CockpitReport.Read(Report)&&Report.EndsWith(TEXT("formula-cc0-signed-qa")))
        {
            FString Root=FPaths::ConvertRelativePathToFull(FPaths::ProjectDir()/TEXT("../target")),Full=FPaths::ConvertRelativePathToFull(Report);
            FPaths::NormalizeDirectoryName(Root);FPaths::CollapseRelativeDirectories(Root);FPaths::NormalizeFilename(Full);FPaths::CollapseRelativeDirectories(Full);
            if(Full.StartsWith(Root+TEXT("/"),ESearchCase::IgnoreCase))FailurePrefix=Full;
        }
        const bool Shadow=FParse::Param(FCommandLine::Get(),TEXT("SimAppFormulaCC0ShadowStages"));
        if(Shadow&&FailurePrefix.IsEmpty())return false;
        TArray<int32> ParentI0;
        if(!FormulaCC0SourceLocal::Apply(Candidate,Tags,Turn.CapturedOriginal,Turn.CapturedRail,FBox(FVector(-95,-48,5),FVector(145,48,100)),FailurePrefix,Shadow,RaisedOrigin?&ParentI0:nullptr))
        {UE_LOG(LogTemp,Error,TEXT("CC0Formula source-local stage gate failed slot=%d; legacy retained"),Slot);return false;}
        if(RaisedOrigin)
        {
            if(ParentI0.Num()!=Candidate.I.Num()/3)return false;
            for(int32 P:ParentI0){if(P<0||P%3||!Turn.OutputSourceI0.IsValidIndex(P/3))return false;RaisedParent->Add(Turn.OutputSourceI0[P/3]);RaisedTags->Add(Turn.OutputTags[P/3]);}
        }
        Out=MoveTemp(Candidate);
        return true;
    }
    bool BuildCC0RaisedCabin(int32 Slot,FColor Livery,FColor Trim,const FormulaArt::FMesh& Ordinary,
                             const FormulaArt::FMesh& Wheel,FormulaArt::FMesh& Out,bool bClosure)
    {
        using namespace FormulaCC0RaisedOrigin;
        using EPart=FormulaAdultTurn::EPart;
        if(Slot!=22||!Seat(Slot).IsNearlyZero())return false;
        FContext RawOrigin,Typed;TArray<int32> Parent;TArray<EPart> Tags;
        const auto Raw=FormulaArt::Chassis(Livery,Trim,Slot+1,nullptr,false,nullptr,&RawOrigin);
        uint64 PH=0,AH=0,WH=0,WA=0;
        if(!RawOrigin.Verify(Raw)||RawOrigin.Ranges.Num()!=36||Raw.I!=Ordinary.I||Raw.P!=Ordinary.P||Raw.N!=Ordinary.N||Raw.C!=Ordinary.C||Raw.UV!=Ordinary.UV||
            !Hash(Raw,0,Raw.I.Num(),PH,AH)||PH!=0x7d532326e714ecaaull||AH!=0xdaedb8a7a129f91bull||
            !Hash(Wheel,0,Wheel.I.Num(),WH,WA)||WH!=0x01d2f60528f4409bull||WA!=0x0823e1a0b58cf8a1ull)return false;
        FormulaArt::FMesh M;
        if(!BuildCC0SignedCabin(Slot,Livery,Trim,Wheel,M,&Typed,&Parent,&Tags)||Parent.Num()!=M.I.Num()/3||Tags.Num()!=Parent.Num())return false;
        const auto IsRoll=[](ERole R){return R==ERole::EngineCover||R==ERole::DorsalTrim||R==ERole::AirboxLip||R==ERole::AirboxSkin||
            R==ERole::AirboxMouth||R==ERole::AirboxBrace||R==ERole::RollSupport||R==ERole::RollAccent||R==ERole::RollLight;};
        const auto Drop=[](ERole R){return R==ERole::Cowl||R==ERole::IntakeInner||R==ERole::HaloRearRod||R==ERole::HaloRing||R==ERole::HaloPillar||R==ERole::HaloAccent;};
        // Source typed ranges in the old exact candidate are unchanged apart
        // from its explicit cowl. Only actual authored roles may be edited.
        for(const auto& R:Typed.Ranges)if(IsRoll(R.Role)||R.Role==ERole::IntakeInner||R.Role==ERole::HaloRearRod||R.Role==ERole::HaloRing||
            R.Role==ERole::HaloPillar||R.Role==ERole::HaloAccent)
        {
            const auto* Base=RawOrigin.Ranges.FindByPredicate([&](const FRange& B){return B.Role==R.Role&&B.Side==R.Side;});
            if(!Base||Base->PositionFNV!=R.PositionFNV||Base->IndexCount!=R.IndexCount)return false;
        }
        const auto Smooth=[](double U){U=FMath::Clamp(U,0.,1.);return U*U*(3.-2.*U);};
        const auto Derivative=[](double U){return U>0.&&U<1.?6.*U*(1.-U):0.;};
        // Keep old mesh vertices and attributes intact; append only changed
        // vertices, sharing each exact source index on its own surface.
        TMap<int32,int32> RollVertices;
        TArray<int32> Original=MoveTemp(M.I);M.I.Reserve(Original.Num());
        int32 Deleted=0,RollFaces=0,IntakeFaces=0,OldColumnFaces=0;
        for(int32 T=0;T<Parent.Num();++T)
        {
            const int32 I=T*3;const EPart Tag=Tags[T];
            const auto* Role=Parent[T]==INDEX_NONE?nullptr:Typed.Ranges.FindByPredicate([&](const FRange& R){return Parent[T]>=R.FirstIndex&&Parent[T]<R.FirstIndex+R.IndexCount;});
            if(bClosure&&Role&&Role->Role==ERole::Column){++OldColumnFaces;++Deleted;continue;}
            const bool OldNose=Tag==EPart::Nose&&FMath::Min3(M.P[Original[I]].X,M.P[Original[I+1]].X,M.P[Original[I+2]].X)<158.-1.e-6;
            if(Tag==EPart::Rail||Tag==EPart::Liner||Tag==EPart::RearRim||Tag==EPart::Intake||OldNose||(Role&&Drop(Role->Role))){++Deleted;continue;}
            if(!Role||!IsRoll(Role->Role)){M.I.Append(Original.GetData()+I,3);continue;}
            ++RollFaces;
            for(int32 K=0;K<3;++K)
            {
                const int32 Src=Original[I+K];const FVector P=M.P[Src];const double U=(P.X+100.)/47.,V=(P.Z-70.)/24.;
                const double Raise=11.2*Smooth(U)*Smooth(V);
                if(Raise==0.){M.I.Add(Src);continue;}
                if(const int32* Existing=RollVertices.Find(Src)){M.I.Add(*Existing);continue;}
                const double DX=11.2*Derivative(U)*Smooth(V)/47.,DZ=1.+11.2*Smooth(U)*Derivative(V)/24.;
                FVector N=M.N[Src];N.Z/=DZ;N.X-=DX*N.Z;
                const auto C=M.C[Src];const auto UV=M.UV[Src];
                const int32 D=M.P.Num();M.P.Add(P+FVector(0,0,Raise));M.N.Add(N.GetSafeNormal());M.C.Add(C);M.UV.Add(UV);
                RollVertices.Add(Src,D);M.I.Add(D);
            }
        }
        // Restore actual typed RAW intake surfaces (not the already relieved
        // old candidate), retaining the outer mouth and exact UV/color.
        // Smooth inner-only shift from measured source envelope.
        for(const auto& R:RawOrigin.Ranges)if(R.Role==ERole::IntakeLip||R.Role==ERole::IntakeInner)
        {
            TMap<int32,int32> Map;
            for(int32 I=R.FirstIndex;I<R.FirstIndex+R.IndexCount;++I)
            {
                const int32 Src=Raw.I[I];if(const int32* Old=Map.Find(Src)){M.I.Add(*Old);continue;}
                FVector P=Raw.P[Src],N=Raw.N[Src];const double U=(28.-FMath::Abs(P.Y))/8.9;
                constexpr double Shift=1.759766021374853;
                const double Y=Shift*Smooth(U);
                if(Y>0.){P.Y+=FMath::Sign(P.Y)*Y;N.Y/=1.-Shift*Derivative(U)/8.9;N=N.GetSafeNormal();}
                const int32 D=M.P.Num();M.P.Add(P);M.N.Add(N);M.C.Add(Raw.C[Src]);M.UV.Add(Raw.UV[Src]);Map.Add(Src,D);M.I.Add(D);
            }
            IntakeFaces+=R.IndexCount/3;
        }
        if(Deleted<=0||RollFaces<=0||IntakeFaces!=1224||(bClosure&&OldColumnFaces!=64))return false;
        UE_LOG(LogTemp,Display,TEXT("CC0Formula RAISED source preview removed=%d retained_roll=%d intake=%d native_faces=%d closure=%d old_column_removed=%d; physical endpoint/continuity/restraints NOT accepted"),
            Deleted,RollFaces,IntakeFaces,M.I.Num()/3,bClosure?1:0,OldColumnFaces);
        Out=MoveTemp(M);return true;
    }
#endif
    FormulaArt::FMesh MakeCC0Piece(const CC0FormulaProof::FInteriorSection& Piece,FColor Paint=FormulaArt::Carbon)
    {
        using namespace FormulaArt;
        FMesh M;
        FColor Color=Carbon;
        if(Piece.MaterialRole==FName(TEXT("paint")))Color=Paint;
        else if(Piece.MaterialRole==FName(TEXT("foam")))Color=Cloth;
        else if(Piece.MaterialRole==FName(TEXT("webbing")))Color=FColor(34,37,40,246);
        else if(Piece.MaterialRole==FName(TEXT("outsert")))Color=Graphite;
        else if(Piece.MaterialRole==FName(TEXT("pedal_metal_or_pad"))||Piece.MaterialRole==FName(TEXT("alloy")))Color=Alloy;
        else if(Piece.MaterialRole==FName(TEXT("carbon_padding")))Color=FColor(22,25,28,245);
        else if(Piece.MaterialRole==FName(TEXT("metal_dark")))Color=FColor(46,48,52,150);
        TArray<FVector> N;N.Init(FVector::ZeroVector,Piece.Vertices.Num());
        for(int32 I=0;I<Piece.Indices.Num();I+=3)
        {
            const int32 A=Piece.Indices[I],B=Piece.Indices[I+1],C=Piece.Indices[I+2];
            // Source exact topology, UE procedural winding convention.
            const FVector Q=(Piece.Vertices[C]-Piece.Vertices[A]).Cross(Piece.Vertices[B]-Piece.Vertices[A]);
            N[A]+=Q;N[B]+=Q;N[C]+=Q;
        }
        for(int32 I=0;I<Piece.Vertices.Num();++I)M.Vertex(Piece.Vertices[I],N[I].GetSafeNormal(SMALL_NUMBER,FVector::UpVector),Color);
        M.I=Piece.Indices;return M;
    }
#if !UE_BUILD_SHIPPING && WITH_EDITOR
    bool DumpCC0Pieces(const FString& Path,int32 Slot,const FTransform& Frame,UProceduralMeshComponent* Hard,UProceduralMeshComponent* Wheel,
                       const TArray<TWeakObjectPtr<UProceduralMeshComponent>>& Pieces,bool bRaised=false,bool bClosure=false,bool bPedal=false)
    {
        FString Root=FPaths::ConvertRelativePathToFull(FPaths::ProjectDir()/TEXT("../target")),Full=FPaths::ConvertRelativePathToFull(Path);
        FPaths::NormalizeDirectoryName(Root);FPaths::CollapseRelativeDirectories(Root);FPaths::NormalizeFilename(Full);FPaths::CollapseRelativeDirectories(Full);
        if(!Full.StartsWith(Root+TEXT("/"),ESearchCase::IgnoreCase)||!Hard||!Wheel||(Pieces.Num()!=(bRaised?(bClosure?26:20):15)&&!(bPedal&&Pieces.Num()==54)))return false;
        FBufferArchive A;uint32 Magic=0x54494652,Version=1;int32 Count=2+Pieces.Num();A<<Magic;A<<Version;A<<Slot;A<<Count;
        const auto Write=[&](int32 Kind,UProceduralMeshComponent* C)->bool
        {
            if(!C)return false;const auto T=HumanRuntimeQA::ReadProc(C,Frame);int32 Num=T.Num();if(Num<=0)return false;A<<Kind;A<<Num;
            for(const auto& Tri:T)for(const auto& P:Tri.V){if(P.ContainsNaN())return false;float X=P.X,Y=P.Y,Z=P.Z;A<<X;A<<Y;A<<Z;}
            return true;
        };
        if(!Write(1,Hard)||!Write(7,Wheel))return false;
        for(int32 I=0;I<Pieces.Num();++I)if(!Write(100+I,Pieces[I].Get()))return false;
        return FFileHelper::SaveArrayToFile(A,*Full);
    }
#endif
#if !UE_BUILD_SHIPPING
    // Explicit diagnostic export of the exact procedural chassis and control
    // triangles installed by Bind, in axle-centred cm. No production work.
    // Reuse the RFIT reader; the Formula slot is the family identifier.
    void ExportFormulaFit(int32 Slot,const FVector& Cockpit,
                          const FormulaArt::FMesh& Tub,const FormulaArt::FMesh& Wheel,
                          const FormulaArt::FMesh* Interior,bool bCandidate=false)
    {
        FString Report,Directory;
        const auto& Opt=FSimAppOptions::Get();
        if(!Opt.GT3CockpitReport.Read(Report)||!(Report.EndsWith(TEXT("formula-fit-export"))||Report.EndsWith(TEXT("formula-candidate-fit-export"))||Report.EndsWith(TEXT("formula-turn-candidate-fit-export"))||Report.EndsWith(TEXT("formula-paddle-fit-export")))
            ||!Opt.Out.Read(Directory)||Directory.IsEmpty())return;
        Directory=FPaths::ConvertRelativePathToFull(Directory);
        FPaths::NormalizeDirectoryName(Directory);
        FPaths::CollapseRelativeDirectories(Directory);
        FString Root=FPaths::ConvertRelativePathToFull(FPaths::ProjectDir()/TEXT(".."));
        FPaths::NormalizeDirectoryName(Root);FPaths::CollapseRelativeDirectories(Root);
        FString Out=FPaths::ConvertRelativePathToFull(Report+FString::Printf(TEXT(".%02d.bin"),Slot));
        FPaths::NormalizeFilename(Out);FPaths::CollapseRelativeDirectories(Out);
        if(!Out.StartsWith(Directory+TEXT("/"),ESearchCase::IgnoreCase)
            ||!Directory.StartsWith(Root+TEXT("/"),ESearchCase::IgnoreCase)
            ||FPaths::FileExists(Out))return;
        const FBox Near(Cockpit+FVector(-95,-48,5),Cockpit+FVector(145,48,100));
        const FTransform Grip(FRotator(9.,0.,0.),Cockpit+FVector(bCandidate?44.:34.,0.,56.8));
        FBufferArchive Archive;uint32 Magic=0x54494652u,Version=1;
        const bool bPaddle=Report.EndsWith(TEXT("formula-paddle-fit-export"));
        // Actual separate moving blade source, exported in its neutral
        // wheel-local mounting pose, not the already baked wheel control trim.
        const FormulaArt::FMesh Blades[]={bPaddle?RaceDriver::PaddleBlade(-1.):FormulaArt::FMesh{},
                                         bPaddle?RaceDriver::PaddleBlade(1.):FormulaArt::FMesh{}};
        int32 Parts=(Interior?6:2)+(bPaddle?2:0),Id=Slot;Archive<<Magic;Archive<<Version;Archive<<Id;Archive<<Parts;
        for(int32 PartIndex=0;PartIndex<Parts;++PartIndex)
        {
            const int32 Kind=PartIndex==0?1:PartIndex==1?7:PartIndex==2?4:PartIndex==3?5:PartIndex==4?2:PartIndex==5?6:PartIndex==6?12:13;
            const auto& Mesh=PartIndex==0?Tub:PartIndex==1?Wheel:PartIndex>=6?Blades[PartIndex-6]:Interior[PartIndex-2];
            TArray<FVector> Points;
            for(int32 K=0;K+2<Mesh.I.Num();K+=3)
            {
                FVector V[3];FBox Bounds(ForceInit);
                for(int32 J=0;J<3;++J)
                {
                    V[J]=Mesh.P[Mesh.I[K+J]];
                    if(Kind==7)V[J]=Grip.TransformPosition(V[J]);
                    if(Kind==12||Kind==13)
                    {
                        const double S=Kind==12?-1.:1.;
                        // FArm::Pose uses contact(0,14*S,-.65) + blade
                        // offset(2.5,-7*S,2.74). Pull rotates about local Z.
                        V[J]=Grip.TransformPosition(V[J]+FVector(2.5,7.*S,2.09));
                    }
                    Bounds+=V[J];
                }
                if(Kind==1&&!Near.Intersect(Bounds))continue;
                Points.Append(V,3);
            }
            int32 Count=Points.Num()/3,Part=Kind;Archive<<Part;Archive<<Count;
            for(const FVector& V:Points)
            { float X=float(V.X),Y=float(V.Y),Z=float(V.Z);Archive<<X;Archive<<Y;Archive<<Z; }
        }
        if(bPaddle)UE_LOG(LogTemp,Display,TEXT("FormulaPaddleFitExport slot=%d right_tri=%d left_tri=%d neutral_local_pivot_x=2.5 pivot_y=+/-7 pivot_z=2.09 pull_deg=+/-10.6 diagnostic_only=1"),Slot,Blades[0].I.Num()/3,Blades[1].I.Num()/3);
        const bool Ok=FFileHelper::SaveArrayToFile(Archive,*Out);
        UE_LOG(LogTemp,Display,TEXT("FormulaFitExport slot=%d bytes=%lld ok=%d"),Slot,int64(Archive.Num()),Ok?1:0);
    }

    void ExportTeamOrigin(int32 Slot,const FVector& D,const FormulaArt::FMesh& Tub,
                          const FormulaArt::FMesh& Wheel,const FormulaArt::FMesh* Interior,
                          const FormulaTeamOrigin::FCapture& C)
    {
        FString Report,Directory;const auto& Opt=FSimAppOptions::Get();
        if(Slot<0||Slot>=22||!Interior||!Opt.GT3CockpitReport.Read(Report)
            ||!Report.EndsWith(TEXT("formula-team-origin-export"))||!Opt.Out.Read(Directory)||Directory.IsEmpty())return;
        Directory=FPaths::ConvertRelativePathToFull(Directory);
        FPaths::NormalizeDirectoryName(Directory);FPaths::CollapseRelativeDirectories(Directory);
        FString Root=FPaths::ConvertRelativePathToFull(FPaths::ProjectDir()/TEXT(".."));
        FPaths::NormalizeDirectoryName(Root);FPaths::CollapseRelativeDirectories(Root);
        FString Out=FPaths::ConvertRelativePathToFull(Report+FString::Printf(TEXT(".%02d.bin"),Slot));
        FPaths::NormalizeFilename(Out);FPaths::CollapseRelativeDirectories(Out);
        if(!Out.StartsWith(Directory+TEXT("/"),ESearchCase::IgnoreCase)
            ||!Directory.StartsWith(Root+TEXT("/"),ESearchCase::IgnoreCase)||FPaths::FileExists(Out))return;
        if(!C.bValid||C.Face.Num()*3!=Tub.I.Num()||C.Raw.IsEmpty())
        {UE_LOG(LogTemp,Error,TEXT("FormulaOrigin slot=%d invalid lineage"),Slot);return;}
        // Legacy RFIT near ROI, expressed in actual axle-centred space.
        const FBox Near(D+FVector(-95,-48,5),D+FVector(145,48,100));
        const auto Relevant=[](uint16 Kind)
        {return (Kind>=FormulaTeamOrigin::NoseHull&&Kind<=FormulaTeamOrigin::ThroatHullR)
          ||Kind==FormulaTeamOrigin::Floor||Kind==FormulaTeamOrigin::Keel;};
        TArray<int32> Final;TBitArray<> RawKeep(false,C.Raw.Num());
        for(int32 K=0;K<Tub.I.Num();K+=3)
        {
            const uint32 R=C.Face[K/3];if(R>=uint32(C.Raw.Num())){UE_LOG(LogTemp,Error,TEXT("FormulaOrigin invalid parent"));return;}
            FBox B(ForceInit);for(int J=0;J<3;++J)B+=Tub.P[Tub.I[K+J]];
            if(Near.Intersect(B)||Relevant(C.Raw[R].Kind)){Final.Add(K/3);RawKeep[int32(R)]=true;}
        }
        // Full directional source surfaces for every relevant primitive, not
        // only hit triangles. Protected raw parents of exported final faces also retained.
        for(int32 K=0;K<C.Raw.Num();++K)if(Relevant(C.Raw[K].Kind))RawKeep[K]=true;
        int32 RawCount=0;for(int32 K=0;K<RawKeep.Num();++K)if(RawKeep[K])++RawCount;
        FBufferArchive A;uint32 Magic=0x314F5446u,Version=1;int32 S=Slot,Team=Slot/2,Car=Slot+1;
        int32 TotalRaw=C.Raw.Num(),TotalFinal=Tub.I.Num()/3,FinalCount=Final.Num(),Parts=5;
        TBitArray<> VertexKeep(false,Tub.P.Num());
        for(int32 F:Final)for(int J=0;J<3;++J)VertexKeep[Tub.I[3*F+J]]=true;
        int32 VertexCount=0;for(int32 V=0;V<VertexKeep.Num();++V)if(VertexKeep[V])++VertexCount;
        // Exact little-endian byte count (not a scenario estimate), before
        // allocation or disk writes. Keep one slot scoped and bounded.
        int64 ExactBytes=68+78ll*RawCount+22ll*FinalCount+84ll*VertexCount;
        for(int32 J=0;J<5;++J)
        {
            const auto& M=J==4?Wheel:Interior[J];if(M.I.Num()%3){UE_LOG(LogTemp,Error,TEXT("FormulaOrigin invalid part"));return;}
            TBitArray<> Keep(false,M.P.Num());for(int32 V:M.I)Keep[V]=true;
            int32 N=0;for(int32 V=0;V<Keep.Num();++V)if(Keep[V])++N;
            ExactBytes+=10+16ll*(M.I.Num()/3)+84ll*N;
        }
        constexpr int64 MaxArchiveBytes=32ll*1024*1024;
        if(ExactBytes>MaxArchiveBytes){UE_LOG(LogTemp,Error,TEXT("FormulaOrigin slot=%d archive bound exceeded bytes=%lld"),Slot,ExactBytes);return;}
        A.Reserve(int32(ExactBytes));
        A<<Magic;A<<Version;A<<S;A<<Team;A<<Car;
        const auto Vec=[&](const FVector& V){double X=V.X,Y=V.Y,Z=V.Z;A<<X;A<<Y;A<<Z;};
        const auto UV=[&](const FVector2D& V){double X=V.X,Y=V.Y;A<<X;A<<Y;};
        const auto Col=[&](const FLinearColor& C0){float R=C0.R,G=C0.G,B=C0.B,Alpha=C0.A;A<<R;A<<G;A<<B;A<<Alpha;};
        Vec(D);A<<TotalRaw;A<<TotalFinal;A<<RawCount;A<<FinalCount;A<<Parts;A<<VertexCount;
        for(int32 K=0;K<RawKeep.Num();++K)if(RawKeep[K])
        {
            uint32 R=uint32(K);uint16 Kind=C.Raw[K].Kind;A<<R;A<<Kind;
            for(const FVector& P:C.Raw[K].P)Vec(P-D);
        }
        const auto Vertex=[&](const FormulaArt::FMesh& M,int32 V,const FTransform& Transform,bool bLocal)
        {
            int32 Id=V;A<<Id;
            Vec(bLocal?Transform.TransformPosition(M.P[V]):M.P[V]-D);
            Vec(bLocal?Transform.TransformVectorNoScale(M.N[V]):M.N[V]);UV(M.UV[V]);Col(M.C[V]);
        };
        for(int32 F:Final)
        {
            uint32 Ord=uint32(F),R=C.Face[F];uint16 Kind=C.Raw[R].Kind;A<<Ord;A<<R;A<<Kind;
            for(int J=0;J<3;++J){int32 V=Tub.I[3*F+J];A<<V;}
        }
        for(int32 V=0;V<VertexKeep.Num();++V)if(VertexKeep[V])Vertex(Tub,V,FTransform::Identity,false);
        const FTransform Grip(FRotator(9.,0.,0.),FVector(34.,0.,56.8));
        for(int32 J=0;J<5;++J)
        {
            uint16 Kind=uint16(FormulaTeamOrigin::SeatCushion+J);
            const auto& M=J==4?Wheel:Interior[J];int32 Count=M.I.Num()/3;
            TBitArray<> Keep(false,M.P.Num());for(int32 V:M.I)Keep[V]=true;
            int32 N=0;for(int32 V=0;V<Keep.Num();++V)if(Keep[V])++N;
            A<<Kind;A<<Count;A<<N;
            for(int32 F=0;F<Count;++F){uint32 Ord=F;A<<Ord;for(int K=0;K<3;++K){int32 V=M.I[3*F+K];A<<V;}}
            for(int32 V=0;V<Keep.Num();++V)if(Keep[V])Vertex(M,V,Grip,J==4);
        }
        if(A.Num()!=ExactBytes){UE_LOG(LogTemp,Error,TEXT("FormulaOrigin slot=%d archive count mismatch actual=%lld expected=%lld"),Slot,int64(A.Num()),ExactBytes);return;}
        const bool Ok=FFileHelper::SaveArrayToFile(A,*Out);
        UE_LOG(LogTemp,Display,TEXT("FormulaOrigin slot=%d raw=%d/%d final=%d/%d bytes=%lld ok=%d"),Slot,RawCount,TotalRaw,FinalCount,TotalFinal,int64(A.Num()),Ok?1:0);
    }
#endif

    FColor TrimOf(int32 Slot)
    {
        if(const auto* Body=TeamBody(Slot)) return Body->Finish[FormulaTeam::Accent];
        return Slot%3==0 ? FormulaArt::Flash : Slot%3==1 ? FormulaArt::White : FColor(76,231,208,88);
    }
}

bool FFormulaGrid::Bind(UWorld* World,const TArray<FLinearColor>& Paint)
{
    using namespace FormulaArt;
    auto* Material=LoadObject<UMaterialInterface>(nullptr,
        TEXT("/Game/Spike/Materials/M_GT3CabinStable.M_GT3CabinStable"));
    if (!World || !Material || Cars.Num()) return false;
    const FMesh Wheels[]={MakeWheel(true,-1),MakeWheel(true,1),MakeWheel(false,-1),MakeWheel(false,1)};
    Cars.Reserve(RaceLineup::Num());
#if !UE_BUILD_SHIPPING
    FString DriverFigure,PoseReport;
    const bool bHumanDiagnostic=FSimAppOptions::Get().DriverFigure.Read(DriverFigure)&&DriverFigure.Equals(TEXT("v2"),ESearchCase::IgnoreCase)&&
        FSimAppOptions::Get().GT3CockpitReport.Read(PoseReport)&&(PoseReport.EndsWith(TEXT("formula-driver-pose-qa"))||PoseReport.EndsWith(TEXT("formula-driver-turn-qa"))||PoseReport.EndsWith(TEXT("formula-driver-six-turn-qa"))||PoseReport.EndsWith(TEXT("formula-driver-paddle-qa")));
    const bool bPaddleDiagnostic=bHumanDiagnostic&&PoseReport.EndsWith(TEXT("formula-driver-paddle-qa"));
    const bool bSixDiagnostic=bHumanDiagnostic&&(bPaddleDiagnostic||PoseReport.EndsWith(TEXT("formula-driver-six-turn-qa")));
    const bool bTurnDiagnostic=bSixDiagnostic||(bHumanDiagnostic&&PoseReport.EndsWith(TEXT("formula-driver-turn-qa")));
    auto* HumanAsset=bHumanDiagnostic?LoadObject<USkeletalMesh>(nullptr,TEXT("/Game/DriverRedesign20261229/Anatomical/DriverCrestAdultAnatomical.DriverCrestAdultAnatomical")):nullptr;
#else
    constexpr bool bHumanDiagnostic=false;
#endif
    FString CC0Sample;
    CC0FormulaProof::FReplayIdentity CC0Identity;double CC0Degrees=0.;
    FString RaisedSample;
    const bool bOfficial=OfficialDriverRuntime::Enabled();
#if !UE_BUILD_SHIPPING && WITH_EDITOR
    const bool bSignedRequested=!bOfficial&&FParse::Value(FCommandLine::Get(),TEXT("SimAppFormulaCC0Sample="),CC0Sample);
    const bool bRaisedRequested=bOfficial||FParse::Value(FCommandLine::Get(),TEXT("SimAppFormulaCC0RaisedSample="),RaisedSample);
#else
    constexpr bool bSignedRequested=false;
    const bool bRaisedRequested=bOfficial;
#endif
    if(bOfficial)RaisedSample=TEXT("closure");
    const bool bCC0Requested=!bHumanDiagnostic&&(bSignedRequested!=bRaisedRequested);
    const bool bRaised=bCC0Requested&&bRaisedRequested;
    const bool bApprovedGrip=bRaised&&RaisedSample==TEXT("closure")&&
        (bOfficial||(FParse::Param(FCommandLine::Get(),TEXT("SimAppFormulaCC0PhotoWheel"))&&
        FParse::Param(FCommandLine::Get(),TEXT("SimAppFormulaCC0ApprovedGrip"))));
    const bool bCC0Valid=bCC0Requested&&(bApprovedGrip?FormulaCC0ApprovedGrip::Replay(CC0Identity,bOfficial||FParse::Param(FCommandLine::Get(),TEXT("SimAppFormulaCC0FullGripRange"))):
        (bRaised?FormulaCC0RaisedParts::Replay(RaisedSample,CC0Identity):CC0FormulaProof::LoadSignedExactIdentity(CC0Sample,CC0Identity,CC0Degrees)));
    const bool bSingleChannel=bRaised&&RaisedSample==TEXT("pedal-single");
    const bool bPedal=bSingleChannel||(bRaised&&RaisedSample==TEXT("pedal"));
    const bool bClosure=bPedal||(bRaised&&RaisedSample==TEXT("closure"));
    if(bRaised)CC0Sample=bSingleChannel?TEXT("raised-neutral-pedal-single"):bPedal?TEXT("raised-neutral-pedal"):(bClosure?TEXT("raised-neutral-closure"):TEXT("raised-neutral"));
    if(bOfficial&&bCC0Valid)CC0Identity.AssetObjectPath=TEXT("/Game/DriverRedesign20261229/OfficialCC0FormulaGripV2LODProof/DriverAdultOfficialLODProof.DriverAdultOfficialLODProof");
    auto* CC0Asset=bCC0Valid?LoadObject<USkeletalMesh>(nullptr,*CC0Identity.AssetObjectPath):nullptr;
    if(bOfficial)OfficialF1Report(FString::Printf(TEXT("requested=%d valid=%d asset=%d path=%s"),bCC0Requested,bCC0Valid,CC0Asset?1:0,*CC0Identity.AssetObjectPath));
    if(bCC0Requested&&!CC0Asset)UE_LOG(LogTemp,Error,TEXT("CC0Formula exact sample/asset unavailable: %s; legacy retained"),*CC0Sample);
    for (int32 J=0;J<RaceLineup::Num();++J)
    {
        if (RaceLineup::ClassOf(J,ERaceClass::Formula)!=ERaceClass::Formula) { Cars.AddDefaulted(); continue; }
        auto* Owner=World->SpawnActor<AActor>();
        if (!Owner) return false;
        FColor Livery=Paint.IsValidIndex(J) ? Paint[J].ToFColor(true) : White;
        Livery.A=74;
        const FColor Trim=TrimOf(J);
        const auto* Team=TeamBody(J);
        auto& Car=Cars.AddDefaulted_GetRef();
        Car.OriginalPaint=Livery;
        const auto TubMesh=Team ? FormulaTeam::Chassis(*Team,nullptr,J+1) : Chassis(Livery,Trim,J+1);
        const auto WheelMesh=Controls(Trim);
        // Unoccupied static inspection only; not a claim of successful hand fit.
        const bool bRBMode=bOfficial||FParse::Param(FCommandLine::Get(),TEXT("SimAppFormulaRBPreview"));
        const bool bMCLMode=bOfficial||FParse::Param(FCommandLine::Get(),TEXT("SimAppFormulaMCLPreview"));
        const bool bExtraMode=bOfficial||FParse::Param(FCommandLine::Get(),TEXT("SimAppFormulaAdditionalPreview"));
        const bool bExtendedMode=bOfficial||FParse::Param(FCommandLine::Get(),TEXT("SimAppFormulaExtendedPreview"));
        const auto* Extended=bApprovedGrip&&Team&&bExtendedMode?FormulaTeamRBProof::Extended(J):nullptr;
        const bool bRBPreview=!Extended&&bApprovedGrip&&Team&&(J==4||J==5)&&bRBMode;
        const bool bMCLPreview=!Extended&&bApprovedGrip&&Team&&(((J==0||J==1)&&bMCLMode)||((J==6||J==7||J==20||J==21)&&bExtraMode));
        const bool bTeamPreview=bRBPreview||bMCLPreview||Extended;
        const bool bPhotoRequested=bRaised&&RaisedSample==TEXT("closure")&&((J==22&&!bRBMode&&!bMCLMode&&!bExtraMode&&!bExtendedMode)||bTeamPreview)&&
            (bOfficial||FParse::Param(FCommandLine::Get(),TEXT("SimAppFormulaCC0PhotoWheel")));
        SpectatorBody::FMesh PhotoWheel,PhotoRocker;
        TArray<CC0FormulaProof::FInteriorSection> PhotoColumns;
        bool bPhotoReady=bPhotoRequested&&FormulaCC0PhotoWheel::Load(PhotoWheel,PhotoColumns,bApprovedGrip?&PhotoRocker:nullptr);
        if(bPhotoRequested&&!bPhotoReady){UE_LOG(LogTemp,Error,TEXT("CC0Formula measured wheel package unavailable; original closure retained"));}
#if !UE_BUILD_SHIPPING && WITH_EDITOR
        if(Team&&(J==4||J==5)&&FParse::Param(FCommandLine::Get(),TEXT("SimAppFormulaRBShadow")))
        {
            FMesh Interior[4];FormulaTeamOrigin::FCapture Origin;
            const auto Candidate=FormulaTeam::Chassis(*Team,nullptr,J+1,Interior,nullptr,&Origin);
            FMesh Expanded;
            if(!FormulaTeamRBProof::VerifyShadow(J,Seat(J),Candidate,Origin,FParse::Param(FCommandLine::Get(),TEXT("SimAppFormulaRBPreviewShadow"))?&Expanded:nullptr))UE_LOG(LogTemp,Error,TEXT("FormulaRBShadow rejected source slot=%d"),J);
        }
        if(!Team&&J==22)ExportCC0RaisedOrigin(J,Livery,Trim,TubMesh,WheelMesh);
#endif
#if !UE_BUILD_SHIPPING
        FString FitReport;
        if(Team&&J<22&&FSimAppOptions::Get().GT3CockpitReport.Read(FitReport)
            &&FitReport.EndsWith(TEXT("formula-team-origin-export")))
        {
            FMesh Interior[4];FormulaTeamOrigin::FCapture Origin;
            const auto Mesh=FormulaTeam::Chassis(*Team,nullptr,J+1,Interior,nullptr,&Origin);
            ExportTeamOrigin(J,Seat(J),Mesh,WheelMesh,Interior,Origin);
        }
        else if(FSimAppOptions::Get().GT3CockpitReport.Read(FitReport)&&(FitReport.EndsWith(TEXT("formula-fit-export"))||FitReport.EndsWith(TEXT("formula-candidate-fit-export"))||FitReport.EndsWith(TEXT("formula-turn-candidate-fit-export"))||FitReport.EndsWith(TEXT("formula-paddle-fit-export"))))
        {
            FMesh Interior[4];
            const bool bTurn=FitReport.EndsWith(TEXT("formula-turn-candidate-fit-export"));
            const bool bCandidate=bTurn||FitReport.EndsWith(TEXT("formula-candidate-fit-export"))||FitReport.EndsWith(TEXT("formula-paddle-fit-export"));
            if(!bCandidate||!Team)
            {
            FormulaAdultTurn::FContext Turn;
            const auto Structural=Team?FormulaTeam::Chassis(*Team,nullptr,J+1,Interior):Chassis(Livery,Trim,J+1,Interior,bCandidate,bTurn?&Turn:nullptr);
            if(bTurn)UE_LOG(LogTemp,Display,TEXT("FormulaTurnFitExport slot=%d authored_parts=%d source_tri=%d candidate_tri=%d diagnostic_only=1"),J,Turn.Parts.Num(),Turn.Outer.Num(),Structural.I.Num()/3);
            ExportFormulaFit(J,Seat(J),Structural,WheelMesh,Interior,bCandidate);
            }
        }
#endif
        Car.Tub=TubMesh.Install(Owner,Material);
        if(CC0Asset&&((!bRBMode&&!bMCLMode&&!bExtraMode&&!bExtendedMode&&!Team&&J==22&&Seat(J).IsNearlyZero())||bTeamPreview))
        {
            FormulaArt::FMesh Candidate;TArray<CC0FormulaProof::FInteriorSection> Sections;
            bool SourceOK=false;auto Identity=CC0Identity;
            if(bTeamPreview)
            {
                FMesh Interior[4];FormulaTeamOrigin::FCapture Origin;
                const auto Source=FormulaTeam::Chassis(*Team,nullptr,J+1,Interior,nullptr,&Origin);
                CaptureOfficialRB2(J,Seat(J),Source,Origin);
                FString Why;const bool bShadowOK=FormulaTeamRBProof::VerifyShadow(J,Seat(J),Source,Origin,&Candidate,&Why);
                if(bOfficial)OfficialF1Report(FString::Printf(TEXT("slot=%d photo=%d shadow=%d %s"),J,bPhotoReady,bShadowOK,*Why));
                const bool HaloOK=!bOfficial||!bShadowOK||ApplyOfficialHaloEyeOpening(Candidate,Source,Origin,*Team,J);
                SourceOK=bPhotoReady&&bShadowOK&&HaloOK;
                if(bOfficial)OfficialF1Report(FString::Printf(TEXT("slot=%d halo_eye_opening=%d"),J,HaloOK));
                UE_LOG(LogTemp,Display,TEXT("FormulaRBPreview source slot=%d photo=%d shadow=%d"),J,bPhotoReady?1:0,bShadowOK?1:0);
                Identity.ReplayRelativePath=TEXT("driver-redesign-20261229/hand-posing-axis-corrected/real-grip-reference/rb-approved-grip-preview.json");
                Identity.ReplayFileFNV=0x3f9f6e770baf5597ull;Identity.ReplayPoseSHA=TEXT("fae8ec6d0ee0b036b29fe11eb8033748bc481455bcdb604a26ebd8bc5e28399e");Identity.Sample=FName(TEXT("rb-neutral"));
                if(Extended){Identity.ReplayRelativePath=FormulaTeamRBProof::BundlePath(*Extended,TEXT("-extended-pose.json")); Identity.ReplayFileFNV=Extended->PoseHash;Identity.ReplayPoseSHA=Extended->PoseSHA;}
                if(bMCLPreview){Identity.ReplayRelativePath=TEXT("driver-redesign-20261229/hand-posing-axis-corrected/real-grip-reference/mcl-approved-grip-preview.json");Identity.ReplayFileFNV=0x5cf919908eddce03ull;Identity.ReplayPoseSHA=TEXT("6ba971a482b9f88369f16499a3381a337b795f50a30c1ae9c5972049b24b5b2f");}
            }
            #if !UE_BUILD_SHIPPING && WITH_EDITOR
            else SourceOK=bRaised?BuildCC0RaisedCabin(J,Livery,Trim,TubMesh,WheelMesh,Candidate,bClosure):BuildCC0SignedCabin(J,Livery,Trim,WheelMesh,Candidate);
#endif
            const FVector ExtKnees[]={Extended?Extended->KneeR:FVector::ZeroVector,Extended?Extended->KneeL:FVector::ZeroVector};
            const bool PartsOK=SourceOK&&(bRaised?FormulaCC0RaisedParts::Load(Sections,bClosure,bSingleChannel):CC0FormulaProof::LoadNeutralInterior(Sections));
            const bool LiningOK=PartsOK&&(!bTeamPreview||FormulaTeamRBProof::ApplyLining(Sections,bMCLPreview,Extended));
            const bool ReplayOK=LiningOK&&Car.CC0.BindHidden(Car.Tub.Get(),CC0Asset,Identity);
            const bool PedalOK=ReplayOK&&(!(bPedal||bApprovedGrip)||FormulaCC0RaisedPedals::BindNeutral(Car.CC0,bSingleChannel,bMCLPreview?2:bRBPreview?1:0,Extended?ExtKnees:nullptr,Extended?Extended->Foot:FVector::ZeroVector));
            if(bOfficial)OfficialF1Report(FString::Printf(TEXT("slot=%d parts=%d liner=%d replay=%d pedals=%d"),J,PartsOK,LiningOK,ReplayOK,PedalOK));
            if(PedalOK)
            {
                if(bPedal&&FParse::Param(FCommandLine::Get(),TEXT("SimAppFormulaCC0PedalFHR")))
                {
                    TArray<CC0FormulaProof::FInteriorSection> VisibleFHR;
                    if(FormulaCC0RaisedParts::LoadVisibleFHR(VisibleFHR)){Sections.Append(MoveTemp(VisibleFHR));UE_LOG(LogTemp,Display,TEXT("CC0Formula visible fixed FHR upper/lap only; hidden lower6point NOT accepted"));}
                    else {UE_LOG(LogTemp,Error,TEXT("CC0Formula visible FHR package rejected; retained brake-only preview without restraints"));}
                }
                if(bPhotoReady)
                {
                    if(Sections.Num()!=26||PhotoColumns.Num()!=2||Sections[22].Name!=FName(TEXT("column_shaft"))||Sections[23].Name!=FName(TEXT("column_bearing")))bPhotoReady=false;
                    else
                    {
                        Sections[22]=MoveTemp(PhotoColumns[0]);Sections[23]=MoveTemp(PhotoColumns[1]);
                        UE_LOG(LogTemp,Display,TEXT("CC0Formula actual measured photo-wheel replaces only shaft and bearing; supported stays retained"));
                    }
                }
                if(bTeamPreview)Car.CC0.Get()->SetRelativeLocation(Seat(J));
                Car.CC0Cabin=Candidate.Install(Owner,Material);
                Car.CC0Cabin->SetVisibility(false,false);
                for(int32 K=0;K<Sections.Num();++K)
                {
                    const auto& S=Sections[K];
                    // Keep actual team outer shell, Halo, pillar and intake; only
                    // the verified common interior components enter this preview.
                    if(bTeamPreview&&(K==0||K==2||K==5||K==6||K==20||K==21)){Car.CC0Pieces.AddDefaulted();continue;}
                    auto* P=MakeCC0Piece(S,Livery).Install(Owner,Material);
                    FVector Offset=bTeamPreview?Seat(J):FVector::ZeroVector;
                    if(bRBPreview&&(K==22||K==23))Offset.X-=1.65;
                    if(bMCLPreview&&(K==22||K==23))Offset+=FVector(-6.5,0.,2.);
                    if(Extended&&(K==22||K==23))Offset+=Extended->Wheel-FVector(46.,0.,54.8);
                    if(Extended&&K>=10&&K<=19)Offset+=Extended->Foot;
                    if(Extended&&Extended->PitchDeg!=9.&&K>=22&&K<=25)
                    {
                        const FQuat R(FRotator(Extended->PitchDeg-9.,0.,0.));
                        const FVector Centre(46.,0.,54.8),Origin=Seat(J)+Extended->Wheel-R.RotateVector(Centre);
                        P->SetRelativeLocationAndRotation(Origin+R.RotateVector(S.RelativePivot),R);
                    }
                    else P->SetRelativeLocation(S.RelativePivot+Offset);
                    P->SetVisibility(false,false);Car.CC0Pieces.Add(P);
                }
                Car.CC0Sample=bPhotoReady?TEXT("raised-neutral-photo-wheel"):CC0Sample;Car.CC0Degrees=CC0Degrees;
                if(bPhotoReady)
                {
                    auto* Lamp=NewObject<UPointLightComponent>(Owner);
                    Owner->AddInstanceComponent(Lamp);Lamp->SetupAttachment(Car.Tub.Get());
                    Lamp->SetMobility(EComponentMobility::Movable);Lamp->SetRelativeLocation(FVector(22.,0.,75.));
                    Lamp->SetIntensityUnits(ELightUnits::Candelas);Lamp->SetIntensity(.75f);Lamp->SetAttenuationRadius(80.f);
                    Lamp->SetLightColor(FLinearColor::White);Lamp->SetCastShadows(true);Lamp->RegisterComponent();
                    UE_LOG(LogTemp,Display,TEXT("CC0Formula unoccupied measured-wheel inspection lamp 0.75cd, ordinary lighting unchanged"));
                }
                // Explicit private inspection lamp only. Neither the product
                // nor the ordinary/other diagnostic lighting and materials change.
                if(bPedal&&FParse::Param(FCommandLine::Get(),TEXT("SimAppFormulaCC0PedalView"))&&
                    FParse::Param(FCommandLine::Get(),TEXT("SimAppFormulaCC0PedalInspectLight")))
                {
                    auto* Lamp=NewObject<UPointLightComponent>(Owner);
                    Owner->AddInstanceComponent(Lamp);Lamp->SetupAttachment(Car.Tub.Get());
                    Lamp->SetMobility(EComponentMobility::Movable);Lamp->SetRelativeLocation(FVector(90.,0.,46.));
                    Lamp->SetIntensityUnits(ELightUnits::Candelas);Lamp->SetIntensity(3.f);Lamp->SetAttenuationRadius(65.f);
                    Lamp->SetLightColor(FLinearColor::White);Lamp->SetCastShadows(true);Lamp->RegisterComponent();
                    UE_LOG(LogTemp,Display,TEXT("CC0FormulaPedal diagnostic neutral inspection lamp 3cd radius65cm; ordinary lighting unchanged"));
                }
                if(bRaised)
                {
                    UE_LOG(LogTemp,Display,TEXT("CC0Formula RAISED VISUAL PREVIEW bind slot=%d pieces=%d; neutral only, physical endpoint/continuous/6point NOT accepted"),J,Car.CC0Pieces.Num());
                }
                else
                {
                    UE_LOG(LogTemp,Display,TEXT("CC0Formula EXACT FROZEN bind PASS slot=%d sample=%s degrees=%.6f pieces=%d; continuous/6point/full range NOT accepted"),J,*CC0Sample,CC0Degrees,Car.CC0Pieces.Num());
                }
            }
            else {if(bPedal||bTeamPreview)Car.CC0.Remove();UE_LOG(LogTemp,Error,TEXT("CC0Formula exact frozen source/bind rejected slot=%d; previous car retained"),J);}
        }
 #if !UE_BUILD_SHIPPING
        if(bHumanDiagnostic&&!Team&&(J==22||J==23))
        {
            const bool bBound=Car.Human.Bind(Car.Tub.Get(),HumanAsset,bTurnDiagnostic,bSixDiagnostic);
            if(bBound)
            {
                FormulaAdultTurn::FContext Turn;Turn.bVisualTurnPreview=bTurnDiagnostic;Turn.bVisualSixPointPreview=bSixDiagnostic;
                Car.CandidateTub=Chassis(Livery,Trim,J+1,nullptr,true,bTurnDiagnostic?&Turn:nullptr).Install(Owner,Material);
                Car.CandidateTub->SetVisibility(false,false);
                if(bTurnDiagnostic)
                {
                    const auto Belts=FormulaHumanTurnHarness::Shoulder(0.,Flash);
                    Car.TurnShoulder=Belts.Install(Owner,Material);
                    Car.TurnShoulder->SetVisibility(false,false);
                    const auto* Sect=Car.CandidateTub->GetProcMeshSection(0);
                    UE_LOG(LogTemp,Display,TEXT("FormulaHumanTurnDiagnostic bind slot=%d candidate_tri=%d shoulder_tri=%d visual_restraint_points=%d"),J,
                        Sect?Sect->ProcIndexBuffer.Num()/3:0,Belts.I.Num()/3,bSixDiagnostic?6:4);
                }
            }
            UE_LOG(LogTemp,Display,TEXT("FormulaHumanDiagnostic bind slot=%d asset=%d bound=%d"),J,HumanAsset?1:0,bBound?1:0);
        }
#endif
        Car.Helm=RaceDriver::ShellHelmet(Livery,Trim,false).Install(Owner,Material);
        // BuildCC0RaisedCabin above always verifies original source. Only the
        // separately requested, successfully bound frozen closure receives the
        // candidate wheel. Ordinary/failed-bind paths retain original geometry.
        const bool bRecessPreview=bRaised&&RaisedSample==TEXT("closure")&&J==22&&Car.CC0.Get()&&Car.CC0Cabin.IsValid()&&
            FParse::Param(FCommandLine::Get(),TEXT("SimAppFormulaCC0AuthenticGripRecess"));
        if(bPhotoReady&&Car.CC0Sample==TEXT("raised-neutral-photo-wheel")&&Car.CC0.Get()&&Car.CC0Cabin.IsValid())
        {
            Car.Controls=PhotoWheel.Install(Owner,Material);
            if(bApprovedGrip)
            {
                auto* R=PhotoRocker.Install(Owner,Material);
                if(R)
                {
                    Car.CC0Rocker=R;R->AttachToComponent(Car.Controls.Get(),FAttachmentTransformRules::KeepRelativeTransform);
                    R->SetRelativeTransform(FTransform(FQuat::Identity,FVector(2.04,0.,5.46)));
                }
            }
            UE_LOG(LogTemp,Display,TEXT("CC0Formula full measured photo wheel, approved_grip_preview=%d"),Car.CC0.IsAngleDriven()?1:0);
        }
        else if(bRecessPreview)
        {
            Car.Controls=Controls(Trim,false,true).Install(Owner,Material);
            UE_LOG(LogTemp,Display,TEXT("CC0Formula authentic grip recess FROZEN NEUTRAL preview; deeper turn unaccepted"));
        }
        else
        Car.Controls=WheelMesh.Install(Owner,Material);
#if !UE_BUILD_SHIPPING
        if(bPaddleDiagnostic&&Car.Human.IsBound())
        {
            // Ordinary wheel stays fully intact and visible on falling back.
            auto* NewWheel=Controls(Trim,true).Install(Owner,Material);Car.PaddleControls=NewWheel;
            for(int32 PSide=0;PSide<2;++PSide)
            {
                const auto Install=[&](int32 Kind,const FVector& Position)
                {
                    auto* Part=FormulaPaddleDiagnosticArt::Part(PSide,Kind).Install(Owner,Material);
                    Part->AttachToComponent(NewWheel,FAttachmentTransformRules::SnapToTargetNotIncludingScale);Part->SetRelativeLocation(Position);return Part;
                };
                Car.PaddleBracket[PSide]=Install(0,FVector::ZeroVector);
                Car.PaddlePlate[PSide]=Install(1,FormulaPaddleDiagnosticArt::Pivot(PSide));
                Car.PaddleLink[PSide]=Install(2,FormulaPaddleDiagnosticArt::Pivot(PSide));
            }
            NewWheel->SetVisibility(false,true);
        }
#endif
        for(int K=0;K<2;++K) Car.Arms[K].Bind(Owner,Material,K?1.:-1.,Trim,true);
        if(Car.CC0Sample==TEXT("raised-neutral-photo-wheel"))
            Car.Panel=FormulaCC0PhotoWheel::Instruments(FormulaCC0PhotoWheel::FPanelState{}).Install(Owner,Material);
        else
        Car.Panel=Instruments(0,0).Install(Owner,Material);
        Car.Panel->SetCastShadow(false);
        Car.Panel->AttachToComponent(Car.Controls.Get(),FAttachmentTransformRules::SnapToTargetNotIncludingScale);
        for (int32 W=0;W<4;++W) Car.Wheel[W]=Wheels[W].Install(Owner,Material);
        Owner->SetActorHiddenInGame(true);
    }
    return true;
}

UProceduralMeshComponent* FFormulaGrid::CreatePitWheel(AActor* Owner,bool bFront)
{
    auto* Material=LoadObject<UMaterialInterface>(nullptr,
        TEXT("/Game/Spike/Materials/M_GT3CabinStable.M_GT3CabinStable"));
    // The +Y face is always turned towards the handler by FormulaService.
    return Owner && Material ? FormulaArt::MakeWheel(bFront,1).Install(Owner,Material) : nullptr;
}

void FFormulaGrid::SetGaragePaint(int32 Index, const FLinearColor* Color)
{
    if (!Cars.IsValidIndex(Index) || !Cars[Index].Tub.IsValid()) return;
    FColor Paint = Color ? Color->ToFColor(true) : Cars[Index].OriginalPaint;
    Paint.A=74;
    // A team car keeps its shape and its other colours; only the main colour is replaced.
    const auto* Team=TeamBody(Index);
    const auto Mesh=Team ? FormulaTeam::Chassis(*Team,Color ? &Paint : nullptr,Index+1) : FormulaArt::Chassis(Paint,TrimOf(Index),Index+1);
    Cars[Index].Tub->UpdateMeshSection_LinearColor(0,Mesh.P,Mesh.N,Mesh.UV,Mesh.C,{},false);
#if !UE_BUILD_SHIPPING
    if(auto* Candidate=Cars[Index].CandidateTub.Get())
    {
        FormulaAdultTurn::FContext Turn;Turn.bVisualTurnPreview=Cars[Index].Human.IsTurn();Turn.bVisualSixPointPreview=Cars[Index].Human.IsSix();
        const auto Adult=FormulaArt::Chassis(Paint,TrimOf(Index),Index+1,nullptr,true,Turn.bVisualTurnPreview?&Turn:nullptr);
        Candidate->UpdateMeshSection_LinearColor(0,Adult.P,Adult.N,Adult.UV,Adult.C,{},false);
    }
#endif
}

void FFormulaGrid::SetSubject(int32 Index)
{
    Subject=Index;
    for(int32 Slot=0;Slot<Cars.Num();++Slot)
        if(auto* Tub=Cars[Slot].Tub.Get())
            if(auto* Owner=Tub->GetOwner())
            {
                const bool bHidden=Subject!=INDEX_NONE && Slot!=Subject;
                if(Owner->IsHidden()!=bHidden) Owner->SetActorHiddenInGame(bHidden);
            }
}

void FFormulaGrid::Apply(int32 Index,const FTransform& Body,const FSimRecording& Recording,int64 Frame,int64 Next,double Alpha,const FPitCrewPlayback& PitCrew)
{
    if (!Cars.IsValidIndex(Index)) return;
    const auto& A=Recording.Get(Frame);
    const auto& B=Recording.Get(Next);
    if (Index>=int32(A.CarCount) || Index>=int32(B.CarCount)) return; // per-car arrays hold CarCount entries
    auto& Car=Cars[Index];
    auto* Root=Car.Tub.Get();
    if (!Root) return;
    auto* Owner=Root->GetOwner();
    const bool bHidden=A.Status[Index].run_state==SIM_RUN_WITHDRAWN || (Subject!=INDEX_NONE && Index!=Subject);
    if (Owner->IsHidden()!=bHidden) Owner->SetActorHiddenInGame(bHidden);
    if (bHidden) return;
    Root->SetWorldTransform(Body);
    double Steer=0.;
    for(int32 K=0;K<4;++K)
    {
        const SimPose& U=A.Wheel[4*Index+K];
        const SimPose& V=B.Wheel[4*Index+K];
        const FVector Hub=FMath::Lerp(SimCoords::ToUeLocation(U.position),SimCoords::ToUeLocation(V.position),Alpha);
        const FQuat Q=FQuat::Slerp(SimCoords::ToUeRotation(U.orientation),SimCoords::ToUeRotation(V.orientation),Alpha);
        if (auto* Wheel=Car.Wheel[K].Get())
        {
            Wheel->SetWorldLocationAndRotation(Hub+FVector(0.,0.,PitCrew.HubLiftCm(Index)),Q);
            const bool bInstalled=!PitCrew.WheelOff(Index,K);
            if (Wheel->IsVisible()!=bInstalled) Wheel->SetVisibility(bInstalled);
        }
        if(K<2)
        {
            // The wheel's spin axis is invariant to rotation about the axle.
            const FVector Axis=Body.InverseTransformVectorNoScale(Q.GetRightVector());
            Steer+=.5*FMath::Atan2(-Axis.X,Axis.Y);
        }
    }
    const int32 Gear=Alpha<.5 ? A.Gear[Index] : B.Gear[Index];
    const int32 Lit=FMath::Clamp(FMath::RoundToInt((FMath::Lerp(A.EngineRpm[Index],B.EngineRpm[Index],Alpha)-7850.)/315.),0,13);
    const int32 State=Gear*16+Lit;
    if(Car.CC0Sample==TEXT("raised-neutral-photo-wheel"))
    {
        const double Speed=FMath::Lerp(A.Status[Index].speed_mps,B.Status[Index].speed_mps,Alpha);
        const double RPM=FMath::Lerp(A.EngineRpm[Index],B.EngineRpm[Index],Alpha);
        const double Brake=FMath::Lerp(double(A.Pedals[Index].brake),double(B.Pedals[Index].brake),Alpha);
        const double Throttle=FMath::Lerp(double(A.Pedals[Index].throttle),double(B.Pedals[Index].throttle),Alpha);
        const uint32 Pit=Alpha<.5?A.Status[Index].pit_phase:B.Status[Index].pit_phase;
        const auto Panel=FormulaCC0PhotoWheel::PanelState(Gear,Speed,RPM,Brake,Throttle,Pit);
        if(Panel.Key()!=Car.LastPanel&&Car.Panel.IsValid())
        {
            const auto M=FormulaCC0PhotoWheel::Instruments(Panel);
            Car.Panel->UpdateMeshSection_LinearColor(0,M.P,M.N,M.UV,M.C,{},false);
            Car.LastPanel=Panel.Key();
            if(!OfficialDriverRuntime::Enabled())UE_LOG(LogTemp,Display,TEXT("CC0FormulaPhotoWheel observed frame=%lld alpha=%.9f gear=%d speed_mps=%.9f rpm=%.9f brake=%.9f throttle=%.9f pit=%u valid=%d displayed_speed=%d rpm_tens=%d shift=%d brake_led=%d throttle_led=%d raw_wheel_deg=%.9f"),
                Frame,Alpha,Gear,Speed,RPM,Brake,Throttle,Pit,Panel.bValid?1:0,Panel.Speed,Panel.RpmTens,Panel.Shift(),Panel.Brake,Panel.Throttle,Steer*415.);
        }
    }
    else
    if (State!=Car.LastPanel && Car.Panel.IsValid())
    {
        const auto M=FormulaArt::Instruments(Gear,Lit);
        Car.Panel->UpdateMeshSection_LinearColor(0,M.P,M.N,M.UV,M.C,{},false);
        Car.LastPanel=State;
    }
    const FVector Place=Seat(Index);
    if(Car.CC0.Get()&&Car.CC0Cabin.IsValid())
    {
        const bool bSingleChannel=Car.CC0Sample==TEXT("raised-neutral-pedal-single");
        const bool bPedal=bSingleChannel||Car.CC0Sample==TEXT("raised-neutral-pedal");
        const bool bPhotoWheel=Car.CC0Sample==TEXT("raised-neutral-photo-wheel");
        const bool bClosure=bPedal||bPhotoWheel||Car.CC0Sample==TEXT("raised-neutral-closure");
        const bool bRaised=bClosure||Car.CC0Sample==TEXT("raised-neutral");
        FormulaCC0RaisedPedals::FInput Input;
        FormulaCC0RaisedPedals::FResult Motion;
        auto* PedalState=bPedal?FormulaCC0RaisedPedals::State(Car.CC0):nullptr;
        bool bValid=!bPedal;
        const double VisualDegrees=bPhotoWheel?FMath::Clamp(Steer*415.,-66.,66.):Car.CC0Degrees;
        const bool bApprovedGrip=Car.CC0.IsAngleDriven();
        const auto GripShift=bApprovedGrip?RaceDriver::Paddle(Recording,Frame,Alpha,Index):RaceAnatomy::FShift{};
        if(bApprovedGrip)
        {
            const double HeadYaw=(OfficialDriverRuntime::Enabled()||FParse::Param(FCommandLine::Get(),TEXT("SimAppFormulaCC0HeadYaw")))?FMath::Clamp(RaceDriver::Helmet(Recording,Frame,Next,Alpha,Index,true).Look.Yaw,-17.,17.):0.;
            bValid=bPhotoWheel&&Car.CC0.ApplyRecordedAngle(VisualDegrees,GripShift.Side,GripShift.Curl,HeadYaw);
            Input.Brake=FMath::Lerp(double(A.Pedals[Index].brake),double(B.Pedals[Index].brake),Alpha);
            Input.Gas=FMath::Lerp(double(A.Pedals[Index].throttle),double(B.Pedals[Index].throttle),Alpha);
            bValid=bValid&&FormulaCC0RaisedPedals::Apply(Car.CC0,Input,Motion,true);
            if(auto* Rocker=Car.CC0Rocker.Get())
                Rocker->SetRelativeRotation(FQuat(FVector::UpVector,FMath::DegreesToRadians((GripShift.Side==1?-2.:2.)*GripShift.Pull)));
            if(!OfficialDriverRuntime::Enabled()&&Car.CC0LastShiftFrame!=Frame&&(Car.CC0LastShiftFrame<0||Car.CC0LastShiftFrame/6!=Frame/6||GripShift.Pull>.01))
            {
                Car.CC0LastShiftFrame=Frame;
                UE_LOG(LogTemp,Display,TEXT("CC0Formula approved motion frame=%lld brake=%.6f gas=%.6f brake_stroke=%.6f gas_stroke=%.6f shift_side=%d pull=%.6f curl=%.6f valid=%d bone_error_cm=%.6f head_yaw=%.6f"),
                    Frame,Input.Brake,Input.Gas,Motion.Stroke[0],Motion.Stroke[1],GripShift.Side,GripShift.Pull,GripShift.Curl,bValid?1:0,Motion.BoneError,HeadYaw);
            }
        }
        const bool bGasSweep=bSingleChannel&&FParse::Param(FCommandLine::Get(),TEXT("SimAppFormulaCC0DiagnosticGasSweep"));
        if(bPedal&&PedalState)
        {
            bool bInput=false;
            if(bGasSweep)
            {
                // Private visual calibration only, not a recorded driver input.
                // 60 ticks rise, 15 hold, 60 release; fixed neutral wheel and zero brake.
                const double T=double(Frame)+Alpha;
                Input.Gas=FMath::Clamp(FMath::Min(T/60.,(135.-T)/60.),0.,1.);
                bInput=FMath::IsFinite(T)&&T>=0.;
            }
            else
            {
                FormulaCC0RaisedPedals::ScanOnce(*PedalState,Recording,Index);
                bInput=FormulaCC0RaisedPedals::ReadInterval(Recording,Frame,Next,Alpha,Index,Input,bSingleChannel);
            }
            bValid=bInput&&
                Car.CC0Pieces.IsValidIndex(19)&&Car.CC0Pieces[13].IsValid()&&Car.CC0Pieces[14].IsValid()&&
                Car.CC0Pieces[18].IsValid()&&Car.CC0Pieces[19].IsValid()&&FormulaCC0RaisedPedals::Apply(Car.CC0,Input,Motion);
        }
        // Unsupported recorded samples restore all ordinary visuals and
        // continue the ordinary driver update below, never freeze the new
        // body at a fake input or imply full motion acceptance.
        Root->SetVisibility(!bValid,false);Car.CC0Cabin->SetVisibility(bValid,false);Car.CC0.SetVisible(bValid&&(!bPhotoWheel||bApprovedGrip));
        if(auto* Helm=Car.Helm.Get())Helm->SetVisibility(!bValid,false);
        for(auto& Arm:Car.Arms)for(auto* Part:{Arm.Upper.Get(),Arm.Lower.Get(),Arm.Palm.Get(),Arm.Finger.Get(),Arm.Blade.Get()})if(Part)Part->SetVisibility(!bValid,false);
        for(auto& P:Car.CC0Pieces)if(auto* C=P.Get())C->SetVisibility(bValid,false);
        if(!bValid)
        {
            if(PedalState&&PedalState->LastLogged!=Frame)
            {
                PedalState->LastLogged=Frame;
                UE_LOG(LogTemp,Display,TEXT("CC0FormulaPedalRecorded invalid frame=%lld alpha=%.9f brake=%.9f gas=%.9f; legacy restored"),
                    Frame,Alpha,FMath::Lerp(double(A.Pedals[Index].brake),double(B.Pedals[Index].brake),Alpha),
                    FMath::Lerp(double(A.Pedals[Index].throttle),double(B.Pedals[Index].throttle),Alpha));
            }
        }
        else
        {
            // Unoccupied measured-wheel diagnostic follows the very same
            // physical front-wheel visual angle as the ordinary Formula wheel.
            const bool bOfficial=OfficialDriverRuntime::Enabled();
            const bool bRB=bPhotoWheel&&(Index==4||Index==5)&&(bOfficial||FParse::Param(FCommandLine::Get(),TEXT("SimAppFormulaRBPreview")));
            const bool bMCL=bPhotoWheel&&(((Index==0||Index==1)&&(bOfficial||FParse::Param(FCommandLine::Get(),TEXT("SimAppFormulaMCLPreview"))))||((Index==6||Index==7||Index==20||Index==21)&&(bOfficial||FParse::Param(FCommandLine::Get(),TEXT("SimAppFormulaAdditionalPreview")))));
            const auto* ExtView=bPhotoWheel&&(bOfficial||FParse::Param(FCommandLine::Get(),TEXT("SimAppFormulaExtendedPreview")))?FormulaTeamRBProof::Extended(Index):nullptr;
            const FQuat Q=FQuat(FRotator(ExtView?ExtView->PitchDeg:9.,0.,0.))*FQuat(FVector::ForwardVector,FMath::DegreesToRadians(VisualDegrees));
            if(auto* Steering=Car.Controls.Get())Steering->SetRelativeTransform(FTransform(Q,ExtView?Place+ExtView->Wheel:bMCL?Place+FVector(39.5,0.,56.8):bRB?Place+FVector(44.35,0.,54.8):(bRaised?FVector(46.,0.,54.8):FVector(44.,0.,56.8))));
            if(bPedal||bApprovedGrip)
            {
                for(int32 I=0;I<2;++I)
                {
                    const FQuat R(FVector::RightVector,FMath::DegreesToRadians(Motion.Stroke[I]));
                    Car.CC0Pieces[13+5*I]->SetRelativeRotation(R);Car.CC0Pieces[14+5*I]->SetRelativeRotation(R);
                }
                if(PedalState&&PedalState->LastLogged!=Frame)
                {
                    PedalState->LastLogged=Frame;
                    if(bGasSweep){UE_LOG(LogTemp,Display,TEXT("CC0FormulaDiagnosticGasSweep frame=%lld alpha=%.9f synthetic_gas=%.9f gas_stroke=%.9f heel_L=%.9f knee_L=%.9f leg_cm=%.9f bone_cm=%.9f; NOT a race input"),Frame,Alpha,Input.Gas,Motion.Stroke[1],Motion.Heel[1],Motion.Knee[1],Motion.LengthError,Motion.BoneError);}
                    else if(bSingleChannel)UE_LOG(LogTemp,Display,TEXT("CC0FormulaPedalSingleRecorded valid frame=%lld alpha=%.9f brake=%.9f gas=%.9f brake_stroke=%.9f gas_stroke=%.9f heel_R=%.9f heel_L=%.9f knee_R=%.9f knee_L=%.9f leg_cm=%.9f bone_cm=%.9f; sampled support only"),Frame,Alpha,Input.Brake,Input.Gas,Motion.Stroke[0],Motion.Stroke[1],Motion.Heel[0],Motion.Heel[1],Motion.Knee[0],Motion.Knee[1],Motion.LengthError,Motion.BoneError);
                    if(!bGasSweep){UE_LOG(LogTemp,Display,TEXT("CC0FormulaPedalRecorded valid frame=%lld alpha=%.9f brake=%.9f gas=%.9f command_deg=%.9f wheel_deg=%.9f stroke=%.9f heel=%.9f knee=%.9f leg_cm=%.9f bone_cm=%.9f; visual preview, sampled support only"),
                        Frame,Alpha,Input.Brake,Input.Gas,Input.CommandDegrees,Input.WheelDegrees,Motion.Stroke[0],Motion.Heel[0],Motion.Knee[0],Motion.LengthError,Motion.BoneError);}
                }
            }
#if !UE_BUILD_SHIPPING && WITH_EDITOR
            if(!OfficialDriverRuntime::Enabled()&&FApp::CanEverRender())
            {
                FString Base;
                if(FSimAppOptions::Get().GT3CockpitReport.Read(Base)&&Base.EndsWith(bRaised?TEXT("formula-cc0-raised-qa"):TEXT("formula-cc0-signed-qa")))
                {
                    FString CaptureList;
                    const bool bSelectedCapture=bPedal||(bApprovedGrip&&FParse::Value(FCommandLine::Get(),TEXT("SimAppFormulaCC0PedalCaptureFrames="),CaptureList));
                    auto* CaptureState=bSelectedCapture?FormulaCC0RaisedPedals::State(Car.CC0):nullptr;
                    const bool Capture=bSelectedCapture?(CaptureState&&FormulaCC0RaisedPedals::CaptureFrame(*CaptureState,Frame)):!Car.bCC0Reported;
                    if(Capture)
                    {
                        if(!bSelectedCapture)Car.bCC0Reported=true;
                        const FString Prefix=Base+TEXT(".")+Car.CC0Sample+(bGasSweep?TEXT(".diagnostic-sweep"):TEXT(""))+(bSelectedCapture?FString::Printf(TEXT(".frame%lld"),Frame):FString());
                        // This diagnostic deliberately hides the incompatible old hand/body.
                        const bool Skin=(!bPhotoWheel||bApprovedGrip)&&Car.CC0.WriteNativeSkin(Prefix+TEXT(".skin.bin"));
                        const bool Geometry=DumpCC0Pieces(Prefix+TEXT(".geometry.bin"),Index,Root->GetComponentTransform(),Car.CC0Cabin.Get(),Car.Controls.Get(),Car.CC0Pieces,bRaised,bClosure,bPedal);
                        if(bPedal)
                        {
                            UE_LOG(LogTemp,Display,TEXT("CC0Formula actual slot=%d sample=%s diagnostic_gas=%d frame=%lld alpha=%.9f brake=%.9f gas=%.9f degrees=%.6f skin=%d geometry=%d"),
                                Index,*Car.CC0Sample,bGasSweep?1:0,Frame,Alpha,Input.Brake,Input.Gas,Car.CC0Degrees,Skin?1:0,Geometry?1:0);
                        }
                        else
                        {
                            UE_LOG(LogTemp,Display,TEXT("CC0Formula frozen actual slot=%d sample=%s degrees=%.6f skin=%d geometry=%d"),Index,*Car.CC0Sample,VisualDegrees,Skin?1:0,Geometry?1:0);
                        }
                    }
                }
            }
 #endif
            return;
        }
    }
    const auto Cue=RaceDriver::Helmet(Recording,Frame,Next,Alpha,Index,true);
    if(auto* Helm=Car.Helm.Get())
        Helm->SetRelativeLocationAndRotation(Place+FVector(-14.,0.,66.)+Cue.Shift,Cue.Look);
    FTransform Grip(FRotator(9.,0.,FMath::Clamp(Steer*415.,-66.,66.)),Place+FVector(34.,0.,56.8));
    const auto Shift=RaceDriver::Paddle(Recording,Frame,Alpha,Index);
#if !UE_BUILD_SHIPPING
    if(auto* Adult=Car.CandidateTub.Get())
    {
        // Not general v2. This explicit QA specimen proves the imported body
        // near neutral only; every unsupported sample restores entire legacy.
        const double Input=FMath::Lerp(double(A.Steering[Index]),double(B.Steering[Index]),Alpha);
        const bool bRecorded=A.bSteeringValid&&B.bSteeringValid&&FMath::IsFinite(Input)&&FMath::Abs(Input)<=1.;
        // Formula uses default steering max .50 rad and existing wheel scale 415.
        const double Degrees=FMath::Clamp(Input*.50*415.,-66.,66.);
        // The neutral paddle preview needs the exact observed gear event age,
        // not anticipation, extrapolated clutch signals or wall-clock timing.
        const bool bPaddlePreview=Car.PaddleControls.IsValid();
        int32 PreviewSide=-1,PreviewSample=-1;double PreviewAge=0.,PreviewPull=0.;bool bPreviewEventOk=true;
        if(bPaddlePreview&&Shift.Side>=0)
        {
            bPreviewEventOk=false;
            for(int64 EventFrame=Frame;EventFrame>0&&Frame-EventFrame<10;--EventFrame)
            {
                const auto& Event=Recording.Get(EventFrame);const int32 From=Recording.Get(EventFrame-1).Gear[Index],To=Event.Gear[Index];
                if(From==To)continue;
                if(Event.SimTick>=Event.GreenTick&&From>=1&&From<=9&&To>=1&&To<=9&&(To>From?1:0)==Shift.Side)
                {PreviewSide=Shift.Side;PreviewAge=(Frame-EventFrame)+Alpha;bPreviewEventOk=true;}
                break;
            }
        }
        bool bHuman=bPaddlePreview?(bRecorded&&bPreviewEventOk&&FMath::Abs(Degrees)<=.2&&Car.Human.Apply(Degrees,PreviewSide,PreviewAge,&PreviewPull,&PreviewSample)):
            (bRecorded&&Shift.Pull<.001&&Shift.Curl<.001&&Car.Human.Apply(Degrees));
        auto* Shoulder=Car.TurnShoulder.Get();
        if(Car.Human.IsTurn())
        {
            if(!Shoulder)bHuman=false;
            if(bHuman)
            {
                const auto Belts=FormulaHumanTurnHarness::Shoulder(Degrees,FormulaArt::Flash);
                if(Belts.P.IsEmpty())bHuman=false;
                else Shoulder->UpdateMeshSection_LinearColor(0,Belts.P,Belts.N,Belts.UV,Belts.C,{},false);
            }
            if(Shoulder)Shoulder->SetVisibility(bHuman,false);
        }
        Root->SetVisibility(!bHuman,false);Adult->SetVisibility(bHuman,false);Car.Human.SetVisible(bHuman);
        if(bPaddlePreview)
        {
            Car.PaddleControls->SetVisibility(bHuman,true);
            if(auto* LegacyWheel=Car.Controls.Get())LegacyWheel->SetVisibility(!bHuman,false);
        }
        if(auto* Helm=Car.Helm.Get())Helm->SetVisibility(!bHuman,false);
        for(auto& Arm:Car.Arms)for(auto* Part:{Arm.Upper.Get(),Arm.Lower.Get(),Arm.Palm.Get(),Arm.Finger.Get(),Arm.Blade.Get()})
            if(Part)Part->SetVisibility(!bHuman,false);
        if(bHuman)
        {
            const FQuat Q=FQuat(FRotator(9.,0.,0.))*FQuat(FVector::ForwardVector,FMath::DegreesToRadians(Degrees));
            Grip=FTransform(Q,Place+FVector(44.,0.,56.8));
            if(auto* Steering=Car.Controls.Get())Steering->SetRelativeTransform(Grip);
            auto* ActualWheel=Car.Controls.Get();
            if(bPaddlePreview)
            {
                ActualWheel=Car.PaddleControls.Get();ActualWheel->SetRelativeTransform(Grip);
                UProceduralMeshComponent* Plate[2]{},*Link[2]{},*Bracket[2]{};
                for(int32 PSide=0;PSide<2;++PSide)
                {
                    Plate[PSide]=Car.PaddlePlate[PSide].Get();Link[PSide]=Car.PaddleLink[PSide].Get();Bracket[PSide]=Car.PaddleBracket[PSide].Get();
                    const double Stroke=PSide==PreviewSide?(PSide?2.:-2.)*PreviewPull:0.;
                    const FQuat Rotate(FVector::UpVector,FMath::DegreesToRadians(Stroke));
                    if(Plate[PSide])Plate[PSide]->SetRelativeRotation(Rotate);if(Link[PSide])Link[PSide]->SetRelativeRotation(Rotate);
                }
                if(Index==22&&PreviewSide>=0&&PreviewSample>=0)Car.Human.ReportPaddleOnce(Index,Frame,Degrees,PreviewSide,PreviewAge,PreviewPull,PreviewSample,Adult,ActualWheel,Shoulder,Plate,Link,Bracket);
            }
            if(Index==22)Car.Human.ReportOnce(Index,Frame,Degrees,Input,FMath::Lerp(A.Pedals[Index].brake,B.Pedals[Index].brake,Alpha),FMath::Lerp(A.Pedals[Index].throttle,B.Pedals[Index].throttle,Alpha),Adult,ActualWheel,Shoulder);
            return;
        }
    }
#endif
    if(auto* Steering=Car.Controls.Get()) Steering->SetRelativeTransform(Grip);
    for(int K=0;K<2;++K)
    {
        const double S=K?1.:-1.;
        const FVector Shoulder=Place+FVector(-10.,13.1*S,49.6)+Cue.Shift*.26;
        Car.Arms[K].Pose(Grip,{0.,14.*S,-.65},Shoulder,{-.22,.17*S,-1.},S,
            26.,22.65,K==Shift.Side?Shift.Pull:0.,K==Shift.Side?Shift.Curl:0.);
    }
}

bool FFormulaGrid::View(int32 Index,FVector& Eye,FVector& Target)
{
    // Slightly off axis as with an eye camera, clear of the helmet and brow.
    const FVector Place=Seat(Index);
#if !UE_BUILD_SHIPPING && WITH_EDITOR
    FString Sample;
    if((Index==22||((Index==4||Index==5)&&FParse::Param(FCommandLine::Get(),TEXT("SimAppFormulaRBPreview")))||((Index==0||Index==1)&&FParse::Param(FCommandLine::Get(),TEXT("SimAppFormulaMCLPreview")))||((Index==6||Index==7||Index==20||Index==21)&&FParse::Param(FCommandLine::Get(),TEXT("SimAppFormulaAdditionalPreview")))||(FormulaTeamRBProof::Extended(Index)&&FParse::Param(FCommandLine::Get(),TEXT("SimAppFormulaExtendedPreview"))))&&(FParse::Value(FCommandLine::Get(),TEXT("SimAppFormulaCC0Sample="),Sample)||FParse::Value(FCommandLine::Get(),TEXT("SimAppFormulaCC0RaisedSample="),Sample)))
    {
        // Explicit unoccupied wheel photograph, no hand/driver acceptance.
        if(Sample==TEXT("closure")&&FParse::Param(FCommandLine::Get(),TEXT("SimAppFormulaCC0PhotoWheel")))
        {
            if(FParse::Param(FCommandLine::Get(),TEXT("SimAppFormulaCC0ApprovedGrip")))
            {
                if(FParse::Param(FCommandLine::Get(),TEXT("SimAppFormulaCC0PedalView")))
                {Eye=Place+FVector(90.,0.,46.);Target=Place+FVector(125.,0.,28.);return true;}
                if(FParse::Param(FCommandLine::Get(),TEXT("SimAppFormulaCC0HeadView")))
                {Eye=Place+FVector(25.,-75.,100.);Target=Place+FVector(0.,0.,68.);return true;}
                if(FParse::Param(FCommandLine::Get(),TEXT("SimAppFormulaCC0GripRearView")))
                {Eye=Place+FVector(59.,0.,66.);Target=Place+FVector(48.,0.,55.);return true;}
                Eye=Place+FVector(10.,-16.,83.);Target=Place+FVector(43.,0.,53.);return true;
            }
            Eye=Place+FVector(18.,0.,73.);Target=Place+FVector(46.,0.,58.);return true;
        }
        // Explicit brake-only camera inside the measured clear footwell.
        if((Sample==TEXT("pedal")||Sample==TEXT("pedal-single"))&&FParse::Param(FCommandLine::Get(),TEXT("SimAppFormulaCC0PedalView")))
        {Eye=Place+FVector(90.,0.,46.);Target=Place+FVector(125.,0.,28.);return true;}
        // Explicit private, frozen-sample photography only; the prior view stays identical.
        if(FParse::Param(FCommandLine::Get(),TEXT("SimAppFormulaCC0ProofWide")))
        {
            Eye=Place+FVector(28.,102.,148.);Target=Place+FVector(15.,0.,61.);return true;
        }
        Eye=Place+FVector(35.,67.,103.);Target=Place+FVector(31.,0.,42.);return true;
    }
#endif
    // Actual adult source eye height: 77.21..77.50 cm. The helmet's
    // maximum forward X across the measured head motion envelope is 10.23 cm.
    // Put the optical origin just outside the visor, not inside opaque shell.
    if(OfficialDriverRuntime::Enabled()&&FormulaTeamRBProof::Extended(Index))
    {
        if(FParse::Param(FCommandLine::Get(),TEXT("SimAppOfficialDriverInspect")))
        {Eye=Place+FVector(10.,-16.,83.);Target=Place+FVector(43.,0.,59.5);return true;}
        Eye=Place+FVector(12.,0.,77.4);Target=Place+FVector(320.,0.,39.);return true;
    }
    Eye=Place+FVector(4.,4.1,69.5);
    Target=Place+FVector(320.,4.1,39.);
    return true;
}

FVector FFormulaGrid::Exhaust(int32 Index)
{
    const auto* Body=TeamBody(Index);
    return Body ? Body->Exhaust : FVector(-230.,0.,42.);
}
