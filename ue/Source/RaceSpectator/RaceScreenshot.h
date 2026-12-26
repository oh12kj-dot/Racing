// Viewer screenshot (F12). Desktop snipping tools clip an HDR picture at the
// SDR white level; this maps it to an ordinary sRGB PNG first.
#pragma once
#include "CoreMinimal.h"
#include "Engine/Engine.h"
#include "Engine/GameViewportClient.h"
#include "HAL/FileManager.h"
#include "HAL/PlatformProcess.h"
#include "ImageUtils.h"
#include "Misc/Paths.h"
#include "UnrealClient.h"

namespace RaceScreenshot
{
    // Input is scRGB (1.0 = 80 nits). Paper white becomes just under full
    // scale and brighter highlights roll off with their hue kept.
    inline FColor ToSdr(FLinearColor C,float PaperWhiteNits)
    {
        const float K=80.f/FMath::Max(80.f,PaperWhiteNits);
        C.R=FMath::Max(0.f,C.R*K); C.G=FMath::Max(0.f,C.G*K); C.B=FMath::Max(0.f,C.B*K);
        const float Top=FMath::Max3(C.R,C.G,C.B);
        constexpr float Knee=.70f;
        if(Top>Knee)
        {
            const float Mapped=Knee+(1.f-Knee)*(1.f-FMath::Exp(-(Top-Knee)/(1.f-Knee)));
            C*=Mapped/Top;
        }
        C.A=1.f;
        return C.ToFColorSRGB();
    }

    inline FString NextPath()
    {
        const FString Dir=FPaths::Combine(FPlatformProcess::UserDir(),TEXT(".."),TEXT("Pictures"),TEXT("RaceSpectator"));
        IFileManager::Get().MakeDirectory(*Dir,true);
        return FPaths::ConvertRelativePathToFull(FPaths::Combine(Dir,
            FString::Printf(TEXT("RaceSpectator_%s.png"),*FDateTime::Now().ToString(TEXT("%Y%m%d_%H%M%S_%s")))));
    }

    inline void Take(const FString& Path,float PaperWhiteNits)
    {
        static FDelegateHandle Pending;
        auto& Captured=UGameViewportClient::OnHDRScreenshotCaptured();
        if(Pending.IsValid()) {Captured.Remove(Pending);Pending.Reset();}
        const auto* View=GEngine?GEngine->GameViewport.Get():nullptr;
        const bool bHdr=View && View->Viewport && View->Viewport->GetSceneHDREnabled();
        if(bHdr)
            Pending=Captured.AddLambda([Path,PaperWhiteNits](int32 W,int32 H,const TArray<FLinearColor>& In)
            {
                TArray<FColor> Out; Out.Reserve(In.Num());
                for(const FLinearColor& C:In) Out.Add(ToSdr(C,PaperWhiteNits));
                const bool bSaved=Out.Num()==W*H && FImageUtils::SaveImageByExtension(*Path,FImageView(Out.GetData(),W,H));
                UE_LOG(LogTemp,Display,TEXT("Screenshot HDR->SDR paper=%.0f saved=%d %s"),PaperWhiteNits,bSaved?1:0,*Path);
                // Removing the running lambda would free Path; do it last.
                const FDelegateHandle Old=Pending; Pending.Reset();
                UGameViewportClient::OnHDRScreenshotCaptured().Remove(Old);
            });
        FScreenshotRequest::RequestScreenshot(Path,true,false);
        UE_LOG(LogTemp,Display,TEXT("Screenshot request hdr=%d %s"),bHdr?1:0,*Path);
    }
}
