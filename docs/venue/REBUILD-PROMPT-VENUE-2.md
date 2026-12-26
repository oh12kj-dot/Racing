# 青山リングの会場改修 その2（PR #75 の取り込みと残りの実装）のプロンプト

2026-12-21 作成。Claude Code、Codex、そのほかのコーディング用 AI のどれに貼っても同じように動くように書いた共通版（ツールごとの版は作らない）。決めごとは [REBUILD-PROMPT-VENUE.md](REBUILD-PROMPT-VENUE.md) の冒頭と同じ（特定のツールにしかない機能に頼らない、Design Contract は自分で書いて KJ の確認を取る、CLAUDE.md をファイルとして読んで守る）。

KJ の指示（2026-12-21）「残りのプロンプト作って」「上記の実装を入れつつ、残りを実装するプロンプトにしてください」を受けて書いた。1本で次の2つをする。
1. クラウドで実装したが一度もビルドしていない下書き PR #75（観客の土手の PR #68 を含む）を、KJPC でビルドし、場内アナウンスの音声を作り、見た目と音を確かめ、エラーを直す。
2. その上に、#75 で残した項目（木の揺れ、雲の流れ、芝のむら、場内アナウンスの字幕と残りの場面、奥の林と建物）を実装する。

## 今の状態（2026-12-21、ブランチ `venue-liveliness-impl-2026-12-21`）
- #68（`feat/spectator-banks`）: ヘアピンとスウィーパー外側の芝の土手、観客 1,640 人、テント・旗・柵、土手の歓声。記録は docs/spectator-banks.md。
- #75: 架空スポンサー 10 社の看板とタイヤカバー（四角形で描いた形。テクスチャではない）、壁際の立ち見約 1,800 人と 1 コーナーテラスの着席、駐車場約 730 台とテント約 80 張、旗 52 本（再生時刻で動く）、ランオフの走行跡、場内アナウンスの作り直し（`RaceVenuePA.*`、音声は `tools/ue_build/render_venue_pa.py`）。記録とスイッチと確認の手順は docs/venue/notes.md。
- どちらも **UE でビルドしていない**。コンパイルを確かめたのは、エンジンの代用品で動かした配置のコードと看板の文字だけ。`VenueBarrierDress.inl`、`VenueRoadEdge.inl`、`VenueFacilities.cpp`、`TrackMesh.cpp`、`RaceAudio.*`、`RaceVenuePA.cpp` は未コンパイル。
- 残した項目（notes.md の「Design Contract」）: 木の揺れ、雲の流れ、芝のむら、場内アナウンスの字幕、レース前・レース後の場内アナウンス、ファステストラップのタイムの読み上げ、`check_voice_semantics.py` への場内アナウンスの検査、奥の密な林と建物（背景は駐車場とテントだけ入った）。
- 関係するコード: 木は `VenueLandscape.inl` の `AddPlantMeshes`（手続きメッシュ、葉は `/Game/Spike/Materials/M_AoyamaCanopy`、材質は `tools/ue_python/build_aoyama_canopy.py`）。雲は `ClearSkyAppearance.h` の `FreezeCloudWind`（雲の材質の Wind 系パラメータを0にして止めている。呼び出しは `RaceSpectatorGameMode.cpp`）。芝と地面は `build_aoyama_ground.py`（`M_AoyamaGround`、刈り跡は `-SimAppNoMown`）。字幕は `FRaceAudio::CurrentSubtitle()` が `RaceSpectatorGameMode.cpp` の表示へ渡す。場内アナウンスの文と日本語訳は `render_venue_pa.py` の `LINES` と `pa-manifest.json` の `en`／`ja`。遠景の集落は `VenueRoadDetail.*`。

## 渡し方
1. KJPC で、使うコーディング用 AI を Racing の作業フォルダで起動する。UE のビルド・エディタ・音声の作成は KJPC でしかできないので、クラウド上で動く版は使わない。
2. 下の「プロンプト」の節の中身（```text から ``` の間）を、最初のメッセージとしてそのまま貼る。
3. AI が止まって聞いてきたら答える。止まるのは、コミットしていない変更が見つかったとき、#75 のビルドと確認が終わったとき、Design Contract を書いたとき、残りの各項目のあと、性能の上限を超えたとき、配布してよいかの確認。

## 渡す前に KJ が決めること
1. **スポンサー名**: #75 の 10 社（VELKARO、MIZUHANE、TORVEX、OKAZURA、RINKAI、SUNVARA、QUARRIX、HELIODA、KESSARO、NOVAREI）のままでよいか。変えたいなら、プロンプトの「第0段」の最後に名前を書き足す。
2. **性能の上限**: #75 を入れた状態と、残りの各項目で、GPU と game thread のフレーム時間の p95 の増加をそれぞれ 0.5 ms 以内とした。変えたければ書き換える。

## プロンプト

```text
Racing リポジトリ（github.com/oh12kj-dot/Racing）の青山リングの会場改修の続きです。まず、クラウドで実装したが一度もビルドしていない下書き PR #75（ブランチ venue-liveliness-impl-2026-12-21。観客の土手の PR #68 を含む）を KJPC でビルドして動かし、見た目と音を確かめ、エラーを直します。そのあと、その上に残りの項目を実装します。描画と音だけの変更で、レースの計算・結果・決定性には触れません。

進め方は次のとおりです。これはユーザー（KJ）の指示なので、CLAUDE.md の「次の明確な作業へ自動で進む」より優先します。CLAUDE.md の Opus と Sonnet の役割は、下の「役割の読み替え」に従います。各段を仕上げたら止まって報告し、KJ が続けるよう言ったら次へ進みます。
- 第0段: #75 を取り込み、ビルド、場内アナウンスの音声、自己テスト、見た目と音、性能を確かめ、問題を直す。
- 第1段: G. 木の揺れ、H. 雲の流れ。
- 第2段: I. 芝と地面のむら、J. 奥の林と建物。
- 第3段: K. 場内アナウンスの字幕と残りの場面。
実況の cue・言い回し・選び方には触れません（別の作業で扱う）。

## 最初にやること（準備。KJ は何もしなくてよい）
1. 今いるフォルダが Racing の作業ツリーか確かめる（`git rev-parse --show-toplevel` が通り、`git remote -v` に github.com/oh12kj-dot/Racing がある）。違ったら KJPC の中で Racing の作業ツリーを探す（`.git` があり上の remote を持つフォルダ。見つかったものが1つならそこへ移る）。見つからない、または2つ以上あって決められないときは、止まって KJ に場所を聞く。
2. `git status --porcelain` で、コミットしていない変更がないか確かめる。あれば何も変えずに止まり、変更のあるファイルの一覧と今のブランチ名を KJ に報告して、どうするか聞く（stash・コミット・破棄を自分で決めない）。
3. `git fetch origin master venue-liveliness-impl-2026-12-21` のあと、作業用のブランチ `venue-liveliness-2-<今日の日付>` を `origin/venue-liveliness-impl-2026-12-21` から切って移る（`git switch -c venue-liveliness-2-YYYYMMDD origin/venue-liveliness-impl-2026-12-21`）。master と venue-liveliness-impl-2026-12-21 には直接コミットしない。`git log --oneline origin/master..HEAD` に #68 と #75 のコミット（「Add grass spectator banks」と「venue-liveliness」の5件）があることを確かめる。origin/master が #75 の分岐点より進んでいたら、マージせずにその差を KJ に報告して、取り込むか聞く。fetch が失敗したら、エラーをそのまま KJ に報告して止まる。
4. `py -I tools/clean_workspaces.py check` を実行し、FAIL があれば CLAUDE.md の規則どおりに扱う。

## 最初に読むもの
1. CLAUDE.md と HANDOFF.md。このリポジトリには AGENTS.md がないので、CLAUDE.md をこの作業の規則として読み、守る。凍結範囲、CRITICAL の不変条件（5節）、テスト、stop rule（4節）、環境の落とし穴（py を使う、clean_workspaces の確認など）、ビルドと配布の手順は、このプロンプトより優先する。ただし CLAUDE.md の Opus と Sonnet の役割分担は、下の「役割の読み替え」に従う。CLAUDE.md が参照するグローバル規則（~/.claude/CLAUDE.md）は読めなくてよい。
2. #75 と #68 の記録: docs/venue/notes.md（スイッチ、数、確認の8項目、やっていないこと）、docs/venue/REBUILD-PROMPT-VENUE.md（元のプロンプト。第2段 C・D・E と第3段 F の要求は、この作業でも同じく守る）、docs/spectator-banks.md。
3. 会場の経緯と測り方: docs/trackside-furniture.md（視線の検査と性能 A/B の測り方。必ず読む）、docs/camera-sightline.md、docs/track-venue-landscape.md、docs/track-venue-sugo-landscape.md、docs/track-venue-scenery.md。
4. コード: ue/Source/RaceSpectator/ の VenueFacilities.*、VenueTracksideCrowd.inl、VenueBackgroundFill.inl、VenueFlagCloth.h、VenueSponsors.h、VenueBarrierDress.inl、VenueRoadEdge.inl、VenueSpectatorBanks.*、VenueLandscape.inl（木）、VenueRoadDetail.*（遠景の集落）、VenueScene.*、ClearSkyAppearance.h（`FreezeCloudWind`）、RaceRain.*（雨の雲）、RaceAudio.*、RaceVenuePA.*、RaceSpectatorGameMode.cpp（`PictureSeconds`、字幕の表示、各 Update の呼び出し）。
5. 材質と音: tools/ue_python/ の build_aoyama_canopy.py、build_aoyama_ground.py、refresh_aoyama_weather.py、capture.py、README.md。tools/ue_build/ の render_venue_pa.py、render_race_speech.py、check_voice_semantics.py、package_app.ps1、README-speech.md。
6. 検査とプレビュー: tools/check_trackside_sight.py、check_trackside_sites.py、check_trackside_crowd.py（`--fill`）、check_spectator_banks.py、tools/diagnostics/venue_liveliness/preview.py、tools/diagnostics/spectator_banks/preview.py。

## 役割の読み替え（CLAUDE.md の Opus・Sonnet の役割）
- 「Opus の Design Contract を先に確定する」→ 第1段の前に、残りの項目（G〜K）の Design Contract を自分で書いて docs/venue/design-contract-2.md に置き、KJ に見せて確認を取ってからコードを変える。第0段の修正は #75 の Design Contract（docs/venue/notes.md）の範囲で直してよい。
- 「Sonnet が実装」→ この作業をしている自分が実装する。
- 「実装後に1回の bounded Opus audit」→ 各段を仕上げるたびに、差分を Design Contract と「変えないもの」に照らして自分で点検し、結果を notes.md と報告に書く。別のモデルに独立して点検させられる環境なら、それを使ってもよい。
- stop rule の「Opus が次の修正を決めて事前登録する」→ 原因の証拠を取り、次の修正を notes.md に先に書いてから直す。同じ基準で2回不合格になったら、その項目の作り方全体を見直して notes.md に書く。
- 凍結範囲（crates/sim-vehicle/**、crates/sim-driver/**）、CRITICAL の不変条件、Design Contract の範囲の外に及ぶ修正は、自分で決めずに止まって KJ に聞く。

## 変えないもの
- crates/** のレースの計算（Rust）と、CLAUDE.md の5節の不変条件。走行・衝突・タイム・ピット戦略・結果。
- RaceDirector* とカメラの選び方、assets/tracks/aoyama_ring.cameras.json のリグ。
- コースの形、走行面、壁と衝突判定。新しく置くものはすべて衝突なしで、走行面・ランオフ・退避帯の上に置かない。
- 実況の cue・言い回し・選び方。
- 決定性: 動くものは、記録・シード・再生時刻（`PictureSeconds`）だけで決める。一時停止すると止まり、シークやリプレイでは同じ絵と音になる。エンジンの経過時間（材質の Time ノード、雲の材質の自前のスクロール）や乱数の状態に頼らない。
- 実在のサーキット、ブランド、人物の名前・ロゴ・写真を取り込まない。
- #75 と #68 のスイッチ（`-SimAppNoSponsorArt`、`-SimAppNoTracksideCrowd`、`-SimAppNoBackgroundFill`、`-SimAppNoVenueFlags`、`-SimAppNoRunoffWear`、`-SimAppNoVenuePA`、`-SimAppNoSpectatorBanks`）の意味。
- 配布版（デスクトップのショートカットが指すもの）。反映は最後に KJ が「反映して」と言ってから。

## 共通の守り方（全項目）
- 視線: 中継のカメラから主役の車が隠れないこと。新しく置く不透明なもの（林、建物）は `VenueTrackside::NearRig` と `SightClear` の除外区間に置かず、検査ツールの対象に入れる（書式を変えるならツールも直す）。置いたら `py -I tools/check_trackside_sites.py`、`py -I tools/check_trackside_sight.py`、`py -I tools/check_trackside_crowd.py`（`--fill`）、`py -I tools/check_spectator_banks.py` を通す。視線模型に入っていないものが車を隠さないことは、連続画像でも確かめる（docs/trackside-furniture.md 3.4 の撮り方）。
- 性能: docs/trackside-furniture.md 3.3 と同じ方法（同じパッケージ・同じ機械・順次の A/B を各2回、seed 826、200 s、1080p、`-SimAppNoHud`、`-nosound`、RenderOffscreen、`-SimAppTimingReport`）で測る。第0段では「#75 の全スイッチを切った状態」と「既定」、残りの各項目ではその項目のスイッチの有無を比べ、GPU と game thread の p95 の増加がそれぞれ 0.5 ms 以内であること。超えたら軽くする手を1つ試し、それでも超えたら止まって KJ に報告する（上限を緩めるかは KJ が決める）。
- スイッチ: 残りの各項目に無効にする引数を作る（例: `-SimAppNoTreeSway`、`-SimAppNoCloudDrift`、`-SimAppNoGroundVariation`、`-SimAppNoBackdropWoods`、`-SimAppNoVenuePASubtitles`）。既定は有効。
- 材質を新しく作る・変えるときは、tools/ue_python/ のスクリプトにして、KJPC の UE エディタで cook する。cook に失敗して古い材質や無地に落ちたことを成功と取り違えないよう、起動ログに材質が新しいものか出す（docs/track-venue-sugo-landscape.md の `vertex_gradient_turf=1` と同じ考え方）。
- 撮影: 各項目の前後を、同じシード・同じ固定視点・同じ再生時刻の中継ショットで撮り、左右に並べた画像を target/venue/ に保存する。動くものは、同じ時刻を2回撮って同じ絵になること、一時停止で止まること、シークで戻ると同じ絵になることを確かめる。

## 第0段: PR #75 の取り込みと確認
1. Development でビルドする（tools/ue_build/ の手順、HANDOFF.md の注意に従う）。コンパイルエラーは #75 の意図（docs/venue/notes.md）を変えずに直す。未コンパイルだった `VenueBarrierDress.inl`、`VenueRoadEdge.inl`、`VenueFacilities.cpp`、`TrackMesh.cpp`、`RaceAudio.*`、`RaceVenuePA.cpp` を特に見る。UE では変数の隠れ（shadowing）の警告がエラーになる。
2. 場内アナウンスの音声を作る: `py tools/ue_build/render_venue_pa.py --model-dir <実況と同じ Kokoro のモデルのフォルダ> --out build/venue-pa`（167 本）。Kokoro のフォルダが分からなければ README-speech.md と RACE_SPEECH_MODEL_DIR から探し、見つからなければ止まって KJ に聞く。音を聞き、スピーカーから響く声になっているか、実況の4役と聞き分けられるかを確かめる。直すなら `PA_FILTER` と `VOICE` を変える（禁止語の検査 `--check` を通す）。
3. 起動ログで数を確かめる: `SIMAPP venue trackside crowd enabled=1 ...`、`SIMAPP venue background fill cars=... tents=... skipped_bank=0 ...`、`SIMAPP venue flags=52`、`SIMAPP venue PA loaded=1 ...`、`SIMAPP spectator banks ...`、`-SimAppWallArtReport` の `sponsor_*`、`-SimAppRoadEdgeReport` の `excursions`。オフラインの数（立ち見 1,797 人、車 732 台、テント 78 張、旗 52 本、#68 の観客 1,640 人）と大きく違えば原因を調べる（地形の高さの違いで少し減るのはよい）。
4. 自己テスト: `-SimAppDirectorTest`、`-SimAppVenueSightTest`、`-SimAppFacilityTest`、`-SimAppRoadDetailTest`（`-nullrhi`）が終了コード 0、`-SimAppVenuePATest` が `ok=1`。`-SimAppSightReport` で隠れ時間が増えていないこと。
5. 見た目: 中継と固定視点で、看板の社名が読めて鏡文字になっていないこと、遠くでちらつかないこと、観客・車・テントが壁や地面に埋まったり浮いたりしていないこと、#68 の土手と #75 の立ち見・駐車場が重なっていないこと、旗が動き一時停止で止まりシークで同じ形になること、ランオフの走行跡が見えること。直したら前後の画像を残す。看板がちらつくなら、社名の四角形を減らすか、遠くでは社名を省くかを試し、それでも駄目なら止まって KJ に報告する（テクスチャ化は第1段以降の候補にする）。
6. 音: 5周と8周のレースを1倍速で最後まで動かし、24台が FIN すること。場内アナウンスが言った事実（スタート、残り周回、ファイナルラップ、首位交代、ファステストラップ、上位のピットイン、リタイア、1〜3位）が記録と合うこと、同じ言い回しが続かないこと、実況と重ならないこと、車載の視点ではほとんど聞こえないこと。音のトレース（`venue_pa tick=...`）を notes.md に要約する。
7. 性能: 上の方法で、#75 と #68 の全スイッチを切った状態と既定を比べる。上限を超えたら、立ち見の区間か列（`VenueTracksideSites.h` の `CrowdZones`）、駐車場の密度、#68 の動く観客の人数を減らす順で1つ試し、それでも超えたら止まる。
8. `cargo test --release`（crates は変えないが CLAUDE.md の規則どおり実行する。既知の失敗は HANDOFF.md にある）。
9. 直したことをコミットし、notes.md に第0段の結果（数、画像の場所、性能の前後、直した点）を書いて、止まって報告する。

## 第1段
G. 木の揺れ
1. `PictureSeconds` を材質に渡す仕組みを作る（材質パラメータコレクションなど。値はゲームスレッドで毎フレーム、一時停止中は変えない）。エンジンの Time ノードは使わない。
2. `M_AoyamaCanopy`（`build_aoyama_canopy.py`）に、その時間で葉と枝の先を小さく揺らす頂点のずらし（World Position Offset）を足す。揺れの強さは高さに比例させ、幹の根元は動かさない。遠くは弱めるか止める。風向きはレースのシードで決め、#75 の旗（`VenueFlagCloth.h` は今は固定の風向き）と同じにする（旗の風向きもシードに合わせて直す）。
3. 影がちらつかないか、木の三角形数（約23万）で性能がもつかを確かめる。

H. 雲の流れ
1. 雲の材質に、位置をずらすパラメータ（オフセット）があるか調べる。あれば `FreezeCloudWind` で風を0にしたまま、オフセットを `PictureSeconds` と G の風向きから決めて流す。ないなら、tools/ue_python/ のスクリプトで雲の材質の複製を作り、Time の代わりにパラメータで流れるようにして cook する。
2. 一時停止で止まり、シークで同じ位置になり、リプレイでも合うこと。雨天（`RaceRain::Configure`）と `-SimAppLegacyClearSky` の見た目と動きを崩さないこと。雲の影が地面に落ちる設定なら、影も同じく動くこと。
3. 決定的に流せないと分かったら、今のまま止めておき、理由を notes.md と報告に書く（無理に Time で動かさない）。
4. 第1段のあと、止まって報告する。

## 第2段
I. 芝と地面のむら
1. コース脇の芝に、刈り跡（`-SimAppNoMown`）に加えて、乾いた所、色の濃い所、土の見える所のむらを付ける。模様は場所の関数で決め（ノイズのテクスチャか、決まった表）、時間で変えない。
2. ランオフの砂利に色の濃淡と粒の大きさのむらを付ける（#75 の走行跡と重ねる）。コーナーの出口では砂利が路面の縁に少し散った跡を付ける。
3. 衝突、グリップ、コースの境界は変えない。#68 の土手の芝（`M_AoyamaGround` の別インスタンス）と境目がずれないこと。

J. 奥の林と建物
1. 中継のリグ（cameras.json）と実際のショット（`-SimAppSightReport` の記録）から、画面の奥に開けた野原が長く映る方向を調べ、一覧にする（リグ番号、向き、映る時間）。#75 の駐車場とテント、#68 の土手、既存の林（`VenueLandscape.inl` の帯）を地図に重ねて、まだ空いている所を選ぶ（`tools/diagnostics/venue_liveliness/preview.py` の略図を使ってよい）。
2. そこに、密な林の帯（遠くは粗い形）と、サーキットらしい建物（売店、仮設トイレ、照明塔、メディアセンター、ホスピタリティの建物、大型ビジョンの裏側など。色と形は架空で、実在の施設を写さない）を置く。木は既存の規則（中心線から 65 m 以上、カメラの周りを空ける、衝突なし）に従う。遠景の集落（VenueRoadDetail.*）は必要なら棟数を増やす。
3. 置いたものは視線の検査ツールの対象に入れ、4つの検査を通す。木と建物の三角形数と描画距離を notes.md に書く。
4. 第2段のあと、止まって報告する。

## 第3段
K. 場内アナウンスの字幕と残りの場面
1. 字幕: 設定で字幕を出しているとき、場内アナウンスにも「場内」と分かる印を付けて英語と日本語の字幕を出す。文は `pa-manifest.json` の `en`／`ja` から作り、`{car}` と `{n}` に車番と姓、周回の数を入れる（姓の日本語表記は実況の字幕と同じ方法）。実況の字幕と重なるときは実況を優先し、場内アナウンスの字幕は出さないか、別の行に小さく出す（Design Contract で決める）。一時停止中は出さない（今の字幕と同じ）。
2. 残りの場面: レース前の案内（グリッドに着いた時など、記録で裏付けられる時だけ）、ファステストラップのタイムの読み上げ（`last_lap_s` から。数の読み方の部品を足す）、レース後の案内（チェッカーのあと、お礼とは別の文）。場面ごとに 4〜6 通りの言い回しを作り、#75 と同じ規則（使い切るまで繰り返さない、同じ種類は 60 秒以上空ける、フレームとシードのハッシュで選ぶ、1倍速だけ、シーク後に遡らない、`BANNED` を守る）に従う。文の一覧は書いたら KJ に見せて確認を取る。
3. `check_voice_semantics.py` に場内アナウンスの検査を足す（言った事実が記録と合うこと、間隔、言い回しの重複、字幕の文が音の文と同じこと）。
4. 音声を作り直す（`render_venue_pa.py`。作った分を作り直さない仕組みがなければ足す）。古いバンクのままでも動くこと（足した場面の音がなければ黙る）。
5. 5周と8周のレースで、字幕と音と記録が合うことを確かめる。第3段のあと、止まって報告する。

## 記録とコミット
- 項目ごとにコミットし、作業用のブランチに積む。master への push・マージはしない。GitHub への push も KJ が言うまでしない。
- docs/venue/notes.md に「その2」の節を足し、項目ごとの置いた場所・数・スイッチ・性能の数値（前→後）・視線の検査結果・画像の場所・やめたこととその理由を書く。画像と大きな生成物は target/ に置き、コミットしない。HANDOFF.md にも短く書く。
- 配布版への反映は、第3段のあとに KJ が「反映して」と言ってから、HANDOFF.md の配布の手順で行う。`package_app.ps1` は `build/venue-pa`（または `RACE_PA_ASSETS`）の場内アナウンスの音声を入れるので、配布の前に音声があることを確かめる。

## 報告
第0段のあと、第1段のあと、第2段のあと、第3段のあとに、次を報告する。報告のあとは止まって、KJ の返事を待つ。
- 直した・足した項目と、前後の画像の場所、どこがどう変わったか（短く）。
- 数: 観客の人数（場所ごと）、看板の数、車・テント・旗の数、足した木と建物の数、場内アナウンスが話した回数と場面。
- 性能の前後（GPU と game thread の p95）と、上限に収まったか。
- 視線の検査の結果と、自己テストの結果。
- できなかったこと、やめたこととその理由、KJ に決めてほしいこと。
```
