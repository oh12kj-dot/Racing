# 構造の検査を外している所

`py -I tools/check_ue_structure.py --write` が書く。月に 1 回見直す手順は [../ue-architecture.md](../ue-architecture.md)。

| ファイル | 何を | 理由 |
|---|---|---|
| `RaceAudio.cpp` | `#include "RaceAudio.h"` | 車ごとの合成音の追加で超過。挙動を変えないため今は分けず、RaceAudio の分割で解消する（docs/ue-architecture.md） |
| `RaceAudio.cpp` | `bCaptureStems=!CapturePath.IsEmpty() && FParse::Param(FCommandLine::Ge` | 表に行がある。RaceAudio のほかの音声オプションと同じ読み方 |
| `RaceAudio.cpp` | `template<bool bCapture>` | 車ごとの合成音の追加で超過。挙動を変えないため今は分けず、RaceAudio の分割で解消する（docs/ue-architecture.md） |
| `RaceAudio.cpp` | `void FRaceAudio::Init(AActor* Owner,const FTrackGeometry& Track,const ` | 車ごとの合成音の追加で超過。挙動を変えないため今は分けず、RaceAudio の分割で解消する（docs/ue-architecture.md） |
| `RaceAudio.cpp` | `void FRaceAudio::Update(const FSimRecording& Rec,double Time,double Dt` | 車ごとの合成音の追加で超過。挙動を変えないため今は分けず、RaceAudio の分割で解消する（docs/ue-architecture.md） |
