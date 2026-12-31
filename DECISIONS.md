# DECISIONS.md — Architecture Decision Record

> 2026-11-25: 終わった結果文書・生ログ・一回きりのツールは削除した。本文やコードの注釈が指す文書で `docs/` に無いものは、タグ `pre-cleanup-2026-11-25` にある（`git show pre-cleanup-2026-11-25:docs/<名前>`）。（監査 2026-12-21: このタグは GitHub に push されておらず、クローンには無い。タグが無いときは削除コミット `40150f77` の親（`14aeedad`）から `git show 40150f77^:<パス>` で取り出す。例 `git show 40150f77^:docs/interaction-model.md`。一覧は `git show --stat --diff-filter=D 40150f77`）

> **再開するときは先に [`HANDOFF.md`](HANDOFF.md) を読むこと。** 現在地・実装済み API・環境・手順が 1 本にまとまっている。


各 ADR は次を必ず含む:
`Current State / Problem / Requirements / Alternatives / Pros / Cons / Migration Cost / Migration Risk / Expected Benefit / Recommendation / Status`

Status 種別: `PROPOSED` / `AWAITING HUMAN APPROVAL` / `ACCEPTED` / `REJECTED` / `SUPERSEDED` / `DEFERRED`

---

## ADR-0018: 接触の観測・審議・正式結果を共通の出来事記録から導出する

- **Date**: 2026-12-28
- **Status**: PROPOSED（独立点検 APPROVED WITH NOTES、段階末の走行記録に不足あり）

### Current State
物理計算は接触組を識別するが、レース側に残るのは車ごとの最大力のみ。UE は近くの車を相手として推測し、正式なペナルティや加算後順位はない。

### Problem
相手の推測には誤認と欠落があり、記録されない責任や結果を実況・画面で断定できない。既存の走行中順位や物理を変えてはならない。

### Requirements
共通 `IncidentLog` を1つにし、ペアと判断根拠を記録する。判定は純粋かつ決定的。既定off、onでも物理不変、既存FFIと順位APIを維持し、seek時には表示時刻より後の情報を漏らさない。

### Alternatives
A: 物理から読み取った組とイベントの時刻付き履歴を session で集約し、別の正式結果APIを追加。B: UEの近接推測を用いてUEが判定。C: 既存順位と物理へペナルティを反映する。

### Pros
Aは実際の組と判断根拠の検証・再判定・決定的再生が可能で、既存の物理と走行中順位を維持できる。

### Cons
履歴・判定・FFI・再生の実装と性能検証が必要。第0段の推測データには真の相手・接触点・接近速度がなく、誤認率やしきい値の妥当性はまだ確定できない。

### Migration Cost
sim-core、sim-session、sim-ffi、UE表示と実況の段階的な追加、独立点検、短場面と段末の検証が必要。既存データの変換は行わない。

### Migration Risk
記録順、複数同時接触、接触が判定期限を超える場合、seek後の未来情報漏洩、他作業の共有記録との衝突。スイッチoff/onのdigest、機能・時刻・境界fixtureと再生検証で抑える。

### Expected Benefit
責任・処分・正式順位・実況が同一の根拠と時刻を参照し、走行を変えずに再現・監査できる。

### Recommendation
案A。詳細は [Design Contract](docs/penalty/2026-12-28/DESIGN-CONTRACT.md)。第1段の独立点検が合格するまで実装しない。Bは推測を真値扱いし、Cは既存不変条件を破るため採らない。

---

## ADR-0000: Discovery Baseline — 本プロジェクトは Greenfield である

- **Date**: 2026-09-06
- **Status**: ACCEPTED

### Current State
`C:\AI\App_Dev\Racing` は監査時点で**完全に空**（隠しファイル・git リポジトリを含め 0 件）。

### Problem
初期指示には「AI車両がコースを無視する / Waypoint へ過剰に向かう / Steering が不自然 / Waypoint index が暴走する」等の
既存不具合が存在する可能性が示されていた。

### 検証結果
既存コードが存在しないため、これらは**現存する不具合ではない**。
ただし当該不具合群は Waypoint 追従型 AI の典型的失敗モードであり、
**再発防止すべき既知のアンチパターン**として Architecture 制約に昇格させる（ARCHITECTURE.md §Racing Line / §Driver AI）。

### Decision
- 既存コード監査・再利用分析・技術的負債分析は **N/A（対象なし）**
- 「以前そうだったはず」を根拠に設計しない。上記は Architecture 制約として明文化する
- 環境実測値（RTX 4060 Ti 8GB / Ryzen 7 5700X / 32GB RAM）を Performance Budget の基準とする

---

## ADR-0001: Simulation Core は Rust の engine-agnostic な headless crate とする

- **Date**: 2026-09-06
- **Status**: **ACCEPTED**（人間承認済み 2026-09-06。ADR-0005 で UE5 採用下でも再確認）

### Current State
コードなし。言語未選定。

### Problem
本プロジェクトは相反する 2 つの要求を同時に満たす必要がある。

1. **Simulation** — 決定的・テスト可能・高信頼。コード量の 60〜70% を占め、反復回数が最も多い
2. **Photorealism** — レンダリングエンジンの機能とアセット品質に依存し、コードで解決する部分は小さい

この 2 つで最適な技術が**一致しない**。Photorealism に最良の環境（Unreal Engine / C++ / エディタ中心）は、
AI エージェント主導の実装・テスト反復には最悪に近い（ビルド数分、バイナリ .uasset、エディタ GUI 必須）。

### Requirements
- R1: Rendering / UI / Camera への依存ゼロ（PROJECT.md Q6）
- R2: ビット一致の決定的再現（Q8）
- R3: headless でのユニット / シナリオテストが高速に回る
- R4: 24 台 × 240 Hz 物理を 2 ms 以内（Q7）
- R5: GC による stop-the-world hitch がない（Q5）
- R6: 将来 UE5 / Unity / Web いずれのレンダラにも**書き直さず**接続できる
- R7: AI エージェント（Sonnet 5）が高い正確性で実装でき、Opus のレビュー負荷が小さい

### Alternatives

| 案 | R1 | R2 | R3 | R4 | R5 | R6 | R7 |
|----|----|----|----|----|----|----|----|
| A. **Rust crate（推奨）** | ◎ | ◎ | ◎ | ◎ | ◎ | ◎ FFI 必要 | ○ |
| B. C++20 crate | ◎ | ◎ | ○ | ◎ | ◎ | ◎ UE と同一言語 | △ UB リスク |
| C. C# class library (Unity 前提) | ◎ | ○ | ◎ | ○ | △ GC | △ UE へは不可 | ◎ |
| D. TypeScript (Web 前提) | ◎ | ○ | ◎ | △ | △ GC | ✕ 要書き直し | ◎ |

### Pros（案 A: Rust）
- **メモリ安全性・データ競合の不在がコンパイル時に保証される。** AI が書いたコードを Opus が全件レビューする本体制では、
  「Simulation が破綻する」クラスのバグ（dangling ref / iterator invalidation / UB / data race）が
  **原理的に混入し得ない**ことの価値が非常に大きい。レビュー面積が実質的に縮小する
- `cargo test` による高速な headless テスト。Scenario Test / Determinism Test の基盤として最良
- GC なし・予測可能なフレームタイム
- **移植性が最も広い**: `wasm32` (Engineering View), C-ABI `cdylib` (UE5 / Unity / Godot いずれにも接続可)
- 数値型・オーバーフロー・浮動小数の扱いが厳密で、決定性の担保がしやすい

### Cons（案 A: Rust）
- **UE5 を最終レンダラに選んだ場合、C FFI 境界の実装・保守コストが発生する**（案 B なら不要）
- Rust に不慣れな実装者では 1 タスクあたりの実装速度が C#/TS より落ちる
- Rust エコシステムに既製のレースゲーム資産はほぼ無い（ただし本 crate は自作前提なので影響小）

### Migration Cost / Risk
Greenfield のため **Migration Cost = 0**。ただし後から言語を変えると Simulation Core 全体の書き直しになるため、
**この決定は事実上不可逆**。よって人間承認を必須とする。

### Mitigation（Cons への対処）
`sim-ffi`（C-ABI ラッパ crate）を **Phase 1 の時点で最小構成で作り、UE/Unity 接続可能性を早期に実証する**。
FFI 境界を Phase 8 まで先送りして「後から繋がらない」事故を防ぐ。

### Expected Benefit
Simulation Core がレンダリングエンジンから完全に独立することで、
**エンジン選定が「全プロジェクトを賭ける決断」から「プレゼンテーション層だけの決断」に格下げされる。**
これが本プロジェクト最大のリスク低減施策である。

### Recommendation
**案 A（Rust）を採用する。**

案 B（C++20）を選ぶべき条件 — 人間が以下に該当すると判断する場合は B に切り替えるべき:
- UE5 を最終レンダラとすることが**既に確定**しており、かつ
- FFI 境界の保守コストを Rust の安全性メリットより重く見る場合

---

## ADR-0002: Photorealistic Renderer の選定を Phase 0.5 スパイクまで意図的に保留する

- **Date**: 2026-09-06
- **Status**: **PARTIALLY SUPERSEDED by ADR-0004**（Godot / Web の除外は有効。UE5 vs Unity の保留は解除され UE5 に確定）

### Current State
エンジン未選定。開発機に Unreal / Unity / Godot いずれもインストールされていない。

### Problem
Photorealism を担うエンジンは、実際のワークロード（24 台・トラック・放送カメラ・8GB VRAM）で
評価しなければ正しく選べない。にもかかわらず、エンジン選定は最も不可逆な決断である。

一方で ADR-0001 により Simulation Core はエンジン非依存なので、
**Phase 1〜5（プロジェクトの最難関部分）はエンジン選定なしで進行できる。**

### Requirements
- 24 台の photorealistic 車両、1080p60、VRAM 7 GB 以内
- 物理ベースのカーペイント（clear coat / metallic flake）、カーボン、ガラス、ブレーキディスク
- 動的太陽 / 大気 / 間接光 / 高品質反射
- **実焦点距離・絞り・センサーサイズを持つ物理カメラ**（放送カメラ言語のために必須）
- 高品質なパーオブジェクト Motion Blur と、回転ホイールで破綻しない Temporal 処理
- AI エージェントによるテキストベース実装との相性

### Alternatives

| Engine | Visual Fidelity | Lighting | Materials | 物理カメラ | 8GB 適合 | AI Coding 相性 | Editor 依存 |
|--------|-----------------|----------|-----------|-----------|---------|---------------|------------|
| **Unreal Engine 5.5+** | ◎ 最高 | ◎ Lumen HW-RT | ◎ 自動車系が強い | ◎ CineCamera | △ 要規律 | **△ 最弱** | 高（.uasset バイナリ） |
| **Unity 6 HDRP** | ○ 高 | ○ RTGI/RT Reflection | ○ ClearCoat Lit | ◎ Physical Camera | ○ | **◎ 最強**（.unity/.prefab は YAML テキスト、コード生成可） | 中 |
| Godot 4.x | △ | △ SDFGI ノイジー / HW-RT なし | △ | △ | ◎ | ◎ | 低 |
| Web 3D (Three/Babylon + WebGPU) | ✕ | ✕ | △ | ✕ | ◎ | ◎ | なし |

### Cons（各案）
- **UE5**: 8GB VRAM で Nanite + VSM + Lumen は余裕が薄い。何よりマテリアル・ライティング・トラック配置・カメラリグの
  大部分が**エディタ GUI 作業**であり、AI エージェントが実行できない。人間が全アセット作業のボトルネックになる
- **Unity 6 HDRP**: 映像の最高到達点は UE5 に一歩劣る。HDRP のセットアップは複雑。RT 機能の成熟度が UE より低い
- **Godot 4**: Photorealism 要件（Q3）を満たせない。**主レンダラとしては不採用**
- **Web 3D**: Q3 を満たせない。**主レンダラとしては不採用**

### Decision（本 ADR で決めること）
1. **Godot 4 と Web 3D を主レンダラ候補から除外する**（Q3 を満たせないことが明確なため）
2. **UE5 と Unity 6 HDRP の二者択一を Phase 0.5 スパイクの実測結果まで保留する**
3. スパイクの評価軸と合否基準を先に確定する（下記）
4. **決定期限を Phase 3 完了時とする。**それ以降の保留は禁止（保留の恒久化を防ぐガード）

### Phase 0.5 Renderer Spike — 評価プロトコル
両エンジンで**同一の最小シーン**を構築し実測する。

シーン内容: 直線 + 1 コーナー、車両 24 台（うち 6 台は近景 LOD0）、動的太陽、路面、ガードレール、放送カメラ 1 台

| 評価軸 | 測定方法 | 合格基準 |
|--------|---------|---------|
| M1 Visual Fidelity | 同一構図の静止画比較（人間判定） | 実写中継のスクショと並べて遜色ないか |
| M2 車体反射品質 | クリアコート面の反射の安定性 | 走行中に反射がちらつかない |
| M3 GPU frame time | エンジン内プロファイラ | <= 14.0 ms @1080p DLSS Quality |
| M4 VRAM | nvidia-smi 実測 | <= 7.0 GB |
| M5 Motion Quality | 高速パン + 回転ホイールの録画確認 | ghosting / smearing / ホイール artifact なし |
| M6 物理カメラ | 焦点距離 300mm 相当の望遠ショット | 実際の中継の圧縮感が再現できる |
| M7 **AI Coding 適合度** | 「車両 1 台をコードのみで配置しマテリアルを設定」を Sonnet が実行 | **人間のエディタ作業なしで完了できるか** |
| M8 外部 Sim 接続 | `sim-ffi` 経由で Rust core から Transform を受け取り描画 | 動作すること |

**M7 は本プロジェクト固有の最重要軸である。** 一般的なエンジン比較記事には現れないが、
実装主体が AI エージェントである以上、ここで劣るエンジンは実際の開発速度で大きく不利になる。

### Migration Cost / Risk
ADR-0001 が承認されている限り、**エンジン変更コストは Presentation 層のみ**に限定される
（Simulation Core・テスト・トラックデータ・AI ロジックは影響を受けない）。
これがエンジン選定を後回しにできる根拠であり、同時にこの ADR の前提条件である。

### Expected Benefit
- 推測ではなく**実測**でエンジンを選べる
- Phase 1〜5（最難関）を、エンジンのインストール・学習・エディタ作業に一切ブロックされず進行できる
- 「Unreal の方が高性能そう」という理由での選定を構造的に排除できる

### Recommendation
**保留を承認し、Phase 0.5 スパイクを Phase 1〜2 と並行実施する。**
現時点の暫定的な見立て: **M1〜M6 は UE5 有利、M7 は Unity 6 が大幅有利。** M7 の実測結果が決定を左右する。

---

## ADR-0003: Engineering View（Rust->WASM + Three.js）を恒久的なデバッグ基盤として構築する

- **Date**: 2026-09-06
- **Status**: ACCEPTED（ADR-0001 承認により確定 2026-09-06）

### Problem
ADR-0002 でエンジン選定を保留する場合、Phase 1〜5 の間、シミュレーションを**目視確認する手段が必要**になる。

### Decision
Simulation Core を `wasm32` にビルドし、ブラウザ上の軽量ビューア（Three.js）で可視化する
**Engineering View** を構築する。

表示内容（product renderer ではなく**計測器**として設計する）:
- トラック centerline / corridor 境界 / racing line
- 車両の位置・ヨー・スリップアングルベクトル
- タイヤ荷重・グリップ円の使用率
- Driver AI の decision state / target trajectory / target speed
- ステアリング・スロットル・ブレーキのトレース
- Gap / Interval / 順位テーブル
- タイムライン スクラブ（Replay の前身）

### Rationale — なぜこれが「二重の作業」でないか
Engineering View は**エンジン選定と無関係に必要**である。
PROJECT.md / TESTING.md が要求する検証（steering の連続性、コース逸脱、AI シナリオ判定、
Waypoint index の暴走検出）は、テレメトリ可視化なしでは実務上不可能。
実在のレースシムはすべて同等のデバッグビューアを持つ。

**Engineering View は製品レンダラではない。** 見た目の品質改善に工数を割いてはならない。
Photorealism は選定されたエンジン側でのみ追求する。

### Cons
- Presentation 層が最終的に 2 つ存在することになる（Engineering View と製品レンダラ）
- WASM ビルドターゲットの維持コスト

### Recommendation
採用する。ただし **Engineering View への装飾的作業は明確に禁止**とし、
機能追加はテレメトリ・検証目的に限定する。

---

## ADR-0004: Unreal Engine 5 を製品レンダラとして採用し、Code-First 運用を必須制約とする

- **Date**: 2026-09-06
- **Status**: **ACCEPTED**（人間承認済み: 2026-09-06）
- **Supersedes**: ADR-0002 の「二者択一を保留する」部分

### Current State
人間より UE5 を製品レンダラとする意向が示された。あわせて
「UE5 でエージェント実装は可能か」という問いが提起された。

### Problem
ADR-0002 で UE5 の最大の懸念として挙げたのは **M7: AI Coding 適合度** である。
UE5 のワークフローは慣習的にエディタ GUI 中心であり、素直に使うと
マテリアル・ライティング・レベル配置・カメラリグの大半が人間の手作業になり、
人間が全アセット作業のボトルネックになる。

### 調査結果 — UE5 のスクリプト可能範囲

| 領域 | 手段 | 可否 |
|------|------|------|
| ゲームプレイ / 描画ロジック | C++ | 完全に可 |
| マテリアル生成・ノード接続 | Python `unreal.MaterialEditingLibrary` | 可（冗長だが完全） |
| Material Instance / パラメータ | Python `MaterialEditingLibrary` + `EditorAssetLibrary` | 可 |
| アセットインポート (FBX/glTF/テクスチャ) | Python `AssetImportTask` / `AssetToolsHelpers` | 可 |
| レベルへのアクタ配置・プロパティ設定 | Python `EditorActorSubsystem` / `LevelEditorSubsystem` | 可 |
| ライティング (DirectionalLight / SkyLight / SkyAtmosphere / PostProcessVolume) | Python でプロパティ全設定 | 可 |
| レンダラ設定 (Lumen / Nanite / VSM / DLSS / TSR) | `Config/DefaultEngine.ini` の `r.*` | 可（純テキスト） |
| トラックメッシュ | C++ による手続き的生成（スプライン -> メッシュ） | 可。そもそも手作業でモデリングすべきでない |
| **ヘッドレス実行** | `UnrealEditor-Cmd.exe <proj>.uproject -run=pythonscript -script=<file>` | 可（GUI 不要） |
| スクリーンショット取得 / 性能計測 | `HighResShot`, `stat unit`, `stat gpu`, Automation, `-ExecCmds` | 可（視覚検証・性能検証を自動化できる） |
| Blueprint ビジュアルスクリプティング | — | **使用しない**（全ロジックを C++ に置く） |

**エージェントに実行できないもの**（ただしこれらはエンジン非依存の性質を持つ）
1. 美的判断（「この光は中継映像に見えるか」）— どのエンジンでも人間の役割
2. 3D モデリング / テクスチャ制作 — 素材調達の問題であり実装の問題ではない
3. C++ のビルド待ち時間 — 実在するコスト

### 結論
「UE5 だからエージェント不可」ではなく **「UE5 を GUI 前提で使うとエージェント不可になる」** が正しい。
本プロジェクトは最初から下記の運用制約を課すことでこれを回避する。

### Decision — UE5 Code-First 運用制約（違反はレビューで HIGH）

1. **Blueprint にロジックを書かない。** ロジックは C++ のみ。BP は必要最小限の薄いラッパのみ許可
2. **エディタ GUI での手作業を「正」としない。** レベル構築・マテリアル・ライティングは
   `tools/ue_python/*.py` のスクリプトを唯一の正とし、エディタでの変更はスクリプトへ還元する
3. **レンダラ設定は `Config/DefaultEngine.ini` にテキストで持つ。** GUI の Project Settings で直接いじらない
4. **トラックは手続き的生成。** `sim-track` のスプラインデータから C++ でメッシュを生成する
5. **視覚検証は `HighResShot` による自動スクショ取得 + 人間レビュー**の 2 段構え
6. **UE 側の C++ は薄く保つ。** ロジックは Rust Simulation Core にあるため、
   UE C++ は「Snapshot を受け取って描画状態に反映する」だけに限定する（ビルド時間の抑制）

### Migration Cost / Risk
Greenfield のため Migration Cost = 0。
残存リスクは (a) 8GB VRAM で目標画質に届くか (b) Code-First 運用が実務で回るか の 2 点。
これは Phase 0.5 で**比較ではなく検証**として実施する（ADR-0002 の評価軸 M1〜M8 を UE5 単独で実施）。

### Expected Benefit
映像品質の最高到達点（Lumen HW-RT / Nanite / CineCamera / パーオブジェクト Motion Blur /
自動車系マテリアル）を、エージェント実装の生産性を大きく損なわずに得る。

### Fallback
Phase 0.5 の検証で M4（VRAM <= 7.0 GB）または M7（Code-First 運用）が成立しないと判明した場合、
**ADR-0001 により Simulation Core は無傷のまま Unity 6 HDRP へ切り替えられる。**
この退避経路の存在が、UE5 を選ぶことのリスクを許容可能にしている。

---

## ADR-0005: UE5 採用下でも Simulation Core は Rust とする（ADR-0001 の再確認）

- **Date**: 2026-09-06
- **Status**: **ACCEPTED**

### Problem
UE5 を採用する場合、Simulation Core を C++20 にすれば FFI 境界が不要になる。
ADR-0001 で Rust の唯一の Cons として挙げたのがこの点であり、再評価が必要になった。

### 再評価

**FFI 境界の実コストは当初想定より小さい。**
本アーキテクチャの Presentation 境界は `WorldSnapshot` の一方向読み出しのみであり、
必要な C-ABI は実質的に以下だけである。

```c
SimHandle* sim_create(const SimConfig*);
void       sim_step(SimHandle*, double dt);
void       sim_snapshot(SimHandle*, SnapshotBuffer* out);   // POD の平坦配列
void       sim_destroy(SimHandle*);
```

これは **narrow / data-only / 低頻度更新** という FFI の理想形であり、
オブジェクトグラフを往復させる chatty な境界とは性質が全く異なる。
実装量は約 300 行で、以降ほとんど変更されない。

### 一方で Rust 側の利点は UE5 採用によりむしろ増す

1. **UE C++ を薄く保つ制約（ADR-0004-6）と整合する。** ロジックが Rust 側にあるほど
   C++ ビルド待ちが減り、UE5 最大の生産性コストが緩和される
2. **`cargo test` による高速な headless 検証**が UE から完全に独立して回る。
   UE のビルド・起動を伴わずに Phase 1〜5 の全検証が可能
3. **Engineering View (WASM) が Phase 1〜5 の唯一の可視化手段**となる。
   Rust -> wasm32 は標準的だが、C++ -> Emscripten は同等の手間ではない
4. **メモリ安全性の価値はコード規模とともに増大する。** 本 Core は数万行規模になり、
   その大半を AI が実装し Opus が全件レビューする。UB / dangling ref / data race が
   原理的に混入しないことは、レビュー面積の実質的な縮小を意味する
5. **ADR-0004 の Fallback（Unity 6 への退避）を維持できる。** C++ 核でも技術的には可能だが、
   Rust の方が退避コストが低い

### Decision
**Simulation Core は Rust とする。** `sim-ffi` crate で C-ABI を提供し、
UE5 側は生成された C ヘッダ経由でリンクする。

**`sim-ffi` は Phase 1B の時点で最小構成を実装し、UE5 との接続可能性を早期に実証する。**
FFI 境界の検証を Phase 8 まで先送りして「後から繋がらない」事故を起こさない。

---

## ADR-0006: アセットは購入せず、Web 画像を参照して自作する（Blender headless + Python）

- **Date**: 2026-09-06
- **Status**: **ACCEPTED**（人間指示 2026-09-06「車やコースのモデルなどは web 上の画像などを参考にして作成してください」）
- **Relates to**: PLAN.md Risk R9

### Current State
アセット調達方針は未定であった（R9 として「エンジン確定後に ADR 化」と保留していた）。

### Decision
**車両・トラック・トラックサイドのモデルは購入・ダウンロードではなく自作する。**
実在のモータースポーツの写真・図面・オンボード映像を **参照資料** として用いる。

### Toolchain — なぜ Blender headless + Python か

| 対象 | 生成方法 | エージェント実行可否 |
|------|---------|------------------|
| **トラック路面・縁石・ランオフ・バリア・フェンス** | `sim-track` のスプラインデータから **UE5 C++ で手続き的生成** | ◎ 完全にコード |
| **車両ボディ・ウイング・ホイール・ディスク・キャリパー** | **Blender Python API（`bpy`）でパラメトリック生成** -> glTF/FBX で UE5 へ | ◎ 完全にコード |
| グランドスタンド・ピットビル・標識・タイヤウォール | Blender Python でパラメトリック生成 + インスタンシング | ◎ |
| 植生・遠景 | UE5 の PCG / Foliage を Python 設定 | ◎ |
| **マテリアル（カーペイント/カーボン/ガラス/ゴム）** | UE5 Python `MaterialEditingLibrary` | ◎ |

Blender は `blender --background --python build_car.py -- --spec cars/gt3_a.json` の形で
**GUI なしで実行できる**。ADR-0004 の Code-First 運用制約と完全に整合する。

**導入**: `winget install BlenderFoundation.Blender.LTS.4.5`（LTS を使う。API 安定性のため）

### Reference Workflow（Web 画像の使い方）

1. 参照対象の**実測寸法**を収集する（ホイールベース、トレッド、全長・全幅・全高、
   最低地上高、タイヤサイズ、ウイング幅、重量、重心高、空力係数）
2. それを `assets/vehicles/<name>.spec.json` に**数値仕様**として記述する
3. Blender Python がその spec からメッシュを生成する
4. **同じ spec ファイルを `sim-vehicle` の物理パラメータにも使う**
   -> 見た目と物理が同一の実寸法から導出され、乖離しない

これは「絵に寄せてモデリングする」のではなく
**「実車の工学的数値を正として、そこから見た目と物理を同時に導出する」**方式である。
Q2（Realistic Vehicle Behaviour）と Q3（Photorealistic Visual Quality）を同じ根から出す。

### IP Policy（遵守必須）

**許可**: 実在車両の寸法・比率・空力形状・断面形状・素材構成・
実在サーキットのコーナー構成の考え方・実際の中継のカメラ言語 を**参照すること**

**禁止**: 実在チーム名 / 実在ドライバー名 / スポンサーロゴ / 特定チームのリバリー配色 /
実在サーキットの名称 を、そのまま製品へ含めること

-> **チーム・ドライバー・リバリー・サーキットはすべてオリジナルを作成する。**
実車の寸法に忠実であることが写実性の本体であり、この方針で写実性は一切損なわれない。

**2026-12-21 の変更（ユーザー決定、GT3 クラスの5車種）**: GT3 の車は実車名で表示し、メーカーが量産車として
付けるロゴ・エンブレム・車名の文字を、実車にある位置へ付ける。ロゴの形は写真からなぞらず、メーカーの報道用素材か
ユーザーが用意した画像だけを使う。画像がない間はその場所を空ける。実在チーム名・ドライバー名・チームのリバリー配色・
スポンサーロゴ・サーキット名の禁止は変えない。配布時にはメーカーの許諾が要る場合がある。

**2026-12-28 の変更（ユーザー決定、Formula クラス）**: 24台のうち22台は、2026年の実在の11チームの車にする。チーム名・車名・
塗装の配色と柄を実在のものにし、チームのロゴも付ける（2026-12-28 の追加指示で、画像は作業側が公開されているものを用意する。出典は README-F1.md）。
実況もチーム名を読む。
スポンサーのロゴと文字、実在のドライバー名、サーキット名の禁止は変えない。GT3 と Road の決まりも変えない。
配布時にはチームの許諾が要る場合がある。詳細は [Design Contract](docs/car-references/f1/measurements/DESIGN-CONTRACT.md)。

### Cons — 正直な品質上の限界

| 項目 | 影響 |
|------|------|
| 自作メッシュの品質はスキャンベースの購入アセットに劣る | **極端なクローズアップ（オンボード / 静止したディテールショット）で差が出る** |
| パラメトリック生成は有機的な曲面の作り込みが苦手 | ボディの微妙な面質感が単純になりがち |
| 制作工数が発生する | Phase 10 の作業量が増える |

**緩和**: 写実性への寄与度は **マテリアル・ライティング・反射 > メッシュ密度** である。
観戦シミュレーターのショットの大半は放送距離（10〜100 m）であり、その距離では
正しい寸法比 + 高品質マテリアル + 正しいライティングが支配的に効く。
メッシュ密度が律速になるのはクローズアップのみ。
そのため **Phase 10 の優先順位は マテリアル > ライティング > メッシュ密度** とする。

### Migration Cost / Risk
Greenfield のためコスト 0。将来「やはり購入アセットを使う」と判断した場合も、
`spec.json` -> メッシュ の構造は維持したまま、生成器を差し替えるだけで済む。

### Expected Benefit
- アセットが 100% テキスト（spec + 生成スクリプト）から再生成可能になり、
  git で完全にバージョン管理できる
- 見た目と物理が同一の実寸法仕様から導出され、乖離しない
- 人間の GUI モデリング作業がボトルネックにならない
- IP リスクがない

### Follow-up Tasks
- Phase 0.5: Blender 導入、`tools/blender/` 生成スクリプト基盤、車両 1 台の生成 -> UE5 インポート実証
- Phase 1A: `sim-track` データからの手続き的トラックメッシュ生成
- Phase 10: マテリアル品質の作り込み（最優先）

---

## ADR-0006 追記: 導入環境の確定と Blender 実行方式

- **Date**: 2026-09-07（2026-09-07 に訂正）
- **Status**: ACCEPTED（ADR-0006 の実装制約として追加）

### 確定した導入環境

| ツール | 実測 | パス |
|--------|------|------|
| Unreal Engine | **5.8** | `C:\Program Files\Epic Games\UE_5.8` |
| UE ヘッドレス実行 | 確認済 | `C:\Program Files\Epic Games\UE_5.8\Engine\Binaries\Win64\UnrealEditor-Cmd.exe` |
| Blender | **5.2.1 LTS**（Microsoft Store / MSIX 版） | 下記「起動方法」を参照 |
| Rust | 1.95.0 | — |

ADR-0004 の Code-First 運用制約で前提とした `UnrealEditor-Cmd.exe -run=pythonscript` の
実行体が存在することを確認した。

### 訂正記録（重要）

**本節は 2026-09-07 に一度「Microsoft Store 版 Blender は headless パイプラインに使用できない」
と誤って記載し、スタンドアロン版 LTS 4.5 の再インストールを要求していた。これは誤りである。**

誤った根拠: `blender-launcher.exe --background --version` が標準出力を返さなかったことのみを見て、
「ヘッドレス実行そのものが不可能」と一般化した。実際には **ランチャーが stdout を転送しないだけ**で、
Blender 本体は正常に起動し Python を実行していた。単一の弱い信号から結論を出した Opus の判断ミスである。

**再検証により、Store 版は ADR-0006 のパイプライン要件をすべて満たすことが確認された。**
スタンドアロン版の再インストールは**不要**である。

### 起動方法（TASK-05-2 以降で遵守すること）

```
%LOCALAPPDATA%\Microsoft\WindowsApps\blender-launcher.exe ^
    --background --factory-startup --python <script.py> -- <args...>
```

**実行体を直接指定してはならない。**
`C:\Program Files\WindowsApps\...\Blender\blender.exe` はファイルとしては存在するが、
WindowsApps の ACL により **実行が Access Denied で拒否される**。
必ず上記のアプリ実行エイリアス経由で起動すること。

### 実測による動作確認（2026-09-07）

| 検証項目 | 結果 |
|----------|------|
| ヘッドレス実行 | ✅ exit code 0 |
| `bpy` の利用 | ✅ `bpy.app.version_string` = `"5.2.1 LTS"` |
| `--` 以降の引数受け渡し | ✅ `sys.argv` から正しく取得できる |
| `--factory-startup` | ✅ ユーザー設定に依存しない再現可能な実行が可能 |
| メッシュ生成 | ✅ `bpy.ops.mesh.primitive_cube_add` で 8 verts / 6 polys |
| **glTF (GLB) エクスポート** | ✅ `bpy.ops.export_scene.gltf` が 1 728 B の GLB を生成 |
| **標準出力 / 標準エラー** | ❌ **転送されない（0 バイト）** |

### 制約: プロセス間通信はファイル経由とすること

ランチャーは子プロセスの stdout / stderr を呼び出し元へ転送しない。
したがって Blender 側スクリプトは **標準出力に依存してはならない**。

TASK-05-2 以降のツールは次の規約に従うこと。

1. **入力**: `--` 以降のコマンドライン引数、または環境変数で渡す
2. **成果物**: ファイルとして書き出す（`.glb` / `.fbx`）
3. **実行結果の報告**: **JSON のサマリファイルを必ず書き出す**
   （生成した頂点数・ポリゴン数・出力パス・警告・エラーを含める）
4. **失敗の検知**: 呼び出し側は「終了コード」と「サマリファイルの存在と内容」の
   両方で判定する。終了コード 0 でもサマリが無ければ失敗として扱う
5. **ログ**: 必要ならスクリプト側でログファイルへ書く。`print()` は届かない

この規約は、ヘッドレス実行の成否を機械的に判定可能にするために必須である。

### LTS 要件について

ADR-0006 は `bpy` API の安定性を理由に LTS を要求していた。
導入されている **5.2.1 は LTS リリースである**（`bpy.app.version_string` が自己申告）。
したがって ADR-0006 の LTS 要件は**満たされている**。

---

## ADR-0007: `sim-ffi`（M8・Rust↔UE5 接続）の API 形と実装方式（Opus 5・2026-09-23）

- **Date**: 2026-09-23
- **Status**: **ACCEPTED**（設計決定。(a)(b) 実装済み・commit 済み `afdad8d`。
  (c)(d) は §4 代替経路で実装・実測完了 2026-09-23 — 詳細は本 ADR末尾「人間承認ゲート」）

### 背景

ADR-0005 は `sim-ffi` を「Phase 1B の時点で最小構成を実装」と決めていたが、実際には
先送りされ、`crates/sim-ffi` は本日時点で**存在しない**。TASK-3-11（Phase 3 Exit・
人間判断ゲート）は Phase 0.5 の M1〜M9 実測の確定を前提とするが、M8（`sim-ffi` 経由の
Transform 反映）が未着手のまま残っていたため、Architect（Opus 5）に実装方式の判断を
仰いだ。

### Decision

**1. API 形**: オペークハンドル + `#[repr(C)]` POD 構造体、呼び出し側が確保した出力
バッファへ書き込む方式。`sim-wasm` の平坦 `Vec<f64>`（JS の TypedArray には最適）は
C++ には不向き（手動オフセット演算がバグの温床）なため踏襲しない。

```c
typedef struct SimWorld SimWorld;
typedef struct { double position[3]; double orientation[4]; } SimPose;  // quat xyzw
typedef struct { uint32_t car_index; uint32_t laps; double s, t, speed_mps, rpm; int32_t gear; } SimCarTelemetry;

int32_t  sim_world_create(const char* track_json, const char* vehicle_spec_json,
                           uint32_t car_count, uint64_t seed, SimWorld** out);
int32_t  sim_world_step(SimWorld*, uint32_t sim_steps);
uint32_t sim_world_vehicle_count(const SimWorld*);
int32_t  sim_world_body_poses (const SimWorld*, SimPose* out, uint32_t cap, uint32_t* written);
int32_t  sim_world_wheel_poses(const SimWorld*, SimPose* out, uint32_t cap, uint32_t* written); // 4/car
int32_t  sim_world_telemetry  (const SimWorld*, SimCarTelemetry* out, uint32_t cap, uint32_t* written);
void     sim_world_destroy(SimWorld*);
const char* sim_last_error(void); // thread-local・次呼び出しまで有効
```

Pose は **f64 のまま**（UE5 の Large World Coordinates 下で `FVector`/`FQuat` は
既に倍精度・`sim-core` もネイティブ f64 のため、無損失かつ直接 memcpy 可能な形）。
出力バッファは呼び出し側所有（`TArray` を `BeginPlay` で確保し毎 tick 再利用）——
境界を越えるアロケーションが無いので `sim_free_*` が不要でクロスアロケータ事故もない。
全ての可失敗呼び出しは `int32_t` ステータスを返し、境界全体を `catch_unwind` で包む
（Rust の panic が UE プロセス側で UB/abort にならないようにする）。ハンドルは
**`Sync` ではない**（ゲームスレッド専用）と明文化する。

**座標変換は UE 側の責務のまま**: `sim-ffi` はシミュレーション座標（SI メートル・
右手系・+Y 上・`+t` が左）をそのまま出す。ハンドネス反転と ×100 cm 変換は
`build_scene.py` が既に行っている `M_TO_CM` と同様、UE 側の C++ アダプタで行う。
`sim-ffi` はエンジン非依存のまま保つ（ADR-0004 Fallback＝Unity 6 経路でもある）。

**2. crate 境界と依存**: `crates/sim-ffi`（`crate-type = ["cdylib", "rlib"]`）。
`sim-math`/`sim-track`/`sim-core`/`sim-vehicle`/`sim-line`/`sim-driver` に加え、
**`sim-race` を通常（非 dev）依存として持つ**。M8 は「本物の 24 台レース」の実証が
目的であり、24 台グリッド生成は `sim_race::build_grid`（検証済み）をそのまま使う——
FFI crate 内で再実装すると幾何の真実の源が二重化する（`sim-core` のテスト専用
`sim-race` 依存は変更しない。境界を持つのは「バインディング crate」であって
core ではない、という TASK-3-4 の構造をそのまま踏襲）。**非ブロッキングの申し送り**:
`sim-wasm` にも同じ非 dev `sim-race` 依存を与え、TASK-3-10 の JS 側簡易グリッドを
`build_grid` に置き換えることを次 hardening pass で検討する（M8 のスコープ外）。

**3. ビルド/リンク（UE5 Code-First 制約下）**: ヘッダは **cbindgen** で
`crates/sim-ffi/include/sim_ffi.h` に生成・commit し、再生成 + 差分ゼロを検証する
`cargo test` を用意する（手動ヘッダ改変を防ぐ）。`cargo build --release -p sim-ffi`
が `sim_ffi.dll` + インポートライブラリを生成。UE 側は新設の薄い C++ ランタイム
モジュール `ue/Source/RaceSpectatorRuntime/`（監査 2026-12-21 注記: 実装はこの名前の別モジュールではなく `ue/Source/RaceSpectator/` にある）（`Build.cs` がインクルードパス・
インポートライブラリ・`RuntimeDependencies` での DLL 同梱を設定）で、`BeginPlay`
で world を作り `Tick` で `sim_world_step` を呼び、取得した Transform を
既存の 24 台 ×24 パーツ `StaticMeshActor` へ書き込む 1 Actor（または
`AGameModeBase`）のみを持つ。Blueprint ロジックは置かない（ADR-0004-1）。

**これにより `ue/` は content-only から C++ プロジェクトへ変わる**——
実務コストの増加（MSVC/Visual Studio ビルドツール前提・UE 反復ごとの C++
コンパイル/リンク時間・`ue/Source/` の追加）ではあるが、**これは ADR-0004（決定 #6
「UE C++ は存在し薄く保つ」）と ADR-0005（「UE5 側は生成された C ヘッダ経由で
リンクする」）が既に承認済みの帰結であり、新規のエンジン/言語/フレームワーク変更
ではない**と Architect として判定する。エンジン変更そのものの再承認は不要。

`build_scene.py` の `vehicles_x24` step は各パーツアクタに車両インデックスの
タグ（例 `SimCar_<i>`）を付与するよう小さく拡張する必要がある（新規アーキテクチャ
ではなく既存 step への追記）。

**4. M8 スパイクのスコープ（最小限）**: 完了条件は (a) `sim-ffi` が上記 API で存在し
`cargo test` green・`unsafe` 境界の hygiene・`rlib` 経由の往復テストがあること、
(b) ホスト側 Python の `ctypes` スモークテストが 24 台 world を作り・stepし・
NaN のない単調増加する pose を読めること（**UE5 の C++ が一切無くても検証可能**——
Sonnet はゲートなしでここから着手できる）、(c) 薄い C++ モジュールが `-game` で
world を tick し既存 576 パーツアクタを実際に駆動すること、(d) 証拠として
grid から広がった t>0 の `HighResShot` 1 枚 + 動きが見える短い `-game` キャプチャ +
NaN ゼロ・正常終了のログ確認。**スコープ外**: ホイールスピンの忠実度・
描画フレームと sim tick の補間/サブステップ・sim のスレッド分離・カメラ・
リプレイ・Sequencer/MRQ パイプライン（すべて Phase 8。TASK-3-11 自身の契約どおり）。
M8 の合格基準は「動作確認」のみ。

**C++ ツールチェーンのゲートを越えられない場合の代替**: (b) に加えて、
エディタ Python の `ctypes` で N tick ぶんの Transform を Level Sequence の
トランスフォームトラックへ焼き込み、ヘッドレスでレンダーする。同じ実 C ABI を
経由し M5 の動画も得られる——これは代替であり本命ではない。

**5. 原則 4 の境界確認**: `sim-core`/`sim-race` 以下のどの crate も、UE5・
レンダリング・カメラ・UI への新規依存・知識を一切獲得しない。`sim-ffi` は
`sim-wasm` と同じ「読み取り専用スナップショットを POD にコピーするだけ」の
純粋な外向きアダプタ（`World::vehicles()` / `Vehicle::wheel_world_transform` /
`World::standings` を読むだけ）。`VehicleState`（原則 8）・Transform/Position/
Velocity（原則 1）への書き込みは一切ない——データはレンダラ方向へのみ流れる。
依存方向は常に `sim-ffi -> {sim-core, sim-race, ...}` であり逆はない。

### 人間承認ゲート（解消済み・2026-09-23）

**ここに記載した内容自体はアーキテクチャ変更の再承認を要しない**（`ue/Source/` の
追加は ADR-0004-6 / ADR-0005 の既承認の帰結として Architect が判定済み）。

VS2022 C++ ツールチェーンの有無は当初「実装着手前に人間の判断が 1 点必要（運用判断）」
としていたが、同日中に `CLAUDE.md` の自律実行ポリシー変更（不可逆でも製品要件変更でも
ない通常の技術判断は人間承認不要）が入ったため、このゲートも人間承認なしで解消して
よいと判定する: このマシンでは 2026-09-23 時点で `cl.exe`/`msbuild.exe`・
`Program Files\Microsoft Visual Studio\2022` が**未検出**のままであり、VS2022 相当の
導入自体が数 GB・数十分規模の環境変更で今回のタスクの本質でもないため、**§4 の代替
（Python/ctypes 焼き込み）を採用**し、M8 を「代替経路で合格」として確定した
（実測は `docs/phase-0.5-results.md` §3「M8 代替経路の実測」）。§3 の C++ モジュール
経路は Phase 8（VS2022 導入判断とセット）へ先送り。

上記 (a)(b)（`sim-ffi` crate 本体 + ctypes スモークテスト）は commit 済み（`afdad8d`）。
(c)(d)（§4 代替経路: `tools/ue_python/bake_sim_ffi.py` による実アクタ駆動 + 証拠キャプチャ）
も実装・実測完了。

### 追記（APP1、Opus 契約 2026-12-08 で承認、M1 で記入）

「ハンドルは `Sync` ではない（**ゲームスレッド専用**）」を「**1 本の専有スレッド専用**」に改める。
`SimRace` / `SimWorld` ハンドルは、生成から破棄まで同じ 1 本のスレッドだけが触る（UE 側は
専用ワーカースレッド `FSimWorker`）。他スレッドからの FFI 呼び出しは禁止のまま。
`sim_last_error` はスレッドローカルなので、エラー文字列はそのワーカー上で写してから渡す。
描画側は記録（追記専用、公開フレーム数を release/acquire で通知）だけを読み、sim へは書き戻さない。
`sim-ffi` の型と API は変えない（ヘッダのコメント「ゲームスレッド専用」は M2 の ABI 更新時に直す）。

## ADR-0008: Blue Flag B2 はハイブリッド受け入れ（幾何は証明、閉ループは試験）とする（Opus・2026-10-24）

**決定（ユーザー方針 2026-10-24「完成を優先した中間案」に基づく）**:
B2 退避の受け入れ根拠を二層に分ける。

1. **経路 algebra は実行時に厳密**: forward settling は R5B 表現（Bernstein、P3=P4=P5=Y、
   二進64比較のみの単調制御多角形証明）を production でも使い、証明失敗の候補は使わない。
2. **経路幾何は実行時サンプル検査＋オフライン証明済み集合**: 登録開始点では
   R5B→scalar→footprint の 3 段で `CERTIFIED_GEOMETRY_CANDIDATE_D3` 400,440 件
   （`docs/phase-4-blue-flag-body-results.md`）。実行時の任意開始点は既存 5m サンプル＋
   端点/極値での幾何 gate とし、区間証明を要求しない。
3. **閉ループ（traffic・予測・hold/return・優先権）は試験で受け入れ**: 事前登録した
   シナリオ fixture と Stage C（24 台・60 分）、および per-tick runtime monitor
   （world_to_track 収束・接地点 within-limits・接触・containment）。

**理由**: 閉ループ全体（任意の将来操舵/加速に対する到達可能集合）の区間証明は
完成時期を大きく遅らせる一方、観戦シミュレータの目的には試験＋監視で足りる。
最も危険な「経路そのものの逆戻り/はみ出し」は証明側に残す。

**変更されない**: CLAUDE.md §5 CRITICAL 不変条件、決定性、no-signal 時の bitwise 同一、
既存 Avoidance/Following/wake/envelope gate。過去の観測結果と失敗は保持する。

**後で挽回する方法**: runtime monitor の違反ログと Stage C 証拠を残し、
受け入れ根拠が「試験」である項目を契約に明記する。後日、オフライン区間証明器
（`blue_flag_scalar` / `body`）を実走行で選ばれた経路に適用して監査できる。

**置き換え**: `docs/phase-4-blue-flag-driver-contract.md` の「B2 凍結前に完全幾何証明・
到達可能不確実性の証明を要する」要件と、最終 B2 の独立 Sol review 要件
（実モデル確認不可）を、本 ADR と `docs/phase-4-blue-flag-b2-hybrid.md` の
bounded independent Opus review に置き換える。

## ADR-0009: Engagement は共有オブジェクトではなく各ドライバーの belief とする（Opus・2026-10-25）

**決定**: ARCHITECTURE §7 の `Engagement` 共有オブジェクトを、各 Driver が自分の遅延知覚
だけから作る `EngagementBelief` に置き換える。world レベルの `EngagementLog` は両者の
belief から毎 tick 読み取り専用で導出し、テレメトリ／将来の Director にのみ使い、
どのドライバーにも戻さない。

**理由**: §7 自身が「Attacker / Defender は独立に Perception を持つ（片方の誤認から接触が
創発しうる）」を要求しており、共有可変オブジェクトは一方の意図を他方へ漏らすため矛盾する。

**影響**: フェーズ名（Assess/Setup/Commit/Alongside/Resolve/Aborted）・遷移入力・能力値の
作用先は §7 のまま。契約: `docs/phase-5-engagement.md`。

## ADR-0010: 車種（性能）差を spec データで導入する（Opus・2026-10-26）

**決定**: 全車同一 `gt_proto_a` の前提をやめ、BoP 規模の性能差を持つ車両 spec
（`gt_proto_b/c/d`）を追加し、車ごとに自 spec の `RacingLine`/`SpeedProfile` を使う。
`sim-vehicle` は変更しない（データのみ）。単一 spec の World は従来とビット同一。

**理由**: 実レースでは同クラスでもエンジン・空力トリム・重量の違いで直線速度と加速が
異なる。同一性能車同士では直線追い抜きが物理的に成立しない（P5-2a/2b 証拠）ことは
シミュレータの再現度不足であり、能力値で v_max を変えることは ARCHITECTURE §6 で禁止。
ユーザー承認 2026-10-26。契約: `docs/phase-5-car-variation.md`。

## ADR-0011: 車間・接近の相互作用を単一モデルへ統合し、継ぎ足しを削除する（Opus・2026-10-27）

**決定**: Following 則・Pressure hold・F-1・Avoidance v_haz・pass 系の個別規則と 3 系統の
他車知覚を廃止し、単一の `TrafficView`（遅延 snapshot＋既存ノイズ）と、計画経路相対の
in-path 判定に基づく 1 つの縦方向相互作用則（RSS 安全上限＋lead への車間制御）へ置き換える。
Avoidance は横方向の緊急回避のみ、Engagement は Pressure のみを残し、追い抜きは
この基盤上で再設計する。履歴専用のテスト・観測コードは削除する（記録は git と docs/evidence）。

**理由**: ユーザー指示（2026-10-27「不必要な部分は完全に削除して、つぎはぎにならないよう、
トータルで見直して再設計」）。同じ安全目的の規則が 5 つ重なり、修正のたびに別所で
破綻した（Phase 5 で 6 回、R1 ヘアピン玉突き）。契約: `docs/interaction-model.md`。

## ADR-0012: 安全上限を先行車の予測挙動ベースにし、最悪想定は異常時のみとする（Opus・2026-10-28）

**決定**: 通常時の安全上限を、先行車の観測ペース×参照速度 profile から予測した軌跡に対し
予測 bumper 車間 1 m を保つ `v_P` とする。急減速・低速・スピン/停止・コース外を
異常として検出した車にだけ、従来の最悪想定 `v_S`（ADR-0011）と緊急回避を適用する。
Pressure の時間車間床と corner extra gap は削除する。

**理由**: 最悪想定は整列した追走に約 20 m 以上を強制し、接近戦と追い抜きを物理的に
不可能にしていた（P5-B 2 回不合格）。実ドライバーは共通のコーナーで先行車の減速を予測して
0.2〜0.3 s で追走する。ユーザー承認 2026-10-28。契約: `docs/predictive-safety.md`。

## ADR-0013: Phase 6A でタイヤ温度・摩耗と燃料を Vehicle 内状態として導入し、ドライバーは計器だけでグリップを推定する（Opus・2026-10-29）

**決定**: `sim-vehicle`/`sim-driver` の凍結を Phase 6A の範囲に限って解除する（APPROVED WITH NOTES）。
タイヤ（集中定数の温度・摩耗・グリップ係数 `g_i`、mu のみに作用）と燃料（質量・慣性・消費、燃料切れでトルク0）を
`VehicleState::consumables: Option<_>` として `Vehicle::step` 内でのみ更新する。ドライバーは
World が作る `DashReading`（車軸平均温度・燃料・スティント周回、量子化・1 Hz）と自車の挙動（スライド）
だけから `g_plan`/`m_plan` を推定し、`ProfileFamily`（グリップ×質量の速度 profile 格子）と
縮尺した envelope に使う。真の摩耗・グリップは読まない。consumables が `None` の経路はビット同一で、
6A では golden の再凍結を認めない。6B（ピット）・6C（戦略）は別契約。

**理由**: DRS のない GT レースでは、順位変動の主因はスティント内のペース変化（M6）と
ピット戦略（M7）である（`docs/phase-5-overtaking-study.md` §1）。追い抜き commit は保留中で、
ペース差の源が必要。実車も TPMS・燃料計という計器でしか状態を知らない。契約: `docs/phase-6-tyres-fuel.md`。

**Amendment 1（Opus・2026-11-03, APPROVED WITH NOTES）**: g_prior は車軸ごとの f_T の最小値、スライド判定は |beta|>7° 持続 0.15 s、較正は高温側車軸 95±3 C＋安定性ゲート、熱モデル構造は不変、stop rule 非該当。`docs/phase-6-tyres-fuel.md` §11。

**Amendment 2（Opus・2026-11-03, APPROVED WITH NOTES）**: 静的輪荷重比のタイヤサイズ係数 s_i で C_th・h・摩耗体積を按分、C_th/h を2倍に再アンカー（較正は eta_heat・k_wear のみ）、スライド判定は横誤差枝を廃止し |beta|>10° 持続 0.15 s、S1 を定グリップ compound で先行、stop rule 非該当。`docs/phase-6-tyres-fuel.md` §12。

**Amendment 2b（Opus・2026-11-03, APPROVED）**: s_i は静的輪荷重＋v_ref=50 m/s の空力ダウンフォース（spec の前後配分）による設計荷重比。閾値 1.23・spread 15 C・falsifier 定数は不変、不足なら Opus へ戻す。`docs/phase-6-tyres-fuel.md` §12b。

**Amendment 2c（Opus・2026-11-03, APPROVED）**: k_wear は最摩耗輪 w(60 min)=0.75±0.03 で較正（max≤0.80 維持、4輪平均は ≥0.40 の報告値）。左右差は方向性サーキットの実挙動でモデル不変。S1 は較正値で元の基準のまま判定、stop rule 0。`docs/phase-6-tyres-fuel.md` §12c。

**Amendment 3（Opus・2026-11-03, APPROVED WITH NOTES・stop-rule failure 1 の唯一の amendment）**: 摩耗スケールを厳密に再アンカー（k_wear 0.905e-8、d_w 0.20、cliff 0.80 据置＝ダブルスティント寿命、cliff 前のグリップ軌跡はビット一致）、タイヤモデル無しでも燃料計から m_plan を形成（g_plan 1.0）、per-wheel TPMS は診断 D2 の判定時のみ、run-1 コードで R1 を読み取り専用再走（D1 摩耗 cliff / D2 1周目逸脱）してから実装、F4 の 75 C 到達は情報化し安全ゲート F4'、F7 摩耗ゲート max≤0.50/mean≥0.20、A6 は全周ハーネス A6'（w0 0.55, stint 83）に再設計、全フィクスチャを1回再走。run 2 の失敗はユーザーへ。`docs/phase-6-tyres-fuel.md` §13。

**Amendment 3 revision §13b（Opus・2026-11-03, APPROVED WITH NOTES）**: D2 は信念起因を否定（(C) 廃止）。D1 では全16件で右後輪の熱・摩耗暴走（106–143 C、wake 1.0）が cliff と >150 C に先行し、(A) では止まらない。原因は未証明のため (A)(B)(E) は維持し、他は実装しない。読み取り専用診断 D3a（ソロ100分）・D3b（R1 全車の車輪別ラップ表、P_slip 縦横分解）・D3c（1周目の4構成比較）を先行し、救済策は §13c で決める。カウンタは 1 のまま。`docs/phase-6-tyres-fuel.md` §13b。

**Amendment 3 fix §13c（Opus・2026-11-03, APPROVED WITH NOTES）**: 終盤崩壊も1周目逸脱も、ブレーキング/ターンインでの後軸飽和という同じ機構（後軸は高温・摩耗、1周目は冷間＋重燃料。wake/Engagement は原因でない）。ドライバー信念にウィンドウ不確かさマージン (W) を追加: g_plan = clamp(c_feel·g_prior − 0.01 − u, 0.60, 1.00)、u = 1 − min_axle f_T（係数1、自由スカラー無し）。(A)(B)(E) 維持、(C) 廃止。run 2 前の falsifier: (A) の厳密半減、(B)(W) の単体テスト、held-out シード（0x5C00_0002 / 0x4900_0002）の開発レース3本で基準1・5、最高温輪 ≤115 C、最摩耗輪 <0.80、run-1 シードの tick 6000 までで 1 m 超逸脱 0（覗き見を開示）。不合格なら Opus へ戻す。`docs/phase-6-tyres-fuel.md` §13c。

**Amendment 3 ruling §13d（Opus・2026-11-03, APPROVED WITH NOTES）**: 開発レースの残差（1レース2件、1つのコーナー出口でのコースアウト→REJOIN）は実レース相当の低頻度ミスとして (a) を採用し、(b) の局所修正は dev データへの当て込みとして却下。6A レースに限り基準1を 1a 完全性（ゼロ許容）と 1b 逸脱エピソード（1レース ≤6件、各60 s以内に復帰、終了時の取り残し 0）に分割。Phase 4/5 の off-path レースは従来どおり。既存 dev ログで 1b を評価して合格すれば run-2 事前登録をコミットする。1b はデータを見た後の受入変更として明記し、ユーザーへ報告する。`docs/phase-6-tyres-fuel.md` §13d。

**Phase 6A クローズ（ユーザー判断・2026-11-04）**: stop rule の失敗 2 回目のあと、ACCEPTED WITH NOTES で閉じる。1 人走行 fixture と R2 は合格、R1 と mixed は条件付きとして記録し再調整しない。次は REJOIN 修正と 6B（ピット）を 1 つずつ進め、6B の受け入れで R1/R2/mixed を走らせ直す。結果: `docs/phase-6a-fixtures-results-run2.md`。

## ADR-0014: REJOIN は車全体がコース外に出たときだけ始め、復帰判定を時間ギャップにして待ちに上限を設ける（Opus・2026-11-04）

**決定**: `sim-driver` の凍結を `rejoin.rs` と `driver.rs` の接続部に限って解除する（APPROVED WITH NOTES）。
開始は四隅すべてがリミット外、または従来のスピン条件のみとする。15 m/s 超では Controller の操舵のままブレーキ 0.30 以下で減速し、
15 m/s 以下で復帰則へ渡す。ゲート T は 150 m 固定をやめ、`25 m + h(τ)·接近速度`（上限 150 m、h は 25 s で 3 s → 1 s）とし、連続待ちは 45 s 以内。
駆動輪の滑り速度によるトラクション制限（下限 0.30）と、停止時のスタック脱出（直進・1 速）を入れる。出力は制御入力のみ（原則 1）。
スタック脱出は読み取り専用の診断 D1 が原因を確認してから実装する。順序は REJOIN が先、6B が後。

**理由**: 調査で、取り残された車は待っているのではなく、芝から砂利へ変わる s≈2383 の 7〜15 m 先で停止していると分かった（mixed 車 22 は s≈2392 に 1000 s 以上）。
ゲート T は車を芝の上で走らせ続けて砂利まで運ぶが、速度は下げないので停止の原因そのものはコードだけでは確定できない。
小さな逸脱の拡大は、26〜30 m/s で 10 m/s 上限と低速用の操舵則へ切り替わるために始まる。実際のレースでは数 cm のはみ出しはそのまま走り続ける。
R1 の終盤基準はタイヤ交換がないと判定できないため 6B の受け入れで判定する。契約: `docs/rejoin-fix.md`。

**Amendment 1（Opus・2026-11-04, APPROVED WITH NOTES）**: G0 で一定スロットルは後輪が暴走して脱出できないと判明したため、下限方式をやめ、スロットルによるスリップ速度制御（範囲 0.10〜0.50）に置き換える。設計下限は g 0.75 に緩和（g 0.60 は報告のみ）。リタイアや回収はこの修正に入れず、限定的な DNF の可否はユーザー判断とし、作業は止めない。§3.1〜3.3 のパッチは維持。読み取り専用 D2 と G0' を先行する。stop rule カウンタは 0。`docs/rejoin-fix.md` §8。

**Amendment 2（Opus・2026-11-04, APPROVED WITH NOTES）**: G0' の不合格は §8.1 の調整則が原因（上限 0.10 への急降下で車を自ら止めていた）。前輪の -700 N は砂利の転がり抵抗で、`sim-vehicle` の凍結解除は却下。調整則を保持トルク以上に保つ形（下限 0.32、目標 σ* = max(2.0, 0.30 v)、下降 0.01、上昇 0.004、ランプ開始）に改め、Unstick の 5 s 終了を削除する。G0'' が不合格ならユーザーへ（g 0.9 未満の車の砂利での停止を 6B の DNF で閉じるかの判断）。stop rule カウンタは 0。`docs/rejoin-fix.md` §9。

**Amendment 3（Opus・2026-11-04, APPROVED WITH NOTES）**: G0'' 不合格後のユーザー判断: 砂利で止まった車はそのまま残してよく、6B で DNF とする。§8・§9 の調整則は削除し、調整則の設計を打ち切る。砂利上ではブレーキ 0、走行中は固定指令（スロットル 0.5、クラッチ 0.3、1 速）、動かなくなったら固定スロットル 0.32 を試し、それでも出られなければ Beached（ブレーキ 1.0 で停止を保持し、DNF 候補として報告）。芝と縁石では脱出を必須とする。「取り残しなし」を再定義し、受け入れ表を更新。g 0.90 以上での Beached は不合格。stop rule カウンタは 0。`docs/rejoin-fix.md` §10。

**Amendment 4（Opus・2026-11-05, APPROVED WITH NOTES・stop-rule failure 1 の唯一の amendment）**: フィクスチャ定義のみの変更で、挙動は変えない。F-TOUCH の配置検査はリリース時点の検査に置き換え、再走なしで合格扱い。S1・S2・F-DENSE の開始を D1 の静止状態（s 2388.65、psi -113°、フルロック）に変更し、旧コードでの実行は 1 回だけ。旧コードでも脱出するものは非判別として残し、取り残しの判別はレースで行う。F-BEACH はブロッカーで Beached を強制する形に再定義。次の失敗はユーザーへ。カウンタは 1。`docs/rejoin-fix.md` §11。

## ADR-0015: Phase 6B のピットレーンは本コースの (s, t) で別アセットとして定義し、車は既存ドライバーのままピット用の走行計画へ乗り換える（Opus・2026-11-05）

**決定**: ピットレーンを本コースの `(s, t)` で定義する別アセットとする（`s` の写像は恒等で、周回・順位は変更不要）。路面はオーバーレイで、アタッチしなければトラックはビット同一。車はピットコール中だけピット用の corridor / trajectory / speed profile / family を受け取り、既存の Driver がそのまま走る。サービスは `Vehicle::step` 内で静止中のみ進む。レース管理は sim-race に置き、配線層で接続する。違反は記録して判定するが順位には反映しない。Beached は `RaceControl::retire` で DNF にする。契約: `docs/phase-6b-pits.md`。

**理由**: 専用の経路追従を作ると追従・安全・グリップ推定を複製することになる。既存層を流用すれば、レーン内の追従もそのまま働く。ピットなしの経路はビット同一に保てる。

## ADR-0016: Phase 6C の戦略は sim-race の純粋なロジックとし、公開タイミングと自車の計器だけを読み、ボックスコールと pace のバイアスだけを出す（Opus・2026-11-06）

**決定**: 各車の戦略は `sim-race/src/strategy.rs` に置き、`World` も `Vehicle` も知らない。入力は公開タイミング（周回、通過 tick、ピット滞在、停止済み、リタイア）と自車の `stint_laps` だけで、型の上で真値が入らない。出力は `StrategyCall { box_this_lap, pace_mode }` で、ボックスは `PitControl` の既存のコール経路へ、pace_mode は `Driver::set_pace_bias` で既存の `pace` へのバイアスとして渡す。乱数は開始時に原因（計画ラップ、積極性）へ 1 回だけ。契約: `docs/phase-6c-strategy.md`。

**理由**: 探索でアンダーカットは物理から既に出ると分かった（3 周差で約 3 s、後半に一部戻る）ので、モデルの変更は不要。不変条件 1、4、8 を構造で守れて、戦略なしの経路はビット同一に保てる。

## ADR-0017: UE アプリを、GameMode が値で持つ部品に分け、部品の向きと大きさを CI で見張る（Opus・2026-12-26）

- **Date**: 2026-12-26
- **Status**: ACCEPTED（設計の点検: 別の Opus、APPROVED WITH NOTES。ユーザーが分割を依頼）

### Current State
`RaceSpectatorGameMode.cpp` は 7,221 行。再生、カメラ、ディレクター、HUD、ガレージ、音のつなぎ、試験、報告が 1 つのクラスにあり、どの関数からも全部の状態を書けた。起動オプションは 70 か所以上で別々に読み、同じ条件（コースの判定など）が最大 13 か所に写されていた。

### Problem
どこを変えるとどこが動くかが読めず、機能を足すたびに 1 つのファイルが伸びた。複数の作業が同じファイルを変え、衝突した。

### Requirements
見た目・音・レースの結果・操作・保存するファイルを変えない。毎フレームの順番を変えない。1 つの役割は 1 つの場所。戻りを機械で見つける。検査が普段の作業を止めない。

### Alternatives
1. GameMode が値で持つ普通の C++ クラス（採用）
2. `UActorComponent`
3. `UWorldSubsystem`
4. ファイルだけを分け、クラスは 1 つのまま（2026-12-23 の計画 A-1 の前半）

### Pros
作る時と消える時が今と同じ。自分の Tick を持てないので、順番が 1 か所に残る。`UPROPERTY` が増えず、ガベージコレクションの形が変わらない。段の番号だけで、向きを検査できる。

### Cons
部品どうしは GameMode を通して触れるので、向きはコンパイラではなく検査が守る。強い参照が要る物は GameMode に残る。

### Migration Cost
26 の部品へ、1 つずつ「移すだけ」のコミット。書き換えはスクリプトで行い、1 つごとに S1〜S4 のダイジェスト、カメラの記録、自己テスト、画面を確かめた。

### Migration Risk
1 コマの順番の違い。`tools/diagnostics/visual_check/app_checks.py flow` が、カットの列とカメラの位置を 1 文字も違わないことで見る。

### Expected Benefit
GameMode は約 410 行。役割ごとに読め、別々の作業が別々のファイルを触れる。計算だけの部分は UE なしで試験できる。

### Recommendation
案 1。2 と 3 は、それぞれが Tick と寿命を持ち、順番と片付けの順が散らばる。4 は状態を誰でも書ける問題が残る。
正本は [docs/ue-architecture.md](docs/ue-architecture.md)、見張りは `tools/check_ue_structure.py`。

## ADR-0018: レースの構成を 1 件のデータにし、Pb2Config と顔ぶれへの写しを Rust に置く（2026-12-27）

- **Date**: 2026-12-27
- **Status**: ACCEPTED（設計の点検: 別の Opus、1 回目 REJECTED、直して APPROVED WITH NOTES）

### Current State
レースの形は、UE の `StartRace`、起動オプション、FFI の `config_from_setup`、`RaceSession` の中の 5・8 周の分かれ道に分かれて決まる。画面で選べるのはクラス、5 / 8 周、天気、ダメージ、シリーズだけで、保存されない。

### Decision
構成 1 件（`RaceSetup`）を画面・保存・起動オプションの共通の入口にする。`Pb2Config` と車の顔ぶれへの写しと、選べない組み合わせの検査は、Rust の `sim_session::race_setup` の純粋な関数に置く。FFI は新しい構造体と関数を足し、今の形は変えない。

### Alternatives
- 写しを UE に置く: 「今の製品と 1 ビットも違わない」をレースなしで試験できず、選べない判定が 2 か所になる。
- `SimRaceSetup` を広げる: 今の呼び出し元と 32 バイトの約束が壊れる。

### Consequences
項目を足すときは表・登録表・構造体の末尾に 1 行ずつ。詳しくは `docs/race-setup/2026-12-27/DESIGN-CONTRACT.md`。

## ADR-0019: ドライバーの個性は人物（名前の pool 番号）に固定し、sim が抽選と座る順を持つ（Sonnet 案・Opus の独立点検は注意つきで承認・2026-12-28）

能力値は車の番号ごとに作り、名前は UE が別に抽選していたため、「この人は攻める」と言える根拠が無かった。人物ごとに 6 つの型を表で固定し、その値を `DriverModel` としてその人が乗る車に渡す。名前の抽選（`RaceRoster::Build`）は Rust に写し、UE はレースを作る前にハンドルの要らない関数で「車ごとの人物と型」を読む。走りの判断は作らず、今ある判断と走行の刷新が読む値だけを変える。スイッチ（`Pb2Config::personas`）が off なら今と 1 ビットも違わない。採らなかった案: UE の抽選を sim に渡し返す（乗る車が予選順で決まるので、人物の値を知る側が座る順を決める必要がある）、`SimRaceSetup` に欄を足す（今の形を変えない決まり）。契約は `docs/personality/2026-12-27/DESIGN-CONTRACT.md`。

## ADR-0020: レースを保存した tick から新規セッションとして復元する

- **Date** 2026-12-28
- **Status** ACCEPTED（独立レビュー APPROVED。legacy の長い検証は 9,000 tick まで）

### Current State

レース検証は tick 0 から対象場面まで計算する。画面のシークは計算済みの再生記録を移動する。車・ドライバー・レース管制の内部状態は各クレートが所有する。

### Problem

中盤の数十秒を確認するたびに、先行する周回を再計算する。試験の待ち時間を減らしながら、続きの状態と製品プリセットの結果を全桁で検証する。

### Requirements

tick 境界で保存し、同じ構築入力・コード・設定の下で新規セッションに復元する。再開直後から毎 tick の観測と内部指紋が一致し、往復の保存バイトも一致すること。異なる環境への持ち込みは明示し、厳密ゲートから除外する。

### Alternatives

1. 所有クレートが保存対象を列挙し、決定的な表現から新規セッションを構築する（採用）。
2. 元のシードと操作列を再実行する。状態の検証はできるが、場面までの計算が残る。
3. プロセスやメモリ配置を保存する。参照・キャッシュ・ワーカーの寿命を含むため、対象の境界を明示できない。

### Pros

物理状態の所有者が変わらず、フィールドを追加したときに保存可否の決定をビルドで要求できる。24台のピットや判断の履歴を含めて実験を再開できる。

### Cons

形式の ID 管理、オーナーごとの網羅性検査、コードと素材の同一性記録が要る。

### Migration Cost

読み出しと構築を小さなコミットに分け、メモリ、ファイル、検証の道具の順に追加する。

### Migration Risk

遅延リングや次 tick に観測される値の漏れと、古い保存の誤使用。毎 tick の比較、列挙の網羅性、厳密・持ち込みの区分と負の試験で確認する。

### Expected Benefit

7周目付近の30秒の例では、計算量をおよそ17〜23分の1にする見込み。実際のI/Oを含む効果は第4段で測る。

### Recommendation

案1。復元 API、保存形式、互換性検査、段ごとの受け入れの正本は [Design Contract](docs/snapshot/2026-12-28/DESIGN-CONTRACT.md)。

## ADR-0021: タイヤ・燃料作戦を任意スイッチと公開情報の契約で統合する

- **Date**: 2026-12-29
- **Status**: ACCEPTED（KJ承認の既定OFF、不確実な実戦条件は既知の限界として明記）

### Current State
旧全車共通コンパウンド・義務ピットと短レースの燃料スケール。OFFの既存挙動とABIを保つ。

### Problem
コンパウンドの選択・攻め/温存・実際の交換をチームの作戦として可視化できず、強制同周ピットの渋滞を真の作戦と混同しやすい。

### Requirements
公開タイミングと自車状態のみ、物理式変更なし、合法な窓と燃料・最大3回、15周以上義務時2種、additive ABI10、実際の事実に基づく表示・実況、既定OFFで7 digest一致。安全は既存走行課題と分離。KJ承認ON+3% step時・HUD+.1ms・メモリ+5%。

### Alternatives
A: 既存規則を維持しONだけ車ごとのrecipeとTeamStrategyV2を追加。B: 旧規則を全面置換。C: 画面だけ作戦を演出。

### Pros
Aは実際の物理と順位、明示スイッチ、検証可能なイベントを両立する。退避・snapshot・旧ABI互換性を確保。

### Cons
短距離の同種タイヤ選択は合理的、追加ピットが常に得にはならない。公開gapが不明な場合の実況は保守的。複数seed/全種の実戦効果には未検証範囲がある。

### Migration Cost
新5recipe、sim-session/core/race/vehicleの承認範囲、FFI追加、UE/音声8本。既存recipe/物理/モデルを再作成しない。

### Migration Risk
誤ったタイヤID・給油期限・seek時の未来情報・同周固定対照・不要なPush。実際の履歴境界とON/OFF証明、actor同値fixture、独立監査で抑制。既存の物理走行リスクは未解決。

### Expected Benefit
戦略の順位効果を実際に観測できる。最新代表GT3/F1各24完走、実HUD/音声・旧7 digest一致、計算性能はKJ承認予算内。

### Recommendation
Aを採用、既定OFF。感度/安全の全シード保証とは区別して公開、必要時は原因台帳の証拠を再利用する。[設計契約](docs/strategy/2026-12-29/10-design-contract.md)、[最終検証](docs/strategy/2026-12-29/50-final.md)。
