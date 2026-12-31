#include "SimAppOptions.h"

#include "Misc/CommandLine.h"
#include "Misc/ConfigCacheIni.h"
#include "Misc/FileHelper.h"
#include "Misc/Parse.h"
#include "Misc/Paths.h"

namespace
{
	const TCHAR* const SavedSection = TEXT("RaceSpectator.Options");

	template <typename T>
	void ReadValue(const TCHAR* Cmd, const TCHAR* Text, TSimAppValue<T>& Out)
	{
		T Value{};
		if (FParse::Value(Cmd, Text, Value)) { Out.Emplace(Value); }
	}

	/** "SimAppName" of a switch member. */
	const TCHAR* OptionName(FStringView Member)
	{
#define SIMAPP_SWITCH(Member_, Text, Class, Since, Until, What) if (Member == TEXTVIEW(#Member_)) { return TEXT(Text); }
#include "SimAppOptionTable.inl"
		return TEXT("");
	}

	bool IsZero(const TCHAR* Cmd, const TCHAR* Name)
	{
		int32 Value = 1;
		return FParse::Value(Cmd, *(FString(Name) + TEXT("=")), Value) && Value == 0;
	}

	FSimAppOptions ReadCommandLine(const TCHAR* Cmd)
	{
		FSimAppOptions O;
		ReadValue(Cmd, TEXT("UserDir="), O.DriverQaUserDir);
		FString Line;
#define SIMAPP_SWITCH(Member, Text, Class, Since, Until, What) O.Member = FParse::Param(Cmd, TEXT(Text));
#define SIMAPP_VALUE(Member, Type, Text, Class, Default, Since, Until, What) ReadValue(Cmd, TEXT(Text), O.Member);
#define SIMAPP_LINE(Member, Text, Class, Default, Since, Until, What) if (FParse::Value(Cmd, TEXT(Text), Line, false)) { O.Member.Emplace(Line); }
#define SIMAPP_ENGINE(Member, Text, Class, Since, Until, What) O.Member = FParse::Param(Cmd, TEXT(Text));
#include "SimAppOptionTable.inl"
		// Rows marked for the settings screen: the saved choice counts when the command line says nothing.
		// -SimAppName=0 turns a saved switch off for one start.
#define SIMAPP_PANEL_SWITCH(Member, Group, Gap, Name) O.Member = O.Member || (FSimAppOptions::SavedNumber(TEXT(#Member), 0.) > 0. && !IsZero(Cmd, OptionName(TEXT(#Member))));
#define SIMAPP_PANEL_FEATURE(Member, Group, Gap, Name) SIMAPP_PANEL_SWITCH(Member, Group, Gap, Name)
#define SIMAPP_PANEL_NUMBER(Member, Group, Gap, Name, Min, Max, Step) \
		if (double Saved = FSimAppOptions::SavedNumber(TEXT(#Member), DBL_MAX); !O.Member.IsSet() && Saved < DBL_MAX) \
		{ O.Member.Emplace(static_cast<std::decay_t<decltype(O.Member.GetValue())>>(FMath::Clamp(Saved, double(Min), double(Max)))); }
#include "SimAppOptionTable.inl"
#if !RACE_QA_TOOLS
		// Say so instead of ignoring them silently. Shipping has no log, so it is a file.
		FString Ignored;
		if (O.bDebugVenue) { Ignored += TEXT("SimAppDebugVenue"); Ignored += LINE_TERMINATOR; }
		if (O.bSurfaceIdView) { Ignored += TEXT("SimAppSurfaceIdView"); Ignored += LINE_TERMINATOR; }
		if (O.bRoadBounds) { Ignored += TEXT("SimAppRoadBounds"); Ignored += LINE_TERMINATOR; }
		if (!Ignored.IsEmpty()) { FFileHelper::SaveStringToFile(Ignored, *(FPaths::ProjectSavedDir() / TEXT("IgnoredOptions.txt"))); }
#endif
		return O;
	}
}

const FSimAppOptions& FSimAppOptions::Get()
{
	static const FSimAppOptions Options = ReadCommandLine(FCommandLine::Get());
	return Options;
}

double FSimAppOptions::SavedNumber(const TCHAR* Member, double Default)
{
	double Value = Default;
	if (GConfig) { GConfig->GetDouble(SavedSection, Member, Value, GGameUserSettingsIni); }
	return FMath::IsFinite(Value) ? Value : Default;
}

void FSimAppOptions::SaveNumber(const TCHAR* Member, double Value)
{
	if (!GConfig) { return; }
	GConfig->SetDouble(SavedSection, Member, Value, GGameUserSettingsIni);
	GConfig->Flush(false, GGameUserSettingsIni);
}
