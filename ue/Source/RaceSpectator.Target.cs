// APP1 G0: game target for the RaceSpectator C++ module (no Blueprint / GUI work, ADR-0004).
using UnrealBuildTool;

public class RaceSpectatorTarget : TargetRules
{
	public RaceSpectatorTarget(TargetInfo Target) : base(Target)
	{
		Type = TargetType.Game;
		DefaultBuildSettings = BuildSettingsVersion.Latest;
		IncludeOrderVersion = EngineIncludeOrderVersion.Latest;
		ExtraModuleNames.Add("RaceSpectator");
	}
}
