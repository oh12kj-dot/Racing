# 青山リングの会場改修 その2（残りの実装）のプロンプト

2026-12-21 作成、2026-12-23 改訂。Claude Code、Codex、そのほかのコーディング用 AI のどれに貼っても同じように動くように書いた共通版（ツールごとの版は作らない）。決めごとは [REBUILD-PROMPT-VENUE.md](REBUILD-PROMPT-VENUE.md) の冒頭と同じ（特定のツールにしかない機能に頼らない、Design Contract は自分で書いて KJ の確認を取る、CLAUDE.md をファイルとして読んで守る）。

KJ の指示（2026-12-21）「残りのプロンプト作って」「上記の実装を入れつつ、残りを実装するプロンプトにしてください」で書き、2026-12-23 に KJ の指示「直して」で改訂した。最初の版は、下書き PR #75 のブランチを取り込んでビルドする「第0段」から始めていた。その第0段は KJPC で済み、#75（#68 を含む）は 2026-12-23 に master へマージされ、配布版にも反映された。#75 のブランチは消えたので、この版は **今の master から始め、第1段から進める**。

## 今の状態（2026-12-23、master）
- master に入っているもの: #68（ヘアピンとスウィーパー外側の芝の土手、観客 1,640 人、テント・旗・柵、土手の歓声。docs/spectator-banks.md）と #75（架空スポンサー 10 社の看板とタイヤカバー、壁際の立ち見 1,797 人と 1 コーナーテラス 117 人、駐車場 732 台とテント 78 張、旗 52 本、ランオフの走行跡、場内アナウンス `RaceVenuePA.*`）。記録・スイッチ・第0段の結果は docs/venue/notes.md の「その2: 第0段」の節、HANDOFF.md の「コースを賑やかにする改修と観客の土手」の節。
- 第0段で済んだこと: UE ビルド、場内アナウンスの音声（`build/venue-pa`、git 管理外）、起動ログの数、自己テスト4本、配置の検査4本、`cargo test --release`（既知の失敗1件だけ）。観客の姿勢を 20 Hz で更新し（`-SimAppNoCrowdThrottle`）、観客席・テラス・土手の観客を 60 m の区画に分けて映る区画だけ更新する（`-SimAppNoCrowdSplit`）修正も入った。
- 残っている不合格（KJ の判断で、残したまま配布版に反映した）:
  - **性能**: #68・#75 を全部切った状態から GPU +2.36 ms、game +4.20 ms（上限は各 +0.5 ms）。区画分けの効果は未測定。**全体の軽量化は KJ が別のセッションで行う**ので、この作業では扱わない。
  - **場内アナウンス**: 5 周でスタート・残り周回・ファイナルラップが出ない。スタートは実況が 2.0〜8.1 s に鳴り、6 s の窓が埋まるため。残り周回とファイナルラップは原因未特定。
  - 未確認: 旗の一時停止・シーク、場内アナウンスの聞き比べ、8 周、24 台の FIN と記録との照合、`-SimAppSightReport`。
  - スポンサー名は KJ の確認待ち。
- 残した項目: 木の揺れ、雲の流れ、芝のむら、奥の密な林と建物（背景は駐車場とテントだけ入った）、場内アナウンスの字幕、レース前・レース後の場内アナウンス、ファステストラップのタイムの読み上げ、`check_voice_semantics.py` への場内アナウンスの検査。
- 関係するコード: 木は `VenueLandscape.inl` の `AddPlantMeshes`（手続きメッシュ、葉は `/Game/Spike/Materials/M_AoyamaCanopy`、材質は `tools/ue_python/build_aoyama_canopy.py`）。雲は `ClearSkyAppearance.h` の `FreezeCloudWind`（雲の材質の Wind 系パラメータを0にして止めている。呼び出しは `RaceSpectatorGameMode.cpp`）。芝と地面は `build_aoyama_ground.py`（`M_AoyamaGround`、刈り跡は `-SimAppNoMown`）。字幕は `FRaceAudio::CurrentSubtitle()` が `RaceSpectatorGameMode.cpp` の表示へ渡す。場内アナウンスの文と日本語訳は `render_venue_pa.py` の `LINES` と `pa-manifest.json` の `en`／`ja`。遠景の集落は `VenueRoadDetail.*`。

## 渡し方
1. KJPC で、使うコーディング用 AI を Racing の作業フォルダで起動する。UE のビルド・エディタ・音声の作成は KJPC でしかできないので、クラウド上で動く版は使わない。
2. 下の「プロンプト」の節の中身（```text から ``` の間）を、最初のメッセージとしてそのまま貼る。
3. AI が止まって聞いてきたら答える。止まるのは、コミットしていない変更が見つかったとき、Design Contract を書いたとき、第1段・第2段・第3段のあと、性能の上限を超えたとき、配布してよいかの確認。

## 渡す前に KJ が決めること
1. **スポンサー名**: master の 10 社（VELKARO、MIZUHANE、TORVEX、OKAZURA、RINKAI、SUNVARA、QUARRIX、HELIODA、KESSARO、NOVAREI）のままでよいか。変えたいなら、プロンプトの「第1段」の最初に名前を書き足す。
2. **性能の上限**: この作業で足す各項目は、その項目のスイッチの有無で GPU と game thread の p95 の増加がそれぞれ 0.5 ms 以内とした。#68・#75 の分の超過はここでは直さない（別のセッション）。変えたければ書き換える。

## プロンプト

```text
Racing リポジトリ（github.com/oh12kj-dot/Racing）の青山リングの会場改修の続きです。会場改修の前半（観客の土手 #68 と、看板・観客・駐車場・旗・場内アナウンスの #75）は master に入り、配布版にも反映されています。その上に、残りの項目を実装します。描画と音だけの変更で、レースの計算・結果・決定性には触れません。

進め方は次のとおりです。これはユーザー（KJ）の指示なので、CLAUDE.md の「次の明確な作業へ自動で進む」より優先します。CLAUDE.md の Opus と Sonnet の役割は、下の「役割の読み替え」に従います。各段を仕上げたら止まって報告し、KJ が続けるよう言ったら次へ進みます。
- 第1段: 前の確認の残り（旗の一時停止・シーク、`-SimAppSightReport`）、G. 木の揺れ、H. 雲の流れ。
- 第2段: I. 芝と地面のむら、J. 奥の林と建物。
- 第3段: K. 場内アナウンスの直し（出ない場面）、字幕、残りの場面。
実況の cue・言い回し・選び方には触れません（別の作業で扱う）。#68・#75 の分の性能の超過（GPU +2.36 ms、game +4.20 ms）は、KJ が別のセッションで直すので、この作業では軽量化しません。ただし、この作業で足すものが重さを増やさないことは守ります。

## 最初にやること（準備。KJ は何もしなくてよい）
1. 今いるフォルダが Racing の作業ツリーか確かめる（`git rev-parse --show-toplevel` が通り、`git remote -v` に github.com/oh12kj-dot/Racing がある）。違ったら KJPC の中で Racing の作業ツリーを探す（`.git` があり上の remote を持つフォルダ。見つかったものが1つならそこへ移る）。見つからない、または2つ以上あって決められないときは、止まって KJ に場所を聞く。
2. `git status --porcelain` で、コミットしていない変更がないか確かめる。あれば何も変えずに止まり、変更のあるファイルの一覧と今のブランチ名を KJ に報告して、どうするか聞く（stash・コミット・破棄を自分で決めない）。
3. `git fetch origin master` のあと、作業用のブランチ `venue-liveliness-3-<今日の日付>` を `origin/master` から切って移る（`git switch -c venue-liveliness-3-YYYYMMDD origin/master`）。master には直接コミットしない。`docs/venue/notes.md` に「その2: 第0段」の節があり、`ue/Source/RaceSpectator/RaceVenuePA.cpp` と `VenueSpectatorBanks.h` があることを確かめる（なければ、会場改修の前半が master に入っていないので、止まって KJ に報告する）。fetch が失敗したら、エラーをそのまま KJ に報告して止まる。
4. `py -I tools/clean_workspaces.py check` を実行し、FAIL があれば CLAUDE.md の規則どおりに扱う。

## 最初に読むもの
1. CLAUDE.md と HANDOFF.md。このリポジトリには AGENTS.md がないので、CLAUDE.md をこの作業の規則として読み、守る。凍結範囲、CRITICAL の不変条件（5節）、テスト、stop rule（4節）、環境の落とし穴（py を使う、clean_workspaces の確認など）、ビルドと配布の手順は、このプロンプトより優先する。ただし CLAUDE.md の Opus と Sonnet の役割分担は、下の「役割の読み替え」に従う。CLAUDE.md が参照するグローバル規則（~/.claude/CLAUDE.md）は読めなくてよい。
2. 会場改修の前半の記録: docs/venue/notes.md（スイッチ、数、やっていないこと、「その2: 第0段」の結果と性能の表）、HANDOFF.md の会場の節、docs/venue/REBUILD-PROMPT-VENUE.md（元のプロンプト。第2段 C・D・E と第3段 F の要求は、この作業でも同じく守る）、docs/spectator-banks.md。
3. 会場の経緯と測り方: docs/trackside-furniture.md（視線の検査と性能 A/B の測り方。必ず読む）、docs/camera-sightline.md、docs/track-venue-landscape.md、docs/track-venue-sugo-landscape.md、docs/track-venue-scenery.md。
4. コード: ue/Source/RaceSpectator/ の VenueFacilities.*、VenueTracksideCrowd.inl、VenueBackgroundFill.inl、VenueFlagCloth.h、VenueSponsors.h、VenueBarrierDress.inl、VenueRoadEdge.inl、VenueSpectatorBanks.*、VenueLandscape.inl（木）、VenueRoadDetail.*（遠景の集落）、VenueScene.*、ClearSkyAppearance.h（`FreezeCloudWind`）、RaceRain.*（雨の雲）、RaceAudio.*、RaceVenuePA.*、RaceSpectatorGameMode.cpp（`PictureSeconds`、字幕の表示、各 Update の呼び出し）。
5. 材質と音: tools/ue_python/ の build_aoyama_canopy.py、build_aoyama_ground.py、refresh_aoyama_weather.py、capture.py、README.md。tools/ue_build/ の render_venue_pa.py、render_race_speech.py、check_voice_semantics.py、package_app.ps1、README-speech.md。
6. 検査とプレビュー: tools/check_trackside_sight.py、check_trackside_sites.py、check_trackside_crowd.py（`--fill`）、check_spectator_banks.py、tools/diagnostics/venue_liveliness/preview.py、tools/diagnostics/spectator_banks/preview.py。

## 役割の読み替え（CLAUDE.md の Opus・Sonnet の役割）
- 「Opus の Design Contract を先に確定する」→ 第1段の前に、残りの項目（G〜K）の Design Contract を自分で書いて docs/venue/design-contract-2.md に置き、KJ に見せて確認を取ってからコードを変える。K の場内アナウンスの直し（出ない場面）は、#75 の Design Contract（docs/venue/notes.md）の範囲で直してよい。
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
- 会場改修の前半のスイッチ（`-SimAppNoSponsorArt`、`-SimAppNoTracksideCrowd`、`-SimAppNoBackgroundFill`、`-SimAppNoVenueFlags`、`-SimAppNoRunoffWear`、`-SimAppNoVenuePA`、`-SimAppNoSpectatorBanks`、`-SimAppNoCrowdThrottle`、`-SimAppNoCrowdSplit`）の意味。
- 配布版（デスクトップのショートカットが指すもの）。反映は最後に KJ が「反映して」と言ってから。

## 共通の守り方（全項目）
- 視線: 中継のカメラから主役の車が隠れないこと。新しく置く不透明なもの（林、建物）は `VenueTrackside::NearRig` と `SightClear` の除外区間に置かず、検査ツールの対象に入れる（書式を変えるならツールも直す）。置いたら `py -I tools/check_trackside_sites.py`、`py -I tools/check_trackside_sight.py`、`py -I tools/check_trackside_crowd.py`（`--fill`）、`py -I tools/check_spectator_banks.py` を通す。視線模型に入っていないものが車を隠さないことは、連続画像でも確かめる（docs/trackside-furniture.md 3.4 の撮り方）。
- 性能: docs/trackside-furniture.md 3.3 と同じ方法（同じパッケージ・同じ機械・順次の A/B を各2回、seed 826、200 s、1080p、`-SimAppNoHud`、`-nosound`、RenderOffscreen、`-SimAppTimingReport`）で測る。残りの各項目ではその項目のスイッチの有無を比べ（基準は今の master の既定）、GPU と game thread の p95 の増加がそれぞれ 0.5 ms 以内であること。超えたら軽くする手を1つ試し、それでも超えたら止まって KJ に報告する（上限を緩めるかは KJ が決める）。
- スイッチ: 残りの各項目に無効にする引数を作る（例: `-SimAppNoTreeSway`、`-SimAppNoCloudDrift`、`-SimAppNoGroundVariation`、`-SimAppNoBackdropWoods`、`-SimAppNoVenuePASubtitles`）。既定は有効。
- 材質を新しく作る・変えるときは、tools/ue_python/ のスクリプトにして、KJPC の UE エディタで cook する。cook に失敗して古い材質や無地に落ちたことを成功と取り違えないよう、起動ログに材質が新しいものか出す（docs/track-venue-sugo-landscape.md の `vertex_gradient_turf=1` と同じ考え方）。
- 撮影: 各項目の前後を、同じシード・同じ固定視点・同じ再生時刻の中継ショットで撮り、左右に並べた画像を target/venue/ に保存する。動くものは、同じ時刻を2回撮って同じ絵になること、一時停止で止まること、シークで戻ると同じ絵になることを確かめる。

## 第1段
前の確認の残り
1. まず今の master を Development でビルドし、起動ログの数（立ち見 1,797・テラス 117、車 732・テント 78、旗 52、土手 440+1,200）が docs/venue/notes.md と合うことを確かめる。場内アナウンスの音声 `build/venue-pa` がなければ `py tools/ue_build/render_venue_pa.py --model-dir <実況と同じ Kokoro のモデルのフォルダ> --out build/venue-pa` で作る（フォルダが分からなければ README-speech.md と RACE_SPEECH_MODEL_DIR から探し、見つからなければ止まって聞く）。
2. 旗が一時停止で止まり、シークで戻ると同じ形になることを、同じ時刻を2回撮って確かめる。
3. `-SimAppSightReport` で、会場改修の前半で隠れ時間が増えていないか確かめる。増えていたら、どこで何が隠しているかを notes.md に書き、直し方を報告に入れる（直すのは KJ の返事のあと）。
4. 性能の基準として、今の master の既定を上の方法で測っておく（区画分け `b0f7cfa0` の効果もここで分かる。`-SimAppNoCrowdSplit` と比べる）。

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
K. 場内アナウンスの直し、字幕、残りの場面
0. 出ない場面を直す: 5 周でスタート・残り周回・ファイナルラップが出ていない（docs/venue/notes.md の「音」）。まず `RaceVenuePA.cpp` に、場面が保留になった時・待った時・捨てた時をトレース（`venue_pa ...`）に出す行を足し、原因を確かめる。スタートは実況が 2.0〜8.1 s に鳴って 6 s の窓が埋まるので、窓を実況の終わりまで延ばすか、実況のスタートの文が鳴ったら場内アナウンスのスタートは言わないか、Design Contract で決める。残り周回とファイナルラップは、先頭がラインを通るフレームを `Dispatch` が受け取っているか（`FFieldFinish::GridLineCrossings` と `laps` の数え方、1 倍速の判定 `bVenuePAOneX`、最新 1 秒の判定）から調べる。直したら 5 周と 8 周で、言った事実が記録と合うこと、24 台が FIN することを確かめる。
1. 字幕: 設定で字幕を出しているとき、場内アナウンスにも「場内」と分かる印を付けて英語と日本語の字幕を出す。文は `pa-manifest.json` の `en`／`ja` から作り、`{car}` と `{n}` に車番と姓、周回の数を入れる（姓の日本語表記は実況の字幕と同じ方法）。実況の字幕と重なるときは実況を優先し、場内アナウンスの字幕は出さないか、別の行に小さく出す（Design Contract で決める）。一時停止中は出さない（今の字幕と同じ）。
2. 残りの場面: レース前の案内（グリッドに着いた時など、記録で裏付けられる時だけ）、ファステストラップのタイムの読み上げ（`last_lap_s` から。数の読み方の部品を足す）、レース後の案内（チェッカーのあと、お礼とは別の文）。場面ごとに 4〜6 通りの言い回しを作り、#75 と同じ規則（使い切るまで繰り返さない、同じ種類は 60 秒以上空ける、フレームとシードのハッシュで選ぶ、1倍速だけ、シーク後に遡らない、`BANNED` を守る）に従う。文の一覧は書いたら KJ に見せて確認を取る。
3. `check_voice_semantics.py` に場内アナウンスの検査を足す（言った事実が記録と合うこと、間隔、言い回しの重複、字幕の文が音の文と同じこと）。
4. 音声を作り直す（`render_venue_pa.py`。作った分を作り直さない仕組みがなければ足す）。古いバンクのままでも動くこと（足した場面の音がなければ黙る）。
5. 5周と8周のレースで、字幕と音と記録が合うことを確かめる。第3段のあと、止まって報告する。

## 記録とコミット
- 項目ごとにコミットし、作業用のブランチに積む。master への push・マージはしない。GitHub への push も KJ が言うまでしない。
- docs/venue/notes.md に「その2: 第1〜3段」の節を足し、項目ごとの置いた場所・数・スイッチ・性能の数値（前→後）・視線の検査結果・画像の場所・やめたこととその理由を書く。画像と大きな生成物は target/ に置き、コミットしない。HANDOFF.md にも短く書く。
- 配布版への反映は、第3段のあとに KJ が「反映して」と言ってから、HANDOFF.md の配布の手順で行う。`package_app.ps1` は `build/venue-pa`（または `RACE_PA_ASSETS`）の場内アナウンスの音声を入れるので、配布の前に音声があることを確かめる。

## 報告
第1段のあと、第2段のあと、第3段のあとに、次を報告する。報告のあとは止まって、KJ の返事を待つ。
- 直した・足した項目と、前後の画像の場所、どこがどう変わったか（短く）。
- 数: 観客の人数（場所ごと）、看板の数、車・テント・旗の数、足した木と建物の数、場内アナウンスが話した回数と場面。
- 性能の前後（GPU と game thread の p95）と、上限に収まったか。
- 視線の検査の結果と、自己テストの結果。
- できなかったこと、やめたこととその理由、KJ に決めてほしいこと。
```
