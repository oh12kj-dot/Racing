# 第0段 — 青山リング依存と並行作業（2026-12-30）

青山リング固有の入口・数値・会場を洗い出した。4案と後段の合格基準は [Design Contract](DESIGN-CONTRACT.md) に記載した。KJ の「進めて」で第1段を開始する。

## 準備

- 本体 `C:/AI/App_Dev/Racing` は clean。開始元 Orca の `oh12kj-dot/サーキット追加` も clean。`git fetch origin` 後の master / origin/master、開始元 HEAD、配布版 SOURCE_COMMIT はいずれも `25b5b9f438c72257704360770672c3cda84b2b62`。master の左右差は 0/0。
- 標準スクリプトで `build/wt-circuits` / `circuits-20261230` を作成。共有 Content は 1,234 ファイル、目録の不足・余分・変更は各 0。保持台帳に build/wt-circuits の印あり。プロンプトのみの基準コミットは `3efb0e1d346fc9a6fa2b1dfbfa706fb441ed4c67`。
- 保持チェックは 5.18 秒、31.47 GB / 40 GB、集計対象15件で FAIL。UTF-8指定の削除プレビューはどちらも実削除候補ゼロ。KJ の「続けて」を第0段に限った例外として使用。作業ツリーや配布物の削除・移動はなし。
- `target/circuits-20261230/` に未統合参照と全作業ツリーのスナップショット、名前・距離での静的検索を記録。未統合参照630件にはアーカイブやプロンプト枝も含む。稼働判断には実登録・コミット差分・dirty・プロセスを使用。観測時点で UnrealEditor、UnrealBuildTool、ShaderCompileWorker、RaceSpectator は見つからなかった。

| 作業 | 現在の証拠 | ゲートへの影響 |
|---|---|---|
| #102 地面 | master に `0edf1657`、既定化 `229f8152`、引き継ぎ `e1e2cd2e`。Orca 側枝の対象ファイル差分なし | 地面作業による第3段の保留は解消。基準画像は最新の地面を採用 |
| #99 ドライバー表示 | `driver-redesign-20261229` の差分に sim-ffi のヘッダ・lib.rs、RaceCameraRig、RaceField、RaceStartup、SimWorker cpp/h。診断用 Python 6本 untracked も観測。作業中に HEAD が進んだ | 第1〜2段はこれらを編集しない。第3段の FFI・UE 接続と ABI 採番は統合後に判定 |
| #95 セーフティカー / #97 天気と時刻 | 専用プロンプト枝あり。今回の登録作業ツリーに実装枝なし。既存の雨・時刻コードは master に存在するが両依頼の統合証拠にはならない | 第1段開始時に実装枝・稼働状況を再確認 |
| #104 ピット作業員 | `4a391875` の反映記録と `74f3d066` の修正が master にある。登録作業ツリーの対象差分なし | 第1・3段の前に再確認 |
| その他 | 能力枝はプロンプトコミットのみ。release-trunk に既存の `ue/Config/DefaultEngine.ini` 差分。初回に見えた複数の登録パスは再採取時に変化した | 別セッションのファイルを変更しない。段の開始ごとに差分を読み直す |

## コース固有の入力と挙動

行番号は `25b5b9f4`。

| 現行箇所 | 切替時の問題 | 設計と青山の同一性 |
|---|---|---|
| sim-session `lib.rs:89,246,305,1812–1819,1927–1934,1980`、`race_setup.rs:584–597`、`mixed.rs:370–373,462`、sim-ffi `lib.rs:137` 前後 | 青山の車種順・sessionの横2.117 m／単独 World FFI の横2.6 m・前後8 m・専用スタートを流用、または名称違いで別経路に入る | グリッド幾何、クラス別の専用有効印、Road 用モデル順を構築時に解決。青山のリテラル・順序・工場関数の分岐順を保持 |
| sim-session `lib.rs:290–297,2067`、`mixed.rs:501,715` | ピット呼出3300.0 mを流用すると入口との前後関係が崩れる | 呼出位置のみコース入力。従来の1500.0/2100.0秒など汎用ルールの順序を保持。青山呼出3300.0 |
| sim-session `lib.rs:1452–1492`、`incident_history.rs:340–381` | 同名だけでは通らず、青山の全フレーム照合と273 mの初周保護に固定 | 新コースは明示承認済み形状＋定義域を検証。青山の比較順と273.0、前進・巻戻り・ギャップの経路を保存 |
| sim-driver `driver.rs:913,2086–2093,2332,2398,4979`、`lateral.rs:245–325`、`rejoin.rs:792` | 専用発進・並走通路・砂利クロールが名前依存。280–345 mの孤立ケースは別条件。初周譲り1000 mは青山向け | 印と距離に置換し、青山では同じ条件。新コースは全24枠の通路を確認するまで専用印をオフ。走行判断の変更は別承認 |
| sim-session `race_setup.rs:316–372,397,440,517,533,695`、`mixed.rs:65–107` | 青山の周回データを使うと作戦・混走の時間換算・燃料を誤る。3クラス化で全クラスの換算に波及 | dry/wet・クラス・車種ごとの実測表を構成前に束縛。青山の順序と数値-bitを保持。周回ベースの汎用 pit_window はそのまま |
| sim-core `racing_line.rs:124–151,203–218`、`world.rs:740–823`、`tests/bake_lines.rs:218–327` / `tests/bake_dive_limits.rs` | 形状・車両の組が未焼成ならレース作成不可。青山のテーブルやゾーンを上書きする危険 | 青山の表を保持し、追補モジュールを組で検索。dive limit の既存未設定時1.0を保持し、新コース公開ゲートは焼成済みを要求 |
| sim-track `surface.rs:38,87`、sim-line `speed.rs:492`、sim-core `world.rs:65` | 市街地の0.97を車の共通係数として入れると青山やピットまで変わる | 路面種別のコース係数。計画側と接地側で1回ずつ評価し、同一路面に重複適用しない。青山既定では既存の呼出 |
| FFI `lib.rs:777,1225,1871,1892,2203,2269,2473–2668`、WASM `lib.rs:86,245,602,623`、sim-session `examples/drive_review.rs:120–127`、`snapshot.rs:205–213` | トラック等のJSONは渡せるが、決まりを同じ実行に渡す入口が無い | 既存入口の互換を保持し、明示入口を追加。保存復元は構築入力の一致まで証明。製品の既定例・固定fixtureは明示青山 |

## UE、道具、配布

| 現行箇所 | 切替時の問題 | 設計と青山の同一性 |
|---|---|---|
| `RaceFiles.h:13`、`RaceStartup.cpp:591–599`、`RaceVenueStage.cpp:122,150`、`RaceCameraRig.cpp:216`、`RaceAudioAcoustics.cpp:32`、`TrackMesh.cpp:77,127`、`RaceQualifying.cpp:40` | 固定資産と別経路の予選が表示と食い違う | 解決済み同一バンドルを共有。青山で同じ5パス、構成・予選・本戦に同じ入力 |
| `RaceStartup.cpp:325,339,582`、`RaceSetup.h:12,116`、`RaceSetupTable.inl`、`RaceSetupSelfTest.cpp`、`SimAppOptionTable.inl:62`、`SeriesStore.h` / `RaceSeriesDesk.*` | L_Expanded と8周での分岐。旧保存にコースIDがない | 旧地図分岐は青山で維持。非青山は設定・モードで決定。欠落キーは青山、起動上書きは保存しない。シリーズ結果に名称 |
| `TrackMesh.h:86`、`TrackMesh.cpp:391–406,493–496,770,798`、`VenueLineT.inl`、`VenueRoadEdge.inl` | 長さで青山を推定。路面材とラバー跡は同じ条件で扱えない | ID・検証済み資産で明示判定。ラバーの既存閾値も維持。汎用材と会場専用配置を分離 |
| `VenueScene.cpp:194–198,367–395`、`VenueFacilities.cpp:207,597,680,782–1077`、`VenueLandscape.inl:270–283`、`VenueInfield.inl:18`、`VenueTracksideSites.h`、`VenueBackdropSites.h`、`VenueSpectatorBanks.h`、`VenueSponsors.h`、`VenueLocalLandmarks.inl` | 寸法・固定座標・手配置・無印の3937.0+83.0×段。地形の区画上限、地面修正の分岐 | 青山の施工順・材・配置を保存。他は幅と弧長から配置し、標高に追従。320セル、14 m、左右各660 mの範囲内 |
| `RaceGridShow.cpp:156`、`PitCrewSetup.cpp:64`、`RaceField.cpp`、`RaceHudDesk.cpp` | 青山専用グリッド映像、ピット作業員と車の紙面図が別経路 | 選択コースの geometry / pit から正規経路へ渡す。内部オブジェクト名や車内アート名を判定キーに使わない |
| `RaceAudio.h:387`、`RaceAudioSpeechTopics.cpp:229–239,589–630,774–783`、`RaceBroadcastIntro.cpp:51`、`RaceStartMenu.cpp:352` | 音声判定が7コーナーと長さに依存。場内・実況・コーナー番号の録音には青山由来の内容あり | キューの意味で選別し、非青山ではコース固有PA・実況を抑制。青山のキュー順を保存。角計算と一般実況は再利用。CornerTable.h:22,77 の上限10をジオメトリのコーナー数に使わない |
| `tools/tracks/make_cameras.py`、`tools/check_trackside_sight.py:44–45`、`tools/ue_build/corner_table.py`、`tools/ue_python/build_scene.py` と `*aoyama*`、`tools/ue_build/distribution.json:39–43` | カメラ・視線の配置と会場資産の選択を個別に決め打ち | 一覧から入力し、視線テストは選択会場に沿う。青山専用生成物・既存素材はそのまま。同梱目録を追加、配布操作なし |

## 添付の基準からの差分

`17703f3..25b5b9f4` の変更で、3クラス混走（`mixed.rs`）、ABI 11 のまま Mixed 3 を受けるFFI、snapshot schema 4、混走予選、セットアップ表と適合チェックが増えた。コース単位の測定表は全クラスを同時に解決する必要がある。UE は地面の既定化と `-SimAppLegacyGroundSeams`、QA 表面マスクが増え、青山画像の基準は更新後の入力を採用する。添付が挙げた固定ファイル、距離、名称分岐は現基準にも残る。調査で設置と音の分岐も追加で特定した。Aoyama に言及するテスト fixture、既存校正・再現履歴、材質名、車内の意匠を一律置換する必要はない。


Engineering View の view-engineering/src/main.js:34 も青山固定URL。第1段では既存デモと固定fixtureを維持し、切替を導入するときは同じ一覧から取得する。

独立レビューでは、本戦7経路・予選2経路の規則伝播と、全24ピット区画の前進順・速度制限内配置を必須指摘として採用し修正。再レビュー APPROVED。モデルは主担当と同じ実行モデル、担当エージェントは別。実走・ビルドは文書段のため0回。図4点のXMLと300 KB以下を確認した。
