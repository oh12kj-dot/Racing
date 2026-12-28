#include "RaceReplayDesk.h"
#include "RaceSpectatorGameMode.h"
#include "BrakeLockSmoke.h"
#include "GenericPlatform/GenericWindow.h"
#include "GameFramework/GameModeBase.h"
#include "RaceHud.h"
#include "RaceDirector.h"
#include "RaceDirectorV1.h"
#include "RaceCameraStabilizer.h"
#include "BroadcastReplay.h"
#include "TrackMesh.h"
#include "VenueScene.h"
#include "VenueMotion.h"
#include "VenueFacilities.h"
#include "VenueScreens.h"
#include "CineCameraSettings.h"
#include "GT3Effects.h"
#include "RaceWetVisuals.h"
#include "RaceDust.h"
#include "CourseSmoke.h"
#include "CourseHeatShimmer.h"
#include "CourseLensDrops.h"
#include "RaceYellowFlags.h"
#include "RaceImpactFx.h"
#include "RaceBattlePip.h"
#include "GT3Cockpit.h"
#include "FormulaGrid.h"
#include "RoadCarGrid.h"
#include "GaragePhotoCamera.h"
#include "GT3RearView.h"
#include "PitCrewPlayback.h"
#include "RaceAudio.h"
#include "PitComparison.h"
#include "SeriesStore.h"
#include "SimAppOptions.h"
#include "VenueCrowdAnimation.h"
#include "RoadSportRoster.h"
#include "GT3Roster.h"
#include "CoreGlobals.h"
#include "RaceBroadcastIntro.h"
#include "RaceDisplayPresets.h"
#include "ClearSkyAppearance.h"
#include "RoadHotParts.h"
#include "CourseLook.h"
#include "RaceRainAppearance.h"
#include "RaceStartMenu.h"
#include "RaceSettings.h"
#include "VenueRoadDetail.h"
#include "RaceRoster.h"
#include "RaceGarageStudio.h"
#include "RaceQaViews.h"
#include "RaceSpectator.h"
#include "SimCoords.h"
#include "SimRecording.h"
#include "SimWorker.h"
#include "Misc/App.h"
#include "Misc/MessageDialog.h"
#include "CineCameraActor.h"
#include "CineCameraComponent.h"
#include "Components/SceneCaptureComponent2D.h"
#include "Engine/TextureRenderTarget2D.h"
#include "Dom/JsonObject.h"
#include "Engine/Engine.h"
#include "Engine/GameViewportClient.h"
#include "Engine/LocalPlayer.h"
#include "Kismet/GameplayStatics.h"
#include "GameFramework/GameUserSettings.h"
#include "Engine/StaticMesh.h"
#include "Engine/StaticMeshActor.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Framework/Application/SlateApplication.h"
#include "Components/InputComponent.h"
#include "Components/StaticMeshComponent.h"
#include "InputCoreTypes.h"
#include "EngineUtils.h"
#include "HAL/IConsoleManager.h"
#include "HAL/FileManager.h"
#include "UnrealClient.h"
#include "Slate/SceneViewport.h"
#include "Camera/PlayerCameraManager.h"
#include "GameFramework/PlayerController.h"
#include "GameFramework/PlayerInput.h"
#include "GameFramework/SpectatorPawn.h"
#include "HAL/PlatformProcess.h"
#include "HAL/PlatformTime.h"
#include "Misc/FileHelper.h"
#include "Misc/ConfigCacheIni.h"
#include "GenericPlatform/GenericApplication.h"
#include "Widgets/SWindow.h"
#include "SceneViewExtension.h"
#include "SceneView.h"
#include "DynamicResolutionState.h"
#include "Misc/Paths.h"
#include "RenderCore.h"
#include "RHI.h"
#include "HDRHelper.h"
#include "RaceScreenshot.h"
#include "RaceHdrOutput.h"
#include "RaceHudAutoHide.h"
#include "Components/PointLightComponent.h"
#include "Components/LightComponent.h"
#include "Components/SkyLightComponent.h"
#include "Components/DirectionalLightComponent.h"
#include "Components/ExponentialHeightFogComponent.h"
#include "Engine/DirectionalLight.h"
#include "Engine/SkyLight.h"
#include "Engine/ExponentialHeightFog.h"
#include "ProceduralMeshComponent.h"
#include "Components/MeshComponent.h"
#include "SpectatorBodyMesh.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"
#include "RaceFiles.h"
#include "RaceStatus.h"
#include "RaceText.h"
#include "RaceWheels.h"

using namespace RaceFiles;
using namespace RaceStatus;
using namespace RaceText;
using namespace RaceWheels;

void FRaceReplayDesk::ResetReplayNotes()
{
	ReplayIncidents.Reset();
	ReplayNoteAt = 0;
}

void FRaceReplayDesk::GatherReplayIncidents(int64 Live)
{
	const double Now = static_cast<double>(Live) / SimFrameHz;
	const auto Position = [this](int64 Frame, int32 Car)
	{
		const SimCarStatus* S = FindStatus(Host.Playback.Recording->Get(Frame), static_cast<uint32>(Car));
		return S && S->run_state == SIM_RUN_RUNNING && S->position > 0 ? static_cast<int32>(S->position) : 99;
	};
	for (; ReplayNoteAt < Host.IncidentLog.IncidentNotes.Num() && Host.IncidentLog.IncidentNotes[ReplayNoteAt].Frame <= Live; ++ReplayNoteAt)
	{
		const FRaceIncidentNote& Note = Host.IncidentLog.IncidentNotes[ReplayNoteAt];
		const double T = static_cast<double>(Note.Frame) / SimFrameHz;
		const bool bSpin = Note.Kind == FRaceIncidentNote::Spin, bOff = Note.Kind == FRaceIncidentNote::Off && !Note.bMinor;
		const bool bContact = Note.Kind == FRaceIncidentNote::Contact, bSlow = Note.Kind == FRaceIncidentNote::Slow;
		if (!bSpin && !bOff && !bContact && !bSlow) continue;
		// One event within 5 s for the same car is one replay: a contact keeps its moment, and what follows makes it count.
		FReplayIncident* Same = nullptr;
		for (int32 N = ReplayIncidents.Num() - 1; N >= 0 && T - ReplayIncidents[N].T <= 5.; --N)
			if ((!bContact || !Host.IncidentLog.ContactIncidentIds.Contains(ReplayNoteAt)) && (ReplayIncidents[N].Car == Note.Car || ReplayIncidents[N].Car2 == Note.Car ||
				(bContact && (ReplayIncidents[N].Car == Note.Car2 || ReplayIncidents[N].Car2 == Note.Car2)))) { Same = &ReplayIncidents[N]; break; }
		if (Same)
		{
			if (!bContact && Same->Kind == FReplayIncident::Contact && Same->ReadyT == -2.) Same->ReadyT = T;
			else if (bSpin && Same->Kind == FReplayIncident::Off) { Same->Kind = FReplayIncident::Spin; }
			continue;
		}
		if (bSlow) continue;
		// The top ten, or a car that was in the picture when it happened (the live picture, at most a moment ago).
		const bool bLivePicture = !InstantReplay.OnAir().IsSet() && Now - T < .1;
		const int32 P = Position(Note.Frame, Note.Car), P2 = bContact ? Position(Note.Frame, Note.Car2) : 99;
		const bool bWorth = FMath::Min(P, P2) <= 10 || (bLivePicture && (Host.View.IsOnScreen(Note.Car) || (bContact && Host.View.IsOnScreen(Note.Car2))));
		// -1: never shown. -2: a contact that still needs a consequence.
		const uint64* ExactId=bContact?Host.IncidentLog.ContactIncidentIds.Find(ReplayNoteAt):nullptr;
        const int64* ExactFrame=ExactId?Host.IncidentLog.ContactStartFrames.Find(ReplayNoteAt):nullptr;
        const double Moment=ExactFrame?double(*ExactFrame)/SimFrameHz:T;
        const double Ready = !bWorth ? -1. : bContact && !ExactId && FMath::Max(P, P2) > 5 ? -2. : T;
        ReplayIncidents.Add({Moment, Ready, Note.Car, bContact ? Note.Car2 : INDEX_NONE,
            static_cast<uint8>(bContact ? FReplayIncident::Contact : bSpin ? FReplayIncident::Spin : FReplayIncident::Off), ExactId?*ExactId:0});
	}
}

bool FRaceReplayDesk::ShownContactInvestigation() const
{
    const auto& Clip=InstantReplay.OnAir();
    if (!Clip.IsSet() || !Clip->IncidentId || !Host.Playback.Recording) return false;
    const auto& Recording=*Host.Playback.Recording;
    const auto* Timeline=Recording.PenaltyTimeline();
    if (!Timeline || Recording.NumPublished()==0) return false;
    // Use the replay picture, not the current live clock. Thresholds/decisions
    // after this picture do not appear in its subtitle, including rewind.
    const int64 Frame=FMath::Clamp<int64>(FMath::FloorToInt64(Clip->Video*SimFrameHz),0,Recording.NumPublished()-1);
    const auto* Cursor=Recording.GetPenaltyCursor(Frame);
    return Cursor && Timeline->InvestigationAt(*Cursor,Clip->IncidentId,Recording.Get(Frame).SimTick);
}

int32 FRaceReplayDesk::BreaksReplay(const FSimFrame& Frame) const
{
	// Once on air an insert is dropped only for news that cannot wait: a spin, a car off, a retirement or a new leader.
	// (The leader's finish ends it in UpdateInstantReplay.) docs/commentary/design-contract-2.md 7.
	for (int32 I = Host.IncidentLog.Incidents.Num() - 1; I >= 0; --I)
	{
		const auto& E = Host.IncidentLog.Incidents[I];
		if (!E.bMinor && E.Kind != 2 && E.StartT > InstantReplayLive && E.StartT <= Host.Playback.PlaySeconds) return 1;
	}
	return Frame.ClassCount > 0 && Frame.Classification[0] != InstantReplayLeader ? 2 : 0;
}

void FRaceReplayDesk::TraceFinishReview(const TCHAR* Stage) const
{
	if (Host.Reports.FinishReviewReport.IsEmpty()) return;
	const auto& Clip = InstantReplay.OnAir();
	const FString Line = FString::Printf(TEXT("%s frame=%lld clock=%.3f video=%.3f %s | %s | %s\n"),
		Stage, Host.Playback.ShownFrame(), Host.Playback.PlaySeconds, Clip ? Clip->Video : -1., *FinishReviewWinner, *FinishReviewMover, *FinishReviewMove);
	FFileHelper::SaveStringToFile(Line, *Host.Reports.FinishReviewReport, FFileHelper::EEncodingOptions::ForceUTF8WithoutBOM,
		&IFileManager::Get(), FILEWRITE_Append);
}

bool FRaceReplayDesk::StartFinishReview(int64 FrameIdx)
{
	const auto& Final = Host.Playback.Recording->Get(FrameIdx);
	for (uint32 I=0; I<Final.CarCount; ++I)
	{
		const auto& S = Final.Status[I];
		if (S.run_state == SIM_RUN_RUNNING &&
			(!Host.Facts.FlagFrame.IsValidIndex(S.car) || Host.Facts.FlagFrame[S.car] < 0 || Host.Facts.FlagFrame[S.car] > FrameIdx)) return false;
	}
    TArray<uint32> Order;
    if (const auto* Timeline=Host.Playback.Recording->PenaltyTimeline())
    {
        const auto* Cursor=Host.Playback.Recording->GetPenaltyCursor(FrameIdx);
        const auto* State=Cursor?Timeline->Read(*Cursor,Final.SimTick):nullptr;
        if (!RacePenalty::CanSealOfficial(State,Host.Playback.Worker && Host.Playback.Worker->IsOfficialComplete(),FrameIdx,Host.Playback.Recording->NumPublished())) return false;
        for (uint32 I=0;I<State->CarCount;++I)
            if (State->OfficialRows[I].checker_tick!=RacePenalty::Missing) Order.Add(State->OfficialRows[I].car);
    }
    else Order=Host.Facts.FinishOrderAt(FrameIdx);
    if (Order.IsEmpty()) return false;

	const auto& GridFrame = Host.Playback.Recording->Get(0);
	TMap<uint32,int32> Starts;
	for (uint32 I=0; I<GridFrame.ClassCount; ++I) Starts.Add(GridFrame.Classification[I],int32(I)+1);
	const uint32 Winner = Order[0];
	int32 Mover = INDEX_NONE, Gain = 0, From = 0, To = 0;
	for (int32 I=0; I<Order.Num(); ++I)
	{
		const int32* Start = Starts.Find(Order[I]);
		if (Start && *Start-I-1>Gain)
		{
			Mover = Order[I]; Gain = *Start-I-1; From = *Start; To = I+1;
		}
	}
	FinishReviewWinner = FString::Printf(TEXT("%s WINS  |  %d CLASSIFIED"), *RaceRoster::Label(int32(Winner)), Order.Num());
	FinishReviewMover = Mover == INDEX_NONE ? FString(TEXT("NO CLASSIFIED FINISHER GAINED POSITIONS"))
		: FString::Printf(TEXT("BIGGEST MOVER  %s   P%d TO P%d  (+%d)"), *RaceRoster::Label(Mover), From, To, Gain);
	bFinishReviewShown = true;
	FinishReviewTime = 15.;
	const FDirectorPass* Best = nullptr;
	int32 BestRank = 0, BestScore = 0;
	const double FinishTime = Host.Facts.LeaderFinishFrame / double(SimFrameHz);
	for (const auto& Pass : Host.Playback.DirPasses)
	{
		if (Pass.Car < 0 || Pass.Opp < 0 || Pass.Car == Pass.Opp || Pass.DoneT > FinishTime ||
			Pass.SwapT < FMath::Max(0.,Host.IncidentLog.GreenT) + 4. || Pass.DoneT < Pass.SwapT) continue;
		const int32 FinalRank = Order.IndexOfByKey(uint32(Pass.Car)) + 1;
		if (FinalRank == 0) continue;
		const auto& After = Host.Playback.Recording->Get(BroadcastPictureFrame(Pass.DoneT, SimFrameHz, FrameIdx+1));
		const auto* A = FindStatus(After, Pass.Car);
		const auto* B = FindStatus(After, Pass.Opp);
		if (!A || !B || A->pit_phase != SIM_PIT_RACING || B->pit_phase != SIM_PIT_RACING
			|| A->run_state != SIM_RUN_RUNNING || B->run_state != SIM_RUN_RUNNING
			|| A->laps != B->laps || A->position+1 != B->position) continue;
		const int32 Score = Pass.Car==int32(Winner) && A->position==1 ? 100
			: FinalRank<=3 && A->position<=3 ? 70 : Pass.Car==Mover ? 50 : 20;
		if (Score > BestScore || (Score == BestScore && Best && Pass.DoneT > Best->DoneT))
		{
			Best = &Pass; BestRank = A->position; BestScore = Score;
		}
	}
	if (Best && InstantReplay.BeginFinishReview(*Best, FMath::Max(0.,Host.IncidentLog.GreenT)))
	{
		bFinishReviewClip = true;
		FinishReviewMove = FString::Printf(TEXT("%s PASSES %s FOR P%d"), *RaceRoster::Label(Best->Car), *RaceRoster::Label(Best->Opp), BestRank);
	}
	TraceFinishReview(bFinishReviewClip ? TEXT("clip_start") : TEXT("summary_only"));
	return true;
}

/** A jump in time ends the replay on air and the recap. */
void FRaceReplayDesk::CancelReplay()
{
	InstantReplay.Step(Host.Playback.PlaySeconds, 0., 0., {}, false, false, true);
	bFinishReviewClip = false;
	FinishReviewTime = 0.;
}

void FRaceReplayDesk::UpdateInstantReplay(float DeltaSeconds)
{
	const int64 I = Host.Playback.ShownFrame();
	const bool bAutomatic = Host.Desk.IsLiveBroadcastView() && Host.AppCam
		&& !Host.Playback.bPaused && !Host.Playback.bWaiting && FMath::IsNearlyEqual(Host.Playback.Speed, 1.f);
	if (I >= 0 && Host.Facts.LeaderFinishFrame >= 0 && I >= Host.Facts.LeaderFinishFrame)
	{
		const bool bRecapMode = bAutomatic && !Host.Desk.bJumpedSinceDirector && Host.Screen.Hud && Host.Screen.HudModel->bShowBoard;
		if (bFinishReviewClip)
		{
			InstantReplay.StepFinishReview(DeltaSeconds, bRecapMode);
			bFinishReviewClip = InstantReplay.OnAir().IsSet();
			if (!bFinishReviewClip) TraceFinishReview(bRecapMode ? TEXT("clip_end") : TEXT("clip_cancel"));
		}
		else
		{
			if (InstantReplay.OnAir().IsSet()) InstantReplayBroke = 3;
			InstantReplay.Step(Host.Playback.PlaySeconds, DeltaSeconds, 0., {}, false, false, Host.Desk.bJumpedSinceDirector);
			if (bRecapMode && !bFinishReviewShown && I >= Host.Facts.LeaderFinishFrame + 3*SimFrameHz && !(bReplayHold && Host.RaceAudio.HoldsReplay(I)))
				StartFinishReview(I);
		}
		FinishReviewTime = bRecapMode ? FMath::Max(0.,FinishReviewTime-double(DeltaSeconds)) : 0.;
		return;
	}
	const bool bNormalTv = bAutomatic && I >= 0;
	if (bIncidentReplay && I >= 0) GatherReplayIncidents(I);
	const auto& Clip = InstantReplay.OnAir();
	const bool bWasOnAir = Clip.IsSet();
	const int32 Breaks = bNormalTv && bWasOnAir && bReplayHold ? BreaksReplay(Host.Playback.Recording->Get(I)) : 0;
	const bool bBusy = bNormalTv && InstantReplay.NeedsLiveGate() &&
		(bWasOnAir && bReplayHold ? Breaks != 0 : Host.Desk.HasUrgentLiveAction(Host.Playback.Recording->Get(I)));
	if (bWasOnAir && bBusy) InstantReplayBroke = Breaks ? Breaks : 4;
	InstantReplay.Step(Host.Playback.PlaySeconds, DeltaSeconds, FMath::Max(0., Host.IncidentLog.GreenT), Host.Playback.DirPasses, bNormalTv, bBusy, Host.Desk.bJumpedSinceDirector,
		bReplayHold && Host.RaceAudio.HoldsReplay(I), ReplayIncidents);
	if (Clip.IsSet() && !bWasOnAir)
	{
		InstantReplayLive = Host.Playback.PlaySeconds;
		InstantReplayBroke = 0;
		InstantReplayLeader = Host.Playback.Recording->Get(I).Classification[0];
	}
	if (!Host.Reports.InstantReplayReportPath.IsEmpty() && Clip.IsSet() && Host.Playback.PlaySeconds >= InstantReplayNextSample)
	{
		InstantReplayNextSample = Host.Playback.PlaySeconds + .25;
		Host.Reports.InstantReplaySamples += FString::Printf(TEXT("%.3f,%.3f,%.3f,%.3f,%d,%d\n"), Host.Playback.PlaySeconds, Clip->Video,
			Clip->Pass.SwapT, Clip->Pass.DoneT, Clip->Pass.Car, Clip->Pass.Opp);
	}
}

void FRaceReplayDesk::AimInstantReplay(float DeltaSeconds, bool bSnap)
{
	const auto& C = *InstantReplay.OnAir();
	const bool bIncident = C.Kind != FReplayIncident::Pass;
	const int32 Other = bIncident && C.Pass.Opp == INDEX_NONE ? C.Pass.Car : C.Pass.Opp;
	if (!Host.Field.CarTransforms.IsValidIndex(C.Pass.Car) || !Host.Field.CarTransforms.IsValidIndex(Other)) return;
	const FTransform& A = Host.Field.CarTransforms[C.Pass.Car];
	const FTransform& B = Host.Field.CarTransforms[Other];
	const FVector ALoc = A.GetLocation(), BLoc = B.GetLocation();
	const FVector Aim = (ALoc + BLoc) * .5 + (bIncident ? FVector::ZeroVector : A.GetRotation().GetForwardVector() * 175.) + FVector(0., 0., 70.); // a spinning nose must not swing the lens
	if (bSnap)
	{
		const int64 Snap = FMath::Clamp<int64>(FMath::FloorToInt64(C.Pass.SwapT * SimFrameHz), 0, Host.Playback.Recording->NumPublished() - 1);
		const auto* Status = FindStatus(Host.Playback.Recording->Get(Snap), C.Pass.Car);
		const double TrackS = Status ? Status->s : 0.;
		// Fixed eye ahead of the recorded swap, not a pursuit drone. For the whole
		// insert only the pan/tilt and lens change.
		const auto Station = Host.Venue.Track.At(TrackS + 70.);
		const bool bLeft = Station.WidthLeft < Station.WidthRight;
		const double Lateral = bLeft ? Station.WidthLeft + 11. : -Station.WidthRight - 11.;
		InstantReplayEye = Host.Venue.Track.ToUe(TrackS + 70., Lateral, 6.4);
		if (Host.Venue.bVenueSight)
		{
			const double Lift = FMath::Max(Host.Venue.VenueScene.RequiredLift(InstantReplayEye, ALoc + FVector(0,0,70.)),
				Host.Venue.VenueScene.RequiredLift(InstantReplayEye, BLoc + FVector(0,0,70.)));
			InstantReplayEye.Z += FMath::Clamp(Lift, 0., 1600.);
		}
	}
	const FRotator Target = (Aim - InstantReplayEye).Rotation();
	const double WidthM = FMath::Max(19., FVector::Dist(ALoc, BLoc) * .01 + 13.);
	const float Lens = FMath::Clamp(static_cast<float>(.2376 * FVector::Dist(Aim, InstantReplayEye) / WidthM), 15.f, 300.f);
	InstantReplayRotation = bSnap ? Target : FMath::RInterpTo(InstantReplayRotation, Target, DeltaSeconds, 7.f);
	InstantReplayFocal = bSnap ? Lens : FMath::FInterpTo(InstantReplayFocal, Lens, DeltaSeconds,
		Lens < InstantReplayFocal ? 7.f : 2.4f);
	Host.AppCam->SetActorLocationAndRotation(InstantReplayEye, InstantReplayRotation);
	if (auto* Cine = Host.AppCam->GetCineCameraComponent()) Cine->CurrentFocalLength = InstantReplayFocal;
}
