## 第4段: 画面
1. 準備 4 の調べ直し（最適化とパネルの作業が、同じ UE のファイルを master の外で変えていないか）。変えていれば止まる。
2. sim-ffi の新しい関数と sim_ffi.h、SimWorker で読み、SimRecording のフレームに残す。古い DLL（ABI 4）や中立化 off のときは、今の表示のまま。
3. 帯、順位表の印、全部のマーシャルの黄旗と SC の板、SC の車（RaceSafetyCar.*。ピット出口から出て、隊列の前を走り、ライトを消してピットに入る）、カメラ（SC が出る所、再開）。中立化 on のときは局所の黄旗の画面も、レースの計算の旗に合わせる（Contract 7）。-SimAppNoSafetyCarDisplay、-SimAppSafetyCar と docs/simapp-options.md、tools/list_simapp_options.py。
4. 確かめ: UE のビルド。第3段の場面を -SimAppScript で自動で撮る（FCY、SC が出る、隊列、この周で戻る、再開。英語字幕と日本語字幕）。状態と表示の一致は記録から数字で確かめる（合格の基準 10）。巻き戻しと seek も。KJ が見る画像の束を target\safety-car-YYYYMMDD\screens\ に置く。
5. 独立した点検を受け、報告して止まる。

