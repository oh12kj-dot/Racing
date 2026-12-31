#include "RaceCarPanel.h"
#include "FormulaRoster.h"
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
			T.Both.Set(Key, [&]() { return TempText + TEXT("  ") + RemainText; });
			T.Band = BandOf(Temp, In.Window);
		}
		const SimCarStatus& S = In.Stepped->Status[In.Index];
		// stint_laps counts crossings of the line: from the grid it is already the lap in progress, after a stop it is one less.
		const uint32 TyreLap = In.Strategy ? In.Strategy->StintLaps
            : S.stops == 0 ? FMath::Max(1u, S.stint_laps) : S.stint_laps + 1;
        const uint32 Id = In.Strategy ? In.Strategy->Compound : S.compound_id;
        const TCHAR* Name = RaceCarPanel::CompoundName(Id);
        Out.Compound.Set((static_cast<int64>(Id) << 32) | (In.Strategy ? (1ll << 40) : 0ll) | TyreLap,
            [Name, TyreLap]() { return FString::Printf(TEXT("%s\n%u %s"), Name, TyreLap, TyreLap == 1 ? TEXT("LAP") : TEXT("LAPS")); });
        Out.bStrategy = In.Strategy != nullptr;
        const uint32 Pace = In.Strategy ? In.Strategy->PaceMode : SIM_PACE_NONE;
        Out.Pace.Set(Pace, [Pace]()
        {
            return FString(Pace == SIM_PACE_PUSH ? TEXT("PUSH") : Pace == SIM_PACE_SAVE ? TEXT("SAVE") : Pace == SIM_PACE_NORMAL ? TEXT("NORMAL") : TEXT(""));
        });
	}
}

const TCHAR* RaceCarPanel::CompoundName(uint32 Id)
{
    switch(Id) {
    case 1: case 7: return TEXT("MEDIUM");
    case 2: return TEXT("RAIN");
    case 3: return TEXT("ROAD");
    case 4: case 6: return TEXT("SOFT");
    case 5: case 8: return TEXT("HARD");
    default: return TEXT("TYRE");
    }
}
const TCHAR* RaceCarPanel::CompoundMark(uint32 Id)
{
    switch(Id) {
    case 1: case 7: return TEXT("M");
    case 2: return TEXT("W");
    case 3: return TEXT("R");
    case 4: case 6: return TEXT("S");
    case 5: case 8: return TEXT("H");
    default: return TEXT("-");
    }
}
FLinearColor RaceCarPanel::CompoundColor(uint32 Id)
{
    switch(Id) {
    case 1: case 7: return FLinearColor(1.f,.8f,.08f);
    case 2: return FLinearColor(.25f,.65f,1.f);
    case 4: case 6: return FLinearColor(1.f,.22f,.18f);
    default: return FLinearColor::White;
    }
}

FString RaceCarPanel::ModelName(ERaceClass Class, int32 Slot, int32 GT3Style)
{
	if (Class == ERaceClass::Road)
	{
		const int32 Family = RoadSportRoster::FamilyBySlot(Slot);
		return RoadSportRoster::IsFamily(Family) ? RoadSportRoster::DisplayNames[Family] : TEXT("Road Sport");
	}
	return Class == ERaceClass::Formula ? FormulaRoster::CarName(Slot) : GT3Roster::DisplayName(GT3Style);
}

FLinearColor RaceCarPanel::ClassColor(int32 Class)
{
	// Told apart by lightness as well as by hue.
	static const FLinearColor Colors[] = {FLinearColor(1.f, .30f, .16f), FLinearColor(.36f, .80f, 1.f), FLinearColor(1.f, .74f, .12f)};
	return Class >= 0 && Class < UE_ARRAY_COUNT(Colors) ? Colors[Class] : FLinearColor::Transparent;
}

const TCHAR* RaceCarPanel::ClassName(int32 Class)
{
	static const TCHAR* const Names[] = {TEXT("GT3"), TEXT("F1"), TEXT("ROAD")};
	return Class >= 0 && Class < UE_ARRAY_COUNT(Names) ? Names[Class] : TEXT("");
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

namespace
{
	// The tank of every car: FuelParams::default in sim-vehicle (no specification under assets/vehicles has its own "fuel").
	constexpr double TankKg = 90.0;
}

void RaceCarPanel::Fill(FCarPanelData& Out, const FCarPanelInput& In)
{
	const SimCarStatus& Now = In.Shown->Status[In.Index];
	const SimCarStatus& Step = In.Stepped->Status[In.Index];
	Out.Color = In.Color;
	Out.Position.Set(Now.position, [&Now]() { return FString::Printf(TEXT("P%u"), Now.position); });
	Out.Class = In.Class;
	Out.ClassPlace.Set(In.Class < 0 ? -1 : In.Class * 100 + In.ClassPos, [&In]()
		{ return In.Class < 0 ? FString() : FString::Printf(TEXT("%s P%d"), ClassName(In.Class), In.ClassPos); });
	Out.Model.Set(In.Model);
	Out.Persona.Set(In.Persona); // the type of the driver (personalities on), on its own line so nothing is cut
	Out.Ability.Set(In.Ability);
	const int64 DriverKey = (static_cast<int64>(In.Car) << 32) | (static_cast<int64>(In.Lap) << 16) | In.TotalLaps;
	Out.Driver.Set(DriverKey, [&In]()
	{
		const FString Laps = In.TotalLaps > 0 ? FString::Printf(TEXT("LAP %u/%u"), FMath::Min(In.Lap, In.TotalLaps), In.TotalLaps)
			: FString::Printf(TEXT("LAP %u"), In.Lap);
		return FString::Printf(TEXT("%s%s#%d   %s"), *In.Driver, In.Driver.IsEmpty() ? TEXT("") : TEXT("  "), In.Car + 1, *Laps);
	});
	Out.Gap.Set(In.Gap.IsEmpty() ? FString(TEXT("-")) : In.Gap);
	Out.Interval.Set(In.Interval.IsEmpty() ? FString(TEXT("-")) : In.Interval);
	Out.Last.Set(RaceText::LapClock(In.LastLap));
	Out.Best.Set(RaceText::LapClock(In.BestLap));
	Out.Current.Set(RaceText::LapClock(In.CurrentLap));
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
		return FMath::IsFinite(Fuel) ? FString::Printf(TEXT("FUEL %d%%  %.1f/%.0f KG   STOPS %u"), FMath::RoundToInt(Fuel / TankKg * 100.0), Fuel, TankKg, Step.stops)
			: FString::Printf(TEXT("FUEL --   STOPS %u"), Step.stops);
	});
	FillTyres(Out, In);
}
