Race Spectator — 観戦のしかた
================================

起動
  RaceSpectator.exe をダブルクリックすると、全画面で開始メニューが出ます。
  クラス・周回数・天気を選んで START RACE（Enter）を押すと、24 台のレース中継が始まります。
  最初の約 10 秒は準備（先読み）です。終わるときは Esc。

  別のレースを見るとき（ショートカットのリンク先の末尾に付けるか、コマンドラインで）:
    RaceSpectator.exe -SimAppRoad -SimAppLaps=8   Road Sport: 8 laps, one required tyre stop on laps 3-5
    RaceSpectator.exe -SimAppSeed=1812594826      レースの種（省略すると起動のたびに別のレース。同じ種なら同じレース）
    RaceSpectator.exe -SimAppLaps=10              周回数（1〜50）。付けるとメニューを出さずにすぐ始まる
    RaceSpectator.exe -SimAppNoVenueWalls          会場（壁・退避路・景色）の無いコースだけで走らせる（検証用。メニューは出ない）
    RaceSpectator.exe -windowed -ResX=1920 -ResY=1080   ウィンドウで表示

画面
  左上   計時タワー（順位・車番・先頭との差 GAP・前の車との差 INT・周回）。行をクリックするとその車を映す
         最初は上位10台と映している車の前後だけを表示。T キーか表の下の帯で全車と詳細（GAP・周回・直前の周・速度）に切り替え
  上     抜きのお知らせ（PASS #a ON #b）、チェッカー
  下     再生バー（時刻、-60s / -10s / PAUSE / +10s / 速度 / LIVE / NEXT PASS / HELP）
         約 4 秒操作しないと自動で隠れる。マウスを動かす・クリック・キー操作で再表示（一時停止中・設定を開いている間は表示のまま）。設定の「操作バー自動非表示」で常時表示にもできる
  HELP ボタン / H   操作説明を開く・閉じる

カメラ（自動の TV 中継が既定）
  1 2 など数字   その車番を映す（2 桁は続けて押す。1 桁は 1 秒待つ）
  タワーの行をクリック   その車を映す
  C              カメラを切り替える（コース脇 → チェイス → オンボード → 空撮）
  X              自由カメラ（WASD/QEで移動、右ドラッグで視点、ホイールでズーム、もう一度で解除）
  P              子画面オンボードを表示 / 非表示
  A              自動の中継に戻す
  右上           トラックマップ（全車の位置）。左下のパネルに選択中の車のラップ・セクター・タイヤ・燃料・速度を表示

再生
  Space          一時停止 / 再開
  ←  /  Shift+← 10 秒 / 60 秒戻る
  →              10 秒進む
  ↑ / ↓          速度を上げる / 下げる（x0.5 / x1 / x2 / x4 / x8）
  Home           最初へ
  L              ライブ（いちばん新しいところ）へ
  N              次の抜きへ（入れ替わる 4 秒前から）
  Esc            終了

うまく起動しないとき
  理由がダイアログに出ます。
  必要なもの: Windows 10/11 64-bit、DirectX 12 対応 GPU（レイトレーシング対応、VRAM 8 GB 程度）。

J: Team radio on/off (passenger cockpit, key I)
K: Broadcast commentary on/off (automatic camera, key A)
Speech is heard at normal playback speed. M mutes all race audio.
