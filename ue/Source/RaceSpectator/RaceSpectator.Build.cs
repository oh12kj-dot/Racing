// APP1 G0: links the existing sim-ffi cdylib (sim_ffi.dll + import lib), never statically
// (PLAN APP1 §1-1). Build the DLL first: `cargo build --release -p sim-ffi`.
using System.IO;
using UnrealBuildTool;

public class RaceSpectator : ModuleRules
{
	public RaceSpectator(ReadOnlyTargetRules Target) : base(Target)
	{
		PCHUsage = PCHUsageMode.UseExplicitOrSharedPCHs;

		PublicDependencyModuleNames.AddRange(new string[] { "Core", "CoreUObject", "Engine", "CinematicCamera", "Json", "RenderCore", "RHI", "InputCore", "Slate", "SlateCore", "ApplicationCore", "ProceduralMeshComponent" });

		// <repo>/ue/Source/RaceSpectator -> <repo>
		string RepoRoot = Path.GetFullPath(Path.Combine(ModuleDirectory, "..", "..", ".."));
		string FfiInclude = Path.Combine(RepoRoot, "crates", "sim-ffi", "include");
		string FfiLibDir = Path.Combine(RepoRoot, "target", "release");

		PublicIncludePaths.Add(FfiInclude);
		PublicAdditionalLibraries.Add(Path.Combine(FfiLibDir, "sim_ffi.dll.lib"));
		PublicDelayLoadDLLs.Add("sim_ffi.dll");
		RuntimeDependencies.Add("$(BinaryOutputDir)/sim_ffi.dll", Path.Combine(FfiLibDir, "sim_ffi.dll"));
	}
}
