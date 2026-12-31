#pragma once
#if !UE_BUILD_SHIPPING && WITH_EDITOR
#include "CC0FormulaProofData.h"
#include "Components/PoseableMeshComponent.h"
#include "Engine/SkeletalMesh.h"
#include "Animation/MorphTarget.h"
#include "DriverPlayback.h"
#include "Misc/Parse.h"
#include "Misc/CommandLine.h"

// Explicit recorded brake-only visible diagnostic, not a continuous clearance
// or product acceptance. Exact corrected-rest morph remains at weight1.
namespace FormulaCC0RaisedPedals
{
    struct FCalibration
    {
        FVector Pivot,Hip,Knee,Ankle;
        double Stroke,SupportRelX;
    };
    // Exact source neutral axle points and sole convex-hull extrema:
    // cc0-ax26-raised-pedal-visible-runtime-analytic-extrema.json.
    const FCalibration Cal[]={
        {{115.7516941955609,-9.,21.2},{40.135766696904724,-9.000000592093855,31.600751119549436},
         {76.82253702002598,-15.883151875888004,47.96057057977886},{116.65369303060302,-9.,31.51357647403026},3.,1.020329733592007e-6},
        {{115.75169678548855,9.,21.2},{40.135766696904724,8.999999407906145,31.600751119549436},
         {76.82192206133267,15.883634010167615,47.96174620994507},{116.65213788770237,9.,31.51267711656253},10.,1.0203297051702975e-6}
    };
    struct FState
    {
        TArray<FTransform> Neutral;
        double ImportY=1.;
        FVector FootOffset=FVector::ZeroVector;
        int32 Limb[2][3]{};
        TSet<int64> Exported;
        bool bScanned=false,bSingleChannel=false;
        int64 LastLogged=INDEX_NONE;
    };
    inline TMap<TWeakObjectPtr<UPoseableMeshComponent>,FState> Baselines;
    inline FVector Reflect(const FVector& P,double S){return FVector(P.X,S*P.Y,P.Z);}
    inline bool BindNeutral(CC0FormulaProof::FExactReplay& Replay,bool bSingleChannel=false,int32 TeamPreview=0,const FVector* ExtendedKnees=nullptr,FVector FootOffset=FVector::ZeroVector)
    {
        auto* C=Replay.Get();if(!C)return false;
        const auto* A=Cast<USkeletalMesh>(C->GetSkinnedAsset());
        if(!A||A->GetRefSkeleton().GetRawBoneNum()!=50||C->GetComponentSpaceTransforms().Num()!=50)return false;
        const auto& Morphs=A->GetMorphTargets();if(Morphs.Num()!=4||C->MorphTargetWeights.Num()!=4||C->ActiveMorphTargets.Num()!=1)return false;
        for(int32 I=0;I<4;++I)
            if(!Morphs[I]||C->MorphTargetWeights[I]!=(Morphs[I]->GetFName()==FName(TEXT("FormulaRaisedNeutral"))?1.f:0.f))return false;
        FState S;S.Neutral=C->GetComponentSpaceTransforms();S.ImportY=Replay.ImportY;S.bSingleChannel=bSingleChannel;S.FootOffset=FootOffset;
        const auto& R=A->GetRefSkeleton();
        for(int32 I=0;I<2;++I)
        {
            const TCHAR* Side=I==0?TEXT("R"):TEXT("L");
            const TCHAR* Prefix[]={TEXT("thigh"),TEXT("shin"),TEXT("foot")};
            const FVector RBKnees[]={FVector(76.823038507,-14.722266737,48.40076119),FVector(76.822428785,14.722635614,48.401966576)};
            const FVector MCLKnees[]={FVector(76.823254331,-14.131010687,48.590205719),FVector(76.822646863,14.131322225,48.591423)};
            const FVector P[]={Cal[I].Hip,ExtendedKnees?ExtendedKnees[I]:TeamPreview==2?MCLKnees[I]:TeamPreview==1?RBKnees[I]:Cal[I].Knee,Cal[I].Ankle+FootOffset};
            for(int32 J=0;J<3;++J)
            {
                const int32 Id=R.FindRawBoneIndex(FName(*FString::Printf(TEXT("%s_%s"),Prefix[J],Side)));
                if(Id<0||Id>=50||FVector::Dist(S.Neutral[Id].GetLocation(),Reflect(P[J],S.ImportY))>.01)return false;
                S.Limb[I][J]=Id;
            }
        }
        for(auto It=Baselines.CreateIterator();It;++It)if(!It.Key().IsValid())It.RemoveCurrent();
        Baselines.Add(TWeakObjectPtr<UPoseableMeshComponent>(C),MoveTemp(S));return true;
    }
    inline FState* State(CC0FormulaProof::FExactReplay& Replay)
    {return Baselines.Find(TWeakObjectPtr<UPoseableMeshComponent>(Replay.Get()));}
    struct FInput
    {
        double Brake=0.,Gas=0.,CommandDegrees=0.,WheelDegrees=0.;
    };
    inline bool PressureValid(double Brake,double Gas,bool bSingleChannel)
    {
        return FMath::IsFinite(Brake)&&FMath::IsFinite(Gas)&&Brake>=0.&&Brake<=1.&&Gas>=0.&&Gas<=1.&&
            (bSingleChannel?(Brake==0.||Gas==0.):Gas==0.);
    }
    inline bool ReadFrame(const FSimRecording& R,int64 Frame,int32 Slot,FInput& Out,bool bSingleChannel=false)
    {
        if(Frame<0||Frame>=R.NumPublished())return false;
        const auto& F=R.Get(Frame);
        if(Slot<0||Slot>=int32(F.CarCount)||!F.bSteeringValid||F.Status[Slot].run_state==SIM_RUN_WITHDRAWN)return false;
        Out.Brake=F.Pedals[Slot].brake;Out.Gas=F.Pedals[Slot].throttle;
        const double Input=F.Steering[Slot];
        if(!FMath::IsFinite(Input)||FMath::Abs(Input)>1.||!PressureValid(Out.Brake,Out.Gas,bSingleChannel))return false;
        Out.CommandDegrees=Input*.50*415.;
        if(FMath::Abs(Out.CommandDegrees)>.2)return false;
        const FQuat CarQ=SimCoords::ToUeRotation(F.Body[Slot].orientation);
        if(CarQ.ContainsNaN())return false;
        for(int32 K=0;K<2;++K)
        {
            const FQuat Q=SimCoords::ToUeRotation(F.Wheel[4*Slot+K].orientation);
            if(Q.ContainsNaN())return false;
            const FVector Axis=CarQ.UnrotateVector(Q.GetRightVector());
            const double Degrees=415.*FMath::Atan2(-Axis.X,Axis.Y);
            if(!FMath::IsFinite(Degrees))return false;
            Out.WheelDegrees+=.5*Degrees;
        }
        if(FMath::Abs(Out.WheelDegrees)>.2)return false;
        const auto Paddle=RaceDriver::Paddle(R,Frame,0.,Slot);
        return Paddle.Pull<.001&&Paddle.Curl<.001;
    }
    inline bool ReadInterval(const FSimRecording& R,int64 Frame,int64 Next,double Alpha,int32 Slot,FInput& Out,bool bSingleChannel=false)
    {
        if(!FMath::IsFinite(Alpha)||Alpha<0.||Alpha>1.)return false;
        FInput A,B;if(!ReadFrame(R,Frame,Slot,A,bSingleChannel)||!ReadFrame(R,Next,Slot,B,bSingleChannel))return false;
        Out.Brake=FMath::Lerp(A.Brake,B.Brake,Alpha);Out.Gas=FMath::Lerp(A.Gas,B.Gas,Alpha);
        if(!PressureValid(Out.Brake,Out.Gas,bSingleChannel))return false;
        Out.CommandDegrees=FMath::Lerp(A.CommandDegrees,B.CommandDegrees,Alpha);
        Out.WheelDegrees=FMath::Lerp(A.WheelDegrees,B.WheelDegrees,Alpha);
        return true;
    }
    inline void ScanOnce(FState& S,const FSimRecording& R,int32 Slot)
    {
        if(S.bScanned||!FParse::Param(FCommandLine::Get(),TEXT("SimAppFormulaCC0PedalScan")))return;
        const int64 Published=R.NumPublished();
        FString MinimumText;int64 Minimum=60;
        if(FParse::Value(FCommandLine::Get(),TEXT("SimAppFormulaCC0PedalScanMinFrames="),MinimumText))
        {
            if(!MinimumText.IsNumeric())return;
            Minimum=FCString::Atoi64(*MinimumText);if(Minimum<60||Minimum>7200)return;
        }
        if(Published<Minimum)return;
        const int64 N=FMath::Min<int64>(Published,7200);
        S.bScanned=true;
        int64 First=INDEX_NONE,BestFirst=INDEX_NONE,BestLast=INDEX_NONE,Valid=0;
        double Lo=1.,Hi=0.,BestRange=0.;
        const auto End=[&](int64 Last)
        {
            if(First==INDEX_NONE)return;
            const double Range=Hi-Lo;
            if(Last>First&&Range>BestRange){BestRange=Range;BestFirst=First;BestLast=Last;}
            if(S.bSingleChannel){if(Last-First>=5&&Range>.01)UE_LOG(LogTemp,Display,TEXT("CC0FormulaPedalScan segment=%lld..%lld gas_min=%.9f gas_max=%.9f brake0 near_neutral=1"),First,Last,Lo,Hi);}
            else if(Last-First>=5&&Range>.01)UE_LOG(LogTemp,Display,TEXT("CC0FormulaPedalScan segment=%lld..%lld brake_min=%.9f brake_max=%.9f gas0 near_neutral=1"),First,Last,Lo,Hi);
            First=INDEX_NONE;Lo=1.;Hi=0.;
        };
        for(int64 I=0;I<N;++I)
        {
            FInput P;if(!ReadFrame(R,I,Slot,P,S.bSingleChannel)||(S.bSingleChannel&&P.Brake!=0.)){End(I-1);continue;}
            ++Valid;if(First==INDEX_NONE)First=I;
            const double Value=S.bSingleChannel?P.Gas:P.Brake;
            Lo=FMath::Min(Lo,Value);Hi=FMath::Max(Hi,Value);
        }
        End(N-1);
        if(S.bSingleChannel){UE_LOG(LogTemp,Display,TEXT("CC0FormulaPedalScan published=%lld scanned=%lld valid=%lld best=%lld..%lld gas_range=%.9f visual_preview_only"),Published,N,Valid,BestFirst,BestLast,BestRange);}
        else {UE_LOG(LogTemp,Display,TEXT("CC0FormulaPedalScan published=%lld scanned=%lld valid=%lld best=%lld..%lld brake_range=%.9f visual_preview_only"),Published,N,Valid,BestFirst,BestLast,BestRange);}
    }
    struct FResult { double Heel[2]{},Knee[2]{},BoneError=0.,LengthError=0.,Stroke[2]{}; };
    inline bool Apply(CC0FormulaProof::FExactReplay& Replay,const FInput& In,FResult& Result,bool bComposite=false)
    {
        auto* C=Replay.Get();auto* S=State(Replay);const auto* A=C?Cast<USkeletalMesh>(C->GetSkinnedAsset()):nullptr;
        const bool bPressure= bComposite?(FMath::IsFinite(In.Brake)&&FMath::IsFinite(In.Gas)&&In.Brake>=0.&&In.Brake<=1.&&In.Gas>=0.&&In.Gas<=1.):(S&&PressureValid(In.Brake,In.Gas,S->bSingleChannel));
        if(!C||!S||!A||S->Neutral.Num()!=50||!bPressure)return false;
        const auto& Ref=A->GetRefSkeleton();
        TArray<FTransform> Desired=bComposite?C->GetComponentSpaceTransforms():S->Neutral,Local;Local.SetNum(50);
        const double Inputs[]={In.Brake,In.Gas};
        for(int32 I=0;I<2;++I)
        {
            const double Theta=Inputs[I]*Cal[I].Stroke, Rad=FMath::DegreesToRadians(Theta);
            const FQuat Rot(FVector::RightVector,Rad);
            const FVector Pivot=Reflect(Cal[I].Pivot+S->FootOffset,S->ImportY);
            const double HeelZ=22.+S->FootOffset.Z;
            const int32 HId=S->Limb[I][0],KId=S->Limb[I][1],AId=S->Limb[I][2];
            const FVector H=S->Neutral[HId].GetLocation(),K0=S->Neutral[KId].GetLocation(),A0=S->Neutral[AId].GetLocation();
            const FVector Axis=Rot.RotateVector(FVector(.8660254037844387,0.,.5));
            const double MinZ=21.2+S->FootOffset.Z-FMath::Sin(Rad)*Cal[I].SupportRelX+.8*FMath::Cos(Rad);
            if(Axis.Z<=.01)return false;
            const double Slip=(HeelZ-MinZ)/Axis.Z;
            const FVector Ankle=Pivot+Rot.RotateVector(A0-Pivot)+Slip*Axis;
            const double L1=FVector::Dist(H,K0),L2=FVector::Dist(K0,A0),D=FVector::Dist(H,Ankle);
            if(Inputs[I]==0.)
            {
                Result.Stroke[I]=0.;Result.Heel[I]=HeelZ;
                Result.Knee[I]=FMath::RadiansToDegrees(FMath::Acos(FMath::Clamp(FVector::DotProduct((H-K0).GetSafeNormal(),(A0-K0).GetSafeNormal()),-1.,1.)));
                continue;
            }
            if(FMath::Abs(L1-40.75463876797766)>.001||FMath::Abs(L2-43.63945902506124)>.001||D<=FMath::Abs(L1-L2)||D>=L1+L2)return false;
            const FVector Chain=(Ankle-H)/D;
            const double Along=(L1*L1-L2*L2+D*D)/(2.*D),R2=L1*L1-Along*Along;
            const FVector Center=H+Along*Chain,Projected=K0-Center-Chain*FVector::DotProduct(K0-Center,Chain);
            if(R2<=0.||Projected.IsNearlyZero())return false;
            const FVector Knee=Center+FMath::Sqrt(R2)*Projected.GetSafeNormal();
            const auto Transport=[&](int32 Id,const FVector& Old,const FVector& New,const FVector& Pos)
            {Desired[Id]=FTransform((FQuat::FindBetweenNormals(Old.GetSafeNormal(),New.GetSafeNormal())*S->Neutral[Id].GetRotation()).GetNormalized(),Pos,FVector::OneVector);};
            Transport(HId,K0-H,Knee-H,H);Transport(KId,A0-K0,Ankle-Knee,Knee);
            Desired[AId]=FTransform((Rot*S->Neutral[AId].GetRotation()).GetNormalized(),Ankle,FVector::OneVector);
            Result.LengthError=FMath::Max3(Result.LengthError,FMath::Abs(FVector::Dist(H,Knee)-L1),FMath::Abs(FVector::Dist(Knee,Ankle)-L2));
            Result.Knee[I]=FMath::RadiansToDegrees(FMath::Acos(FMath::Clamp(FVector::DotProduct((H-Knee).GetSafeNormal(),(Ankle-Knee).GetSafeNormal()),-1.,1.)));
            Result.Heel[I]=MinZ+Slip*Axis.Z;Result.Stroke[I]=Theta;
            if(Result.Knee[I]<20.||Result.Knee[I]>160.||Result.LengthError>.001||FMath::Abs(Result.Heel[I]-HeelZ)>.001)return false;
        }
        for(int32 I=0;I<50;++I)
        {
            const int32 P=Ref.GetRawParentIndex(I);Local[I]=P==INDEX_NONE?Desired[I]:Desired[I].GetRelativeTransform(Desired[P]);
            if(Local[I].ContainsNaN())return false;
        }
        // Existing raised corrective morph remains exactly active; no
        // new asset or additive guessed motion correction.
        C->BoneSpaceTransforms=Local;C->MarkRefreshTransformDirty();C->RefreshBoneTransforms();C->MarkRenderDynamicDataDirty();
        const auto& Read=C->GetComponentSpaceTransforms();if(Read.Num()!=50)return false;
        for(int32 I=0;I<50;++I)
        {
            if(Read[I].ContainsNaN()||Read[I].GetRotation().AngularDistance(Desired[I].GetRotation())>.001)return false;
            Result.BoneError=FMath::Max(Result.BoneError,FVector::Dist(Read[I].GetLocation(),Desired[I].GetLocation()));
        }
        return Result.BoneError<=.01;
    }
    inline bool CaptureFrame(FState& S,int64 Frame)
    {
        FString List;if(!FParse::Value(FCommandLine::Get(),TEXT("SimAppFormulaCC0PedalCaptureFrames="),List)||S.Exported.Contains(Frame))return false;
        TArray<FString> Rows;List.ParseIntoArray(Rows,TEXT(","),true);
        if(Rows.Num()>3)return false;
        for(const auto& V:Rows)if(V.IsNumeric()&&FCString::Atoi64(*V)==Frame){S.Exported.Add(Frame);return true;}
        return false;
    }
}
#endif
