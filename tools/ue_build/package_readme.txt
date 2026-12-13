Race Spectator — 観戦のしかた
================================

起動
  RaceSpectator.exe をダブルクリックすると、全画面で 24 台・5 周のレース中継が始まります。
  最初の約 10 秒は準備（先読み）です。終わるときは Esc。

  別のレースを見るとき（ショートカットのリンク先の末尾に付けるか、コマンドラインで）:
    RaceSpectator.exe -SimAppSeed=1812594826      レースの種（省略すると起動のたびに別のレース。同じ種なら同じレース）
    RaceSpectator.exe -SimAppLaps=10              周回数（1〜50）
    RaceSpectator.exe -windowed -ResX=1920 -ResY=1080   ウィンドウで表示

画面
  左上   計時タワー（順位・車番・先頭との差 GAP・前の車との差 INT・周回）。行をクリックするとその車を映す
  上     抜きのお知らせ（PASS #a ON #b）、チェッカー
  下     再生バー（時刻、-60s / -10s / PAUSE / +10s / 速度 / LIVE / NEXT PASS / HELP）
  HELP ボタン / H   操作説明を開く・閉じる

カメラ（自動の TV 中継が既定）
  1 2 など数字   その車番を映す（2 桁は続けて押す。1 桁は 1 秒待つ）
  タワーの行をクリック   その車を映す
  C              カメラを切り替える（コース脇 → チェイス → オンボード → 空撮）
  X              自由カメラ（WASD/QE＋マウスで会場を自由に移動、もう一度で解除）
  P              子画面オンボードを表示 / 非表示
  A              自動の中継に戻す
  右上           トラックマップ（全車の位置）。左下のパネルに選択中の車のラップ・セクター・タイヤ・燃料・速度を表示

再生
  Space          一時停止 / 再開
  ←  /  Shift+← 10 秒 / 60 秒戻る
  →              10 秒進む
  ↑ / ↓          速度を上げる / 下げる（x0.25 / x0.5 / x1 / x2 / x4 / x8）
  Home           最初へ
  L              ライブ（いちばん新しいところ）へ
  N / Shift+N    次の抜きへ / 前の抜きへ（入れ替わる 4 秒前から）
  T              次のインシデント（スピン・接触・リタイア）へ
  , / .          1フレーム戻る / 進む
  F12            スクリーンショットを保存（Saved/Screenshots）
  Esc            終了

うまく起動しないとき
  理由がダイアログに出ます。
  必要なもの: Windows 10/11 64-bit、DirectX 12 対応 GPU（レイトレーシング対応、VRAM 8 GB 程度）。

J: Team radio on/off (passenger cockpit, key I)
K: Broadcast commentary on/off (automatic camera, key A)
Speech is heard at normal playback speed. M mutes all race audio.
