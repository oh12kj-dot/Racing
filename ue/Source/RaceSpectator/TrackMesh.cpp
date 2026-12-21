#include "TrackMesh.h"
#include "VenueRubber.h"

#include "RaceSpectator.h"

#include "Components/StaticMeshComponent.h"
#include "Dom/JsonObject.h"
#include "DrawDebugHelpers.h"
#include "Misc/CommandLine.h"
#include "Misc/Parse.h"
#include "Engine/StaticMesh.h"
#include "Engine/StaticMeshActor.h"
#include "Engine/World.h"
#include "EngineUtils.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Materials/MaterialInterface.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "ProceduralMeshComponent.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"

namespace
{
	// Cross-section, metres from the road edge outward.
	constexpr double KerbWidthM = 1.2;
	constexpr double VergeWidthM = 14.0;
	constexpr double VergeDropM = 0.03;   // keep the verge just under the road plane
	constexpr double BarrierHeightM = 1.1;
	// On the inside of a tight corner an offset larger than the radius folds the strip; keep
	// every offset on the inner side under this share of the local radius.
	constexpr double InnerRadiusShare = 0.85;
	// Phase 10 trackside detail (user request 2026-12-09), all generated from the track frames:
	// kerbs only at corners (|curvature| above this, extended along the lap) in red/white stripes,
	// a painted white line at both road edges, and advertising hoardings on the barriers.
	constexpr double KerbCurvature = 1.0 / 300.0;
	constexpr double KerbExtendM = 25.0;
	constexpr double KerbStripeM = 1.5;
	constexpr double EdgeLineM = 0.15;
	constexpr double LineLiftM = 0.006;
	constexpr double BoardLengthM = 10.0;
	constexpr double BoardGapM = 2.0;
	constexpr double BoardBottomM = 1.0; // overlaps the barrier top (1.1 m): mounted on it
	constexpr double BoardTopM = 2.05;
	constexpr double BoardInsetM = 0.15; // towards the track from the barrier face

	FVector UeVec(const FVector3d& Sim) { return FVector(Sim.X, Sim.Z, Sim.Y); }
	FVector UePos(const FVector3d& Sim) { return FVector(Sim.X, Sim.Z, Sim.Y) * 100.0; }
}

bool FTrackGeometry::Load(const FString& Path, FString& Error)
{
	FString Text;
	if (!FFileHelper::LoadFileToString(Text, *Path))
	{
		Error = FString::Printf(TEXT("cannot read %s"), *Path);
		return false;
	}
	TSharedPtr<FJsonObject> Root;
	const TSharedRef<TJsonReader<>> Reader = TJsonReaderFactory<>::Create(Text);
	if (!FJsonSerializer::Deserialize(Reader, Root) || !Root.IsValid())
	{
		Error = FString::Printf(TEXT("bad json %s"), *Path);
		return false;
	}
	Length = Root->GetNumberField(TEXT("length"));
	Root->TryGetNumberField(TEXT("start_finish_s"), StartFinishS);
	// Sector splits live in the track definition the simulator reads; load them
	// best-effort for display-only sector timing (absent file = no sectors shown).
	SectorSplits.Reset();
	{
		FString TrackText;
		const FString TrackPath = FPaths::GetPath(Path) / TEXT("aoyama_ring.track.json");
		TSharedPtr<FJsonObject> TrackRoot;
		if (FFileHelper::LoadFileToString(TrackText, *TrackPath)
			&& FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(TrackText), TrackRoot) && TrackRoot.IsValid())
		{
			// The definition nests its fields under "track" (the root only carries the schema).
			TSharedPtr<FJsonObject> Def = TrackRoot;
			const TSharedPtr<FJsonObject>* Nested = nullptr;
			if (TrackRoot->TryGetObjectField(TEXT("track"), Nested) && Nested && (*Nested).IsValid()) { Def = *Nested; }
			const TArray<TSharedPtr<FJsonValue>>* Splits = nullptr;
			if (Def->TryGetArrayField(TEXT("sector_splits"), Splits))
			{
				for (const TSharedPtr<FJsonValue>& V : *Splits)
				{
					const double F = V->AsNumber();
					if (F > 0.0 && F < 1.0) { SectorSplits.Add(F); }
				}
				SectorSplits.Sort();
			}
		}
	}
	const TArray<TSharedPtr<FJsonValue>>& Frames = Root->GetArrayField(TEXT("frames"));
	Stations.Reset(Frames.Num());
	for (const TSharedPtr<FJsonValue>& V : Frames)
	{
		const TArray<TSharedPtr<FJsonValue>>& A = V->AsArray();
		if (A.Num() < 13)
		{
			Error = TEXT("frame row too short");
			return false;
		}
		FTrackStation St;
		St.S = A[0]->AsNumber();
		St.Pos = FVector3d(A[1]->AsNumber(), A[2]->AsNumber(), A[3]->AsNumber());
		St.Lateral = FVector3d(A[4]->AsNumber(), A[5]->AsNumber(), A[6]->AsNumber());
		St.Normal = FVector3d(A[7]->AsNumber(), A[8]->AsNumber(), A[9]->AsNumber());
		St.WidthLeft = A[10]->AsNumber();
		St.WidthRight = A[11]->AsNumber();
		St.Curvature = A[12]->AsNumber();
		Stations.Add(St);
	}
	if (Stations.Num() < 2 || Length <= 0.0)
	{
		Error = TEXT("track frames empty");
		return false;
	}
    PitEntry = {};
    FString PitText;
    TSharedPtr<FJsonObject> Pit;
    // Shared Aoyama input: no copy of the station/blend constants in the renderer.
    if (FFileHelper::LoadFileToString(PitText,*(FPaths::GetPath(Path)/TEXT("aoyama_ring.pit.json"))) &&
        FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(PitText),Pit) && Pit.IsValid() &&
        Pit->TryGetNumberField(TEXT("entry_start_s"),PitEntry.Begin) &&
        Pit->TryGetNumberField(TEXT("limit_start_s"),PitEntry.End) &&
        Pit->TryGetNumberField(TEXT("entry_join_t"),PitEntry.JoinT) &&
        Pit->TryGetNumberField(TEXT("lane_t"),PitEntry.LaneT) &&
        Pit->TryGetNumberField(TEXT("lane_half_width"),PitEntry.HalfWidth) &&
        FMath::IsFinite(PitEntry.Begin) && FMath::IsFinite(PitEntry.End) &&
        FMath::IsFinite(PitEntry.JoinT) && FMath::IsFinite(PitEntry.LaneT) &&
        FMath::IsFinite(PitEntry.HalfWidth) && PitEntry.Valid() && PitEntry.End<=Length)
    {
        // Validated rendering-only cue; simulator continues to read its input separately.
    }
    else { PitEntry = {}; }
    VenueWalls.Reset();
    const TArray<TSharedPtr<FJsonValue>>* Walls = nullptr;
    if (Root->TryGetArrayField(TEXT("venue_barriers"), Walls))
    {
        auto ReadVector = [](const TSharedPtr<FJsonObject>& Object, const TCHAR* Key, FVector3d& Out)
        {
            const TArray<TSharedPtr<FJsonValue>>* A = nullptr;
            if (!Object->TryGetArrayField(Key, A) || A->Num() != 3) { return false; }
            double X, Y, Z;
            if (!(*A)[0]->TryGetNumber(X) || !(*A)[1]->TryGetNumber(Y) ||
                !(*A)[2]->TryGetNumber(Z) || !FMath::IsFinite(X) || !FMath::IsFinite(Y) ||
                !FMath::IsFinite(Z)) { return false; }
            Out = FVector3d(X, Y, Z);
            return true;
        };
        for (const auto& WallValue : *Walls)
        {
            const TSharedPtr<FJsonObject>* Object = nullptr;
            const TArray<TSharedPtr<FJsonValue>>* Points = nullptr;
            FString Side;
            if (!WallValue->TryGetObject(Object) || !Object || !Object->IsValid() ||
                !(*Object)->TryGetStringField(TEXT("side"), Side) ||
                (Side != TEXT("left") && Side != TEXT("right")) ||
                !(*Object)->TryGetArrayField(TEXT("stations"), Points) || Points->Num() < 2)
            {
                Error = TEXT("invalid venue barrier strip");
                return false;
            }
            FVenueWall& Wall = VenueWalls.AddDefaulted_GetRef();
            Wall.bLeft = Side == TEXT("left");
            (*Object)->TryGetStringField(TEXT("id"),Wall.Id);
            (*Object)->TryGetBoolField(TEXT("keep_legacy_boards"), Wall.bKeepLegacyBoards);
            for (const auto& PointValue : *Points)
            {
                const TSharedPtr<FJsonObject>* P = nullptr;
                FVenueWallPoint Point;
                if (!PointValue->TryGetObject(P) || !P || !P->IsValid() ||
                    !(*P)->TryGetNumberField(TEXT("s"), Point.S) || !FMath::IsFinite(Point.S) ||
                    Point.S < 0.0 || Point.S > Length + 1e-7 ||
                    (!Wall.Points.IsEmpty() && Wall.Points.Last().S >= Point.S) ||
                    !ReadVector(*P, TEXT("bottom"), Point.Bottom) ||
                    !ReadVector(*P, TEXT("top"), Point.Top) ||
                    !ReadVector(*P, TEXT("inward"), Point.Inward) || Point.Top.Y <= Point.Bottom.Y)
                {
                    Error = TEXT("invalid venue barrier station");
                    return false;
                }
                Wall.Points.Add(Point);
            }
        }
    }
    VenueSurfaces.Reset();
    const TArray<TSharedPtr<FJsonValue>>* Surfaces = nullptr;
    if (Root->TryGetArrayField(TEXT("venue_surfaces"), Surfaces))
    {
        auto ReadFour = [](const TSharedPtr<FJsonObject>& Object, const TCHAR* Key, FVector3d (&V)[4])
        {
            const TArray<TSharedPtr<FJsonValue>>* A = nullptr;
            if (!Object->TryGetArrayField(Key, A) || A->Num() != 4) { return false; }
            for (int32 I = 0; I < 4; ++I)
            {
                const TArray<TSharedPtr<FJsonValue>>* Row = nullptr;
                if (!(*A)[I]->TryGetArray(Row) || Row->Num() != 3) { return false; }
                double X, Y, Z;
                if (!(*Row)[0]->TryGetNumber(X) || !(*Row)[1]->TryGetNumber(Y) || !(*Row)[2]->TryGetNumber(Z) ||
                    !FMath::IsFinite(X) || !FMath::IsFinite(Y) || !FMath::IsFinite(Z)) { return false; }
                V[I] = FVector3d(X, Y, Z);
            }
            return true;
        };
        for (const auto& Value : *Surfaces)
        {
            const TSharedPtr<FJsonObject>* Object = nullptr;
            const TArray<TSharedPtr<FJsonValue>>* Quads = nullptr;
            FString Side;
            FVenueSurfaceStrip Surface;
            if (!Value->TryGetObject(Object) || !Object || !Object->IsValid() ||
                !(*Object)->TryGetStringField(TEXT("side"), Side) ||
                (Side != TEXT("left") && Side != TEXT("right")) ||
                !(*Object)->TryGetNumberField(TEXT("start_s"), Surface.Start) ||
                !(*Object)->TryGetNumberField(TEXT("end_s"), Surface.End) ||
                !FMath::IsFinite(Surface.Start) || !FMath::IsFinite(Surface.End) ||
                Surface.Start < 0.0 || Surface.Start >= Surface.End || Surface.End > Length + 1e-7 ||
                !(*Object)->TryGetArrayField(TEXT("quads"), Quads) || Quads->IsEmpty())
            {
                Error = TEXT("invalid venue surface strip");
                return false;
            }
            Surface.bLeft = Side == TEXT("left");
            (*Object)->TryGetBoolField(TEXT("overlay"), Surface.bOverlay);
            for (const auto& QuadValue : *Quads)
            {
                const TSharedPtr<FJsonObject>* QuadObject = nullptr;
                FString Material;
                FVenueSurfaceQuad Quad;
                if (!QuadValue->TryGetObject(QuadObject) || !QuadObject || !QuadObject->IsValid() ||
                    !(*QuadObject)->TryGetStringField(TEXT("material"), Material) ||
                    !ReadFour(*QuadObject, TEXT("vertices"), Quad.P) ||
                    !ReadFour(*QuadObject, TEXT("normals"), Quad.N))
                {
                    Error = TEXT("invalid venue surface quad");
                    return false;
                }
                if (Material == TEXT("kerb_red")) { Quad.Material = 0; }
                else if (Material == TEXT("kerb_white")) { Quad.Material = 1; }
                else if (Material == TEXT("gravel")) { Quad.Material = 2; }
                else if (Material == TEXT("paved_runoff")) { Quad.Material = 3; }
                else if (Material == TEXT("pit_asphalt")) { Quad.Material = 4; }
                else if (Material == TEXT("pit_line")) { Quad.Material = 5; }
                else if (Material == TEXT("pit_verge")) { Quad.Material = 6; }
                else { Error = TEXT("unknown venue surface material"); return false; }
                Surface.Quads.Add(Quad);
            }
            VenueSurfaces.Add(MoveTemp(Surface));
        }
    }
	return true;
}

FTrackStation FTrackGeometry::At(double S) const
{
	S = FMath::Fmod(S, Length);
	if (S < 0.0) { S += Length; }
	int32 Lo = 0, Hi = Stations.Num() - 1;
	while (Lo < Hi)
	{
		const int32 Mid = (Lo + Hi + 1) / 2;
		if (Stations[Mid].S <= S) { Lo = Mid; } else { Hi = Mid - 1; }
	}
	const FTrackStation& A = Stations[Lo];
	const FTrackStation& B = Lo + 1 < Stations.Num() ? Stations[Lo + 1] : Stations[0];
	const double SpanEnd = Lo + 1 < Stations.Num() ? B.S : Length;
	const double F = SpanEnd > A.S ? (S - A.S) / (SpanEnd - A.S) : 0.0;
	FTrackStation R;
	R.S = S;
	R.Pos = FMath::Lerp(A.Pos, B.Pos, F);
	R.Lateral = FMath::Lerp(A.Lateral, B.Lateral, F).GetSafeNormal();
	R.Normal = FMath::Lerp(A.Normal, B.Normal, F).GetSafeNormal();
	R.WidthLeft = FMath::Lerp(A.WidthLeft, B.WidthLeft, F);
	R.WidthRight = FMath::Lerp(A.WidthRight, B.WidthRight, F);
	R.Curvature = FMath::Lerp(A.Curvature, B.Curvature, F);
	return R;
}

FVector FTrackGeometry::ToUe(double S, double T, double Up) const
{
	const FTrackStation St = At(S);
	return UePos(St.Pos + St.Lateral * T + St.Normal * Up);
}

double FTrackGeometry::Delta(double A, double B) const
{
	double D = FMath::Fmod(B - A, Length);
	if (D <= -0.5 * Length) { D += Length; }
	if (D > 0.5 * Length) { D -= Length; }
	return D;
}

namespace
{
	struct FStrip
	{
		TArray<FVector> Verts;
		TArray<int32> Tris;
		TArray<FVector> Normals;

		// Adds a quad strip between two polylines with the same number of points (one per
		// station). Both windings, so the strip is visible from either side whatever the
		// engine's front-face convention (the y/z swap of the sim->UE map mirrors handedness).
		void AddStrip(const TArray<FVector>& A, const TArray<FVector>& B, const TArray<FVector>& N, const TBitArray<>* Skip = nullptr)
		{
			const int32 Base = Verts.Num();
			const int32 Count = A.Num();
			for (int32 I = 0; I < Count; ++I)
			{
				Verts.Add(A[I]); Normals.Add(N[I]);
				Verts.Add(B[I]); Normals.Add(N[I]);
			}
			for (int32 I = 0; I < Count; ++I)
			{
				if (Skip && (*Skip)[I]) { continue; }
				const int32 J = (I + 1) % Count; // closed lap
				const int32 A0 = Base + 2 * I, B0 = A0 + 1, A1 = Base + 2 * J, B1 = A1 + 1;
				Tris.Append({A0, B0, A1, A1, B0, B1});
				Tris.Append({A0, A1, B0, A1, B1, B0});
			}
		}

		// One quad between stations (A0, B0) and (A1, B1), both windings.
		void AddQuad(const FVector& A0v, const FVector& B0v, const FVector& A1v, const FVector& B1v, const FVector& N0, const FVector& N1)
		{
			const int32 A0 = Verts.Num(), B0 = A0 + 1, A1 = A0 + 2, B1 = A0 + 3;
			Verts.Append({A0v, B0v, A1v, B1v});
			Normals.Append({N0, N0, N1, N1});
			Tris.Append({A0, B0, A1, A1, B0, B1});
			Tris.Append({A0, A1, B0, A1, B1, B0});
		}
	};

#include "VenueBarrierDress.inl"
#include "VenueRoadEdge.inl"
#include "VenuePaving.inl"

	UMaterialInstanceDynamic* MakeMaterial(UObject* Outer, UMaterialInterface* Parent, const FLinearColor& Color, float Roughness)
	{
		UMaterialInstanceDynamic* M = UMaterialInstanceDynamic::Create(Parent, Outer);
		M->SetVectorParameterValue(TEXT("BaseColor"), Color);
		M->SetScalarParameterValue(TEXT("Roughness"), Roughness);
		M->SetScalarParameterValue(TEXT("Metallic"), 0.f);
		return M;
	}
}

AActor* SpawnTrackMesh(UWorld* World, const FTrackGeometry& Track, FString& Error, bool bWet)
{
	UMaterialInterface* Master = LoadObject<UMaterialInterface>(nullptr, TEXT("/Game/Spike/Materials/M_VehicleMaster.M_VehicleMaster"));
	if (!Master)
	{
		Error = TEXT("cannot load /Game/Spike/Materials/M_VehicleMaster");
		return nullptr;
	}

    UMaterialInterface* TrackFinish = FParse::Param(FCommandLine::Get(),TEXT("SimAppNoAoyamaSurface"))
        ? nullptr : LoadObject<UMaterialInterface>(nullptr,TEXT("/Game/Spike/Materials/Aoyama/M_AoyamaSurface.M_AoyamaSurface"));
    UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP aoyama_surface textured=%d preserve_contact_mesh=1"),
        TrackFinish ? 1 : 0);

	// Hide the Phase 0.5 slice: its road and rails are engine Plane / Cube static mesh actors.
	int32 Hidden = 0;
	for (TActorIterator<AStaticMeshActor> It(World); It; ++It)
	{
		const UStaticMesh* Mesh = It->GetStaticMeshComponent() ? It->GetStaticMeshComponent()->GetStaticMesh() : nullptr;
		const FString Path = Mesh ? Mesh->GetPathName() : FString();
		if (Path.StartsWith(TEXT("/Engine/BasicShapes/Plane")) || Path.StartsWith(TEXT("/Engine/BasicShapes/Cube")))
		{
			It->SetActorHiddenInGame(true);
			It->SetActorEnableCollision(false);
			++Hidden;
		}
	}

	const int32 N = Track.Stations.Num();
	// Offsets along the lateral (+left) for each edge of each band.
	auto InnerClamp = [](const FTrackStation& St, double Offset, bool bLeft)
	{
		// The inside of a left-hand corner (curvature > 0) is the left side.
		const bool bInside = (St.Curvature > 0.0) == bLeft;
		if (bInside && FMath::Abs(St.Curvature) > 1e-6)
		{
			return FMath::Min(Offset, InnerRadiusShare / FMath::Abs(St.Curvature));
		}
		return Offset;
	};

	TArray<FVector> RoadL, RoadR, KerbLo, KerbRo, VergeLo, VergeRo, BarLtop, BarRtop, Up;
	for (TArray<FVector>* A : {&RoadL, &RoadR, &KerbLo, &KerbRo, &VergeLo, &VergeRo, &BarLtop, &BarRtop, &Up})
	{
		A->SetNum(N);
	}
	for (int32 I = 0; I < N; ++I)
	{
		const FTrackStation& St = Track.Stations[I];
		const double Wl = St.WidthLeft, Wr = St.WidthRight;
		const double Kl = InnerClamp(St, Wl + KerbWidthM, true), Kr = InnerClamp(St, Wr + KerbWidthM, false);
		const double Vl = InnerClamp(St, Wl + KerbWidthM + VergeWidthM, true), Vr = InnerClamp(St, Wr + KerbWidthM + VergeWidthM, false);
		auto P = [&St](double T, double H) { return UePos(St.Pos + St.Lateral * T + St.Normal * H); };
		RoadL[I] = P(Wl, 0.0);
		RoadR[I] = P(-Wr, 0.0);
		KerbLo[I] = P(Kl, 0.0);
		KerbRo[I] = P(-Kr, 0.0);
		VergeLo[I] = P(Vl, -VergeDropM);
		VergeRo[I] = P(-Vr, -VergeDropM);

		BarLtop[I] = P(Vl, BarrierHeightM);
		BarRtop[I] = P(-Vr, BarrierHeightM);
		Up[I] = UeVec(St.Normal);
	}

	// Corner kerbs: stations within KerbExtendM of a corner station.
	TArray<bool> KerbAt;
	KerbAt.Init(false, N);
	{
		const double Step = N > 1 ? Track.Length / N : 1.0;
		const int32 Reach = FMath::CeilToInt(KerbExtendM / Step);
		for (int32 I = 0; I < N; ++I)
		{
			if (FMath::Abs(Track.Stations[I].Curvature) > KerbCurvature)
			{
				for (int32 J = -Reach; J <= Reach; ++J) { KerbAt[(I + J + N) % N] = true; }
			}
		}
	}
	TArray<FVector> LineLi(RoadL), LineRi(RoadR), LineLo(RoadL), LineRo(RoadR);
	for (int32 I = 0; I < N; ++I)
	{
		const FTrackStation& St = Track.Stations[I];
		auto P = [&St](double T, double H) { return UePos(St.Pos + St.Lateral * T + St.Normal * H); };
		LineLi[I] = P(St.WidthLeft - EdgeLineM, LineLiftM);
		LineLo[I] = P(St.WidthLeft, LineLiftM);
		LineRi[I] = P(-(St.WidthRight - EdgeLineM), LineLiftM);
		LineRo[I] = P(-St.WidthRight, LineLiftM);
	}

	FStrip Road, KerbRed, KerbWhite, Verge, Barrier, Lines, VenueBarrier;
    TArray<FVector2D> ShoulderUV;
	constexpr int32 NumBoardColors = 5;
	FStrip Boards[NumBoardColors];
    const bool bVenueSurfaces = FParse::Param(FCommandLine::Get(), TEXT("SimAppVenueWalls"));
    const bool bRenew=bVenueSurfaces && TrackFinish && FMath::IsNearlyEqual(Track.Length,VenueRubber::LineLengthM,.50)
        && !FParse::Param(FCommandLine::Get(),TEXT("SimAppNoRoadEdge"));
    FStrip BinderFresh,BinderLight,PitConcrete,StoneEdge,KerbShoulder;
    TArray<FVector2D> FreshUV,LightUV;
    TBitArray<> Relay(false,N);
    if(bRenew)
        for(int32 I=0;I<N;++I) Relay[I]=PavingLotAt(Track.Stations[I].S)!=nullptr;
    Road.AddStrip(RoadL, RoadR, Up, &Relay);
    // Pass signed metres from the measured rubber centre and bend activity on the
    // existing asphalt.  No raised duplicate surface, two wheel ribbons or extra draw.
    const bool bAoyamaRubber = TrackFinish && FMath::IsNearlyEqual(Track.Length,VenueRubber::LineLengthM,.50)
        && !FParse::Param(FCommandLine::Get(),TEXT("SimAppNoRubberLine"));
    TArray<FVector2D> RubberUV;
    if (bAoyamaRubber)
    {
        RubberUV.Reserve(2*N);
        for (const FTrackStation& St : Track.Stations)
        {
            const double S = St.S/Track.Length*VenueRubber::LineLengthM;
            const double Centre = .5*(VenueRubber::WheelOffset(S,true)+VenueRubber::WheelOffset(S,false));
            const double Load = VenueRubber::Deposit(Track,St.S);
            RubberUV.Emplace(St.WidthLeft-Centre, Load);
            RubberUV.Emplace(-St.WidthRight-Centre, Load);
        }
        ensure(RubberUV.Num()==Road.Verts.Num());
    }

    if(bRenew)
    {
        for(int32 I=0;I<N;++I)
        {
            if(!Relay[I]) continue;
            const FPavingLot& Lot=*PavingLotAt(Track.Stations[I].S);
            const auto V=[&](int32 K){ return FSurveySlice::FPoint{Road.Verts[K],Road.Normals[K],
                bAoyamaRubber ? RubberUV[K] : FVector2D::ZeroVector}; };
            const int32 Next=(I+1)%N;
            const FSurveySlice Slice{V(2*I),V(2*I+1),V(2*Next),V(2*Next+1)};
            if(Lot.From>0.) Slice.Emit(Road,0.,Lot.From,bAoyamaRubber ? &RubberUV : nullptr);
            Slice.Emit(Lot.Fresh ? BinderFresh : BinderLight,Lot.From,Lot.To,Lot.Fresh ? &FreshUV : &LightUV);
            if(Lot.To<1.) Slice.Emit(Road,Lot.To,1.,bAoyamaRubber ? &RubberUV : nullptr);
        }
    }
    const bool bMarkPit = bVenueSurfaces && Track.PitEntry.Valid() &&
        !FParse::Param(FCommandLine::Get(),TEXT("SimAppNoPitMarkings")) && Track.VenueSurfaces.ContainsByPredicate(
        [](const FVenueSurfaceStrip& Strip) { return Strip.bOverlay && Strip.bLeft; });
    TBitArray<> SkipPitEdge(false,N);
    if (bMarkPit)
    {
        const auto& Pit = Track.PitEntry;
        for (int32 I=0; I+1<N; ++I)
        {
            const auto& A=Track.Stations[I];
            const auto& B=Track.Stations[I+1];
            const double Mid=(A.S+B.S)*0.5;
            if (Mid<Pit.Begin || Mid>=Pit.End) { continue; }
            const double Edge=(A.WidthLeft+B.WidthLeft)*0.5;
            if (FMath::Abs(Pit.Centre(Mid)-Edge) < Pit.HalfWidth && FMath::Fmod(Mid-Pit.Begin,8.)>=3.)
                SkipPitEdge[I]=true;  // dashed separation only where the two paved corridors actually meet
        }
    }
    Lines.AddStrip(LineLi, LineLo, Up, &SkipPitEdge);
    Lines.AddStrip(LineRo, LineRi, Up);
    TBitArray<> SurfaceLeft(false, N), SurfaceRight(false, N);
    if (bVenueSurfaces)
    {
        for (const FVenueSurfaceStrip& Strip : Track.VenueSurfaces)
        {
            if (Strip.bOverlay) { continue; }
            for (int32 I = 0; I < N; ++I)
            {
                const int32 J = (I + 1) % N;
                const double S = 0.5 * (Track.Stations[I].S + (J == 0 ? Track.Length : Track.Stations[J].S));
                if (Strip.Start <= S && S < Strip.End)
                {
                    if (Strip.bLeft) { SurfaceLeft[I] = true; }
                    else { SurfaceRight[I] = true; }
                }
            }
        }
    }
	for (int32 I = 0; I < N; ++I)
	{
		const int32 J = (I + 1) % N;
		if (KerbAt[I])
		{
			const int32 Stripe = FMath::FloorToInt(Track.Stations[I].S / KerbStripeM);
			FStrip& K = (Stripe % 2 == 0) ? KerbRed : KerbWhite;
            // The legacy decorative kerbs are flush and non-physical.
            // Give the outer edge a worn green sealed return, with the red
            // blocks finishing against a plain service strip by the pit wall.
            auto Shoulder=[&](const TArray<FVector>& Outer,const TArray<FVector>& Inner,bool bService)
            {
                if(!bRenew || bService)
                {
                    FStrip& Finish=bService ? KerbShoulder : K;
                    Finish.AddQuad(Outer[I],Inner[I],Outer[J],Inner[J],Up[I],Up[J]); return;
                }
                const FVector A=FMath::Lerp(Outer[I],Inner[I],.24), B=FMath::Lerp(Outer[J],Inner[J],.24);
                KerbShoulder.AddQuad(Outer[I],A,Outer[J],B,Up[I],Up[J]);
                K.AddQuad(A,Inner[I],B,Inner[J],Up[I],Up[J]);
            };
            if(!SurfaceLeft[I]) Shoulder(KerbLo,RoadL,bRenew && (Track.Stations[I].S>=3760. || Track.Stations[I].S<170.));
            if(!SurfaceRight[I]) Shoulder(KerbRo,RoadR,false);
		}
		else
		{
            // Metres from pavement, never a second overlay or decal. The
            // matching continuation below grazes the outside of the kerb.
            if (!SurfaceLeft[I])
            {
                Verge.AddQuad(KerbLo[I], RoadL[I], KerbLo[J], RoadL[J], Up[I], Up[J]);
                ShoulderUV.Append({{KerbWidthM,0.},{0.,0.},{KerbWidthM,0.},{0.,0.}});
            }
            if (!SurfaceRight[I])
            {
                Verge.AddQuad(RoadR[I], KerbRo[I], RoadR[J], KerbRo[J], Up[I], Up[J]);
                ShoulderUV.Append({{0.,0.},{KerbWidthM,0.},{0.,0.},{KerbWidthM,0.}});
            }
        }
    }
    // A single material per verge instead of a repeated hard-edged checker
    // of six bands and 36 m tone alternations. Share the exact outer
    // kerb rail; drop only at the far edge to avoid a 3 cm open seam.
    for (int32 Side=0; Side<2; ++Side)
    {
        if (Side==0) Verge.AddStrip(VergeLo,KerbLo,Up,&SurfaceLeft);
        else Verge.AddStrip(VergeRo,KerbRo,Up,&SurfaceRight);
        for (int32 I=0; I<N; ++I)
        {
            const double D=KerbAt[I] ? 0. : KerbWidthM;
            ShoulderUV.Emplace(VergeWidthM+D,0.);
            ShoulderUV.Emplace(D,0.);
        }
    }
    ensure(ShoulderUV.Num()==Verge.Verts.Num());
    FStrip Gravel, PavedRunoff, PitAsphalt, PitLines, PitVerge;
    FStrip* const VenueBands[] = {&KerbRed, &KerbWhite, &Gravel, &PavedRunoff, &PitAsphalt, &PitLines, &PitVerge};
    int32 VenueSurfaceQuads = 0;
    FRoadEdgeArt EdgeArt;
    const bool bEdgeArt=bVenueSurfaces && !FParse::Param(FCommandLine::Get(),TEXT("SimAppNoRoadEdge"));

    if (bVenueSurfaces)
    {
        for (const FVenueSurfaceStrip& Surface : Track.VenueSurfaces)
        {
            if (bEdgeArt) { EdgeArt.AddRunoff(Surface, TrackFinish == nullptr); }
            for (const FVenueSurfaceQuad& Quad : Surface.Quads)
            {
                FStrip& Band = *VenueBands[Quad.Material];
                if(bRenew && SplitServiceOrStone(Quad,Band,PitConcrete,StoneEdge))
                {
                    ++VenueSurfaceQuads; continue;
                }
                const int32 Base = Band.Verts.Num();
                Band.AddQuad(UePos(Quad.P[0]), UePos(Quad.P[1]), UePos(Quad.P[2]), UePos(Quad.P[3]),
                             UeVec(Quad.N[0]), UeVec(Quad.N[2]));
                Band.Normals[Base + 1] = UeVec(Quad.N[1]);
                Band.Normals[Base + 3] = UeVec(Quad.N[3]);
                ++VenueSurfaceQuads;
            }
        }
    }
    AuditPaving(RoadL,RoadR,Road,BinderFresh,BinderLight,PitConcrete,StoneEdge,RubberUV,FreshUV,LightUV);
    // Service walk behind the slim barrier, not a second surface across
    // the active pit lane. The desk supports now seat on concrete.
    if (bRenew && bMarkPit)
    {
        for(int32 I=0;I<N;++I)
        {
            const auto& A=Track.Stations[I];
            if(A.S<3780. && A.S>=120.) continue;
            const int32 J=(I+1)%N;
            const auto& B=Track.Stations[J];
            auto Point=[](const FTrackStation& St,double T)
            {
                return UePos(St.Pos+St.Lateral*T+St.Normal*.004);
            };
            PitConcrete.AddQuad(Point(A,A.WidthLeft+2.34),Point(A,11.50),
                                Point(B,B.WidthLeft+2.34),Point(B,11.50),Up[I],Up[J]);
            PitLines.AddQuad(Point(A,11.51)+Up[I]*.8,Point(A,11.62)+Up[I]*.8,
                             Point(B,11.51)+Up[J]*.8,Point(B,11.62)+Up[J]*.8,Up[I],Up[J]);
        }
    }
    if (bMarkPit)
    {
        // Flat direction arrows along the actual lane centre. No physical prop
        // or collision body is added to the entrance throat.
        const auto& Pit=Track.PitEntry;
        for (double U : {0.42,0.71,0.94})
        {
            const double S=FMath::Lerp(Pit.Begin,Pit.End,U);
            constexpr double H=.021, Shaft=.13, Head=.52;
            const auto P=[&](double Along,double Offset)
            {
                return Track.ToUe(S+Along,Pit.Centre(S+Along)+Offset,H);
            };
            const auto Normal=[&](double Along) { return UeVec(Track.At(S+Along).Normal); };
            PitLines.AddQuad(P(-1.15,-Shaft),P(-1.15,Shaft),P(.08,-Shaft),P(.08,Shaft),Normal(-1.15),Normal(.08));
            const int32 Base=PitLines.Verts.Num();
            PitLines.Verts.Append({P(.08,-Head),P(.08,Head),P(1.02,0.)});
            PitLines.Normals.Append({Normal(.08),Normal(.08),Normal(1.02)});
            PitLines.Tris.Append({Base,Base+1,Base+2,Base,Base+2,Base+1});
        }
        // Low stencil on the left branch, readable from the approach. All
        // vertices use the road frame rather than adding a physical sign.
        constexpr uint8 Stencil[][5]={{7,5,7,4,4},{7,2,2,2,7},{7,2,2,2,2},
                                      {7,2,2,2,7},{5,7,7,7,5}};
        const double S=FMath::Lerp(Pit.Begin,Pit.End,.53);
        for (int32 Letter=0;Letter<5;++Letter)
        {
            const double Centre=-(Letter<3 ? Letter-2.4 : Letter-1.9)*.65;
            for (int32 Row=0;Row<5;++Row)
            {
                const double A=S+2.2-Row*.82,B=A-.82;
                for (int32 Col=0;Col<3;++Col)
                {
                    if (!(Stencil[Letter][Row] & (1u<<(2-Col)))) { continue; }
                    const double L=Centre+(1.5-Col)*.16,R=L-.16;
                    PitLines.AddQuad(Track.ToUe(B,Pit.Centre(B)+L,.021),Track.ToUe(B,Pit.Centre(B)+R,.021),
                        Track.ToUe(A,Pit.Centre(A)+L,.021),Track.ToUe(A,Pit.Centre(A)+R,.021),
                        UeVec(Track.At(B).Normal),UeVec(Track.At(A).Normal));
                }
            }
        }
    }
    auto FindVenueWall = [&Track](bool bLeft, double S) -> const FVenueWall*
    {
        for (const FVenueWall& Wall : Track.VenueWalls)
        {
            if (Wall.bLeft == bLeft && Wall.Points[0].S <= S && S < Wall.Points.Last().S)
            {
                return &Wall;
            }
        }
        return nullptr;
    };
    TBitArray<> SkipLeft(false, N), SkipRight(false, N);
    for (int32 I = 0; I < N && !Track.VenueWalls.IsEmpty(); ++I)
    {
        const int32 J = (I + 1) % N;
        const double S = (Track.Stations[I].S + (J == 0 ? Track.Length : Track.Stations[J].S)) * 0.5;
        SkipLeft[I] = FindVenueWall(true, S) != nullptr;
        SkipRight[I] = FindVenueWall(false, S) != nullptr;
    }
    Barrier.AddStrip(VergeLo, BarLtop, Up, &SkipLeft);
    Barrier.AddStrip(VergeRo, BarRtop, Up, &SkipRight);
    const bool bDebugWalls = FParse::Param(FCommandLine::Get(), TEXT("SimAppDebugVenue"));
    const bool bDressWalls=bVenueSurfaces && !bDebugWalls &&
        !FParse::Param(FCommandLine::Get(),TEXT("SimAppNoWallArt"));
    FStrip BarrierParts[BarrierPartCount];
    FBarrierDressStats DressStats;
    int32 LegacyWallSegments=0;
    const bool bNoFastRail=FParse::Param(FCommandLine::Get(),TEXT("SimAppNoFastRail"));
    for (const FVenueWall& Wall : Track.VenueWalls)
    {
        const EBarrierFinish Finish=BarrierFinish(Wall,bDressWalls);
        if (Finish!=EBarrierFinish::Legacy && !(Finish==EBarrierFinish::FastRail && bNoFastRail))
        {
            DressBarrier(Wall,Finish,BarrierParts,DressStats);
            continue;
        }
        for (int32 I = 1; I < Wall.Points.Num(); ++I)
        {
            const FVenueWallPoint& A = Wall.Points[I - 1];
            const FVenueWallPoint& B = Wall.Points[I];
            const FVector A0 = UePos(A.Bottom), A1 = UePos(A.Top);
            const FVector B0 = UePos(B.Bottom), B1 = UePos(B.Top);
            VenueBarrier.AddQuad(A0, A1, B0, B1, UeVec(A.Inward), UeVec(B.Inward));
            ++LegacyWallSegments;
            if (bDebugWalls)
            {
                DrawDebugLine(World, A0, B0, FColor::Cyan, true, -1.0f, 0, 3.0f);
                DrawDebugLine(World, A1, B1, FColor::Cyan, true, -1.0f, 0, 3.0f);
                DrawDebugLine(World, A0, A1, FColor::Cyan, true, -1.0f, 0, 2.0f);
                if (I == Wall.Points.Num() - 1)
                {
                    DrawDebugLine(World, B0, B1, FColor::Cyan, true, -1.0f, 0, 2.0f);
                }
            }
        }
    }

	// Hoardings: BoardLengthM panels with BoardGapM gaps on both barriers, colours cycling.
	{
		const double Pitch = BoardLengthM + BoardGapM;
		for (int32 I = 0; I + 1 < N; ++I)
		{
			const int32 J = I + 1;
			const double S0 = Track.Stations[I].S;
			if (FMath::Fmod(S0, Pitch) >= BoardLengthM)
			{
				continue;
			}
			const int32 Panel = FMath::FloorToInt(S0 / Pitch);
			for (int32 Side = 0; Side < 2; ++Side)
			{
				const bool bLeft = Side == 0;
                const FVenueWall* Wall = FindVenueWall(bLeft, (S0 + Track.Stations[J].S) * 0.5);
                if (Wall && (!Wall->bKeepLegacyBoards || bDressWalls)) { continue; }
                // The packaged course is covered by baked walls. If future
                // data leaves a procedural gap, do not add a free-standing board.
                if (bDressWalls) { continue; }
				FStrip& B = Boards[(Panel * 2 + Side) % NumBoardColors];
				auto Q = [&](int32 K, double H)
				{
					const FTrackStation& St = Track.Stations[K];
                    if (Wall)
                    {
                        const TArray<FVenueWallPoint>& Points = Wall->Points;
                        int32 Lo = 0, Hi = Points.Num() - 1;
                        while (Hi - Lo > 1)
                        {
                            const int32 Mid = (Lo + Hi) / 2;
                            if (Points[Mid].S <= St.S) { Lo = Mid; } else { Hi = Mid; }
                        }
                        const double Alpha = FMath::Clamp((St.S - Points[Lo].S) / (Points[Hi].S - Points[Lo].S), 0.0, 1.0);
                        const FVector3d Top = FMath::Lerp(Points[Lo].Top, Points[Hi].Top, Alpha);
                        const FVector3d Inward = FMath::Lerp(Points[Lo].Inward, Points[Hi].Inward, Alpha);
                        return UePos(Top + Inward * BoardInsetM + FVector3d(0.0, H - BarrierHeightM, 0.0));
                    }
					const double Off = bLeft
						? InnerClamp(St, St.WidthLeft + KerbWidthM + VergeWidthM, true) - BoardInsetM
						: -(InnerClamp(St, St.WidthRight + KerbWidthM + VergeWidthM, false) - BoardInsetM);
					return UePos(St.Pos + St.Lateral * Off + St.Normal * H);
				};
				B.AddQuad(Q(I, BoardBottomM), Q(I, BoardTopM), Q(J, BoardBottomM), Q(J, BoardTopM), Up[I], Up[J]);
			}
		}
	}

	FActorSpawnParameters Params;
	Params.Name = TEXT("AppTrack");
	AActor* Actor = World->SpawnActor<AActor>(AActor::StaticClass(), FTransform::Identity, Params);
	UProceduralMeshComponent* Mesh = NewObject<UProceduralMeshComponent>(Actor, TEXT("TrackMesh"));
	Mesh->bUseAsyncCooking = true;
	Actor->SetRootComponent(Mesh);
	Mesh->RegisterComponent();
	const TArray<FVector2D> NoUv;
	const TArray<FLinearColor> NoColor;
	const TArray<FProcMeshTangent> NoTangent;
	int32 Section = 0;
	struct FBand { FStrip* Strip; FLinearColor Color; float Rough; int32 Finish = -1; };
	TArray<FBand> Bands = {
		FBand{&Road, (TrackFinish ? FLinearColor(0.042f, 0.046f, 0.050f) : FLinearColor(0.045f, 0.045f, 0.05f)), 0.85f, bAoyamaRubber ? 7 : 0},
        FBand{&BinderFresh, FLinearColor(.030f,.034f,.039f), .80f, bAoyamaRubber ? 7 : 0},
        FBand{&BinderLight, FLinearColor(.052f,.055f,.057f), .88f, bAoyamaRubber ? 7 : 0},
        FBand{&PitConcrete, FLinearColor(.187f,.181f,.169f), .91f, 0},
        FBand{&StoneEdge, FLinearColor(.158f,.129f,.094f), .97f, 4},
        FBand{&KerbShoulder, FLinearColor(.021f,.141f,.101f), .86f, 1},
		FBand{&KerbRed, (TrackFinish ? FLinearColor(0.275f, 0.013f, 0.017f) : FLinearColor(0.55f, 0.03f, 0.03f)), 0.78f, 1},
		FBand{&KerbWhite, (TrackFinish ? FLinearColor(0.53f, 0.53f, 0.50f) : FLinearColor(0.75f, 0.75f, 0.74f)), 0.78f, 1},
		FBand{&Lines, FLinearColor(0.70f, 0.70f, 0.68f), 0.85f, 2},
		FBand{&Verge, FLinearColor(0.055f, 0.112f, 0.038f), 0.95f, 3},
		FBand{&Barrier, FLinearColor(0.55f, 0.56f, 0.58f), 0.6f},
        FBand{&VenueBarrier, FLinearColor(0.45f, 0.44f, 0.41f), 0.86f},
        FBand{&Gravel, (TrackFinish ? FLinearColor(0.210f, 0.181f, 0.145f) : FLinearColor(0.40f, 0.31f, 0.23f)), 0.97f, 4},
        FBand{&PavedRunoff, FLinearColor(0.092f, 0.107f, 0.122f), 0.90f, 0},
        FBand{&PitAsphalt, FLinearColor(0.068f, 0.079f, 0.090f), 0.90f, 0},
        FBand{&PitLines, FLinearColor(0.70f, 0.70f, 0.68f), 0.85f, 2},
        FBand{&PitVerge, FLinearColor(0.055f, 0.112f, 0.038f), 0.95f, 3}};
    // Dust tint follows the underlying gravel cutoff without creating bright floating patches.
    const FLinearColor EdgeColors[RoadEdgeParts] = {
        {0.215f,0.206f,0.180f}, {0.085f,0.11f,0.122f}, {0.038f,0.044f,0.046f},
        {0.14f,0.117f,0.10f}, {0.40f,0.33f,0.28f},
        (TrackFinish ? FLinearColor(0.320f,0.252f,0.190f) : FLinearColor(0.43f,0.34f,0.25f)), (TrackFinish ? FLinearColor(0.274f,0.216f,0.165f) : FLinearColor(0.366f,0.287f,0.214f)), {0.105f,0.114f,0.123f},
    };
    int32 PatchTriangles=0;
    if (bEdgeArt && EdgeArt.Counts.Areas>0)
    {
        // Surface overlays must receive shadows, not cast thin shadows of
        // their own; this also avoids unnecessary shadow draw calls.
        UProceduralMeshComponent* Detail=NewObject<UProceduralMeshComponent>(Actor,TEXT("RoadEdgeArt"));
        Detail->SetupAttachment(Mesh);
        Detail->SetCollisionEnabled(ECollisionEnabled::NoCollision);
        Detail->SetCastShadow(false);
        Detail->RegisterComponent();
        for (int32 I=0; I<RoadEdgeParts; ++I)
        {
            const FStrip& P=EdgeArt.Parts[I];
            if(P.Verts.IsEmpty()) { continue; }
            Detail->CreateMeshSection_LinearColor(I,P.Verts,P.Tris,P.Normals,NoUv,NoColor,NoTangent,false);
            const int32 DetailFinish = I==GravelDust || I==GravelDarker ? 4
                : (I==KerbRubber || I==KerbScuff || I==AsphaltPatina || I==DrainConcrete ? 0 : -1);
            const bool bTextured = TrackFinish && DetailFinish>=0;
            auto* Finish = MakeMaterial(Detail,bTextured ? TrackFinish : Master,EdgeColors[I],I==DrainIron ? 0.54f : 0.94f);
            if(bTextured)
                Finish->SetScalarParameterValue(TEXT("SurfaceKind"),static_cast<float>(DetailFinish));
            Detail->SetMaterial(I,Finish);
            PatchTriangles+=P.Tris.Num()/6;
        }
    }
    FString EdgeArtFile;
    if (FParse::Value(FCommandLine::Get(),TEXT("SimAppRoadEdgeReport="),EdgeArtFile) && !EdgeArtFile.IsEmpty())
    {
        const FRoadEdgeCounts& C=EdgeArt.Counts;
        const FString Report=FString::Printf(
            TEXT("areas=%d\nchannels=%d\ngrates=%d\nkerb_marks=%d\ngravel_patches=%d\nasphalt_patches=%d\ntriangles=%d\n"),
            C.Areas,C.Channels,C.Grates,C.Marks,C.Gravel,C.Patina,PatchTriangles);
        FFileHelper::SaveStringToFile(Report,*EdgeArtFile);
    }
    const FLinearColor BarrierColors[BarrierPartCount] = {
        {0.36f,0.37f,0.37f}, {0.29f,0.30f,0.30f}, {0.16f,0.17f,0.17f},
        {0.125f,0.16f,0.17f}, {0.15f,0.19f,0.19f}, {0.032f,0.035f,0.038f},
        {0.043f,0.047f,0.05f}, {0.062f,0.075f,0.081f}, {0.018f,0.205f,0.240f},
        {0.29f,0.34f,0.36f}, {0.119f,0.155f,0.169f}, {0.68f,0.20f,0.018f},
    };
    for (int32 I=0; I<BarrierPartCount; ++I)
        Bands.Add(FBand{&BarrierParts[I],BarrierColors[I],I==RailFace || I==RailShade ? 0.40f : (I==Steel || I==Wire ? 0.58f : 0.88f)});
    FString ArtReportFile;
    if (FParse::Value(FCommandLine::Get(),TEXT("SimAppWallArtReport="),ArtReportFile) && !ArtReportFile.IsEmpty())
    {
        int32 ArtQuads=0;
        for (const FStrip& Part : BarrierParts) { ArtQuads+=Part.Verts.Num()/4; }
        const FString Report=FString::Printf(
            TEXT("main=%d\npit_outer=%d\nhairpin=%d\nposts=%d\ntyres=%d\nplaques=%d\nquads=%d\nfast_rail=%d\nrail_posts=%d\nrail_joints=%d\nrail_markers=%d\nrail_ends=%d\nperimeter=%d\ndividers=%d\nmounted_panels=%d\nlegacy_wall_segments=%d\n"),
            DressStats.Main,DressStats.Pit,DressStats.Hairpin,DressStats.Posts,DressStats.Tyres,DressStats.Signs,ArtQuads,
            DressStats.FastRail,DressStats.RailPosts,DressStats.RailJoints,DressStats.RailMarkers,DressStats.RailEnds,
            DressStats.Perimeter,DressStats.Dividers,DressStats.MountedPanels,LegacyWallSegments);
        FFileHelper::SaveStringToFile(Report,*ArtReportFile);
    }
	// Hoarding colours (linear): fictional sponsors' panels.
	const FLinearColor BoardColors[NumBoardColors] = {
		FLinearColor(0.02f, 0.06f, 0.35f), FLinearColor(0.60f, 0.03f, 0.02f), FLinearColor(0.80f, 0.62f, 0.02f),
		FLinearColor(0.02f, 0.02f, 0.02f), FLinearColor(0.01f, 0.30f, 0.12f)};
	for (int32 C = 0; C < NumBoardColors; ++C)
	{
		Bands.Add(FBand{&Boards[C], BoardColors[C], 0.5f});
	}
	int32 BoardQuads = 0;
	for (const FStrip& B : Boards) { BoardQuads += B.Verts.Num() / 4; }
	for (const FBand& B : Bands)
	{
		if (B.Strip->Verts.Num() == 0)
		{
			continue;
		}
		Mesh->CreateMeshSection_LinearColor(Section, B.Strip->Verts, B.Strip->Tris, B.Strip->Normals, B.Strip==&Road ? RubberUV : B.Strip==&BinderFresh ? FreshUV : B.Strip==&BinderLight ? LightUV : B.Strip==&Verge ? ShoulderUV : NoUv, NoColor, NoTangent, false);
        const bool bTextured = TrackFinish && B.Finish>=0;
        const bool bWetPaving = bWet && (B.Strip == &Road || B.Strip == &BinderFresh || B.Strip == &BinderLight ||
            B.Strip == &PavedRunoff || B.Strip == &PitAsphalt || B.Strip == &PitConcrete);
        const bool bWetKerb = bWet && (B.Strip == &KerbRed || B.Strip == &KerbWhite || B.Strip == &KerbShoulder);
        // Small variations in the water film are applied in the material, not by a reflective overlay.
        auto* Finish = MakeMaterial(Mesh,bTextured ? TrackFinish : Master,
            bWetPaving ? B.Color * .81f : bWetKerb ? B.Color * .91f : B.Color,
            bWetPaving ? .48f : bWetKerb ? .45f : B.Rough);
        if(bTextured)
            Finish->SetScalarParameterValue(TEXT("SurfaceKind"),static_cast<float>(B.Finish));
        Mesh->SetMaterial(Section,Finish);
		++Section;
	}
    UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP venue surfaces enabled=%d quads=%d"),
        bVenueSurfaces ? 1 : 0, VenueSurfaceQuads);
    UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP venue strips=%d faces=%d debug=%d (render only)"),
        Track.VenueWalls.Num(), VenueBarrier.Verts.Num() / 4, bDebugWalls ? 1 : 0);
	int32 KerbStations = 0;
	for (bool K : KerbAt) { KerbStations += K ? 1 : 0; }
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP track detail kerb_share=%.3f board_quads=%d"),
		N > 0 ? double(KerbStations) / N : 0.0, BoardQuads);
	UE_LOG(LogRaceSpectator, Display, TEXT("SIMAPP track stations=%d length_m=%.1f road_verts=%d hidden_slice_actors=%d"),
		N, Track.Length, Road.Verts.Num(), Hidden);
	return Actor;
}
