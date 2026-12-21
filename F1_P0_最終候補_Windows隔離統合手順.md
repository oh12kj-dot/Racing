# Race Spectator：F1ピット入口／候補をWindowsで隔離評価する手順

**下流の再試行は入れない。UEのアセット、字幕、音声、天候、車体、ショートカットを作り替えない。** 入庫失敗後の救済と、範囲が広すぎた旧案・継続警戒を再照合しなかった中間案を混ぜない。このメモは担当者向けで、Windows版の配布・起動が完了したことを示すものではない。

## 何を適用するか
- 起点：`2d715a50f0816558820f61507d07fe6cb3e7929a`。対照した公開先：`dc6ba1774677f0dceda05684829ba1feb3a109e2`。18コミット／145ファイルの差に `crates/`、`assets/`、`Cargo.*`、`.cargo/`、UEの `*.Build.cs` はない。確認時点の固定refで、それ以後のmasterとの一致は保証しない。
- 動作：`crates/sim-driver/src/decision.rs` 62行。警戒対象の新規・継続の危険がともに消え、他にも警戒条件を満たす車がなく、対象車は前方へ離れていて、通常の入庫なら車両幅がピット路内に収まるのに、新しい回避先では全幅がその本線側へ外れる場合だけ、その横移動を選択しない。終端での予測は、実データの路面幅・ピット通路中心と直線部の車体を計画経路の向きに投影した幅を使う。シーンの壁ポリゴンごとの検査や3Dの接触解法の差し替えではない。既に開始した回避・縦方向の制動・速度・戦略・必須整備は変更しない。
- テスト：`crates/sim-driver/src/decision/hazard/tests.rs` 111行。停止車・スピン中の車・すでに回避中の車・上流での微小な修正・実際にピット路を外れる移動を分ける。
- 適用ファイル：`pit-entry-live-hazard-v3.patch`、SHA-256 `38b829aa82887d3f763cab06e7a9eaf99b6e39f82ee752f71e5e05688352d622`。デバッグ出力、試験用注入、特定車番号・順位・コース距離による分岐なし。
- 適用前Git blob（LF）：判断 `eb302d47978e2dcb02387fddd11fa22b7a54b380`、テスト `ecac54f617b652132e80ac31e7d397b6a7f5b7ec`。適用後：判断 `fc8e10b272ebb465182cf54e50f171698486d56c`、テスト `85c1243126913556cb8ca33f808af4c53b79e69d`。Linux LF／Windows CRLFのテスト作業ツリー双方で `git apply --check --index`、実適用、`git diff --cached --check` を検証した。

## 静的リンクではない根拠
`ue/Source/RaceSpectator/RaceSpectator.Build.cs` は `target/release/sim_ffi.dll.lib` をインポートライブラリとして指定し、`PublicDelayLoadDLLs.Add("sim_ffi.dll")` と `RuntimeDependencies.Add("$(BinaryOutputDir)/sim_ffi.dll", …)` を設定する。Rust側は `cdylib`。CヘッダのABI定数は3、ヘッダのGit blobは両refで `1b994b2d7ec72828dabeb6ae2b99476c616ef32e`。この変更では公開関数、引数、C構造体、呼び出し規約、UEバイナリ自体は変えない。

## 隔離ワークツリーとビルド
1. 現在のレースアプリとほかのビルドを妨げない。GitHub master、現ローカル、ショートカットのターゲット、実パッケージのソース記録とハッシュを確認。別の追加変更があれば無断で上書きしない。**デスクトップがテスト時のrefより新しく、クレート・アセット・FFI・アプリ初期化に差があれば、更新先の上で対照を再実行。**
2. 最新の検証済みrefから別の作業ツリーと候補ブランチを作り、清潔な状態を確認してから次を実行（`$Patch` は同梱パッチへの絶対パス）。最初のゲートが失敗したら止める。
   ```powershell
   git apply --check --index "$Patch"
   git apply --index "$Patch"
   git diff --cached --check
   git diff --cached --stat
   cargo test --locked --release -p sim-driver --lib
   cargo build --locked --release -p sim-ffi --target x86_64-pc-windows-msvc --target-dir target-ffi
   ```
   x64 MSVC用Rust・Windows SDK・Visual Studio C++ツールが前提。以後の `$NewDll` は `target-ffi\x86_64-pc-windows-msvc\release\sim_ffi.dll`。既存実行ファイルを再リンクしない限り、出力した `*.lib` をパッケージに置かない。
3. **現役の配布フォルダは書き換えない。** 元のデスクトップ配布フォルダの兄弟として同一内容のステージ複製を用意し、旧版DLLのハッシュと全アセットのハッシュを記録。ハードリンク・ジャンクション先への書き込みは不可。元版でRust DLLが実際に読み込まれる位置を特定し、ステージの対応する `sim_ffi.dll` だけを差し替える。複数の同名ファイルがあれば推測せず該当するShippingプロセスのModules/ビルドマニフェストで特定する。
4. 旧版と新版の `dumpbin /nologo /exports <DLL>` でエクスポート**名**を比較（アドレス等は変わり得る）。64bitマシン型およびABIバージョン3を検証。`pak/utoc/ucas`、UE実行ファイル・プラグイン・音声・その他ゲーム資産は全て同じハッシュであることを確認。違いのある既存資産を古いコピーで「修正」しない。
5. 実アプリと同じデータ4ファイルを使い、64bit Pythonでストックと候補を別プロセスで再生してからUEを起動する。テストは `sim_race_create_with_weather`、`sim_race_set_venue`、`sim_race_car_status` など公開C APIのみを使う。正常なら旧版は3周目で未作業のまま本線停止、新版は3周目に実作業1回。`$Assets` 下に `tracks/aoyama_ring.{track,pit,venue}.json` と `vehicles/formula_x.spec.json` が必要。
   ```powershell
   python pit_ffi_stage_probe.py "$OldStagedDll" "$Assets" --expect stock
   python pit_ffi_stage_probe.py "$NewStagedDll" "$Assets" --expect fixed
   ```
6. **ステージのShipping版UE**を単独起動し、Modulesで読み込んだDLLのフルパスとSHA-256を記録。実UIからF1・8周を設定し、再現seedが指定できる検証経路で3周目の#23入庫、本線継続と24台1回のサービスを再確認。正常F1・GT3・市販車、セーブ設定とメニュー・映像・実況の主要スモークも行う。DLL単体の合格はUI確認の代用にしない。
7. 全てのゲートを通った場合だけ、新コミットに対応する正確なソース記録をステージ複製に反映し、ユーザーの既定手順でコミット・push・既存ショートカットの反映／ロールバックを行う。すでに起動している他のユーザー作業は止めない。旧配布フォルダ・実績のあるアセット・ショートカットの元の値を保持し、ローカル／originの同一性と実際の起動を確認する。

**対象外**：下流の「既に入口を外した場合の翌周再試行」、スタートの一列化、全ての渋滞、雨や全seed、Windows描画性能。これらは当該修正の合格項目ではない。
