#include "RaceCarPanel.h"
#include "GT3Roster.h"
#include "RaceFiles.h"
#include "RaceText.h"
#include "RoadSportRoster.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"

namespace
{
	ECarTyreBand BandOf(int16 TempC, const SimTyreWindow& W)
	{
		if (TempC == SimNoTyreTemp || !FMath::IsFinite(W.t_opt_c)) { return ECarTyreBand::None; }
		// Half a window each side of the optimum: where the simulation's temperature factor is 0.97 or more.
		if (TempC < W.t_opt_c - 0.5 * W.d_t_cold_c) { return ECarTyreBand::Cold; }
		return TempC > W.t_opt_c + 0.5 * W.d_t_hot_c ? ECarTyreBand::Hot : ECarTyreBand::Good;
	}

	/** As RaceText::LapClock, with the seconds always two digits ("1:08.867"). */
	FString Clock(double Seconds)
	{
		if (!FMath::IsFinite(Seconds) || Seconds < 60.0) { return RaceText::LapClock(Seconds); }
		const int64 Ms = FMath::RoundToInt64(Seconds * 1000.0); // rounded first, so 119.9996 is not "1:60.000"
		return FString::Printf(TEXT("%lld:%06.3f"), Ms / 60000, (Ms % 60000) / 1000.0);
	}

	void FillTyres(FCarPanelData& Out, const FCarPanelInput& In)
	{
		for (int32 W = 0; W < 4; ++W)
		{
			const int16 Temp = In.Stepped->TyreTempC[In.Index][W];
			const uint8 Remain = In.Stepped->TyreRemainPct[In.Index][W];
			const FString TempText = Temp == SimNoTyreTemp ? FString(TEXT("--\u00B0")) : FString::Printf(TEXT("%d\u00B0"), Temp);
			const FString RemainText = Remain == SimNoTyreRemain ? FString(TEXT("--%")) : FString::Printf(TEXT("%u%%"), Remain);
			FCarPanelTyre& T = Out.Tyres[W];
			const int64 Key = (static_cast<int64>(Temp) << 8) | Remain;
			T.Temp.Set(Key, [&TempText]() { return TempText; });
			T.Remain.Set(Key, [&RemainText]() { return RemainText; });
			T.Both.Set(Key, [&]() { return TempText + TEXT("  ") + RemainText; });
			T.Band = BandOf(Temp, In.Window);
		}
		const SimCarStatus& S = In.Stepped->Status[In.Index];
		// stint_laps counts crossings of the line: from the grid it is already the lap in progress, after a stop it is one less.
		const uint32 TyreLap = S.stops == 0 ? FMath::Max(1u, S.stint_laps) : S.stint_laps + 1;
		const TCHAR* Name = S.compound_id == 1 ? TEXT("MEDIUM") : S.compound_id == 2 ? TEXT("RAIN") : S.compound_id == 3 ? TEXT("ROAD") : TEXT("TYRE");
		Out.Compound.Set((static_cast<int64>(S.compound_id) << 32) | TyreLap,
			[Name, TyreLap]() { return FString::Printf(TEXT("%s\n%u %s"), Name, TyreLap, TyreLap == 1 ? TEXT("LAP") : TEXT("LAPS")); });
	}
}

FString RaceCarPanel::ModelName(bool bRoad, bool bFormula, int32 Slot, int32 GT3Style)
{
	if (bRoad)
	{
		const int32 Family = RoadSportRoster::FamilyBySlot(Slot);
		return RoadSportRoster::IsFamily(Family) ? RoadSportRoster::DisplayNames[Family] : TEXT("Road Sport");
	}
	return bFormula ? TEXT("Formula AX-26") : GT3Roster::DisplayName(GT3Style);
}

float RaceCarPanel::ReadLimiterRpm(const TCHAR* SpecFile)
{
	FString Json;
	TSharedPtr<FJsonObject> Spec;
	const TSharedPtr<FJsonObject>* Engine = nullptr;
	double Limiter = 0.0;
	if (FFileHelper::LoadFileToString(Json, *(RaceFiles::SimAssetsDir() / TEXT("vehicles") / SpecFile))
		&& FJsonSerializer::Deserialize(TJsonReaderFactory<>::Create(Json), Spec) && Spec.IsValid()
		&& Spec->TryGetObjectField(TEXT("engine"), Engine))
	{
		(*Engine)->TryGetNumberField(TEXT("limiter_rpm"), Limiter);
	}
	return static_cast<float>(Limiter);
}

void RaceCarPanel::Fill(FCarPanelData& Out, const FCarPanelInput& In)
{
	const SimCarStatus& Now = In.Shown->Status[In.Index];
	const SimCarStatus& Step = In.Stepped->Status[In.Index];
	Out.Color = In.Color;
	Out.Position.Set(Now.position, [&Now]() { return FString::Printf(TEXT("P%u"), Now.position); });
	Out.Model.Set(In.Model);
	const int64 DriverKey = (static_cast<int64>(In.Car) << 32) | (static_cast<int64>(In.Lap) << 16) | In.TotalLaps;
	Out.Driver.Set(DriverKey, [&In]()
	{
		const FString Laps = In.TotalLaps > 0 ? FString::Printf(TEXT("LAP %u/%u"), FMath::Min(In.Lap, In.TotalLaps), In.TotalLaps)
			: FString::Printf(TEXT("LAP %u"), In.Lap);
		return FString::Printf(TEXT("%s%s#%d   %s"), *In.Driver, In.Driver.IsEmpty() ? TEXT("") : TEXT("  "), In.Car + 1, *Laps);
	});
	Out.Gap.Set(In.Gap.IsEmpty() ? FString(TEXT("-")) : In.Gap);
	Out.Interval.Set(In.Interval.IsEmpty() ? FString(TEXT("-")) : In.Interval);
	Out.Last.Set(Clock(In.LastLap));
	Out.Best.Set(Clock(In.BestLap));
	Out.Current.Set(Clock(In.CurrentLap));
	Out.Sectors.Set(In.Sectors);

	const int32 Kmh = FMath::IsFinite(Step.speed_mps) ? FMath::RoundToInt(3.6 * FMath::Max(0.0, Step.speed_mps)) : 0;
	Out.Speed.Set(Kmh, [Kmh]() { return FString::FromInt(Kmh); });
	const int32 Gear = In.Shown->Gear[In.Index];
	Out.Gear.Set(Gear, [Gear]() { return Gear > 0 ? FString::FromInt(Gear) : FString(Gear == 0 ? TEXT("N") : TEXT("R")); });
	const int32 Rpm = FMath::IsFinite(In.Stepped->EngineRpm[In.Index]) ? FMath::RoundToInt(In.Stepped->EngineRpm[In.Index]) : 0;
	Out.Rpm.Set(Rpm, [Rpm]() { return FString::FromInt(Rpm); });
	const double LiveRpm = In.Shown->EngineRpm[In.Index];
	Out.RpmFraction = In.LimiterRpm > 0.f && FMath::IsFinite(LiveRpm) ? FMath::Clamp(static_cast<float>(LiveRpm) / In.LimiterRpm, 0.f, 1.f) : 0.f;
	const SimPedals& Pedals = In.Shown->Pedals[In.Index];
	Out.Throttle = FMath::IsFinite(Pedals.throttle) ? FMath::Clamp(static_cast<float>(Pedals.throttle), 0.f, 1.f) : 0.f;
	Out.Brake = FMath::IsFinite(Pedals.brake) ? FMath::Clamp(static_cast<float>(Pedals.brake), 0.f, 1.f) : 0.f;

	const double Fuel = Step.fuel_kg;
	const int64 FuelKey = (static_cast<int64>(FMath::IsFinite(Fuel) ? FMath::RoundToInt(Fuel * 10.0) : -1) << 16) | Step.stops;
	Out.Fuel.Set(FuelKey, [Fuel, &Step]()
	{
		return FMath::IsFinite(Fuel) ? FString::Printf(TEXT("FUEL %.1f KG   STOPS %u"), Fuel, Step.stops)
			: FString::Printf(TEXT("FUEL --   STOPS %u"), Step.stops);
	});
	FillTyres(Out, In);
}
