#include "RaceQaSurfaceId.h"
#include "RaceSpectator.h"

#if RACE_QA_TOOLS
#include "Materials/MaterialInstanceDynamic.h"
#include "ProceduralMeshComponent.h"
#include "UObject/UObjectIterator.h"

namespace
{
	struct FLayer { const TCHAR* Name; FLinearColor Color; };
	// Linear 0 / .2 / 1 only: far apart after the display curve. A plain material: take the picture with "viewmode unlit".
	constexpr FLayer Layers[] = {
		{TEXT("road"), {1.f, 0.f, 0.f}}, {TEXT("kerb"), {1.f, 1.f, 0.f}}, {TEXT("line"), {1.f, .2f, 1.f}},
		{TEXT("verge"), {0.f, 1.f, 0.f}}, {TEXT("pitverge"), {.2f, 1.f, 0.f}}, {TEXT("gravel"), {0.f, 0.f, 1.f}},
		{TEXT("runoff"), {1.f, 0.f, 1.f}}, {TEXT("pit"), {1.f, .2f, 0.f}}, {TEXT("service"), {.2f, 0.f, 1.f}},
		{TEXT("terrain"), {0.f, 1.f, 1.f}}, {TEXT("bank"), {0.f, .2f, 1.f}}, {TEXT("drain"), {1.f, 0.f, .2f}},
		{TEXT("gravelmark"), {0.f, 1.f, .2f}}, {TEXT("patina"), {1.f, 1.f, .2f}}};
	enum ELayer { Road, Kerb, Line, Verge, PitVerge, Gravel, Runoff, Pit, Service, Terrain, Bank, Drain, GravelMark, Patina };

	/** The layer of one section, from the parameters its maker gave the material. INDEX_NONE: not ground. */
	int32 LayerOf(const UProceduralMeshComponent& Mesh, int32 Section, bool& bVergeSeen)
	{
		const FString Name = Mesh.GetName();
		if (Name == TEXT("RoadEdgeArt")) { return Section <= 2 ? Drain : Section == 7 ? Patina : Section >= 5 ? GravelMark : Kerb; }
		UMaterialInstanceDynamic* Look = Cast<UMaterialInstanceDynamic>(Mesh.GetMaterial(Section));
		if (!Look) { return INDEX_NONE; }
		if (Look->GetBaseMaterial()->GetName().StartsWith(TEXT("M_AoyamaGround"))) { return Name == TEXT("Scenery") ? Terrain : Bank; }
		float Kind = -1.f;
		if (!Look->GetScalarParameterValue(FMaterialParameterInfo(TEXT("SurfaceKind")), Kind)) { return INDEX_NONE; }
		FLinearColor Tint = FLinearColor::Black;
		Look->GetVectorParameterValue(FMaterialParameterInfo(TEXT("BaseColor")), Tint);
		switch (FMath::RoundToInt(Kind))
		{
		case 7: return Road;
		case 1: return Kerb;
		case 2: return Line;
		case 3: { const bool bFirst = !bVergeSeen; bVergeSeen = true; return bFirst ? Verge : PitVerge; }
		case 4: return Gravel;
		case 8: return Service;
		// The paved run-off is the lighter of the two plain pavings, wet or dry (TrackMesh.cpp, Bands).
		case 0: return Name == TEXT("TrackMesh") ? (Tint.B > Tint.R * 1.075f ? Runoff : Pit) : Service;
		default: return INDEX_NONE;
		}
	}
}

void RaceQaSurfaceId::Paint(UWorld* World)
{
	static TWeakObjectPtr<UWorld> Done;
	if (!World || Done.Get() == World) { return; }
	Done = World;
	UMaterialInterface* Flat = LoadObject<UMaterialInterface>(nullptr, TEXT("/Game/Spike/Materials/M_VehicleMaster.M_VehicleMaster"));
	if (!Flat) { UE_LOG(LogRaceSpectator, Error, TEXT("SIMAPP surface_id: no flat material")); return; }
	bool bVergeSeen = false;
	for (TObjectIterator<UProceduralMeshComponent> It; It; ++It)
	{
		if (It->GetWorld() != World || !It->IsRegistered()) { continue; }
		for (int32 Section = 0; Section < It->GetNumSections(); ++Section)
		{
			const int32 Id = LayerOf(**It, Section, bVergeSeen);
			if (Id == INDEX_NONE) { continue; }
			UMaterialInstanceDynamic* Paint = UMaterialInstanceDynamic::Create(Flat, *It);
			Paint->SetVectorParameterValue(TEXT("BaseColor"), Layers[Id].Color);
			It->SetMaterial(Section, Paint);
			UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP surface_id %s section=%d layer=%s"), *It->GetName(), Section, Layers[Id].Name);
		}
	}
}
#else
void RaceQaSurfaceId::Paint(UWorld*) {}
#endif
