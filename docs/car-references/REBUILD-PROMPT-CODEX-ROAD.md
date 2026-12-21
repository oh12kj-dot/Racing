# ロードカー13車種の3Dモデル作り直しプロンプト（Codex 版）

2026-12-21 作成。[REBUILD-PROMPT-ROAD.md](REBUILD-PROMPT-ROAD.md)（Claude Code 向け）を、OpenAI の Codex で動くように書き直したもの。写真の使い方、測り方、合格基準、変えないものは同じ。

Claude Code 版との違い：
- CLAUDE.md の「Opus の Design Contract」「Opus audit」「Sonnet が実装」は、Codex では呼べない。代わりに、Codex が自分で Design Contract を書き、**KJ の確認を取ってからコードを変える**。実装後の Opus audit は、Codex の自己点検と報告に置き換える。
- stop rule で「Opus が次の修正を決める」ところは、Codex が原因と次の修正を notes.md に先に書いてから直す形にする。凍結範囲や Design Contract の外に及ぶ修正は、Codex が自分で判断せず KJ に聞く。
- リポジトリに AGENTS.md はない。規則は CLAUDE.md をファイルとして読ませて守らせる（CLAUDE.md が参照するグローバル `~/.claude/CLAUDE.md` は Codex からは読めないので、その分はこのプロンプトに書いた）。
- サブエージェントなど Claude 専用の機能には頼らない。

## 渡し方
**KJPC で Codex（CLI かデスクトップアプリ）を開き、下の「プロンプト」の節を貼るだけで始まる。** ブランチの取り込みと資料の読み込みはプロンプトの中で Codex が自分で行う。描画のビルド（UE）と確かめは KJPC でしかできないので、クラウドの Codex では使わない。

途中で Codex が止まって返事を待つのは2回。コードを変える前に Design Contract を見せたとき（OK か、直してほしい点を返す）と、スープラ1台が終わって報告したとき（残り12台に進むかを返す）。

## プロンプト

```text
Racing リポジトリ（github.com/oh12kj-dot/Racing）のロードカー13車種（Road Sport クラス）の3Dモデルを、実車の参照写真から測った値に合わせて作り直してください。外形（シルエット）だけでなく、パネルの継ぎ目、塗装の分かれ目、ライト・グリル・吸気口などの部品の位置と形も、写真から測りながら合わせます。

まず GR Supra（id: supra）1台だけを、下の「1台ごとの手順」の最後まで仕上げてください。仕上がったら、残り12台に進む前に一度止まって報告してください。これはユーザー（KJ）の指示なので、CLAUDE.md の「次の明確な作業へ自動で進む」より優先します。報告を見たユーザーが続けるよう言ったら、references-road.json の順に1台ずつ進めてください。

## 最初にすること（準備は自分で行う。ユーザーはこのプロンプトを貼るだけ）
1. 今開いているフォルダが Racing の作業ツリーか確かめる（`git remote -v` に github.com/oh12kj-dot/Racing があること）。違えば、KJPC の中で Racing の作業ツリーを探して、そこで作業する。見つからなければ、ここで止まって、どのフォルダかユーザーに聞く。
2. `git status` で、コミットしていない変更や途中のマージ・リベースがないか確かめる。あれば何も変えずに止まり、変更のあるファイルの一覧をユーザーに報告する（消したり退避したりしない）。
3. `git fetch origin car-references-2026-12-20` のあと、`git checkout -b road-rebuild origin/car-references-2026-12-20` で作業用のブランチを作る（同じ名前があれば日付を付けた名前にする）。資料は docs/car-references/ の、名前に ROAD が付いたファイル（README-ROAD.md、references-road.json、EXTRA-VIEWS-ROAD.md、MEASURE-ROAD.md）にある。GT3 と F1 の資料（docs/car-references/gt3/、f1/）はこの作業では使わない。
4. 写真の保存、測定、ビルド、テストは自分で行う。ユーザーに手作業を頼まない。ユーザーに返事をもらうのは、このプロンプトで止まると書いたところだけ。

## 最初に読むもの
1. CLAUDE.md と HANDOFF.md。このリポジトリには AGENTS.md がないので、CLAUDE.md をこの作業の規則として読み、守る。凍結範囲、CRITICAL の不変条件（5節）、テスト、stop rule（4節）、環境の落とし穴（py を使う、clean_workspaces の確認など）は、このプロンプトより優先する。ただし CLAUDE.md の Opus と Sonnet の役割分担（2節・3節の Opus の設計判断・Opus audit、Sonnet の実装）は、Codex には当てはまらないので、下の「Codex での読み替え」に従う。CLAUDE.md が参照するグローバル規則（~/.claude/CLAUDE.md）は読めなくてよい。
2. docs/car-references/ の README-ROAD.md（正面・真横・真後ろの輪郭の基準の写真）、EXTRA-VIEWS-ROAD.md（斜め・高い位置・真上・細部の写真）、MEASURE-ROAD.md（測り方、記録の置き場所、許容誤差、食い違ったときの扱い）、references-road.json（機械可読版）。
3. docs/road-metrology/README.md、docs/road-metrology/calibrated-views/README.md と check_numbers.py、tools/road_metrology.py。測定の原則と、カメラの投影式、目印の付け方はこれに従う。
4. ロードカーの車体を作っているコード：ue/Source/RaceSpectator/RoadCarGrid.cpp と Road*.h（RoadSectionLines.h、RoadR35Measured.h、RoadR8Measured.h など）。以前の測定に基づく作り直しの例として docs/road-metrology/r35-rebuild.md も読む。
5. docs/road-class.md と assets/vehicles/road_*.spec.json（諸元）。

## 作業の前に決めること
- この作り直しは描画側の大きな変更なので、コードを変える前に Design Contract を自分で書き、docs/car-references/measurements-road/DESIGN-CONTRACT.md に置く。中身：作り直す範囲（車体の面、継ぎ目、塗り分け、部品）、変えないもの（下の「変えないもの」）、合格基準（MEASURE-ROAD.md の7節）、確かめ方（下の「確かめ方」）、記録の置き場所（MEASURE-ROAD.md の6節）、モデルを撮る仕組みを新しく作るならその形（描画側だけに作ること）。
- 書いたら、コードを変える前に一度止まり、Design Contract の要点をユーザーに示して確認を取る。ユーザーが OK と言うまで、コード（ue/ 以下、crates/ 以下、assets/ 以下）は変えない。写真の保存と測定（手順1・2）は確認を待たずに進めてよい。ユーザーが直すよう言ったら、直した版をもう一度示す。
- 合格基準は、直す前に docs/car-references/measurements-road/<車種id>/notes.md にも書く。

## Codex での読み替え（CLAUDE.md の Opus・Sonnet の役割）
- 「Opus の Design Contract を先に確定する」→ 上のとおり、自分で書いてユーザーの確認を取る。
- 「Sonnet が実装する」→ 自分で実装する。
- 「実装後に1回の bounded Opus audit」→ 1台を仕上げるたびに、差分を Design Contract と「変えないもの」に照らして自分で点検し、結果を notes.md と報告に書く。独立した点検が要るとユーザーが言ったら、そのとき従う。
- stop rule の「Opus が次の修正を決めて事前登録する」→ 原因の証拠を取り、次の修正を notes.md に先に書いてから直す。同じ基準で2回不合格になったら、次の修正の前に、その車の作り方全体（断面の取り方、目印、縮尺）を見直して notes.md に書く。
- 「凍結クレートや契約の範囲外に及ぶ修正は Opus ゲートで判断し、ユーザーに戻さない」→ Opus がいないので、凍結範囲（crates/sim-vehicle/**、crates/sim-driver/**）、CRITICAL の不変条件、Design Contract の範囲の外に及ぶ修正は、自分で決めずに止まってユーザーに聞く。
- 修正するかどうかは、何回目の不合格でもユーザーに聞かない（CLAUDE.md の stop rule のとおり）。聞くのは、合格基準を緩めるとき、不合格のまま受け入れるとき、上の範囲外の修正、ユーザーの要件を変えるときだけ。

## 変えないもの
- crates/sim-vehicle/** と crates/sim-driver/** を含むレースの計算（Rust）。CLAUDE.md の5節の不変条件。
- assets/vehicles/road_*.spec.json の値。車両の物理の値。
- ホイール・サスペンション・ドライバー・室内の位置関係と、レースの挙動。
- テストで固定された部品の名前とスロットがあれば、その名前と数。
- 写真はリポジトリに入れない。target/ 以下に置く。

## 写真の使い方（必ず守る）
- 形の合否判定に使うのは、references-road.json の views で class が outline の写真（正面・真横・真後ろ）と、諸元の寸法だけ。
- extra_views（斜め・高い位置・真上・細部）は、各写真の use に書いた用途だけに使う。斜め・高い位置・真上はカメラの位置を解いて、継ぎ目・塗り分けの線の3D位置を求めることと、検証に使う。細部は部品の中の比率と、有無・数・配置の確認だけに使う。
- match が「ほぼ一致（違いあり）」の写真は、differences に書いた違いを形に入れない。checked が「ファイル名と説明のみ」の写真は、使う前に開いて中身を確かめる。
- CG・レンダリング（Edmunds で白背景の車、ファイル名に izmo を含むもの）、別の年式・グレードの写真、改造車の写真は使わない。ページが消えていたら、その写真を「使えなかった」と notes.md に書く。
- 写真が足りないとき（ページが消えた、測りたい部位がどの写真にも写っていない、斜め・高い位置・真上の角度が足りない）は、web 上から写真を探して足してよい。そのときは MEASURE-ROAD.md の2節「写真を足すとき」に従い、年式・グレード（型式）が references-road.json の vehicle と同じ車の写真だけを使い、根拠と出典を added_views.csv と notes.md に書く。条件に合う写真が見つからなければ、その部位は写真から測らず今の形を残す。
- 例外として、references-road.json で outline になっている GT-R NISMO の正面と真後ろ（日産の公式画像で、CGの可能性がある）と、MC20 の extra_views（マセラティの発表用画像で、写真かCGか確かめていない）は、書いてある用途に使ってよい。
- identification_caveats と photo_notes を読み、社外品の部品や限定車の色・ホイールを形に入れない。

## カマロと GT-R の対象グレード
- カマロは Camaro SS 1LE（2024年、6速MT）、GT-R は GT-R NISMO（2024年モデル）に合わせる。
- 寸法の基準：下書きPR #70（ブランチ vehicle-specs-ss1le-nismo）が master にマージ済みなら、road_camaro_zl1.spec.json と road_gtr.spec.json の値を使う。未マージなら、references-road.json の identification_evidence にある新しいグレードの値を使い、spec_file は変えない。どちらを使ったかを notes.md に書く。
- docs/road-metrology/ にある R35 の以前の測定は GT-R Premium の写真なので、NISMO で形が違う前後のバンパー・ウイング・ホイールには使わない。

## 1台ごとの手順
1. 写真をそろえる（MEASURE-ROAD.md の2節）。views と extra_views の写真を local_file の場所に保存し、sources.csv に出典URL・ファイル名・SHA-256・幅と高さを書く。
2. 写真を測る（MEASURE-ROAD.md の3〜5節）。
   - 正面・真横・真後ろで縮尺を決め、確かめの寸法が諸元と ±1.0% 以内か調べる（scales.csv）。
   - 外形、継ぎ目、塗り分け、灯火、開口、窓、飾りに目印を付ける（landmarks.csv、lines.csv）。
   - 斜め・高い位置・真上の写真でカメラの位置を解き（cameras.csv）、継ぎ目・塗り分けなどの点の3D位置を三角測量する（points_cm.csv、高信頼・低信頼を付ける）。
   - 細部の写真から部品の中の比率と数を測る（ratios.csv）。
   - 斜めの写真のうち1枚（use に pose_holdout があるもの）を検証用に残し、測定にもモデル合わせにも使わない。
3. 今のモデルを同じ方法で測る（直す前）。モデルを、正面・真横・真後ろは正射影で、斜め・高い位置・真上は手順2で解いたカメラと同じ位置・向き・画角で撮り、同じ目印を付けて model_vs_photo.csv に「前」として書く。モデルの撮影には、ガレージ表示（-SimAppGarage=road -SimAppGarageCar=n）を土台にした撮影用の起動オプションを使う。決まった位置・向き・画角・正射影で撮る仕組みがなければ、描画側だけに作る（レースの計算は変えない）。
4. 作り直す。
   - 車体の面は、測った外形と、高信頼の3D点から作った断面（前車軸、Aピラーの根元、Bピラー、後ろ車軸など、少なくとも6か所）を通るように作る。屋根・ボンネット・トランクの面は、上から見える写真（高い位置・真上）がある車種ではそれも使う。
   - 継ぎ目は、測った位置に本物の溝（すき間と奥の面）として作る。すき間の幅は写真で測れればその値、測れなければ 4 mm とし、どちらにしたか notes.md に書く。
   - 塗り分けは、測った線の位置で材質（マテリアルのスロット）を分ける。テクスチャの絵で描かない。
   - ライト・グリル・吸気口・排気口・窓は、測った外形の位置に作る。奥行きは、2枚以上の写真で決まったものだけを変え、決まらないものは今の形を残す。
   - 1台の中では、一度に1つの部位だけを直す（例：側面シルエット、屋根とガラスの線、ボンネット先端と継ぎ目、前バンパーと開口、ドアの継ぎ目、リアウイング、ディフューザー、ライト）。
5. 測り直す（直した後）。手順3と同じ方法で撮って測り、MEASURE-ROAD.md の7節の基準で合否を出し、model_vs_photo.csv に「後」として書く。最後に、検証用に残した斜めの写真でも確かめる。不合格なら、上の「Codex での読み替え」の stop rule に従って原因を調べ、次の修正を notes.md に書いてからやり直す。修正するかどうかはユーザーに聞かない。基準を緩めるとき、不合格のまま受け入れるときは、ユーザーに確認する。
6. 記録する。部位ごとにコミットし、CLAUDE.md と TESTING.md が指定するテスト（cargo test --release ほか）を通す。コミットは作業用のブランチに積み、master への push やマージはしない。重ねた画像は target/car-references/<車種id>/overlays/ に置き、コミットしない。

## 写真と寸法が食い違ったとき
- MEASURE-ROAD.md の8節に従う。信頼する順番は、公式の諸元、輪郭の基準の写真、斜め・高い位置・真上の写真の三角測量（高信頼の点）、細部の写真の比率、今のモデルの順。
- 2枚以上の別々の写真が同じ向きに諸元と違っていたら、spec_file は変えず、notes.md に書いて最後の報告でユーザーに伝える。

## 確かめ方
- 描画は KJPC でビルドして確かめる（tools/ue_build/ の手順、HANDOFF.md の注意に従う）。
- Road Sport のガレージ表示で、作り直した車を正面・真横・真後ろ・斜めから撮り、写真と並べた画像を target/ に保存する。
- 合否の数値は model_vs_photo.csv と notes.md に書く。

## 報告
1台目（スープラ）のあとと、全車の最後に、次を報告する。報告のあとは止まって、ユーザーの返事を待つ。
- 車種ごとに作り直した部位と、外形・継ぎ目と塗り分け・検証用の写真の数値（前→後）、合否。
- 低信頼のまま残した点と、使えなかった写真、web 上から足した写真（年式・グレードの根拠つき）。
- 諸元と写真の食い違い（spec_file を直すかどうかはユーザーが決める）。
- 緩めた基準や不合格のまま残したもの（あれば）。
- 自己点検の結果（Design Contract と「変えないもの」に照らして外れたところがないか）。
```
