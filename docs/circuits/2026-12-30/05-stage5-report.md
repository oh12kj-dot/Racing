# 第5段: 相性を測って画面に出す（2027-01-01）

相性の表と合否は [FIT.md](FIT.md)。C1 と braking は合格、C2（GT3・Road）と市街地の cornering は不合格で、KJ が不合格のまま受け入れた（2027-01-01）。

## 画面
- レース設定の Circuit の行の横に、コースの性格の 1 行（例「4.1 km · Fast corners and a hairpin」）。
- 放送の開始前の画面に、コース名の下へ種類・長さ・性格の 1 行。
- 文は各コースの `rules.json` の `description`。

## 未実施
- `rules.json` に性格の数（直線の割合、強いブレーキの数、角の速さの幅、壁の近さ、高低差）を書く項目（第5段の手順 3）。読む側（能力の個性）がまだ無いので入れていない。
- 開始前の画面の画像確認。

## 道具
`setup_probe` に `driver=pace,braking,cornering`（1 台だけ、全能力 0.5 を土台）と、`summary.txt` の `top_speed_mps` を足した（試験用の例。製品には入らない）。測定の生ログと CSV は `target/circuits-20270101/fit`。
