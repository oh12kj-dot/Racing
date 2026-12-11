# Aoyama Ring: ヘアピンのバリア試作

## 実装済み

- 外側（右）の s=3300–3355 m のバリアを `assets/tracks/aoyama_ring.venue.json` で定義。白線から 15.2 m、地上高 1.13 m。センターライン、車両、AI、路面係数は変更しない。
- `sim-track::venue` が `ground_frame_at` から壁面の頂点を生成する。`track_frames` が同じ頂点を `venue_barriers` に出力し、UE はその面を描画する。`-SimAppDebugVenue` は Development 版で同じ面の輪郭を水色で表示する。他の壁は従来どおり見た目のみ。
- Rust の `sim_track::venue_sweep::BodySweep` は、車体の簡易箱が壁を横切る最初の時刻（0〜1）、面番号、およびコース向きの法線を返す。車体の向きは 1 回の掃引の間は固定。上下方向は面区間の範囲で保守的に判定する。**車両の走行ループには未接続。壁の反力、減速、回転はまだ発生しない。**

## 再生成と検証

```powershell
cargo run --release -p sim-track --example track_frames -- assets/tracks/aoyama_ring.track.json assets/tracks/aoyama_ring.frames.json assets/tracks/aoyama_ring.venue.json
cargo test --release -p sim-track
```

## 次の設計レビューへ渡す内容

走行ループに反力を入れる前に、既存の外力入力 `ContactWrench` を使う案と衝突時刻から残時間を進める案を比較する。固定 240 Hz、並列と逐次の順序独立、`Vehicle::step` 外から状態を書き換えないことを維持する。車同士と壁の同時接触で押し出し力が過大にならないことを確認する。接触点とヨー、静止接触、浅い接触、回転中の車体とバリアの端部を追加試験し、非接触時の既存 digest を保存する。

反力が合格してから、縁石の段差と砂利の路面特性を Rust と UE で揃え、放送画面の比較後に全周へ拡張する。24 台の Shipping 性能、ピット通過、損傷や演出は未検証。

## 検証結果

- cargo test --release -p sim-track: 49 件合格、うち新規 5 件。既存のコース断面 8,615 点は JSON 値が変更前と一致。
- UE Win64 Development のパッケージ作成と実行に成功。起動ログで 1 区間・122 面を読み込み、デバッグ表示を有効化したことを確認。95 秒へシークしてスクリーンショットを保存。既存の Shipping 配布版は差し替えていない。
- ログ・画像: target/app1/venue_hairpin/。試験版: target/app1/package_Development/Windows/RaceSpectator.exe。

## デスクトップ配布版（2026-12-10）

現行の GT 車両版 out29 を基に、TrackMesh の変更だけを入れた Shipping 実行ファイルと断面表示データに差し替えた。ショートカット、ランチャー、走行 DLL、車両を含むパッケージアセットは既存のまま。別コピーで 95 秒地点の描画を確認後、配布先に反映し、再起動試験も合格。
旧実行ファイル・シンボル・断面表示データは build/venue-shortcut-20261210/previous-distribution-files/ に保存。走行中の壁反力は未接続。
