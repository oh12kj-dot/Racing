#pragma once
#include "CoreMinimal.h"
#include "RacePart.h"

/** One car on show: orbit and seat views, paint, studio light, the way into a test drive. */
class FRaceGarageRoom : public FRacePart
{
public:
	explicit FRaceGarageRoom(ARaceSpectatorGameMode& InHost) : FRacePart(InHost) {}

	FString TakeGarageReload();
	void RemoveGarageOverlay();
	void EndStudio();
	void GarageBegin(TFunction<void()> Back, TFunction<void()> Settings);
	double GarageRestSeconds(int64 Published) const;
	void GarageStep(int32 Delta);
	void GarageSelect(int32 Index);
	void GarageChooseClass(uint32 Class);
	FText GarageEntryTitle(int32 Index) const;
	void GarageCyclePaint();
	/** The garage listens to its keys: not while the settings are open. */
	bool TakesKeys() const;
	void GarageSubject();
	void GarageResetView();
	void GarageToggleAuto();
	void GarageLook(FVector2D Delta);
	void GarageZoom(float Notches);
	FText GarageTitle() const;
	FText GarageDetail() const;
	void GarageAim(float DeltaSeconds);
	void BuildGarageSlots();
	void GarageReload(bool bDrive);
	void GarageCycleView();
	void GarageSetStudio(bool bOn);
	void HideCircuit(UWorld* World);
	void GaragePlaceStudio();

	TArray<int32> GarageSlots;       // one slot per entry (road: first slot of each model)
	int32 GarageIndex = 0;
	double GarageYaw = 35., GaragePitch = 12., GarageDist = 820.;
	double GarageQaFocus = 62., GarageQaFocal = 35.;
	bool bGarageQaFocus = false, bGarageQaFocal = false;
	bool bGarageQaPitch = false, bGarageQaDistance = false;
	double GarageIdleUntil = 0.;     // wall time until which auto-rotate stays off after a drag
	bool bGarageAuto = true;
	TMap<int32, int32> GaragePaintChoices;
	TMap<TWeakObjectPtr<UMaterialInstanceDynamic>, FLinearColor> GarageOriginalPaint;
	FVector ChaseFlat = FVector::ForwardVector;
	bool bChaseInit = false;
	FString GarageReloadOptions;
	// I: orbit -> driver's seat -> passenger's seat (Road Sport only) -> orbit.
	int32 GarageView = 0;
	double GarageSeatYaw = 0., GarageSeatPitch = 0.;
	// L: lit studio room built around the shown car (sun, sky and fog switched off meanwhile).
	bool bGarageStudio = false;
	TWeakObjectPtr<AActor> StudioRoom;
	TArray<TWeakObjectPtr<USceneComponent>> StudioMuted;
	TArray<TWeakObjectPtr<AActor>> StudioHiddenScenery;
};
