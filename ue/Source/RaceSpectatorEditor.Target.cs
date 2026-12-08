// APP1 G0: editor target (used for `UnrealEditor.exe <uproject> -game` runs).
using UnrealBuildTool;

public class RaceSpectatorEditorTarget : TargetRules
{
	public RaceSpectatorEditorTarget(TargetInfo Target) : base(Target)
	{
		Type = TargetType.Editor;
		DefaultBuildSettings = BuildSettingsVersion.Latest;
		IncludeOrderVersion = EngineIncludeOrderVersion.Latest;
		ExtraModuleNames.Add("RaceSpectator");
	}
}
