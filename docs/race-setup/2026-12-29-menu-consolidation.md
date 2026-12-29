# Race Setup 集約（2026-12-29）

KJ 指示: メイン画面のクラス選択・固定 5/8 周選択は Race Setup と重複するので集約。Race Setup 内で選択し、そのままレースを始める。

- メインは次のレースの摘要（クラス・周回数・台数・ピット規則）と Race Setup 入口。Enter/C またはクリックで開く。5/8・F/G・T/Y の旧起動キーは撤去。
- Race Setup の行選択（3〜30 周、混走、台数、車種、順序、ピット、時刻等）は既存のまま。右下に Start Race を設け、元の StartChosen/Remember を呼ぶ。不正な構成はボタンと Enter の双方で開始不可。途中のシリーズと車列が違う場合の二重確認は同じ画面へ移した。
- Garage/試乗、シリーズ、新規シリーズ、天候・ダメージ、Driver Personality/Penalties の既存選択/保存、表示・設定操作は維持。レース計算・素材・FFI は変更なし。

## 重点検証

基準 87b724036f29590bc0b2338d987fb02ac18dce58。コード 21c08663b11249483592637ebd9940f2f8088af7、source-key a6aa8f9ad30c03dd8f3d9538dbdbf76c441d5bce408ae1cbe6edd8bfdcad5b12。
- UE 構造 275 ファイル、error/warning 0（既録 waiver 1）。option 表 221、誤り 0。変更 4 翻訳単位の MSVC Shipping /Zs: 8.55/3.37/7.32/5.78 秒、全成功。
- Shipping の基準 UBT action response と .dep.json 85 対、PCH と未変更 obj を読み取りのみ利用。変更ヘッダ・ソース依存 26 単位を同じ MSVC フラグで再コンパイル、すべて成功。2 並列の各組所要計約 102 秒。初回 link は mt.exe の PATH 不足 LNK1158（6.63 秒）。同じ Windows SDK 10.0.22621.0 x64 をプロセスの PATH へ追加し、既存成功 obj を再利用して link 10.12 秒で成功。UAT/cook は不要（レース計算、素材、構成、シェーダー変更なし）。
- 基準配布版の重要 9 ファイル SHA256、旧 exe と DLL のビルド SHA が一致することを確認。候補パッケージは静的素材 3,797 ファイルを read-only 用 hardlink、exe/DLL/構成ほか 23 ファイルはコピー。候補 exe のみ新しいリンク結果。ログはプロジェクト内のみ。
- 既存製品ブートストラップ経由、隔離 UserDir、変更した画面と短い開始のみ確認。すべて終了コード 0。

|確認|実時間|結果|
|---|---:|---|
|RaceSetupTest (1280x720)|36.92 s|PASS: class/混走/車種/台数/周回/ピット/条件/Seed/保存スロット/独立 feature 設定、不正台数はボタン/Enter で開始不可|
|GT3 12 周・キーボード|7.78 s|PASS: 12 周、dry、24 台正タイヤ、HUD LAP 1 / 12|
|Formula 5 周・クリック|3.75 s|PASS: AX-26、5 周、dry、24 台正タイヤ|
|Road 8 周・クリック|18.78 s|PASS: wet、damage on、17 車種/24 台、ZR1 最後、HUD LAP 1 / 8|

全開始試験で旧開始ショートカットは無効、Setup 画面の実際の入力を通じてレース開始し、両メニューが閉じて worker が起動した。menu/setup/models/wrong_total の実画像を目視確認（Start Race は正常時のみ有効、Road 全車種展開でもフッターが見える）。シリーズの互換性確認はソースで維持、実際に互換性のないシリーズを確定・退避する実場面、Garage/試乗の再実行は未検証（関連ロジック未変更）。シミュレーション全周・digest・別画面・素材や音の再確認は変更範囲外につき実行していない。

実行・コンパイル・リンクとベース/候補の SHA は本作業ツリーの target/menu-consolidation-20261229/native/ に保存。候補は target/app1/package_Shipping_menu_21c08663/Windows。
