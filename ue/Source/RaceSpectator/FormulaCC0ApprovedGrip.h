#pragma once
#if !UE_BUILD_SHIPPING && WITH_EDITOR
#include "CC0FormulaProofData.h"
// Explicit visual review of the accepted static grip on recorded steering.
// Private source data and imported asset, not a default product override.
namespace FormulaCC0ApprovedGrip
{
    inline bool Replay(CC0FormulaProof::FReplayIdentity& ID)
    {
        ID=CC0FormulaProof::FReplayIdentity{};
        ID.AssetObjectPath=TEXT("/Game/DriverRedesign20261229/OfficialCC0FormulaApprovedGripV2Diagnostic/DriverAdultOfficial.DriverAdultOfficial");
        ID.ReplayRelativePath=TEXT("driver-redesign-20261229/hand-posing-axis-corrected/real-grip-reference/approved-grip-native-replay-paddle.json");
        ID.ReplayFileFNV=0x002aad9d0d1dd7ebull;
        ID.ReplayAssetSHA=TEXT("d9a627867973c550f444f169ec4ef47d8c97010640e5949fd767bf56c9bb9c82");
        ID.ReplayPoseSHA=TEXT("9bbf87cb4461f7e43706b16d00d7a6fe5a633b74e885baf5f41e13c3f1ea527d");
        ID.Sample=FName(TEXT("approved-grip-885"));
        ID.CompleteMorphNames={FName(TEXT("CrestHipSeated15")),FName(TEXT("CrestBrakeDelta")),FName(TEXT("CrestGasDelta")),FName(TEXT("FormulaRaisedNeutral"))};
        ID.ActiveMorphWeights.Add(FName(TEXT("FormulaRaisedNeutral")),1.);
        ID.bAngleDrive=true;
        return true;
    }
}
#endif
