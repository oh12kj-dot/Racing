// What the car panel under the timing tower shows, made from one recorded frame.
#pragma once
#include "CoreMinimal.h"
#include "RaceLineup.h"
#include "SimRecording.h"

/** A line of the panel. The FText is remade only when its value changes. */
struct FCarPanelText
{
	FText Text;
	int64 Key = MIN_int64;

	template <typename TMake>
	void Set(int64 InKey, TMake Make)
	{
		if (InKey == Key) { return; }
		Key = InKey;
		Text = FText::FromString(Make());
	}
	void Set(const FString& Value) { Set(static_cast<int64>(GetTypeHash(Value)), [&Value]() { return Value; }); }
};

enum class ECarTyreBand : uint8 { None, Cold, Good, Hot };

struct FCarPanelTyre
{
	FCarPanelText Both;
	ECarTyreBand Band = ECarTyreBand::None;
};

/** Owned by the HUD model; written every frame, read by the widgets. */
struct FCarPanelData
{
	FLinearColor Color = FLinearColor::Transparent;
	int32 Class = INDEX_NONE; // with two classes: ERaceClass
	FCarPanelText Position, ClassPlace, Model, Driver, Persona, Ability, Gap, Interval, Last, Best, Current;
	FCarPanelText Speed, Gear, Rpm, Compound, Sectors, Fuel, Pace;
	bool bStrategy = false;
	float RpmFraction = 0.f, Throttle = 0.f, Brake = 0.f;
	FCarPanelTyre Tyres[4]; // FL, FR, RL, RR
};

/** The facts the panel cannot read from the frame itself. */
struct FCarPanelInput
{
	const FSimFrame* Shown = nullptr;   // the frame on screen: bars and gear
	const FSimFrame* Stepped = nullptr; // the frame of the last 0.1 s step: running numbers
	int32 Car = INDEX_NONE;             // car id
	int32 Index = INDEX_NONE;           // its index in the frames
	uint32 Lap = 0, TotalLaps = 0;
	int32 Class = INDEX_NONE, ClassPos = 0; // with two classes
	FString Model, Driver, Persona, Ability, Gap, Interval, Sectors;
	double LastLap = 0.0, BestLap = 0.0, CurrentLap = 0.0;
	float LimiterRpm = 0.f;
	FLinearColor Color = FLinearColor::Transparent;
	SimTyreWindow Window = {};
	const FSimStrategyCar* Strategy = nullptr;
};

namespace RaceCarPanel
{
	/** The car's name, the one place for all classes. GT3Style is used for GT3 only. */
	FString ModelName(ERaceClass Class, int32 Slot, int32 GT3Style);

	/** The mark of a class (ERaceClass, or INDEX_NONE) wherever two of them are told apart. */
	FLinearColor ClassColor(int32 Class);
	const TCHAR* ClassName(int32 Class);

	/** engine.limiter_rpm of a specification under assets/vehicles; 0 when it cannot be read. */
	float ReadLimiterRpm(const TCHAR* SpecFile);

	const TCHAR* CompoundName(uint32 Id);
	const TCHAR* CompoundMark(uint32 Id);
	FLinearColor CompoundColor(uint32 Id);
	void Fill(FCarPanelData& Out, const FCarPanelInput& In);
}
