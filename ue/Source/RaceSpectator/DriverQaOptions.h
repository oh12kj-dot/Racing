#pragma once
#include "SimAppOptions.h"
#include "Misc/Paths.h"

// Narrow read-only adapter for driver visual QA. No command-line re-parsing.
namespace DriverQaOptions
{
    inline bool NullRHI(){return FSimAppOptions::Get().bNullRhi;}
    inline bool CC0CrestPaddleSource(){return FSimAppOptions::Get().bDriverQaCC0CrestPaddleSource;}
    inline bool CC0FormulaGripLODProof(){return FSimAppOptions::Get().bDriverQaCC0FormulaGripLODProof;}
    inline bool CC0LODProof(){return FSimAppOptions::Get().bDriverQaCC0LODProof;}
    inline bool FormulaAdditionalPreview(){return FSimAppOptions::Get().bDriverQaFormulaAdditionalPreview;}
    inline bool FormulaCC0ApprovedGrip(){return FSimAppOptions::Get().bDriverQaFormulaCC0ApprovedGrip;}
    inline bool FormulaCC0AuthenticGripRecess(){return FSimAppOptions::Get().bDriverQaFormulaCC0AuthenticGripRecess;}
    inline bool FormulaCC0DiagnosticGasSweep(){return FSimAppOptions::Get().bDriverQaFormulaCC0DiagnosticGasSweep;}
    inline bool FormulaCC0FullGripRange(){return FSimAppOptions::Get().bDriverQaFormulaCC0FullGripRange;}
    inline bool FormulaCC0GripRearView(){return FSimAppOptions::Get().bDriverQaFormulaCC0GripRearView;}
    inline bool FormulaCC0HeadView(){return FSimAppOptions::Get().bDriverQaFormulaCC0HeadView;}
    inline bool FormulaCC0HeadYaw(){return FSimAppOptions::Get().bDriverQaFormulaCC0HeadYaw;}
    inline bool FormulaCC0OriginProof(){return FSimAppOptions::Get().bDriverQaFormulaCC0OriginProof;}
    inline bool FormulaCC0PedalFHR(){return FSimAppOptions::Get().bDriverQaFormulaCC0PedalFHR;}
    inline bool FormulaCC0PedalInspectLight(){return FSimAppOptions::Get().bDriverQaFormulaCC0PedalInspectLight;}
    inline bool FormulaCC0PedalScan(){return FSimAppOptions::Get().bDriverQaFormulaCC0PedalScan;}
    inline bool FormulaCC0PedalView(){return FSimAppOptions::Get().bDriverQaFormulaCC0PedalView;}
    inline bool FormulaCC0PhotoWheel(){return FSimAppOptions::Get().bDriverQaFormulaCC0PhotoWheel;}
    inline bool FormulaCC0ProofWide(){return FSimAppOptions::Get().bDriverQaFormulaCC0ProofWide;}
    inline bool FormulaCC0ShadowStages(){return FSimAppOptions::Get().bDriverQaFormulaCC0ShadowStages;}
    inline bool FormulaExtendedPreview(){return FSimAppOptions::Get().bDriverQaFormulaExtendedPreview;}
    inline bool FormulaMCLPreview(){return FSimAppOptions::Get().bDriverQaFormulaMCLPreview;}
    inline bool FormulaRBPreview(){return FSimAppOptions::Get().bDriverQaFormulaRBPreview;}
    inline bool FormulaRBPreviewShadow(){return FSimAppOptions::Get().bDriverQaFormulaRBPreviewShadow;}
    inline bool FormulaRBShadow(){return FSimAppOptions::Get().bDriverQaFormulaRBShadow;}
    inline bool GT3OfficialAdultPreview(){return FSimAppOptions::Get().bDriverQaGT3OfficialAdultPreview;}
    inline bool OfficialCaptureSource(){return FSimAppOptions::Get().bDriverQaOfficialCaptureSource;}
    inline bool OfficialDriverInspect(){return FSimAppOptions::Get().bDriverQaOfficialDriverInspect;}
    inline bool OfficialReport(){return FSimAppOptions::Get().bDriverQaOfficialReport;}
    inline bool RoadOfficialAdultPreview(){return FSimAppOptions::Get().bDriverQaRoadOfficialAdultPreview;}
    inline bool CC0CrestSample(FString& Out){return FSimAppOptions::Get().DriverQaCC0CrestSample.Read(Out);}
    inline bool CC0MaterialProof(FString& Out){return FSimAppOptions::Get().DriverQaCC0MaterialProof.Read(Out);}
    inline bool FormulaCC0PedalCaptureFrames(FString& Out){return FSimAppOptions::Get().DriverQaFormulaCC0PedalCaptureFrames.Read(Out);}
    inline bool FormulaCC0PedalScanMinFrames(FString& Out){return FSimAppOptions::Get().DriverQaFormulaCC0PedalScanMinFrames.Read(Out);}
    inline bool FormulaCC0RaisedSample(FString& Out){return FSimAppOptions::Get().DriverQaFormulaCC0RaisedSample.Read(Out);}
    inline bool FormulaCC0Sample(FString& Out){return FSimAppOptions::Get().DriverQaFormulaCC0Sample.Read(Out);}
    inline bool UserDir(FString& Out){return FSimAppOptions::Get().DriverQaUserDir.Read(Out);}
    inline const auto& GT3CockpitReport(){return FSimAppOptions::Get().GT3CockpitReport;}
    inline const auto& Out(){return FSimAppOptions::Get().Out;}
    inline const auto& Script(){return FSimAppOptions::Get().Script;}
}
