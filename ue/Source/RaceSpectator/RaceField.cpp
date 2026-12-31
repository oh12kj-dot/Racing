#include "RaceField.h"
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
#include "FormulaRoster.h"
#include "GT3Lineup.h"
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
#include "RaceText.h"
#include "RaceWheels.h"

using namespace RaceFiles;
using namespace RaceText;
using namespace RaceWheels;

namespace
{
	// Per-car liveries now live in RaceRoster.h (shared with the helmets and the tower).
	using RaceRoster::FLivery;
	using RaceRoster::Liveries;
	constexpr TCHAR LiveryParam[] = TEXT("BaseColorFactor"); // glTF-imported material instances
	// Wide slicks at the back of a Formula car; narrower treaded tyres, and no marbles, on road cars.
	FTyreMarkStyle MarksOf(ERaceClass Class)
	{
		FTyreMarkStyle Marks;
		if (Class == ERaceClass::Formula) { Marks.FrontM = .29f; Marks.RearM = .38f; }
		if (Class == ERaceClass::Road) { Marks.FrontM = .24f; Marks.RearM = .28f; Marks.bMarbles = false; }
		return Marks;
	}
	void CopyPaintScalar(UMaterialInterface& Base, UMaterialInstanceDynamic& MID, FName Name, float Default)
	{
		Base.GetScalarParameterValue(FMaterialParameterInfo(Name), Default);
		MID.SetScalarParameterValue(Name, Default);
	}
}

/** Hides every car but this one (the garage). */
void FRaceField::ShowOnlyCar(int32 Slot)
{
    OnlyCar = Slot;
    if (Host.Run.bRoadRace) RoadGrid.SetPhotoSubject(Slot);
    else if (Host.Run.bFormulaRace) FormulaGrid.SetSubject(Slot);
    // GT3 parts are hidden by ApplyPlayback; force one more pass over the cached frame.
    if (Wheels) Wheels->LastFrame = -1;
}

/** Centre of gravity and hub offset of the class's own specification. */
void FRaceField::ReadCarHeights(const std::string& SpecJson)
{
	FWheelPlayback& WheelPlayback = *Wheels;
	TSharedPtr<FJsonObject> Spec;
	const TSharedRef<TJsonReader<>> Reader = TJsonReaderFactory<>::Create(UTF8_TO_TCHAR(SpecJson.c_str()));
	const TSharedPtr<FJsonObject>* Mass = nullptr;
	if (FJsonSerializer::Deserialize(Reader, Spec) && Spec.IsValid() && Spec->TryGetObjectField(TEXT("mass"), Mass))
	{
		(*Mass)->TryGetNumberField(TEXT("cg_height"), Host.Run.CgHeightM);
		const TSharedPtr<FJsonObject>* Dimensions = nullptr;
		double WheelbaseM = 0.0;
		double FrontDistribution = 0.5;
		if (Spec->TryGetObjectField(TEXT("dimensions"), Dimensions)
			&& (*Dimensions)->TryGetNumberField(TEXT("wheelbase"), WheelbaseM)
			&& (*Mass)->TryGetNumberField(TEXT("distribution_front"), FrontDistribution))
		{
			// Sim hubs are measured from the CG. The meshes put the axles at +/- half the wheelbase.
			WheelPlayback.HubOffsetCm = (FrontDistribution - 0.5) * WheelbaseM * 100.0;
		}
	}
}

bool FRaceField::BindCarModels()
{
	FWheelPlayback& WheelPlayback = *Wheels;
	FindCarActors();
    // The cooked level contains one GT3 group per grid slot. Suppress all of
    // those meshes before painting and binding any articulated Formula parts.
    const bool bGT3=Host.Run.Has(ERaceClass::GT3), bFormula=Host.Run.Has(ERaceClass::Formula), bRoad=Host.Run.Has(ERaceClass::Road);
    if (!bGT3)
    {
        for (auto& Group : CarActors)
        {
            for (auto& Weak : Group) if (auto* Old=Weak.Get()) Old->SetActorHiddenInGame(true);
            Group.Reset();
        }
    }
    else if (RaceLineup::IsChosen())
    {
        int32 Copies=0;
        const double Start=FPlatformTime::Seconds();
        TArray<int32> Wanted=RaceLineup::Models;
        for (int32 C=0;C<Wanted.Num();++C) if (Host.Run.ClassOf(C)!=ERaceClass::GT3) Wanted[C]=INDEX_NONE;
        if (!GT3Lineup::Arrange(*GetWorld(),CarActors,Wanted,Copies))
        { Host.Fail(TEXT("Could not put the chosen GT3 cars on the grid"),3); return false; }
        NumCarGroups=RaceLineup::Num();
        UE_LOG(LogRaceSpectator,Display,TEXT("SIMAPP gt3_lineup cars=%d copies=%d ms=%.1f"),NumCarGroups,Copies,(FPlatformTime::Seconds()-Start)*1000.);
    }
	for (const auto& Group : CarActors)
	{
		BindWheelParts(Group, WheelPlayback);
	}
	ApplyLiveries();
	if (bFormula)
    {
        if (!FormulaGrid.Bind(GetWorld(), Host.Screen.HudModel->CarColors))
        {
            Host.Fail(TEXT("Could not assemble Formula grid"),3);
            return false;
        }
    }
    if (bRoad)
    {
        uint32 RoadFamiliesInField=0;
        for(int32 Slot=0;Slot<RaceLineup::Num();++Slot)
        {
            if(Host.Run.ClassOf(Slot)!=ERaceClass::Road) continue;
            const int32 Family=RoadSportRoster::FamilyBySlot(Slot);
            if(!RoadSportRoster::IsFamily(Family))
            { Host.Fail(TEXT("Road Sport grid contains an unknown vehicle family"),3); return false; }
            RoadFamiliesInField|=1u<<Family;
        }
        if(!RaceLineup::IsChosen() && RoadFamiliesInField!=((1u<<RoadSportRoster::FamilyCount)-1))
        { Host.Fail(TEXT("Road Sport roster does not match the installed simulation"),3); return false; }
        if (!RoadGrid.Bind(GetWorld(),Host.Screen.HudModel->CarColors,Host.Run.bRaceRain,Host.Run.bDriverFigureV2))
        {
            Host.Fail(TEXT("Could not assemble the Road Sport grid"),3);
            return false;
        }
    }
    if (bGT3) GT3Effects.Bind(GetWorld(),CarActors,&Host.Venue.Track,MarksOf(Host.Run.RaceClass()));
	return true;
}

void FRaceField::BindCarEffects()
{
    // One set of marks on the road, by the class of the race; the GT3 cars bring theirs with their effects.
    if (!Host.Run.Has(ERaceClass::GT3) && CourseLook::ClassTyreMarks())
        ClassMarks.Bind(GetWorld(),{},&Host.Venue.Track,MarksOf(Host.Run.RaceClass()));
    {
        const ERaceClass Kind=Host.Run.RaceClass();
        CourseSmoke.Bind(GetWorld(),Kind,Host.Run.bCmdVenueWalls,Host.Run.bRaceRain,VenueMotion::WindDirection(Host.Run.Seed));
        ImpactFx.SetClass(Kind);
    }
    if (!Host.Run.bRaceRain && (!CourseSmoke.IsBound() || !CourseLook::LockSmoke())) BrakeLockSmoke.Bind(&Host);
	if (!CourseSmoke.IsBound() || !CourseLook::Dust()) { RaceDust.Bind(GetWorld(), Host.Run.bCmdVenueWalls); }
	YellowFlags.Bind(GetWorld(),Host.Venue.Track);
	{
		TArray<FRaceImpactFx::FWheelDisc> Hot;
		TArray<FGT3Effects::FPipe> Pipes;
		if (Host.Run.Has(ERaceClass::Formula)) { HotParts::Formula(FormulaGrid, Hot, Pipes); }
		if (Host.Run.Has(ERaceClass::Road)) { HotParts::Road(RoadGrid, Hot, Pipes); }
		ImpactFx.Bind(&Host, CarActors, Hot);
		if (!Pipes.IsEmpty() && CourseLook::ClassExhaust()) { GT3Effects.BindPipes(Pipes); }
	}
	LensDrops.Bind(&Host, Host.Run.bRaceRain);
    const bool bGT3=Host.Run.Has(ERaceClass::GT3);
    if (bGT3) GT3Cockpit.Bind(GetWorld(),CarActors,Host.Venue.Track,Host.Run.bDriverFigureV2);
    if (Host.Run.bRaceRain) WetVisuals.Bind(&Host,CarActors,bGT3,Host.Run.Has(ERaceClass::Road)?&RoadGrid:nullptr);
}

/** Wheelbase, height, balance and rev limit of each model, and which car has which. */
bool FRaceField::ReadModelProfiles(uint32 Mixed)
{
	const FString Assets = SimAssetsDir();
	FWheelPlayback& WheelPlayback = *Wheels;
    static constexpr const TCHAR* Files[]={TEXT("crest"),TEXT("flare"),TEXT("ridge"),TEXT("mesa"),TEXT("ion")};
    constexpr int32 GT3Style=FWheelPlayback::GT3Style;
    static_assert(GT3Style+UE_ARRAY_COUNT(Files)==UE_ARRAY_COUNT(WheelPlayback.Style));
    const int32 GT3Count=!Host.Run.Has(ERaceClass::GT3) ? 0 : Mixed==3 || RaceLineup::IsChosen() ? 5 : 3;
    for(int32 S=Host.Run.Has(ERaceClass::Road) ? 0 : GT3Style;S<GT3Style+GT3Count;++S)
    {
        FString Json;
        TSharedPtr<FJsonObject> Model;
        const TSharedPtr<FJsonObject>* D=nullptr;
        const TSharedPtr<FJsonObject>* M=nullptr;
        const TSharedPtr<FJsonObject>* E=nullptr;
        auto& P=WheelPlayback.Style[S];
        if(!FFileHelper::LoadFileToString(Json,*(Assets/(S<GT3Style ? FString::Printf(TEXT("vehicles/%s.spec.json"),RoadSportRoster::SpecNames[S]) :
                FString::Printf(TEXT("vehicles/gt3_%s.spec.json"),Files[S-GT3Style])))) ||
            !FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Json),Model) || !Model.IsValid() ||
            !Model->TryGetObjectField(TEXT("dimensions"),D) || !Model->TryGetObjectField(TEXT("mass"),M) ||
            !Model->TryGetObjectField(TEXT("engine"),E) ||
            !(*D)->TryGetNumberField(TEXT("wheelbase"),P.Wheelbase) || P.Wheelbase<2.4 || P.Wheelbase>3.0 ||
            !(*M)->TryGetNumberField(TEXT("cg_height"),P.CgHeight) ||
            !(*M)->TryGetNumberField(TEXT("distribution_front"),P.Distribution) ||
            !(*E)->TryGetNumberField(TEXT("limiter_rpm"),P.Limiter))
        { Host.Fail(TEXT("Missing or invalid vehicle body / physics profile"),3); return false; }
    }
    for(int32 C=0;C<RaceLineup::Num();++C)
    {
        const ERaceClass Class=Host.Run.ClassOf(C);
        if(Class==ERaceClass::Formula) continue;
        if(Class==ERaceClass::Road) { WheelPlayback.CarStyle[C]=RoadSportRoster::FamilyBySlot(C); continue; }
        const int32 S=GT3Cockpit.BodyStyle(C);
        static constexpr int32 Expanded[]={0,1,2,3,4,2};
        const int32 Wanted=RaceLineup::IsChosen() ? RaceLineup::ModelOf(C) : Mixed==3 ? Expanded[C%6] : C%3;
        if(S!=Wanted || !CarActors.IsValidIndex(C))
        { Host.Fail(TEXT("Cooked GT3 body order does not match simulation field"),3); return false; }
        WheelPlayback.CarStyle[C]=GT3Style+S;
        const auto& P=WheelPlayback.Style[GT3Style+S];
        GT3Cockpit.SetTachLimit(C,P.Limiter);
        for(const auto& Weak:CarActors[C])
            if(AActor* Part=Weak.Get(); Part && !WheelPlayback.Parts.Contains(Weak))
            {
                FVector Scale=Part->GetActorScale3D();
                Scale.X*=P.Wheelbase/2.75;
                Part->SetActorScale3D(Scale);
            }
    }
    WheelPlayback.bModelledGT3=GT3Count>0;
	return true;
}

void FRaceField::BindRenderParts()
{
	FWheelPlayback& WheelPlayback = *Wheels;
	// SimCar actors only display frames recorded by the solver. Moving their
	// decorative meshes through Unreal's collision and overlap path duplicates
	// work and can block the game thread on physics. Bind once and retain the
	// original wheel pivot, so no map lookup is needed while playing.
	for (int32 C = 0; C < CarActors.Num(); ++C)
	{
		auto& RenderParts = WheelPlayback.RenderParts[C];
		RenderParts.Reserve(CarActors[C].Num());
		for (const TWeakObjectPtr<AActor>& Weak : CarActors[C])
		{
			FRenderPartBinding& Binding = RenderParts.AddDefaulted_GetRef();
			Binding.Actor = Weak;
			if (const auto* Wheel = WheelPlayback.Parts.Find(Weak)) { Binding.Wheel = *Wheel; }
			auto* Actor = Cast<AStaticMeshActor>(Weak.Get());
			auto* Visual = Actor ? Actor->GetStaticMeshComponent() : nullptr;
			if (Visual && Actor->GetRootComponent() == Visual && !Visual->GetAttachParent()
				&& Visual->GetMobility() == EComponentMobility::Movable && !Visual->IsSimulatingPhysics())
			{
				Binding.Visual = Visual;
				Visual->SetGenerateOverlapEvents(false);
				Visual->SetCanEverAffectNavigation(false);
				Visual->SetCollisionEnabled(ECollisionEnabled::NoCollision);
			}
		}
	}
}

void FRaceField::FindCarActors()
{
	CarActors.SetNum(SimMaxCars);
	CarTransforms.SetNum(SimMaxCars);
	for (TActorIterator<AActor> It(GetWorld()); It; ++It)
	{
		for (const FName& Tag : It->Tags)
		{
			const FString S = Tag.ToString();
			if (S.StartsWith(TEXT("SimCar_")))
			{
				const int32 Idx = FCString::Atoi(*S.Mid(7));
				if (Idx >= 0 && Idx < SimMaxCars)
				{
					CarActors[Idx].Add(*It);
				}
				break;
			}
		}
	}
	NumCarGroups = 0;
	for (const auto& G : CarActors) { NumCarGroups += G.Num() > 0 ? 1 : 0; }
}

void FRaceField::ApplyLiveries()
{
	if (Host.Run.bRaceRain)
	{
		// Beaded water on the exterior of every canopy. The material reads RainWet; a dry race
		// keeps the shared asset untouched. Cockpit glass drops and wipers are a separate layer.
		int32 Wetted = 0;
		for (const TArray<TWeakObjectPtr<AActor>>& Parts : CarActors)
		{
			for (const TWeakObjectPtr<AActor>& Weak : Parts)
			{
				const AStaticMeshActor* Actor = Cast<AStaticMeshActor>(Weak.Get());
				UStaticMeshComponent* Comp = Actor ? Actor->GetStaticMeshComponent() : nullptr;
				const UStaticMesh* Mesh = Comp ? Comp->GetStaticMesh() : nullptr;
				if (!Mesh || Mesh->GetFName() != TEXT("glass"))
				{
					continue;
				}
				const TArray<FStaticMaterial>& Slots = Mesh->GetStaticMaterials();
				for (int32 Slot = 0; Slot < Slots.Num(); ++Slot)
				{
					UMaterialInterface* Glass = Slots[Slot].MaterialSlotName == TEXT("M_Glass") ? Comp->GetMaterial(Slot) : nullptr;
					if (!Glass)
					{
						continue;
					}
					UMaterialInstanceDynamic* Mid = UMaterialInstanceDynamic::Create(Glass, Comp);
					Mid->SetScalarParameterValue(TEXT("RainWet"), 1.f);
					Comp->SetMaterial(Slot, Mid);
					++Wetted;
				}
			}
		}
		UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP wet glass slots=%d"), Wetted);
	}
	if (FSimAppOptions::Get().bNoLivery)
	{
		return;
	}
	Host.Screen.HudModel->CarColors.Init(FLinearColor::Transparent, SimMaxCars);
	UMaterialInterface* NumberPaint = nullptr;
	{
		NumberPaint = LoadObject<UMaterialInterface>(nullptr,
			TEXT("/Game/Spike/Materials/M_RaceNumberV2.M_RaceNumberV2"), nullptr, LOAD_NoWarn);
	}
	if (!NumberPaint)
	{
		NumberPaint = LoadObject<UMaterialInterface>(nullptr,
			TEXT("/Game/Spike/Materials/M_RaceNumber.M_RaceNumber"), nullptr, LOAD_NoWarn);
	}
	UE_LOG(LogTemp, Display, TEXT("[Livery] registration panel material: %s"), *GetNameSafe(NumberPaint));
	int32 Painted = 0;
	int32 Numbered = 0;
	for (int32 Car = 0; Car < CarActors.Num(); ++Car)
	{
		const FLivery& L = Liveries[Car % UE_ARRAY_COUNT(Liveries)];
		const FLinearColor Body = FLinearColor::FromSRGBColor(L.Body);
		const FLinearColor Accent = FLinearColor::FromSRGBColor(L.Accent);
		const FormulaRoster::FTeam* Team = Host.Run.ClassOf(Car)==ERaceClass::Formula ? FormulaRoster::Find(Car) : nullptr;
		Host.Screen.HudModel->CarColors[Car] = Team ? FLinearColor(Team->Colour) : Body;
		for (const TWeakObjectPtr<AActor>& Weak : CarActors[Car])
		{
			const AStaticMeshActor* Actor = Cast<AStaticMeshActor>(Weak.Get());
			UStaticMeshComponent* Comp = Actor ? Actor->GetStaticMeshComponent() : nullptr;
			const UStaticMesh* Mesh = Comp ? Comp->GetStaticMesh() : nullptr;
			if (!Mesh)
			{
				continue;
			}
			const TArray<FStaticMaterial>& Slots = Mesh->GetStaticMaterials();
			const bool bNumberBody = NumberPaint && Mesh->GetFName() == TEXT("body")
				&& Slots.ContainsByPredicate([](const FStaticMaterial& Slot)
				{
					return Slot.MaterialSlotName == TEXT("M_GridAccent");
				});
			for (int32 Slot = 0; Slot < Slots.Num(); ++Slot)
			{
				const FName Name = Slots[Slot].MaterialSlotName;
				const bool bBody = Name == TEXT("M_Body");
				if (!bBody && Name != TEXT("M_GridAccent"))
				{
					continue;
				}
				UMaterialInterface* Base = Comp->GetMaterial(Slot);
				if (!Base)
				{
					continue;
				}
				UMaterialInstanceDynamic* Mid = UMaterialInstanceDynamic::Create(bNumberBody ? NumberPaint : Base, Comp);
				Mid->SetVectorParameterValue(LiveryParam, bBody ? Body : Accent);
				// Suppress the grazing-angle Fresnel term on paint too: the
				// long-lens trackside camera blew out to white at distance
				// (docs/vehicle-visual-upgrade.md 3.1). No-op if the parent
				// glTF material has no SpecularFactor parameter.
				Mid->SetScalarParameterValue(TEXT("SpecularFactor"), 0.05f);
				if (bNumberBody)
				{
					CopyPaintScalar(*Base, *Mid, TEXT("MetallicFactor"), bBody ? 0.30f : 0.0f);
					CopyPaintScalar(*Base, *Mid, TEXT("RoughnessFactor"), bBody ? 0.29f : 0.31f);
					CopyPaintScalar(*Base, *Mid, TEXT("ClearCoatFactor"), bBody ? 0.45f : 0.40f);
					// Keep the paint glossy without reflecting road edges as stepped white stripes.
                    Mid->SetScalarParameterValue(TEXT("ClearCoatRoughnessFactor"), 0.18f);
					Mid->SetScalarParameterValue(TEXT("LiveryNumber"), Car + 1);
					Mid->SetVectorParameterValue(TEXT("LiveryTrim"), Accent);
					Mid->SetScalarParameterValue(TEXT("RainWet"), Host.Run.bRaceRain ? 1.f : 0.f);
					Numbered += bBody ? 1 : 0;
				}
				Comp->SetMaterial(Slot, Mid);
				++Painted;
			}
		}
	}
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP liveries slots=%d numbered=%d"), Painted, Numbered);
}

/** Exhaust heat, dust, smoke, haze, rain, brake smoke, flags, impacts: all from the same frame. */
void FRaceField::UpdateEffects(const FPictureMoment& P)
{
	const FVector Eye = P.View->GetActorLocation();
    RoadGrid.UpdateDriverLODCamera(Eye,P.Cabin,P.bCloseUp);
    GT3Cockpit.UpdateOfficialDriverLODCamera(Eye,P.Cabin,P.bCloseUp);
    if (Host.Run.Has(ERaceClass::GT3) || CourseLook::ClassExhaust()) GT3Effects.UpdateHeat(*Host.Playback.Recording, P.Frame, P.Motion, CarTransforms, Eye);
    RaceDust.Update(*Host.Playback.Recording, P.Frame, Host.Venue.Track, Eye);
    CourseSmoke.Update(*Host.Playback.Recording, P.Frame, Host.Venue.Track, Eye);
    HeatShimmer.Update(P.Motion, P.Focal, P.bCloseUp);
    if (Host.Run.bRaceRain)
    {
        if (const auto* Cine = Cast<ACineCameraActor>(P.View)) LensDrops.Update(Cine->GetCineCameraComponent(), P.Motion, P.Rig, P.bTrackside);
        for (const auto& Weak : WetPavingMaterials())
            if (auto* Paving = Weak.Get()) Paving->SetScalarParameterValue(TEXT("RainTime"), float(FMath::Fmod(P.Motion + 600.0, 600.0)));
    }
    if (Host.Run.bRaceRain && RainStreaks.IsValid())
    {
        if (!WetVisuals.HasCabinGlass(P.Cabin) && !WetVisuals.HasAirRain())
            RaceRain::Draw(*RainStreaks.Get(), P.View->GetActorTransform(), P.Motion);
        else
            RainStreaks->Flush();
        WetVisuals.Draw(*Host.Playback.Recording, P.Frame, P.Motion, P.View->GetActorTransform(), P.Cabin);
    }
    if (!Host.Run.bRaceRain && BrakeLockSmoke.IsBound())
        BrakeLockSmoke.Update(*Host.Playback.Recording, P.Frame, Eye);
    YellowFlags.Update(*Host.Playback.Recording, P.Frame, P.FinishFrame, P.Seconds);
    ImpactFx.Update(*Host.Playback.Recording, P.Frame, Eye);
}

uint64 FRaceField::PoseHash() const
{
	// FNV-1a 64 over the applied car transforms (location then rotation, as doubles).
	uint64 H = 0xcbf29ce484222325ull;
	auto Mix = [&H](double V)
	{
		const uint8* B = reinterpret_cast<const uint8*>(&V);
		for (int32 I = 0; I < 8; ++I) { H ^= B[I]; H *= 0x100000001b3ull; }
	};
	for (const FTransform& T : CarTransforms)
	{
		const FVector L = T.GetLocation();
		const FQuat Q = T.GetRotation();
		Mix(L.X); Mix(L.Y); Mix(L.Z); Mix(Q.X); Mix(Q.Y); Mix(Q.Z); Mix(Q.W);
	}
	return H;
}

void FRaceField::ReleaseWheels()
{
	Wheels.Reset();
}

void FRaceField::ApplyPlayback(double Seconds)
{
	const int64 Published = Host.Playback.Recording->NumPublished();
	if (Published == 0)
	{
		return;
	}
	const double FramePos = Seconds * SimFrameHz;
	const int64 F0 = FMath::Clamp<int64>(static_cast<int64>(FMath::FloorToDouble(FramePos)), 0, Published - 1);
	const int64 F1 = FMath::Min<int64>(F0 + 1, Published - 1);
	const double Alpha = FMath::Clamp(FramePos - static_cast<double>(F0), 0.0, 1.0);
	const FSimFrame& A = Host.Playback.Recording->Get(F0);
	const FSimFrame& B = Host.Playback.Recording->Get(F1);
	const double VenueSeconds = Host.Playback.GridShow < 0.0 ? Host.Playback.GridShow : Seconds;
	Host.Venue.VenueFacilities.UpdateCrowd(VenueSeconds,FVenueCrowdStimulus::FromRecording(*Host.Playback.Recording,FVenueCrowdStimulus::PoseSeconds(Seconds)));
	// The start lights stay dark until the race's own countdown begins.
	if (Host.Playback.GridShow < 0.0) { Host.Venue.VenueFacilities.UpdateStartLights(0,0); }
	else { Host.Venue.VenueFacilities.UpdateStartLights(A.SimTick,A.GreenTick); }
	Host.Venue.VenueWind.Update(VenueSeconds);
	const int64 EffectFrame=FMath::Clamp<int64>(FMath::FloorToInt64(FramePos+1.0e-6),0,Published-1);
	if (Host.Run.Has(ERaceClass::GT3)) GT3Effects.ApplyLamps(*Host.Playback.Recording,EffectFrame);
	else if (CourseLook::ClassTyreMarks()) ClassMarks.Apply(*Host.Playback.Recording,EffectFrame);
	FWheelPlayback& W = *Wheels;
	if (F0 == W.LastFrame && F1 == W.LastNext && Alpha == W.LastAlpha) return;
	W.LastFrame = F0;
	W.LastNext = F1;
	W.LastAlpha = Alpha;

    PitCrew.Apply(*Host.Playback.Recording,F0,F1,Alpha);
	const int32 Cars = FMath::Min<int32>(static_cast<int32>(A.CarCount), CarActors.Num());
	for (int32 C = 0; C < Cars; ++C)
	{
		const FCarPlacing P = PlaceCar(C, A, B, Alpha);
		const ERaceClass Class = Host.Run.ClassOf(C);
		if (Class == ERaceClass::Road) RoadGrid.Apply(C,CarTransforms[C],*Host.Playback.Recording,F0,F1,Alpha,PitCrew);
		else if (Class == ERaceClass::Formula) FormulaGrid.Apply(C,CarTransforms[C],*Host.Playback.Recording,F0,F1,Alpha,PitCrew);
		else
		{
			GT3Cockpit.Apply(C,*Host.Playback.Recording,F0,F1,Alpha);
			MoveCarParts(C, P, A, B, Alpha);
		}
	}
}

/** Where the body of one car stands between two recorded frames. */
FCarPlacing FRaceField::PlaceCar(int32 C, const FSimFrame& A, const FSimFrame& B, double Alpha)
{
	const FWheelPlayback& W = *Wheels;
	FCarPlacing P;
    const ERaceClass Class = Host.Run.ClassOf(C);
    P.Model = Class == ERaceClass::Road || (Class == ERaceClass::GT3 && W.bModelledGT3) ? &W.Style[W.CarStyle[C]] : nullptr;
    FTransform& TA = P.A;
    TA = CarTransform(A.Body[C], P.Model ? P.Model->CgHeight : Host.Run.CgHeightM);
    FTransform& TB = P.B;
    TB = CarTransform(B.Body[C], P.Model ? P.Model->CgHeight : Host.Run.CgHeightM);
    if(P.Model || Class == ERaceClass::Formula)
    {
        // Real hub positions are already CG-relative. Translate body origin to
        // the axle midpoint so the original shell can scale around the right point.
        const double Cm=P.Model ? (P.Model->Distribution-.5)*P.Model->Wheelbase*100. : W.HubOffsetCm;
        TA.AddToTranslation(-TA.GetRotation().GetForwardVector()*Cm);
        TB.AddToTranslation(-TB.GetRotation().GetForwardVector()*Cm);
    }
	P.Loc = FMath::Lerp(TA.GetLocation(), TB.GetLocation(), Alpha)+
        FVector(0,0,PitCrew.BodyLiftCm(C));
    const FQuat PhysicsRot = FQuat::Slerp(TA.GetRotation(), TB.GetRotation(), Alpha);
    // Small visible compression at loaded kerbs only. The solvers' four hub
    // poses remain exact; only the shell settles by at most ~3 mm at a sill.
    const auto KerbRoll=[C](const FSimFrame& F)
    {
        if (!F.bWheelAudio || F.Status[C].speed_mps < 5.) return 0.;
        double Side[2]={0.,0.};
        for (int32 W=0; W<4; ++W)
        {
            const uint16 Q=F.WheelAudio[C][W];
            if ((Q&7)==2) Side[W&1]=FMath::Max(Side[W&1],FMath::Clamp(((Q>>3)&63)/63.-.26,0.,.74));
        }
        return (Side[0]-Side[1])*.25;
    };
    P.Rot=(PhysicsRot * FQuat(FVector::ForwardVector,
        FMath::DegreesToRadians(FMath::Lerp(KerbRoll(A),KerbRoll(B),Alpha)))).GetNormalized();
    CarTransforms[C] = FTransform(P.Rot, P.Loc, FVector(P.Model && Class == ERaceClass::GT3 ? P.Model->Wheelbase/2.75 : 1.,1.,1.));
	return P;
}

/** Hub, wheel and caliper pose of one corner. */
FWheelVisualPose FRaceField::WheelPoseAt(int32 Car, const FWheelPartBinding& Binding, const FCarPlacing& P,
	const FSimFrame& A, const FSimFrame& B, double Alpha) const
{
		const int32 WheelIndex = Car * WheelsPerCar + Binding.Corner;
		const SimPose& WA = A.Wheel[WheelIndex];
		const SimPose& WB = B.Wheel[WheelIndex];
		const FQuat WheelA = SimCoords::ToUeRotation(WA.orientation);
		const FQuat WheelB = SimCoords::ToUeRotation(WB.orientation);
		const FQuat BodyA = P.A.GetRotation();
		const FQuat BodyB = P.B.GetRotation();
		const FQuat CaliperA = CaliperRotation(BodyA, WheelA);
		const FQuat CaliperB = CaliperRotation(BodyB, WheelB);
		const FQuat Caliper = FQuat::Slerp(CaliperA, CaliperB, Alpha);
		const double SpeedMps = (A.Status[Car].speed_mps + B.Status[Car].speed_mps) * 0.5;
        const double LegacyOffset=P.Model ? 0. : Wheels->HubOffsetCm;
        const FVector HubA = SimCoords::ToUeLocation(WA.position) + BodyA.GetForwardVector() * LegacyOffset;
        const FVector HubB = SimCoords::ToUeLocation(WB.position) + BodyB.GetForwardVector() * LegacyOffset;
		return {
			FMath::Lerp(HubA, HubB, Alpha)+FVector(0,0,PitCrew.HubLiftCm(Car)),
			WheelRotation(Caliper, CaliperA.Inverse() * WheelA, CaliperB.Inverse() * WheelB,
                Alpha, SpeedMps*(1.-FMath::Max(A.BrakeSlip[Car][Binding.Corner],B.BrakeSlip[Car][Binding.Corner])/255.),
                Binding.TyreRadiusCm),
			Caliper};
}

/** Moves the separate meshes of a GT3 car: body, cabin, wheels, calipers. */
void FRaceField::MoveCarParts(int32 C, const FCarPlacing& P, const FSimFrame& A, const FSimFrame& B, double Alpha)
{
	const bool bWithdrawn = A.Status[C].run_state == SIM_RUN_WITHDRAWN;
	TOptional<FWheelVisualPose> WheelPoses[WheelsPerCar];
	const FRotator BodyEuler = P.Rot.Rotator();
	for (const FRenderPartBinding& Part : Wheels->RenderParts[C])
	{
		AActor* Actor = Part.Actor.Get();
		if (!Actor) continue;
		const FWheelPartBinding* Binding = Part.Wheel.IsSet() ? &Part.Wheel.GetValue() : nullptr;
		UStaticMeshComponent* Visual = Part.Visual.Get();
		FVector PartLoc = P.Loc;
		FQuat PartRot = P.Rot;
		if (Binding)
		{
			TOptional<FWheelVisualPose>& Pose = WheelPoses[Binding->Corner];
			if (!Pose.IsSet()) Pose = WheelPoseAt(C, *Binding, P, A, B, Alpha);
			PartRot = Binding->Part == EWheelPart::Caliper ? Pose->Caliper : Pose->Wheel;
			PartLoc = Pose->Hub - PartRot.RotateVector(Binding->Pivot * Actor->GetActorScale3D());
		}
		if (Visual)
		{
			const FTransform& Current = Visual->GetComponentTransform();
			if (Current.GetLocation() != PartLoc || !Current.GetRotation().Equals(PartRot, 1.e-6))
			{
				Visual->SetWorldLocationAndRotationNoPhysics(PartLoc, Binding ? PartRot.Rotator() : BodyEuler);
			}
		}
        const bool bWheelOff=Binding && (Binding->Part==EWheelPart::Tyre || Binding->Part==EWheelPart::Rim) &&
            PitCrew.WheelOff(C,Binding->Corner);
        const bool bHidePlaybackPart=bWithdrawn || bWheelOff || (OnlyCar != INDEX_NONE && C != OnlyCar);
		if (Actor->IsHidden() != bHidePlaybackPart) { Actor->SetActorHiddenInGame(bHidePlaybackPart); }
	}
}

void FRaceField::LogCoordSample(int64 FrameIndex)
{
	if (FrameIndex >= Host.Playback.Recording->NumPublished())
	{
		return;
	}
	const FSimFrame& F = Host.Playback.Recording->Get(FrameIndex);
	const SimPose& P = F.Body[0];
	const FVector L = SimCoords::ToUeLocation(P.position);
	const FQuat Q = SimCoords::ToUeRotation(P.orientation);
	const FVector Fw = Q.GetForwardVector(), Rt = Q.GetRightVector(), Up = Q.GetUpVector();
	UE_LOG(LogRaceSpectator, Display,
		TEXT("SIMAPP coord frame=%lld sim_pos=%.9g,%.9g,%.9g sim_quat=%.9g,%.9g,%.9g,%.9g ue_loc=%.9g,%.9g,%.9g ue_fwd=%.9g,%.9g,%.9g ue_right=%.9g,%.9g,%.9g ue_up=%.9g,%.9g,%.9g"),
		FrameIndex, P.position[0], P.position[1], P.position[2],
		P.orientation[0], P.orientation[1], P.orientation[2], P.orientation[3],
		L.X, L.Y, L.Z, Fw.X, Fw.Y, Fw.Z, Rt.X, Rt.Y, Rt.Z, Up.X, Up.Y, Up.Z);
}

void FRaceField::WriteCarReports()
{
    if(!Host.Reports.CmdGT3ReportPath.IsEmpty()) { GT3Effects.WriteReport(Host.Reports.CmdGT3ReportPath); }
    FString WetReport;
    if(FSimAppOptions::Get().WetVisualReport.Read(WetReport)) { WetVisuals.WriteReport(WetReport); }
    UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP run_dust bound=%d dust_puffs_seen=%d smoke_puffs_seen=%d peak_puffs=%d"), RaceDust.IsBound()?1:0, RaceDust.DustPuffsSeen(), RaceDust.SmokePuffsSeen(), RaceDust.PuffPeak());
    UE_LOG(LogRaceSpectator, Display, TEXT("%s"), *CourseSmoke.Report());
	WriteModelReport();
    FString CockpitReport;
    if(FSimAppOptions::Get().GT3CockpitReport.Read(CockpitReport)) { GT3Cockpit.WriteReport(CockpitReport); }
	WriteBrakeReport();
}

void FRaceField::WriteModelReport() const
{
    FString ModelReport;
    if(!FSimAppOptions::Get().ModelReport.Read(ModelReport)) return;
    FString Data=TEXT("car,style,body_xscale,axles_m,limiter,peak_rpm,shift_count\n");
    const auto* Models=Wheels.Get();
    if(Models && Models->bModelledGT3)
        for(int32 C=0;C<RaceLineup::Num();++C)
        {
            const int32 S=GT3Cockpit.BodyStyle(C);
            if(S==INDEX_NONE) continue;
            double Peak=0.; int32 Shifts=0, PreviousGear=0;
            for(int64 J=0;J<Host.Playback.Recording->NumPublished();++J)
            {
                const auto& Frame=Host.Playback.Recording->Get(J);
                Peak=FMath::Max(Peak,Frame.EngineRpm[C]);
                const int32 New=Frame.Gear[C];
                Shifts+=PreviousGear>0 && New>0 && New!=PreviousGear; PreviousGear=New;
            }
            const auto& F=Host.Playback.Recording->Get(0);
            const double W=FVector::DotProduct(
                SimCoords::ToUeLocation(F.Wheel[C*4].position)-SimCoords::ToUeLocation(F.Wheel[C*4+2].position),
                SimCoords::ToUeRotation(F.Body[C].orientation).GetForwardVector())*.01;
            Data+=FString::Printf(TEXT("%d,%d,%.6f,%.6f,%.0f,%.1f,%d\n"),C+1,S,CarTransforms[C].GetScale3D().X,
                W,Models->Style[Models->GT3Style+S].Limiter,Peak,Shifts);
        }
    FFileHelper::SaveStringToFile(Data,*ModelReport);
}

void FRaceField::WriteBrakeReport() const
{
    FString BrakeReport;
    if(!FSimAppOptions::Get().BrakeSmokeReport.Read(BrakeReport)) return;
    int64 First=INDEX_NONE, Count=0, PeakFrame=INDEX_NONE;
    float Peak=0.f;
    for (int64 I=0; I<Host.Playback.Recording->NumPublished(); ++I)
    {
        const auto& F=Host.Playback.Recording->Get(I);
        if (F.LockCount && First==INDEX_NONE) First=I;
        Count+=F.LockCount;
        for (int32 E=0; E<F.LockCount; ++E)
            if (F.LockSmoke[E].Level>Peak) {Peak=F.LockSmoke[E].Level; PeakFrame=I;}
    }
    FFileHelper::SaveStringToFile(FString::Printf(TEXT("bound=%d events=%lld first=%lld peak=%f peak_frame=%lld"),
        BrakeLockSmoke.IsBound(),Count,First,Peak,PeakFrame),*BrakeReport);
}

FString FRaceField::CountDust()
{
	FString DustLine;
	if (RaceDust.IsBound() && Host.Playback.Recording->NumPublished()>1)
	{
		// Census over the whole recording (read only): how much dust and smoke the race produces.
		const int64 Total=Host.Playback.Recording->NumPublished();
		RaceDust.ResetCounters();
		for (int64 F=0; F<Total; F+=15) { RaceDust.Update(*Host.Playback.Recording,F,Host.Venue.Track,FVector(0,0,5000)); }
		DustLine=FString::Printf(TEXT("run_dust bound=1 dust_puffs=%d smoke_puffs=%d peak_puffs=%d first_dust_frame=%lld first_smoke_frame=%lld dust_st=%.1f,%.1f smoke_st=%.1f,%.1f dust_logged_gravel_share=%.3f\n"),
			RaceDust.DustPuffsSeen(),RaceDust.SmokePuffsSeen(),RaceDust.PuffPeak(),RaceDust.FirstDustFrame(),RaceDust.FirstSmokeFrame(),
			RaceDust.FirstDustST().X,RaceDust.FirstDustST().Y,RaceDust.FirstSmokeST().X,RaceDust.FirstSmokeST().Y,RaceDust.DustLoggedGravelShare());
	}
	return DustLine;
}

bool FRaceField::PreparePitCrew(const FString& PitJson)
{
    const ERaceClass First=Host.Run.RaceClass();
    if (!RaceLineup::IsMixed()) return BuildPitCrew(PitCrew,First,PitJson);
    PitCrew.ServeOnly(RaceLineup::SlotsOf(First,First),true);
    if (!BuildPitCrew(PitCrew,First,PitJson)) return false;
    if (!Host.Run.bPitStops) return true; // the people beside the track are the first class's
    // Every other class in the race has crews of its own, chained behind the first's, the faster first.
    FPitCrewPlayback* Last=&PitCrew;
    for (const ERaceClass Class : {ERaceClass::Formula, ERaceClass::GT3, ERaceClass::Road})
    {
        if (Class==First || !RaceLineup::Classes.Contains(Class)) continue;
        auto Other=MakeUnique<FPitCrewPlayback>();
        Other->ServeOnly(RaceLineup::SlotsOf(Class,First),false);
        if (!BuildPitCrew(*Other,Class,PitJson)) return false;
        Last->Partner=MoveTemp(Other);
        Last=Last->Partner.Get();
    }
	return true;
}

bool FRaceField::BuildPitCrew(FPitCrewPlayback& Crew, ERaceClass Class, const FString& PitJson)
{
    const bool bRoad=Class==ERaceClass::Road;
    if (bRoad && (!Host.Run.IsPitComparisonRace() || FSimAppOptions::Get().bNoPitCrew)) return true;
    const bool bReady=Crew.Build(GetWorld(),Host.Venue.Track,PitJson,Class==ERaceClass::Formula,Host.Run.IsPitComparisonRace(),bRoad,SimAssetsDir());
    if (bRoad && !bReady) { Host.Fail(TEXT("cannot prepare Road Sport pit crew"),3); return false; }
    return true;
}
