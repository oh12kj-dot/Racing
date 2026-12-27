# 構造の検査を外している所

`py -I tools/check_ue_structure.py --write` が書く。月に 1 回見直す手順は [../ue-architecture.md](../ue-architecture.md)。

| ファイル | 何を | 理由 |
|---|---|---|
| `RaceAudioMix.cpp` | `template<bool bCapture>` | 1 サンプルごとの 1 つの計算。車の準備と場内放送を関数に出すと丸めが変わり、出る音が前と同じにならなかった（2026-12-27、S1〜S4 で比較） |
