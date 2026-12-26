# Road Sport に市販車4台を足すプロンプト（296 GTB・765LT・Revuelto・1970 Charger R/T）

2026-12-24 作成。Claude Code、Codex、そのほかのコーディング用 AI のどれに貼っても同じように動くように書いた共通版（ツールごとの版は作らない）。作り方は、市販車13台の作り直し（[DESIGN-CONTRACT.md](../measurements/DESIGN-CONTRACT.md)、`tools/road_sculpt/`）と同じ「写真で校正して測りながら作る」方式に合わせた。

足す車:

| 順番 | id（spec 名） | 車 | 年式・グレード |
|---|---|---|---|
| 1 | `road_296gtb` | Ferrari 296 GTB | 2022年〜の標準車（Assetto Fiorano パッケージではない、Spider・Speciale ではない） |
| 2 | `road_765lt` | McLaren 765LT Coupé | 2020〜2022年のクーペ（Spider ではない） |
| 3 | `road_revuelto` | Lamborghini Revuelto | 2024年〜の標準車（SV ではない） |
| 4 | `road_charger70` | 1970 Dodge Charger R/T | 外観は映画『ワイルド・スピード』（2001年）のドミニクの車。出力も劇中の「900馬力」（KJ の指示、2026-12-24） |

勧める進め方は、まず 296 GTB 1台を最後まで（諸元・グリッド・外装・室内・音・メニュー・確認）通し、結果を見てから残り3台に進むこと。296 GTB は MC20 と同じミッドシップ・左ハンドル・8速 DCT で、既存の手順と部品をいちばん流用しやすい。

## 渡し方
1. KJPC で、使うコーディング用 AI（Claude Code、Codex など）を Racing の作業フォルダで起動する。描画のビルド（UE）と確かめは KJPC でしかできないので、クラウド上で動く版は使わない。
2. 下の「プロンプト」の節の中身（```text から ``` の間）を、最初のメッセージとしてそのまま貼る。ブランチ作りと資料の読み込みは、AI が「最初にすること」で自分でする。
3. 貼る前に、プロンプトの先頭にある「KJ が決めること（既定値）」を見て、変えたいところがあれば書き換える。何も変えなければ既定値で進む。
4. AI が止まって聞いてきたら答える。止まるのは、コミットしていない変更が見つかったとき、コードを変える前に Design Contract を見せたとき、296 GTB 1台が終わって報告したとき（残り3台に進むかを返す）、全車の最後。ほかに、合格基準を緩めるとき、不合格のまま受け入れるとき、凍結範囲や Design Contract の外に及ぶ修正が要るときも聞いてくる。

## このプロンプトで既存の結果が変わるところ（先に知っておくこと）
- **Road Sport のレース結果は変わる。** 24台の枠に入る車種が13から17に増えるので、スロットごとの車（`ROAD_GRID`）と遅い順の並びが変わる。同じ seed でも Road Sport の順位・ラップタイム・追い越しは前と同じにならない。これは足す以上避けられないので、プロンプトでは「市販車の digest（road、road_rain）は変わる。新しい値を記録する」と扱う。
- **Road Sport 以外の結果は1ビットも変えない。** GT 混走 5周、GT3 5周・8周・雨、旧基準の digest が、各段階の前後で一致することを合格条件にした（監査 2026-12-21 と同じ測り方。測るプログラムはプロンプトに入れてある）。
- **既存13台の見た目は変えない。** 起動時のメッシュダンプ（`-SimAppRoadMeshDump`）で、既存13台のメッシュが段階の前後でバイト単位で同じことを確かめる。車種番号で書き分けている箇所（`Family>=7` など）を直すときに、既存車の形が変わらないようにするため。
- **既存13台の spec ファイルの値は変えない。**
- **1レースに出る車の種類が増えるので、描画の負荷は少し上がる見込み。** 24台中で別々の車体が17種類になる。Road Sport 24台の frame p50/p95 を前後で測って報告する（合否の基準にはせず、+0.5 ms を超えたら報告で目立たせる）。
- **凍結クレート（crates/sim-vehicle/**、crates/sim-driver/**）は変えない。** 前回 4台を足したとき（`a0d28a9d`）は sim-vehicle のテスト表に行を足したが、今回は sim-session 側のテストで同じことを確かめ、sim-vehicle に触る必要が出たら止まって聞く。
- **Charger は劇中の「900馬力」にする（KJ の指示）。** この値は映画の台詞で、測った値ではない（撮影で走ったスタント車は普通のダッジのエンジンだった）。そこで出力は 900 hp（約 671 kW）を最高出力とし、トルク曲線・回転数・ギアは推定で作る。推定の出発点は、最高出力 671 kW/6,500 rpm、最大トルク 約 1,150 Nm/4,500 rpm、リミッター 7,000 rpm（スーパーチャージャー付きの大排気量 V8 の形）。重量は 1970 R/T の 1,760 kg のまま。これで重さあたりの出力は約 0.38 kW/kg になり、296 GTB・765LT・Revuelto（約 0.41〜0.42）に近く、Camaro ZL1 1LE（約 0.28）より大きい。最高速は、当時の4速（4速 1.00）と最終減速比 3.54、F70-15 相当のタイヤなら 7,000 rpm で約 250 km/h のギア止まりになる見込み（空気抵抗だけなら約 360 km/h まで出る計算）。低いギアでは後輪が空転するほどの力があり、ブレーキと古いタイヤが弱いので、ラップタイムがどこに来るかは測るまで分からない。**工場出荷の 426 Hemi（425 hp）なら Charger はいちばん遅く先頭に並ぶはずだったが、900馬力では遅い順の中ほどか後ろ寄りに入る可能性があり、スタートの並びと「2台出る車種」が変わる。** 並びは road_clean_pace で測った順で決める（ほかの車と同じ）。
- 実車にあって今の物理モデルに無いもの（ハイブリッドの電池残量、Revuelto の前輪モーターと4輪操舵）は、モデルを変えずに近似する。近似の中身は spec の注記と docs/road-class.md に書く。

## 調べた諸元の出発点（AI は出典を自分で確かめ直す）

| | 296 GTB | 765LT Coupé | Revuelto | 1970 Charger R/T（426 Hemi・4速MT） |
|---|---|---|---|---|
| 全長・全幅・全高 mm | 4,565・1,958・1,187 | 4,600・1,930（ミラー除く）・1,157 | 4,947・2,033・1,160 | 5,296・1,946・1,346 |
| ホイールベース mm | 2,600 | 2,670 | 2,779 | 2,972 |
| トレッド 前/後 mm | 1,665 / 1,632 | 1,656 / 1,612（接地面中心） | 1,720 / 1,701 | 1,516 / 1,504 |
| 重量 | 乾燥 1,470 kg（軽量オプション込み） | 最軽量乾燥 1,229 kg、DIN 1,339 kg | 乾燥 1,772 kg | 車両重量 1,760 kg |
| 前後配分 | 40.5 : 59.5 | 未公表 | 44 : 56 | 未確認 |
| エンジン | 120° V6 ツインターボ 2,992 cc、663 cv、740 Nm/6,250 rpm、最高 8,500 rpm | V8 ツインターボ 3,994 cc、765 PS/7,500 rpm、800 Nm/5,500 rpm | V12 自然吸気 6,499 cc、825 cv/9,250 rpm、725 Nm/6,750 rpm、リミッター 9,500 rpm | V8 426 Hemi 6,974 cc、425 hp（グロス）/5,000 rpm、664 Nm/4,000 rpm |
| 電動 | MGU-K 122 kW・315 Nm、合計 830 cv（610 kW）/8,000 rpm | なし | 前輪モーター2基＋変速機側1基、合計 1,015 cv | なし |
| 変速機・駆動 | 8速 DCT、後輪 | 7速 SSG、後輪 | 8速 DCT（横置き）、4輪（前は電動） | 4速 MT、後輪 |
| タイヤ 前/後 | 245/35 ZR20、305/35 ZR20 | 245/35 R19、305/30 R20 | 265/35 ZR20、345/30 ZR21（標準） | F70-15（当時） |
| ブレーキ 前/後 | 398 / 360 mm | 390 / 380 mm（カーボンセラミック） | 410 / 390 mm | ドラム 279 mm（前ディスクはオプション） |
| 公表性能 | 0-100 2.9 s、0-200 7.3 s、>330 km/h | 0-100 2.8 s、0-200 7.2 s、330 km/h | 0-100 2.5 s、350 km/h | — |

出典（2026-12-24 に読んだもの）: [Ferrari 公式 296 GTB](https://corporate.ferrari.com/en/296-gtb-defining-fun-drive)、[McLaren 765LT プレスリリース](https://assets.documentcloud.org/documents/6793113/McLaren-765LT-Coupe-Press-Release.pdf)、[auto-data.net の Revuelto](https://www.auto-data.net/en/lamborghini-revuelto-lb744-6.5-v12-1015hp-plug-in-hybrid-4wd-dct-48341)（第三者。個々のモーター値は合計と合わないので使わない）、[The Drive の Revuelto 記事](https://www.thedrive.com/news/the-lamborghini-revuelto-is-a-1001-hp-9500-rpm-hybrid-v12-aventador-replacement)（44:56、1,051 lb-ft 合計）、[ultimatespecs の 1970 Charger R/T 426 Hemi 4速](https://www.ultimatespecs.com/fr/car-specs/Dodge/132370/Dodge-Charger-R-T-(XS29)-1970-426-V8-Hemi-4-speed.html)（第三者）。映画の車について: [Hagerty](https://www.hagerty.com/media/?p=154544)（1作目の撮影用エンジンは 392 Hemi を 445 ci にしたもの、6-71 スーパーチャージャーとバグキャッチャー、劇中の台詞は「900馬力」、スタント車は普通のダッジのエンジン）、[Motor1](https://www.motor1.com/news/713352/dom-charger-fast-furious-fake-supercharger/)（ボンネットから出たスーパーチャージャーは飾りで、エンジンにつながっていなかった）。

Revuelto はメーカーのメディアサイトの諸元ページがこの環境から開けなかった。KJPC の AI が Lamborghini 公式の数値で確かめ直す。

参照写真の一覧は [README-ADD4.md](README-ADD4.md) と [references-add4.json](references-add4.json)（2026-12-24 作成、同じ日にブラウザで写真を1枚ずつ開いて選び直した）。正面・真横・真後ろは4台とも3方向ずつ目で確かめてある。足りないのは各車の真上と、2001年の映画の Charger そのものの写真。

## プロンプト

```text
Racing リポジトリ（github.com/oh12kj-dot/Racing）の Road Sport クラスに、市販車を4台足してください。足す順に Ferrari 296 GTB、McLaren 765LT Coupé、Lamborghini Revuelto、1970 Dodge Charger R/T です。1台ごとに、物理の諸元（spec）、スタートの並び、外装（実車の写真で校正して測りながら作る）、室内とメーター、エンジン音、メニューとガレージの表示まで、今の13台と同じところまで仕上げます。

まず Ferrari 296 GTB 1台だけを、下の「1台ごとの手順」の最後まで仕上げてください。仕上がったら、残り3台に進む前に一度止まって報告してください。これはユーザー（KJ）の指示なので、CLAUDE.md の「次の明確な作業へ自動で進む」より優先します。報告を見た KJ が続けるよう言ったら、765LT、Revuelto、Charger の順に1台ずつ進め、全車の最後にもう一度止まって報告してください。

## KJ が決めること（既定値。KJ が書き換えていなければこのとおりに進める）
1. ロゴと車名: 今の13台と同じく、実在のメーカー名とロゴを使う（フェラーリの跳ね馬の盾と FERRARI 文字、マクラーレンのスピードマーク、ランボルギーニの牛の盾と文字、ダッジの CHARGER と R/T のバッジ）。表示名は「Ferrari 296 GTB」「McLaren 765LT」「Lamborghini Revuelto」「Dodge Charger R/T 1970」。
2. Charger の見た目: 映画『ワイルド・スピード』1作目（2001年）のドミニクの車の形に合わせる。黒の塗装、ボンネットを突き抜けたスーパーチャージャーとバグキャッチャー（吸気口）、黒いグリル。ただし映画の題名、登場人物の名前、映画会社のロゴやステッカーは、車体にも表示名にも入れない（実車の部品とダッジのバッジだけ）。
3. Charger の物理: 劇中の台詞の「900馬力」にする（KJ の指示、2026-12-24）。最高出力 900 hp（約 671 kW）は台詞の値で、トルク曲線・回転数・ギア・タイヤ・ブレーキは推定で作る（下の「物理の諸元」の Charger の項）。スーパーチャージャーは働いているものとして扱い、音にも入れる。推定であること、台詞の値であることを spec の注記、docs/road-class.md、報告に書く。工場出荷の 426 Hemi（425 hp グロス、664 Nm）にしたいときは、この行をそう書き換える。
4. Charger の色: 他の車はパレットの色で塗られるが、Charger はどのスロットでも黒（つや有り）に固定する。
5. スタートの並び（24台の枠の配り方）: 車種の数を N とすると、24 − N 車種が2台、残りが1台。遅い順に測って、遅い方から 24 − N 車種を2台にする（296 GTB を足した段階は N=14 で10車種が2台、4台そろうと N=17 で7車種が2台）。どの車種も必ず1台以上出る。
6. ハンドル位置: 4台とも左ハンドル。
7. 296 GTB は標準車（Assetto Fiorano なし）、765LT はクーペ、Revuelto は 2024年の標準車（SV なし、ホイールは標準の 20/21 インチ）、Charger は 1970年 R/T。

## 最初にすること（準備は自分で行う。KJ はこのプロンプトを貼るだけ）
1. 今開いているフォルダが Racing の作業ツリーか確かめる（`git remote -v` に github.com/oh12kj-dot/Racing があること）。違えば KJPC の中で Racing の作業ツリーを探して、そこで作業する。見つからなければ止まって、どのフォルダか KJ に聞く。
2. `git status` で、コミットしていない変更や途中のマージ・リベースがないか確かめる。あれば何も変えずに止まり、変更のあるファイルの一覧を KJ に報告する（消したり退避したりしない）。
3. `py -I tools/clean_workspaces.py check` を実行し、FAIL があれば CLAUDE.md の規則どおり容量を是正してから進める。
4. `git fetch origin` のあと、`git checkout -b road-add4-<今日の日付 YYYYMMDD> origin/master` で作業用のブランチを作る（同じ名前があれば末尾に -2 などを付ける）。続けて `git fetch origin road-add4-prompt-2026-12-24` と `git checkout origin/road-add4-prompt-2026-12-24 -- docs/car-references/add4/` で、参照写真の一覧（references-add4.json、README-ADD4.md）とこのプロンプトを作業ブランチに取り込み、最初のコミットにする。master へのマージ、master への push、配布版（dist/）やデスクトップのショートカットの変更はしない。作業ブランチを origin へ push するのは、KJ が言ったときだけ。
5. 写真の保存、測定、ビルド、テストは自分で行う。KJ に手作業を頼まない。KJ に返事をもらうのは、このプロンプトで止まると書いたところだけ。

## 最初に読むもの
1. CLAUDE.md、HANDOFF.md、TODO.md の「既知の失敗テスト」、TESTING.md。このリポジトリには AGENTS.md がないので、CLAUDE.md をこの作業の規則として読み、守る。凍結範囲、CRITICAL の不変条件（5節）、座標系（6節）、テスト、stop rule（4節）、環境の落とし穴（py を使う、clean_workspaces など）は、このプロンプトより優先する。ただし Opus と Sonnet の役割分担は、下の「役割の読み替え」に従う。グローバル規則（~/.claude/CLAUDE.md）は読めなくてよい。
2. docs/road-class.md（13台の表、遅い順の決め方、諸元の書き方、近似の書き方）と assets/vehicles/road_*.spec.json（特に road_mc20、road_db11、road_r8、road_gtr、road_camaro_zl1）。
3. docs/car-references/add4/README-ADD4.md と references-add4.json（4台の参照写真の一覧。ここから始める）。docs/car-references/measurements/DESIGN-CONTRACT.md（外装の作り直しの合格基準と撮り方）と、measurements/mc20/、db11/、civic/ の notes.md と sources.csv（写真の集め方と記録の書き方の手本）。
4. tools/road_sculpt/ の sculpt.py、calib.py、run_calib.py、export.py、try_car.py、render.py と、mc20.py・picks_mc20.py（1台分の手本）。tools/check_road_sculpt.py。
5. 車種を足すと手が入るファイル（前回 4台を足したコミット `a0d28a9d` と、外装を作り直したコミット `1def4ea6` の差分も読む）:
   - Rust: crates/sim-session/src/lib.rs（ROAD_FAMILY_COUNT、ROAD_GRID、include_str の並び）、crates/sim-session/src/pit_timing_tests.rs（名前・ホイールベース・期待する並び・台数）、crates/sim-session/examples/road_clean_pace.rs と road_launch_pace.rs、crates/sim-ffi（sim_road_family_for_slot のテスト）。
   - 配布: tools/ue_build/distribution.json。
   - UE: ue/Source/RaceSpectator/RoadSportRoster.h（SpecNames、EFamily、DisplayNames、static_assert、IsRightHandDrive、IsTurbo）、RoadCarGrid.cpp（Sculpted、IsEuro、IsGm、ManualGearbox、SelectorCentre、HeadMount、FamilySteering、FamilyReadout、RpmBand の AddedLimiter、CabinMirror の `Family>=7`、車軸の取り付け、ガラスの色、カメラ）、RoadSculpt.h（.inl の include と RoadSculptData）、RoadEmblems.h（Brand と Spots の表）、RoadProductionDetail.h（`Family>=3`、`Family<3`）、RoadDb11Mc20Art.h とその仲間（EuroDriverRig、EuroSteering、EuroReadout、FEuroRoadAxle、FEuroCoach、EuroRoadView が bool の Mc20 で2台を分けている）、RoadGmArt.h、RaceAudio.cpp と RaceAudio.h（RoadEngine、RoadFamilies、Texture の表と static_assert）、RaceSpectatorGameMode.cpp（全車種がそろっているかの RoadMask の確認、ガレージ表示名）、RaceStartMenu.cpp（車種一覧の表示）。
   - ツールと CI: tools/check_road_sculpt.py（SIZE、CARS）、tools/road_finish_ab.py（ADDED_FAMILIES、FULL_ROAD）、tools/road_new_family_audio.py、.github/workflows/ci.yml。

## 作業の前に決めること
- コードを変える前に Design Contract を自分で書き、docs/car-references/measurements/add4/DESIGN-CONTRACT.md に置く。中身: 足す範囲（下の「1台ごとの手順」）、変えないもの（下の「変えないもの」）、合格基準（docs/car-references/measurements/DESIGN-CONTRACT.md の表をそのまま使う）、確かめ方（下の「確かめ方」）、車種番号（Ferrari 13、McLaren 14、Lamborghini 15、Charger 16）、車種番号で書き分けている箇所の直し方（下の「車種番号の決め打ち」）、近似の扱い（下の「物理の諸元」）。
- 書いたら、コードを変える前に一度止まり、要点を KJ に示して確認を取る。KJ が OK と言うまで、ue/、crates/、assets/、tools/ 以下は変えない。段階 0 の測定と、写真の保存・測定（手順2）は確認を待たずに進めてよい。KJ が直すよう言ったら、直した版をもう一度示す。

## 役割の読み替え（CLAUDE.md の Opus・Sonnet の役割）
- 「Opus の Design Contract を先に確定する」→ 上のとおり、自分で書いて KJ の確認を取る。
- 「Sonnet が実装する」→ この作業をしている自分が実装する。
- 「実装後に1回の bounded Opus audit」→ 1台を仕上げるたびに、差分を Design Contract と「変えないもの」に照らして自分で点検し、結果を notes.md と報告に書く。別のモデルに独立して点検させられる環境なら使ってもよい。
- stop rule の「Opus が次の修正を決めて事前登録する」→ 原因の証拠を取り、次の修正を notes.md に先に書いてから直す。同じ基準で2回不合格になったら、次の修正の前に、その車の作り方全体を見直して notes.md に書く。
- 凍結範囲（crates/sim-vehicle/**、crates/sim-driver/**）、CRITICAL の不変条件、Design Contract の外に及ぶ修正は、自分で決めずに止まって KJ に聞く。
- 修正するかどうかは、何回目の不合格でも KJ に聞かない（CLAUDE.md の stop rule のとおり）。聞くのは、合格基準を緩めるとき、不合格のまま受け入れるとき、上の範囲外の修正、KJ の要件を変えるときだけ。

## 変えないもの
- crates/sim-vehicle/** と crates/sim-driver/**（テストの表も含む）。CLAUDE.md の5節の不変条件。レースの計算の仕組み。今回足すのは spec のデータと、車種の並びの表と、それを読む側の表だけ。
- 既存13台の assets/vehicles/road_*.spec.json の値と、既存13台の見た目・室内・音。
- Road Sport 以外（GT 混走、GT3、Formula、旧基準）のレース結果。
- 24台・5周・ピットなし・晴れの Road Sport の決まり（docs/road-class.md）。ネイティブ ABI（SimRaceSetup の形、関数の形）。
- 写真はリポジトリに入れない。target/ 以下に置く。

## 段階 0（何も変える前に測る。KJ の確認を待たずにしてよい）
結果は target/road-add4/baseline/ に置き、要点を docs/car-references/measurements/add4/baseline.md に書く。
1. `cargo test --release` を流し、失敗したテスト名と、それが TODO.md に登録済みの既知の失敗かどうかを記録する。
2. 製品プリセットの digest を取る。下のプログラムを crates/sim-session/examples/audit_digest.rs として置き（コミットしない。最後に消す）、`cargo run --release -p sim-session --example audit_digest -- <case> <ticks>` を case と ticks の組 legacy 9000、app5 30000、gt3_5 30000、gt3_5_rain 30000、gt3_8 48000、road 30000、road_rain 30000 で実行して記録する。gt3_5 は2回流して同じ値になることも確かめる。
   ---- audit_digest.rs ここから ----
   use sim_session::{Pb2Config, RaceSession, StrategyArm};
   use std::collections::hash_map::DefaultHasher;
   use std::hash::{Hash, Hasher};
   const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
   const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
   const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");
   fn main() {
       let a: Vec<String> = std::env::args().collect();
       let case = a.get(1).map(String::as_str).unwrap_or("app5");
       let ticks: u64 = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(9000);
       let seed = 0x6C0A_0051u64;
       let mut cfg = match case {
           "legacy" => Pb2Config::default(),
           "app5" => Pb2Config::app(true, 5).with_desktop_pits(),
           "gt3_5" | "gt3_5_rain" => Pb2Config::app_gt3(true, 5).with_desktop_pits(),
           "gt3_8" => Pb2Config::app_gt3(true, 8).with_desktop_pits(),
           "road" | "road_rain" => Pb2Config::app_road(),
           c => panic!("unknown case {c}"),
       };
       if case.ends_with("rain") {
           cfg.surface_condition = sim_track::surface::SurfaceCondition::LightRainWithWets;
       }
       let mut race = RaceSession::new_with_config(TRACK, SPEC, PIT, seed, StrategyArm::All, &cfg).expect("race");
       let mut h = DefaultHasher::new();
       let mut done = 0u64;
       while done < ticks { race.step(300); done += 300; format!("{:?}", race.car_status()).hash(&mut h); }
       format!("{:?}", race.passes()).hash(&mut h);
       println!("case {case} ticks {ticks} digest {:016x} passes {}", h.finish(), race.passes().len());
   }
   ---- ここまで ----
   今の master の API と合わずにビルドできなければ、意味を変えずに直し、直した点を baseline.md に書く。
3. `cargo run --release -p sim-session --example road_clean_pace` で13台の単独タイムと遅い順を記録する。
4. UE を Development でビルドし（tools/ue_build/ の手順、HANDOFF.md の注意に従う）、`-SimAppRoad -SimAppRoadMeshDump=target/road-add4/baseline/mesh` で既存13台のメッシュを書き出し、ファイルごとの SHA-256 を記録する。
5. Road Sport 24台を 1080p で60秒走らせ、frame p50/p95 と GPU p95 を取る（HANDOFF.md にある今までの測り方に合わせる。GPU を他の作業と共用しているときはそう書く）。
6. ガレージ（`-SimAppGarage=road -SimAppGarageCar=n`）で13台を正面・真横・真後ろ・斜めから撮っておく（あとで既存車が変わっていないことを目で見る用）。

## 車種番号の決め打ち（足す前に直す）
今のコードには、車種番号の大小で車を分けている箇所がある。新しい番号 13〜16 を足すと、意図しない分け方に入る。例: RoadCarGrid.cpp の CabinMirror の `Family>=7`（右ハンドル扱い）、ManualGearbox の `Family<RoadFamily::Zr1`、SelectorCentre の `Family>=RoadFamily::M2`、RpmBand の `Family<RoadFamily::R8` と AddedLimiter、RoadProductionDetail.h の `Family>=3` と `Family<3`、DB11/MC20 の部品を bool の Mc20 で分ける関数。ほかにもないか `Family *[<>]` などで全部探す。
- 直し方: 既存13台の結果が変わらない形で、名前のある判定（IsRightHandDrive、IsTurbo、ManualGearbox など）か、車種ごとの表に置き換える。新しい車がどの判定に入るかは、その車の実際の仕様で決める（例: 4台とも左ハンドル、Charger だけ手動変速、ターボは 296 GTB と 765LT）。
- 直したら、段階 0 の4番と同じ方法で既存13台のメッシュを書き出し、SHA-256 が全部一致することを確かめる。一致しなければ直し方を戻す。
- 表の長さを static_assert で FamilyCount に結びつけている箇所は、そのまま新しい車の行を足す（足し忘れはビルドで止まる）。

## 物理の諸元（spec）の作り方
- assets/vehicles/road_<id>.spec.json を、今の road spec と同じ形・同じ単位で作る（name は「Road Ferrari 296 GTB」のように "Road " で始める。class は "road"）。寸法、重量、配分、タイヤ、エンジン、変速機、空力、ブレーキ、サスペンションの各値に、出典か「推定」の別を notes.md に書く。出典はメーカーの公式資料を優先し、第三者のサイトは公式で確かめられない値だけに使ってそう書く。
- 出発点の値（2026-12-24 に調べたもの。必ず自分で出典を開いて確かめ直す）:
  - 296 GTB: 全長 4,565、全幅 1,958、全高 1,187、WB 2,600、トレッド 1,665/1,632 mm。乾燥 1,470 kg（軽量オプション込み）、前後 40.5:59.5。V6 2,992 cc、エンジン単体 663 cv・740 Nm/6,250 rpm、最高 8,500 rpm、MGU-K 122 kW・315 Nm、合計 830 cv/8,000 rpm。8速 DCT。245/35 ZR20、305/35 ZR20。ディスク 398/360 mm。0-100 2.9 s、0-200 7.3 s。出典 https://corporate.ferrari.com/en/296-gtb-defining-fun-drive
  - 765LT: 全長 4,600、全幅 1,930（ミラー除く）、全高 1,157、WB 2,670、トレッド 1,656/1,612 mm（接地面中心）。最軽量乾燥 1,229 kg、DIN 1,339 kg。V8 3,994 cc、765 PS/7,500 rpm、800 Nm/5,500 rpm。7速 SSG。245/35 R19、305/30 R20。カーボンセラミック 390/380 mm。0-100 2.8 s、0-200 7.2 s、最高 330 km/h。出典 McLaren のプレスリリース https://assets.documentcloud.org/documents/6793113/McLaren-765LT-Coupe-Press-Release.pdf
  - Revuelto: 全長 4,947、全幅 2,033、全高 1,160、WB 2,779、トレッド 1,720/1,701 mm。乾燥 1,772 kg、前後 44:56。V12 6,499 cc、825 cv/9,250 rpm、725 Nm/6,750 rpm、リミッター 9,500 rpm、合計 1,015 cv。8速 DCT。標準 265/35 ZR20、345/30 ZR21。ディスク 410/390 mm。0-100 2.5 s、最高 350 km/h 超。Lamborghini 公式の諸元で確かめ直す（第三者の値しか確かめられなければそう書く）。
  - 1970 Charger R/T（寸法と重量は工場出荷の R/T）: 全長 5,296、全幅 1,946、全高 1,346、WB 2,972、トレッド 1,516/1,504 mm、車両重量 1,760 kg。工場出荷の 426 Hemi は 425 hp（SAE グロス）/5,000 rpm、664 Nm/4,000 rpm、4速 MT、当時のタイヤ F70-15、ブレーキは前後ドラム（前ディスクはオプション）。
  - Charger の出力（劇中の「900馬力」、KJ の指示）: 最高出力 900 hp ≒ 671 kW。推定の出発点は 671 kW/6,500 rpm、最大トルク 約 1,150 Nm/4,500 rpm、アイドル 900 rpm、max_rpm 6,500、リミッター 7,000 rpm。曲線は、最高出力の点で P = トルク × 回転数 が 671 kW になり、最大トルクから最高出力まで無理なく下がる形にする（4,500 rpm で約 540 kW、6,500 rpm で約 990 Nm）。映画の撮影用エンジン（392 Hemi を 445 ci にした、アルコール噴射、6-71 スーパーチャージャー）の記事は形の参考にだけ使う。
  - Charger の変速機: 4速 MT。ギア比と最終減速比は、1970年の Hemi 4速の資料で探して使い（見つからなければ推定）、最終減速比は工場の標準を使う。最終減速比 3.54・4速 1.00・タイヤ半径 約 0.337 m なら、7,000 rpm で約 250 km/h のギア止まりになる。この最高速が測った走りで出るかを road_desktop_two の最高速で確かめ、報告に書く。
  - Charger の重量・配分・ブレーキ: 重量は 1,760 kg のまま（スーパーチャージャーの重さは足さない）。前後配分は当時の資料で探し、無ければ推定（フロントエンジンの大型車なので前寄り）。ブレーキは当時のオプションの前ディスクと後ドラム相当にする（推定）。
  - ギア比・最終減速比・前後配分・空力は、当時のメーカー資料か信頼できる資料で探し、見つからなければ推定とする。
- 今の物理モデルにないものの近似（凍結クレートは変えない）:
  - ハイブリッド（296 GTB、Revuelto）: 電池の残量は扱わず、5周のあいだ電動の助けが続く前提で、エンジンと電動を合わせた「クランク換算のトルク曲線」を1本作る。合計の最高出力と公表の加速に無理なく合うようにし、作り方を notes.md と docs/road-class.md に書く。
  - Revuelto の4輪駆動: 前輪は電動だけで駆動するが、今のモデルの `awd_coupled`（後輪寄りで、後輪が滑ると前へ配る）で近似する。front_percent と front_max_percent は推定。4輪操舵は扱わない。どちらも近似だと書く。
  - 765LT と 296 GTB のギア比が公表されていなければ、DB11 と同じく代表的なギア比を推定で作り、そう書く。
  - Charger のタイヤ: Road Sport 共通の夏タイヤの温度・摩耗の曲線はそのまま使う。サイズは、映画の車の写真で後輪が太いことが確かめられればその見た目に合う幅、確かめられなければ当時の F70-15 に相当する値にする。グリップ（mu0）を下げるかどうかは、根拠を書いたうえで決め、推定と書く。900馬力ではタイヤがまず負けるので、グリップを盛って速くしない。
  - 電子速度リミッターは、メーカーが「電子制御で制限」と公表している車だけに `engine.speed_limiter_mps` を入れる（今の13台と同じ決まり）。
- 力や重さを、順位を作るために盛ったり削ったりしない（docs/road-class.md の決まり）。公表の 0-100 km/h との差は、今の4台と同じく表にして書く。

## スタートの並びの作り方
- crates/sim-session/src/lib.rs の ROAD_FAMILY_COUNT を増やし、include_str の並びに新しい spec を足す（番号は Ferrari 13、McLaren 14、Lamborghini 15、Charger 16）。
- road_clean_pace の名前の表に足して全車種を測り、遅い順に並べて ROAD_GRID を作り直す（台数は「KJ が決めること」の5番）。road_clean_pace は、測った順と ROAD_GRID がずれると失敗するので、これが通ること。
- pit_timing_tests.rs の名前・ホイールベース・期待する並び・台数を新しい値にする。sim-ffi のスロット境界のテストが通ること。
- docs/road-class.md の表（車種、遅い順と単独タイム、諸元の出典、加速の表）を更新する。

## 外装（写真で校正して作る）
- やり方は今の 13台（特に mc20・db11・civic）と同じ: `tools/road_sculpt/picks_<id>.py` に写真上の目印を書き、`py tools/road_sculpt/run_calib.py <id>` でカメラと目印の3次元位置を解き、`tools/road_sculpt/<id>.py` で車体を1枚の連続した面として作り、灯火・開口・窓・見切り線を同じ面から切り出し、`py tools/road_sculpt/export.py <id>` で `ue/Source/RaceSpectator/RoadSculpt<Car>.inl` を書き出す（生成物なので手で直さない）。重ね合わせは `py tools/road_sculpt/try_car.py <id>`。
- 写真は docs/car-references/add4/references-add4.json の一覧から始める。一覧の写真は、クラウドのブラウザで1枚ずつ開いて選んだもの（checked に「目視確認」か「サムネイルで目視確認」）。
  - views（正面・真横・真後ろ）の写真は class が outline で、2026-12-24 に写真を開いて、正対しているか、年式とグレード、手が入っていないか、CG でないかを目で確かめてある（checked）。保存したあと、レンズのゆがみと車の端が切れていないかだけ確かめて、輪郭の基準として使う。Charger の3枚は Hagerty のページの写真一覧の何枚目かで書いてあるので、ページを開いて同じ写真を保存する。使えなかったときだけ web で探す。
  - extra_views は use に書いた用途だけに使う。match が「ほぼ一致（違いあり）」のものは differences の違いを形に入れない。not_used に書いたものは使わない。
  - 一覧の gaps に書いた足りないもの（特に各車の真上と、2001年の映画の Charger の部品の写真）と、確かめて外れた分だけを web で探して足す。Wikimedia Commons の写真を優先し、なければメーカーの報道写真か、販売ページ・記事の写真を使う。
  - 写真本体は local_file（target/ 以下）に置き、コミットしない。作者・ライセンス（または利用条件）・出典 URL・SHA-256・幅と高さを docs/car-references/measurements/<id>/sources.csv に書く。確かめた結果（使った・外れた・理由）と、足した写真は references-add4.json の checked・match と、measurements/<id>/added_views.csv に書く。
- 年式・グレードが上の表と同じ車の写真だけを使う。使わないもの: CG・レンダリング、別の年式・グレード（296 の Assetto Fiorano・Speciale・GTS・GT3、765LT の Spider・720S・750S、Revuelto の SV、Charger の 1968・1969 年型や Daytona）、社外品や改造の写真。ただし Charger の映画の車の部品（スーパーチャージャー、バグキャッチャー、黒いグリル、ホイール）は「KJ が決めること」の2番の範囲で、映画の車の写真（展示されている撮影用の車やその複製の写真）から形を取ってよい。車体の形そのものは、写真の多い普通の 1970 年 Charger R/T の写真で校正する。
- 正面・真横・真後ろで縮尺を決め、確かめの寸法が諸元と ±1.0% 以内か調べる。斜めの写真のうち1枚を検証用に残し、形合わせに使わない。
- 合格基準は docs/car-references/measurements/DESIGN-CONTRACT.md の表（写真の縮尺、カメラ再投影、3方向の外形、継ぎ目・塗り分け・灯火・開口、留保した斜め視点、細部）。新しい車は「直す前」がないので、外形は諸元と写真に対して、留保写真は同じ画角のモデルと比べて合否を出す。結果を model_vs_photo.csv と notes.md に書く。
- tools/check_road_sculpt.py の SIZE と CARS に新しい車を足し、RoadSculpt.h に .inl を足し、RoadCarGrid.cpp の Sculpted に足す。
- エンブレムは RoadEmblems.h の Brand と Spots に、写真で測った位置で足す（「KJ が決めること」の1番）。Charger の色は4番。
- 室内・ハンドル・メーター・運転手の位置・車軸の取り付け: ミッドシップの3台は DB11/MC20 の部品（EuroDriverRig など）を、車種番号を受け取る形に広げて使う。Charger はカマロの部品（GmRoadRig など）を土台にする。広げるときは既存車のメッシュが変わらないこと（段階 0 の4番の方法で確かめる）。写真で測れない室内の形は、今の部品の形を残し、残したと書く。

## 音
- RaceAudio.cpp の RoadEngine と RoadFamilies に、エンジンの形に合った行を足す: 296 GTB は 120° V6 ツインターボ、765LT はフラットプレーン V8 ツインターボ、Revuelto は自然吸気 V12（9,500 rpm まで回る）、Charger はクロスプレーン V8 にルーツ式スーパーチャージャー（6-71）の音を足す（カマロの過給機の音の仕組みを使う。900馬力なので過給は働いている扱い）。エンジンの質感の表（Texture）にも足す。
- RpmBand の AddedLimiter に、各車の spec のリミッター回転数を足す。
- tools/road_new_family_audio.py と tools/road_finish_ab.py の表に足し、Shipping パッケージから新しい車の音を録って、出力されていることを確かめる（音色が実車と同じかの判定はしない。耳で聞いていないことは報告に書く）。

## 1台ごとの手順
1. 諸元を作る（上の「物理の諸元」）。
2. 写真を集めて測る（上の「外装」）。
3. Rust 側を足す（spec、ROAD_FAMILY_COUNT、include_str、road_clean_pace、ROAD_GRID、テスト）。`cargo test --release` を通す。
4. UE 側を足す（RoadSportRoster.h、外装、エンブレム、室内、音、配布の distribution.json、CI の表）。車種番号の決め打ちは、1台目の前に一度だけ直す。
5. 確かめる（下の「確かめ方」）。
6. 記録する。部位ごとにコミットし、作業ブランチに積む。HANDOFF.md に、この段階で変わったこと、確かめたこと、確かめていないことを書く。

## 確かめ方（各段階の最後）
- `cargo test --release`: 失敗したテスト名と、登録済みの既知の失敗かどうかを書く。既知でない失敗があれば直す。
- digest: 段階 0 の2番と同じ7件。legacy、app5、gt3_5、gt3_5_rain、gt3_8 は段階 0 と一致すること（一致しなければ原因を調べて直す。合格基準は緩めない）。road と road_rain は変わってよいので、新しい値を記録する。
- `cargo run --release -p sim-session --example road_clean_pace` が通ること。`cargo test --release -p sim-session --lib road_desktop_two -- --ignored --nocapture` の2レースで、24台が完走し、新しい車も含めて各車の最高速が spec のリミッター以下であること。
- UE の Development と Shipping のビルドが通ること。既存13台のメッシュの SHA-256 が段階 0 と一致すること。
- ガレージで新しい車を正面・真横・真後ろ・斜めから撮り、写真と並べた画像を target/car-references/<id>/overlays/ に置く。メニューの車種一覧とガレージの表示名を目で確かめる。
- Road Sport を Shipping で起動し、新しい車がグリッドに並び、スタートしてレースを終えることを確かめる。「全車種がそろっている」の確認（RoadMask）が通ること。
- frame p50/p95 と GPU p95 を段階 0 と同じ条件で測る。
- tools/check_road_sculpt.py と CI のリポジトリ内チェックが通ること。

## 写真と寸法が食い違ったとき
- 信頼する順番は、公式の諸元、輪郭の基準の写真、斜め・高い位置の写真の三角測量（高信頼の点）、細部の写真の比率。
- 2枚以上の別々の写真が同じ向きに諸元と違っていたら、諸元を勝手に変えず、notes.md に書いて報告で KJ に伝える。

## 報告
296 GTB のあとと、全車の最後に、次を報告する。報告のあとは止まって KJ の返事を待つ。
- 足した車ごとの諸元（出典と推定の別）、単独タイムと新しい遅い順、スタートの並び（どの車種が何台か）。
- digest: Road Sport 以外の5件が一致したか。road と road_rain の新しい値。
- 既存13台のメッシュが一致したか。frame p50/p95 と GPU p95 の前後。
- 外装の合否の数値（外形・継ぎ目と塗り分け・留保写真）、低信頼のまま残した点、使えなかった写真、足した写真。
- 近似したもの（ハイブリッド、Revuelto の4輪駆動と4輪操舵、推定のギア比、Charger の出力曲線・ギア・タイヤ・ブレーキ）。Charger は、測った単独タイム、遅い順のどこに入ったか、最高速、0-100 km/h を、425 hp なら先頭（いちばん遅い）だったはずの位置と比べて書く。
- cargo test の結果（失敗したテスト名と既知かどうか）、確かめていないこと（音を耳で聞いたか、など）。
- 「KJ が決めること」をどう使ったか。決めた方がよいことが新しく出てきたら、それも書く。
- 自己点検の結果（Design Contract と「変えないもの」に照らして外れたところがないか）。
- 最後に crates/sim-session/examples/audit_digest.rs を消したこと。
```
