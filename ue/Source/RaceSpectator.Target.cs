// APP1 G0: game target for the RaceSpectator C++ module (no Blueprint / GUI work, ADR-0004).
using UnrealBuildTool;

public class RaceSpectatorTarget : TargetRules
{
	public RaceSpectatorTarget(TargetInfo Target) : base(Target)
	{
		Type = TargetType.Game;
        // Windows must report physical display pixels to the game at 125/150% DPI.
        WindowsPlatform.bForceHighDPIInGameMode = true;
		DefaultBuildSettings = BuildSettingsVersion.Latest;
		IncludeOrderVersion = EngineIncludeOrderVersion.Latest;
		ExtraModuleNames.Add("RaceSpectator");
	}
}
