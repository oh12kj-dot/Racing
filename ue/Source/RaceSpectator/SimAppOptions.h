#pragma once
#include "CoreMinimal.h"

/** The value of one -SimAppName= option. Unset when the option was not given. */
template <typename T>
struct TSimAppValue : TOptional<T>
{
	/** Overwrites Out only when the option was given, as FParse::Value does, and says whether it was. */
	bool Read(T& Out) const
	{
		if (this->IsSet()) { Out = this->GetValue(); }
		return this->IsSet();
	}
};

/**
 * The command line, read once on first use: it does not change while the app runs.
 * One member per row of SimAppOptionTable.inl. Nothing else reads the command line.
 */
struct FSimAppOptions
{
#define SIMAPP_SWITCH(Member, Text, Class, Since, Until, What) bool Member = false;
#define SIMAPP_VALUE(Member, Type, Text, Class, Default, Since, Until, What) TSimAppValue<Type> Member;
#define SIMAPP_LINE(Member, Text, Class, Default, Since, Until, What) TSimAppValue<FString> Member;
#define SIMAPP_ENGINE(Member, Text, Class, Since, Until, What) bool Member = false;
#include "SimAppOptionTable.inl"

	// Engine -UserDir value, captured once for explicit task-local driver QA output only.
	TSimAppValue<FString> DriverQaUserDir;

	static const FSimAppOptions& Get();

	/** A start option that has a row on the settings screen: its saved value, used from the next start. */
	static double SavedNumber(const TCHAR* Member, double Default);
	static void SaveNumber(const TCHAR* Member, double Value);
};
