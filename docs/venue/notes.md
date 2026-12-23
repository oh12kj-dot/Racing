# コースを賑やかにする改修（第1〜3段）の記録 — 2026-12-21

KJ の依頼「コースのプロンプトをあなたが実行してください」（2026-12-21）により、[REBUILD-PROMPT-VENUE.md](REBUILD-PROMPT-VENUE.md) をクラウド上の Claude が実行した記録。UE のビルドと画面の確認はクラウドではできないので、**どれも未ビルド・未確認**。KJPC での確認手順は最後の節。

ブランチ `venue-liveliness-impl-2026-12-21` は、下書き PR #68（観客の土手、`feat/spectator-banks`）の上に積んだ。#68 と同じ「寂しい」への対策で同じファイルを触るため、別々に出すと片方のマージでもう片方が崩れる。このブランチをマージすると #68 も入る（#68 を先にマージしてもよい）。

## 変えないもの
シミュレーター（`crates/**`）、コースデータ、衝突、グリップ、走行、配布版。描画と音だけ。

## Design Contract（プロンプトとの差）
- スポンサーの絵は、テクスチャ（アトラス）を cook する代わりに、色付きの四角形を並べた形（5×7 のドット文字と記号）で描いた。cook はエディタが要り、クラウドではできないため。遠くのちらつきが出たら、KJPC でアトラス化を検討する。
- 木の揺れと雲の流れはやっていない。材質（WPO、パラメータコレクション）の編集と cook が要るため。雲は今のまま止めてある。
- 芝のむら（E3）、場内アナウンスの字幕、レース前・レース後の案内、ファステストラップのタイムの読み上げ、`check_voice_semantics.py` への検査の追加は、今回やっていない。
- 場内アナウンスの声は Kokoro だけで作る前提（Chatterbox の仕上げは任意）。

## 項目ごと

### B. 架空スポンサー（`VenueSponsors.h`、`VenueBarrierDress.inl`、`TrackMesh.cpp`）
- 10 社: VELKARO、MIZUHANE、TORVEX、OKAZURA、RINKAI、SUNVARA、QUARRIX、HELIODA、KESSARO、NOVAREI。実在の会社名や似せた名前にしない方針で作った。**KJ の確認待ち**（見本: `docs/evidence/venue-liveliness/sponsors_preview.png`）。
- 横断幕（`DressBanner`）と壁の銘板に、地色・記号・社名を描く。タイヤ壁の手前とヘアピンに、スポンサー色のカバー（0.74 m ごとの帯、6 m ごとに社名）。
- 色は `BarrierColors` に 7 色を足した。新しい材質や cook はない。
- `-SimAppWallArtReport` に `sponsor_art`、`sponsor_banners`、`sponsor_plaques`、`sponsor_rects`、`tyre_belt_metres` を足した。
- 無効化: `-SimAppNoSponsorArt`（従来の無地に戻る）。

### A. コース脇の観客（`VenueTracksideSites.h` の `CrowdZones`、`VenueTracksideCrowd.inl`、`VenueLocalLandmarks.inl`）
- 壁の外 1.8〜4.2 m に、立ち見の人を最大 3 列、塊のむらを付けて並べる。14 区間（メインストレート外、東ストレート外、高速左コーナー外、中央区間外 4 か所、最終コーナー手前、インフィールド 6 か所）。中継リグの前後 60 m、フラッグポストの前後 14 m、`SightClear` の区間は空ける。
- 1 コーナー外の観戦テラスの座席に約 110 人。
- オフラインの数（`tools/diagnostics/venue_liveliness/preview.py`）: 立ち見 1,797 人、地形の段差で置かなかった所 29、動く頂点 71,880（メインスタンド約 9.1 万、#68 の土手の 6.6 万に加わる）。
- 動きは既存の観客アニメーション。区間ごとに別の部品にし、画面に映っている区間だけ姿勢を更新する（`WasRecentlyRendered`）。手前の人も奥の人も、車に顔を向ける反応はなし（`bCheers=false`）、上半身と頭だけ動く。
- #68 の土手とは場所が重ならない（土手は中心線から 38〜57 m、こちらは壁際の 23〜30 m）。スウィーパーとヘアピンでは、壁際の立ち見の奥に #68 の土手が続く形になる。
- 無効化: `-SimAppNoTracksideCrowd`。

### C. 背景（`VenueBackgroundFill.inl`）
- 壁の外 14〜34 m に来場者の駐車場と、テント村。7 か所。オフラインの数: 車 732 台、テント 78 張。
- スウィーパー（s 1520〜1960）に予定していた駐車場とテントは、#68 の土手と重なるので外した。念のため、土手の上と周り 6 m には置かない判定も入れた（`skipped_bank`、今は 0）。
- 無効化: `-SimAppNoBackgroundFill`。

### D. 旗（`VenueFlagCloth.h`、`VenueBackgroundFill.inl` の `BuildVenueFlags`）
- 52 本: テントの脇、メインスタンドの裏、1 コーナーのテラス。6×3 の布の格子を、再生時刻（`PictureSeconds`）だけで決まる波で動かす。一時停止で止まり、シークで同じ形になる（オフラインで、同じ時刻の姿勢が一致すること、0.5 秒で最大 52 cm 動くことを確認）。風向きは全体で一つ（固定）。
- 無効化: `-SimAppNoVenueFlags`。

### E. ランオフの走行跡（`VenueRoadEdge.inl`）
- 長さ 40 m 以上の砂利のランオフに、はみ出したタイヤの溝 2 本と散った砂利を最大 2 か所。位置は決まった計算で、レースの記録とは連動しない。
- `-SimAppRoadEdgeReport` に `excursions` を足した。無効化: `-SimAppNoRunoffWear`。

### F. 場内アナウンス（`RaceVenuePA.h/.cpp`、`RaceAudio.*`、`tools/ue_build/render_venue_pa.py`）
- 実況とは別の声（Kokoro の `bm_lewis`、英国英語）。スピーカー風のフィルタと短い反響。
- 場面: スタート、残り周回（先頭がラインを通るときの、半分・残り3・残り2 など）、ファイナルラップ、首位交代（3 秒保持してから、スタート 15 秒後以降）、ファステストラップ（3 周目以降の更新）、上位 3 台のピットイン、リタイア（原因は言わない）、優勝・2 位・3 位、チェッカー 40 秒後のお礼。
- 言い回し: 場面ごとに 4〜5 通り、名前は「車番＋姓」の部品。同じ言い回しは使い切るまで繰り返さない。選び方はフレームとシードのハッシュだけ（オフラインで、使い切るまで重複しないこと・同じ入力で同じ結果・偏りがないことを確認）。同じ場面は 60 秒（首位交代とリタイアは 20 秒）空ける。
- 1 倍速だけで話し、シーク後に遡らない（最新 1 秒のフレームだけ）。実況が鳴っている間は始めない。巻き戻しで履歴を忘れる（実況の履歴リセットと同じ所）。
- 音量: 観客席と #68 の土手からの距離で決める既存の観客の声の強さに合わせ、外の視点では最低でもかすかに聞こえ、車載の視点ではほとんど聞こえない。実況が始まると、既存の仕組みで周囲の音と一緒に下がる。
- バンクがなければ黙り、今の 2 文の場内アナウンスに戻る。無効化: `-SimAppNoVenuePA`。自己テスト: `-SimAppVenuePATest`（ログ `SIMAPP venue PA selftest ok=1`）。
- 音声: `python tools/ue_build/render_venue_pa.py --model-dir <Kokoroのモデル> --out build/venue-pa`（167 本）。`package_app.ps1` は `build/venue-pa`（または `RACE_PA_ASSETS`）を `Audio/PA` に入れる。`--check` で文の表と禁止語を検査できる（クラウドで OK）。

## クラウドで確かめたこと
- `tools/check_trackside_sight.py`、`tools/check_trackside_sites.py`、`tools/check_spectator_banks.py`: OK。
- `tools/check_trackside_crowd.py`（立ち見 14 区間）、`--fill`（駐車場・テント 7 か所）: 17 基のリグから車への視線を遮らない。
- `tools/diagnostics/venue_liveliness/preview.py`: 立ち見・駐車場・テント・旗の配置コードを、エンジンの代用品で g++ (`-Wall -Wshadow`) でコンパイルし、実行して数え、上から見た略図を描く（`docs/evidence/venue-liveliness/venue_*.png`。光・地形・壁の飾り・木なしの略図で、ゲーム画面ではない）。
- `VenueSponsors.h` は代用品でコンパイルし、見本を描いた。場内アナウンスの選び方は代用品でテスト。
- `render_venue_pa.py --check`: 167 本、表と禁止語 OK。
- コンパイルできていないもの: `VenueBarrierDress.inl`、`VenueRoadEdge.inl`、`VenueFacilities.cpp`、`TrackMesh.cpp`、`RaceAudio.*`、`RaceVenuePA.cpp`（UE が要る）。

## KJPC で確かめること
1. ブランチを取ってきて Development でビルド（`tools/ue_build/` の手順）。エラーが出たら、その出力をそのまま Claude に渡す。
2. 場内アナウンスの音声を作る: `python tools/ue_build/render_venue_pa.py --model-dir <実況と同じ Kokoro のフォルダ> --out build/venue-pa`。
3. 起動ログで数を見る: `SIMAPP venue trackside crowd enabled=1 ...`、`SIMAPP venue background fill cars=... tents=...`、`SIMAPP venue flags=52`、`SIMAPP venue PA loaded=1 ...`、`SIMAPP spectator banks ...`（#68 分）。
4. 中継で見る: 看板の社名が読めて鏡文字になっていないこと、観客が壁や地面に埋まったり浮いたりしていないこと、旗が動き一時停止で止まること、砂利の跡が見えること。気になる所はスクリーンショットを Claude に渡す。
5. 音: 5 周レースを 1 倍速で最後まで。スタート・残り周回・ファイナルラップ・1〜3 位の場内アナウンスが、記録と合っていること、実況と重ならないこと。
6. 性能: 同じシード・1 倍速で、スイッチ（`-SimAppNoTracksideCrowd -SimAppNoBackgroundFill -SimAppNoVenueFlags -SimAppNoSponsorArt -SimAppNoRunoffWear`）の有無を比べ、GPU と game thread の p95（docs/trackside-furniture.md 3.3 の方法）。上限は各 0.5 ms 増まで。重ければ、立ち見の区間か列を減らす。
7. 自己テスト: `-SimAppDirectorTest`、`-SimAppVenueSightTest`、`-SimAppFacilityTest`、`-SimAppRoadDetailTest`（`-nullrhi`）、`-SimAppVenuePATest` が終了コード 0／`ok=1`。
8. 配布版への反映は、KJ が「反映して」と言ってから。

## 残りの作業
KJPC で #75 を取り込んでビルド・確認し、その上で残りの項目（木の揺れ、雲の流れ、芝のむら、奥の林と建物、場内アナウンスの字幕と残りの場面）を実装するプロンプト: [REBUILD-PROMPT-VENUE-2.md](REBUILD-PROMPT-VENUE-2.md)。

## その2: 第0段（KJPC での取り込みと確認、2026-12-21〜22）

ブランチ `venue-liveliness-2-20261221`。KJ の指示で `origin/master`（`abd3c6a0`）と配布中だった `53c58175`（Supra 修正）を取り込んだ。1 コーナーテラスの観客は、master 版と重なったので新しい方の #75 版を残した（KJ の指示）。

直した点:
- `VenueBackgroundFill.inl`: `TNumericLimits<double>::QuietNaN` は存在せずコンパイルできなかった。`std::numeric_limits` に変更。
- `VenueBarrierDress.inl`: タイヤカバーの社名が、曲がった壁で 0.74 m の板の裏に隠れて字画が欠けた（RINKAI が「:INKA=」）。文字を板と同じ面に載せた。

確認:
- 起動ログ: 立ち見 1,797・テラス 117、車 732・テント 78・`skipped_bank=0`、旗 52、土手 440+1,200（オフラインの数と一致）。master の小物はカメラ台 13・マーシャル小物 16・車両 3・テント 4。
- 自己テスト: Director / VenueSight / Facility / RoadDetail は終了コード 0。
- 配置の検査 4 本（`--fill` 含む）: OK。
- `cargo test --release --no-fail-fast`: 失敗は既知の `paired_handover_keeps_a_real_shoulder_open` だけ。
- 画像: `target/venue/stage0/`、欠けの修正前後は `target/venue/stage0_hd/m3_wallhp_hd.png` と `m3_wallhp_fix.png`。

性能（2026-12-22、候補パッケージ `ef13de72`、seed 826・200 s・1080p・`-SimAppNoHud -nosound -SimAppVenueWalls`、RenderOffscreen、**各 1 回**、起動 5 s を除く p95 ms、`target/venue/perf/`）: **不合格**。

| 構成 | GPU | game |
| --- | ---: | ---: |
| #75・#68 を全部切 | 22.88 | 7.86 |
| 既定 | 25.24 | 12.06 |
| 立ち見だけ切 | 24.52 | 10.16 |
| 土手だけ切 | 22.99 | 10.06 |
| 旗だけ切 | 24.99 | 11.93 |
| 配布中 `53c58175` | 22.89 | 8.82 |

上限 +0.5 ms に対して +2.36 / +4.20 ms。土手か立ち見を丸ごと切っても game は +2.2 ms 以上残るので、一つの手では届かない。軽量化の試作はせず KJ の判断待ち。

音（5 周、seed 826、`-SimAppAudioCapture`、`target/venue/race5/voice.txt`）: **不合格**。話したのは首位交代（tick 25130）、1 位（27380）、2 位（27741）、3 位（28054）、お礼（28658）だけ。スタート・残り周回・ファイナルラップが出ない。スタートは実況が 2.0〜8.1 s に鳴っていて 6 s の窓が埋まる。残り周回・ファイナルラップの原因は未特定（次は保留と破棄をトレースに出して調べる）。24 台の FIN と事実の照合は未確認。8 周は未実施。

未実施: 一時停止・シークでの旗の確認、場内アナウンスの音の聞き比べ、`-SimAppSightReport`。**配布版には反映していない。**

### 性能の原因と次の修正（2026-12-23）
- 原因（game thread）: `-SimAppFreezeCrowd` で game p50 11.1 → 7.8 ms（エディタ版）。主観客メッシュ 157,048 頂点（うち土手 66,000）が
  1 コンポーネントで境界が全周に及び、毎回全頂点を姿勢計算・送信していた（土手なしは 91,000）。
- 否定（GPU）: 主観客の影、VSM、観客メッシュのレイトレーシング。固定場面の土手の差は約 0.6 ms。梱包版の +1.7 ms は未解明。
- 修正: 主観客メッシュを人の位置で 60 m の区画に分け、各区画は画面に映る時だけ姿勢を更新する（壁際のゾーンと同じ）。
  頂点・人・影の設定は変えない。`-SimAppNoCrowdSplit` で 1 区画に戻す。

### 配布版への反映（2026-12-23）
- KJ の指示で、性能と PA の不合格を残したまま反映する。性能改善は別セッションで行う。分割（`b0f7cfa0`）の効果は、PC が空かず未測定。

## その2: 第1段（2026-12-23、ブランチ `venue-liveliness-3-20261223`、契約 [design-contract-2.md](design-contract-2.md)）

### 前の確認の残り
- 起動ログ（seed 826）: 立ち見 1,797・テラス 117、車 732・テント 78、旗 52。予定どおり。
- 旗: 同じ時刻で一時停止した 2 枚と、シークで戻った 1 枚の差は、旗の部分で 1 画素あたり 0.6〜1.0（描画の揺らぎと同じ）。2 秒後との差は 2〜17。止まり、戻り、動く。
- 視線（`-SimAppSightReport`、会場改修の全スイッチ有無、200 s、640×360）: seed 826・828・830 とも、有無のどちらも隠れ 0.0 s（PC が混んでいて、記録は 1 秒に 3〜17 コマ）。`-nullrhi` では記録が空になる（描画が要る）。このレポートは壁と丘だけを見る。フェンス・観客・木は配置の検査で見る。
- 性能の基準（配布版 `003f8227`、seed 826・200 s・1080p・`-SimAppNoHud -nosound -SimAppVenueWalls`、RenderOffscreen、交互に各 2 回、起動 5 s を除く p95 ms、`target/venue/stage1/base/`）:

| 構成 | GPU | game | render |
| --- | ---: | ---: | ---: |
| 既定 | 24.46 / 24.66 | 7.65 / 7.48 | 17.67 / 17.54 |
| `-SimAppNoCrowdSplit` | 25.08 / 24.56 | 9.99 / 10.01 | 20.99 / 21.13 |

  観客の分割（`b0f7cfa0`）は game を約 2.4 ms、render を約 3.4 ms 下げている。

### G. 木の揺れ、H. 雲の流れ（`VenueMotion.h`、契約での仮の名前は `VenueWind.h`）
- 風向きはシードのハッシュで 1 つ（seed 826 は −135°）。旗・木・雲が共有する。旗の以前の固定の風向きはなくなった。
- 木: 材質 `M_AoyamaCanopySway` と `MPC_VenueMotion`（`build_aoyama_canopy.py`）。12 m の高さで約 15 cm。影の描画ではずらさない。`-SimAppNoTreeSway` で元の材質 `M_AoyamaCanopy`。
- 雲: 第一案（配置の位置を動かす）で、形を保ったまま流れて見えた。第二案は不要。
  - 最初の試作は風と逆向きで、速さは秒速約 65 m だった。符号を直し、速さを 0.3 倍にした。直したあとの測定: 向き −130〜−140°、秒速 17〜24 m（雲底 2.6 km として、2 視点の画像の照合）。
  - 雨でも流れる。`-SimAppLegacyClearSky` では止まったまま。`-SimAppNoCloudDrift` で止まる。
- 決定性: 一時停止の前後とシークで戻った絵の差は、画面全体で 0.7〜0.9。上端 140 行（警告の文字）を除くと、動く版は一時停止 0.74〜0.83・シーク 0.71〜0.78、動くものを全部止めた版は 0.82〜0.86・0.84〜0.87。基準の差を超えない。合格。
- 地面に落ちる雲の影: 時刻 2・70・130・190 s で地面の明るさがそろって変わるので動いているが、差は 1% 未満で見た目にはほぼ分からない（影の強さは元から 0.30）。
- 画面の「VSM Non-Nanite Marking Job Queue overflow」の警告は、両方のスイッチを切っても出る。この変更が原因ではない。
- 性能の A/B（パッケージ `026882ba`、基準と同じ条件、p95 ms、`target/venue/stage1/ab_gh/`）:

| 構成 | GPU | game |
| --- | ---: | ---: |
| 既定（2・3 回目） | 24.04 / 24.88（平均 24.46） | 7.86 / 7.37（平均 7.62） |
| `-SimAppNoTreeSway` | 24.74 / 23.60（平均 24.17） | 7.58 / 7.26（平均 7.42） |
| `-SimAppNoCloudDrift` | 23.81 / 24.15（平均 23.98） | 7.23 / 7.84（平均 7.54） |

  木は GPU +0.29・game +0.20、雲は GPU +0.48・game +0.08。どちらも上限 0.5 ms 以内。ただし同じ構成の 2 回の差が GPU で最大 1.1 ms あり、この差は測定のぶれより小さい。雲の GPU は上限ぎりぎり。
  既定の 1 回目（GPU 25.02・game 9.44）は外した。別セッションの計算が 23:10 まで動いていて重なったと見たため。含めると、木 +0.48／+0.80、雲 +0.67／+0.69 で、木の game と雲の両方が上限を超える。
- 画像: `target/venue/stage1/`（`shots1` 最初の試作、`shots2` 直したあと、`shots_off` 両方切、`rain`、`legacy`）。

### 自己テスト
- Director / VenueSight / Facility / RoadDetail（`-nullrhi`）: 終了コード 0。配置の検査 4 本（`--fill` 含む）: OK。
- PA: `selftest ok=1`、文 45・音声 167。**`-nosound` だけではこのテストは走らず、終了コード 0 になる。** `-SimAppAudioCapture=<wav>` を付け、音声が `Audio/PA` にある状態で、ログの `ok=1` を見る。
- `cargo test --release --no-fail-fast`: 失敗は既知の `paired_handover_keeps_a_real_shoulder_open` だけ（Rust は無変更）。

### 点検（契約と「変えないもの」に照らして、実装者自身。別モデルの独立点検はしていない）
- 基点 `d333dc26` から `crates/`・`assets/` の変更は 0 件。カメラ、実況、衝突、既存スイッチの意味は変えていない。配布版は差し替えていない。
- エンジンの経過時間は使っていない（`PictureSeconds` とシードだけ）。
- 契約との違い: ファイル名は `VenueWind.h` でなく `VenueMotion.h`。A/B は既定を木と雲で共用し、6 回（＋既定 1 回の取り直し）。
- 前後画像: `target/venue/stage1/before_after.png`（上段が両方切、下段が既定。左右は時刻違い）。
