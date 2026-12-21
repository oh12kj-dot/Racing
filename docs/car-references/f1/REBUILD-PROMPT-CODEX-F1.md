# F1（AX-26）の3Dモデル作り直しプロンプト（Codex 版）

2026-12-21 作成。[REBUILD-PROMPT-F1.md](REBUILD-PROMPT-F1.md)（Claude Code 向け）を、OpenAI の Codex で動くように書き直したもの。写真の使い方、測り方、合格基準、変えないもの、3段の進め方は同じ。写真の一覧は [README-F1.md](README-F1.md)、測り方は [MEASURE-F1.md](MEASURE-F1.md)。

Claude Code 版との違い（ロードカーの [../REBUILD-PROMPT-CODEX.md](../REBUILD-PROMPT-CODEX.md) と同じ読み替え）：
- CLAUDE.md の「Opus の Design Contract」「Opus audit」「Sonnet が実装」は、Codex では呼べない。代わりに、Codex が自分で Design Contract を書き、**KJ の確認を取ってからコードを変える**。実装後の Opus audit は、Codex の自己点検と報告に置き換える。
- stop rule で「Opus が次の修正を決める」ところは、Codex が原因と次の修正を notes.md に先に書いてから直す形にする。凍結範囲や Design Contract の外に及ぶ修正は、Codex が自分で判断せず KJ に聞く。
- リポジトリに AGENTS.md はない。規則は CLAUDE.md をファイルとして読ませて守らせる（CLAUDE.md が参照するグローバル `~/.claude/CLAUDE.md` は Codex からは読めないので、その分はこのプロンプトに書いた）。
- サブエージェントなど Claude 専用の機能には頼らない。

## 渡し方
1. KJPC で Codex（Codex CLI か Codex のデスクトップアプリ）を、Racing の作業フォルダを開いて起動する。描画のビルド（UE）と確かめは KJPC でしかできないので、クラウドの Codex は使わない。
2. 下の「プロンプト」の節の中身（```text から ``` の間）を、Codex の最初のメッセージとしてそのまま貼る。ブランチの取り込み（git fetch・checkout）は Codex がプロンプトの「最初にやること」で自分でする。KJ が先に git を操作する必要はない。
3. Codex が止まって聞いてきたら答える。止まるのは、コミットしていない変更が見つかったとき、Design Contract を書いたとき（特に、どの部品を車体の色にし、どれをカーボンにするかの一覧）、第1段・第2段・第3段のあと。

## 渡す前に KJ が決めること
1. 形の基準にする実車：この一覧は **Mercedes-AMG F1 W17 の 2026年オーストリアGP〜イギリスGP の仕様**で作った。別のチームや別のレースにするなら、写真を集め直す。
2. 塗装の分かれ目の扱い：AX-26 の架空の配色は残し、写真からは「塗った面と、塗っていないカーボンの部品の境目」と「部品の継ぎ目」だけを測る（MEASURE-F1.md の7節）。メルセデスの模様はまねない。この方針でよいか。

## プロンプト

```text
Racing リポジトリ（github.com/oh12kj-dot/Racing）の Formula クラスの車（AX-26、24台同じ車体）の3Dモデルを、実車の参照写真から測った値に合わせて作り直してください。形の基準は Mercedes-AMG F1 W17 E Performance の 2026年オーストリアGP〜イギリスGP の仕様です。外形（シルエット）だけでなく、部品の継ぎ目、塗った面とカーボンの部品の境目、フロントウイング・サイドポッドの吸気口・ハロー・ミラー・エンジンカバー・フロア・ディフューザー・リアウイングなどの部品の位置と形も、写真から測りながら合わせます。AX-26 は架空の車のままにし、W17 のリバリー、スポンサーの文字、チームのロゴは写しません。

進め方は次の3段です。これはユーザー（KJ）の指示なので、CLAUDE.md の「次の明確な作業へ自動で進む」より優先します。
- 第1段：ガレージの0番の車で、真横の写真で測れる部位（真横のシルエット、ノーズの上の線、サイドポッドの肩と下のえぐれ、エンジンカバーの背骨の線、ロールフープとエアボックス、フロアの縁の高さ）を、下の「部位ごとの手順」の最後まで仕上げる。仕上がったら止まって報告する。
- 第2段：KJ が続けるよう言ったら、残りの部位（フロントウイング、前のコーナー、ハロー、ミラー、コクピットの縁、サイドポッドの吸気口、エンジンカバーのルーバーと出口、フロアの細部、ディフューザー、リアウイングとビームウイング、後ろのコーナー、塗装の分かれ目）を1つずつ直す。
- 第3段：24台全部をガレージで回して、配色とゼッケンが正しく出ること、形がどの車でも同じことを確かめて報告する。

## 最初にやること（準備。KJ は何もしなくてよい）
このプロンプトは、KJ が KJPC で貼るだけで始められるように書いてある。git の操作とファイルの取り込みは自分でする。
1. 今いるフォルダが Racing の作業ツリーか確かめる（`git rev-parse --show-toplevel` が通り、`git remote -v` に github.com/oh12kj-dot/Racing がある）。違ったら、KJPC の中で Racing の作業ツリーを探す（`.git` があり、上の remote を持つフォルダ。見つかったものが1つならそこへ移る）。見つからない、または2つ以上あってどれか決められないときは、止まって KJ に場所を聞く。
2. `git status --porcelain` で、コミットしていない変更がないか確かめる。あれば何も変えずに止まり、変更のあるファイルの一覧を KJ に報告して、どうするか聞く（stash・コミット・破棄を自分で決めない）。今のブランチ名も報告に書く。
3. `git fetch origin f1-car-references-2026-12-21` のあと、作業用のブランチ `f1-rebuild-<今日の日付>` を `origin/f1-car-references-2026-12-21` から切って移る（`git switch -c f1-rebuild-YYYYMMDD origin/f1-car-references-2026-12-21`）。master には触らない。fetch が失敗したら、そのエラーをそのまま KJ に報告して止まる。
4. docs/car-references/f1/README-F1.md があることを確かめてから、下の「最初に読むもの」に進む。

## 最初に読むもの
1. CLAUDE.md と HANDOFF.md。このリポジトリには AGENTS.md がないので、CLAUDE.md をこの作業の規則として読み、守る。凍結範囲、CRITICAL の不変条件（5節）、テスト、stop rule（4節）、環境の落とし穴（py を使う、clean_workspaces の確認など）は、このプロンプトより優先する。ただし CLAUDE.md の Opus と Sonnet の役割分担（2節・3節の Opus の設計判断・Opus audit、Sonnet の実装）は、Codex には当てはまらないので、下の「Codex での読み替え」に従う。CLAUDE.md が参照するグローバル規則（~/.claude/CLAUDE.md）は読めなくてよい。
2. docs/car-references/f1/ の README-F1.md（写真の一覧と、仕様の範囲を決めた根拠）、MEASURE-F1.md（F1 用の測り方）、references-f1.json（機械可読版）。共通の手順として docs/car-references/MEASURE.md も読む。（上の準備で切ったブランチにある。）
3. docs/road-metrology/README.md、docs/road-metrology/calibrated-views/README.md と check_numbers.py、tools/road_metrology.py。測定の原則と、カメラの投影式、目印の付け方はこれに従う。
4. F1 の車体を作っているコード：ue/Source/RaceSpectator/FormulaGrid.cpp と FormulaGrid.h、SpectatorBodyMesh.h（メッシュの部品）、DriverPlayback.h（ドライバーの腕）、PitCrewPlayback.*（ピット作業員とタイヤの位置）。設計の経緯は docs/formula-sprint.md、docs/formula-art.md（実写比較の撮り方と、body-local のカメラ位置の表）、docs/pit-crew-playback.md。
5. assets/vehicles/formula_x.spec.json（諸元）。

## 作業の前に決めること
- この作り直しは描画側の大きな変更なので、コードを変える前に Design Contract を自分で書き、docs/car-references/f1/measurements/DESIGN-CONTRACT.md に置く。中身：作り直す範囲（車体の面、部品、継ぎ目、塗装の分かれ目）、変えないもの（下の「変えないもの」）、W17 の形を AX-26 の諸元に移す決まり（MEASURE-F1.md の5節）、どの部品を車体の色（Paint）にし、どれをカーボン（Trim・Carbon）にするかの一覧（MEASURE-F1.md の7節）、合格基準（MEASURE-F1.md の9節）、確かめ方（下の「確かめ方」）、記録の置き場所（MEASURE-F1.md の8節）、モデルを撮る仕組みを新しく作るならその形（描画側だけに作ること）。
- 書いたら、コードを変える前に一度止まり、Design Contract の要点（特に、どの部品を車体の色にし、どれをカーボンにするかの一覧）をユーザーに示して確認を取る。ユーザーが OK と言うまで、コード（ue/ 以下、crates/ 以下、assets/ 以下）は変えない。写真の保存と測定（手順1・2）は確認を待たずに進めてよい。ユーザーが直すよう言ったら、直した版をもう一度示す。
- 合格基準は、直す前に docs/car-references/f1/measurements/ax26/notes.md にも書く。

## Codex での読み替え（CLAUDE.md の Opus・Sonnet の役割）
- 「Opus の Design Contract を先に確定する」→ 上のとおり、自分で書いてユーザーの確認を取る。
- 「Sonnet が実装する」→ 自分で実装する。
- 「実装後に1回の bounded Opus audit」→ 各段を仕上げるたびに、差分を Design Contract と「変えないもの」に照らして自分で点検し、結果を notes.md と報告に書く。独立した点検が要るとユーザーが言ったら、そのとき従う。
- stop rule の「Opus が次の修正を決めて事前登録する」→ 原因の証拠を取り、次の修正を notes.md に先に書いてから直す。同じ基準で2回不合格になったら、次の修正の前に、その部位の作り方全体（断面の取り方、目印、縮尺、W17 から AX-26 への移し方）を見直して notes.md に書く。
- 「凍結クレートや契約の範囲外に及ぶ修正は Opus ゲートで判断し、ユーザーに戻さない」→ Opus がいないので、凍結範囲（crates/sim-vehicle/**、crates/sim-driver/**）、CRITICAL の不変条件、Design Contract の範囲の外に及ぶ修正は、自分で決めずに止まってユーザーに聞く。
- 修正するかどうかは、何回目の不合格でもユーザーに聞かない（CLAUDE.md の stop rule のとおり）。聞くのは、合格基準を緩めるとき、不合格のまま受け入れるとき、上の範囲外の修正、ユーザーの要件を変えるときだけ。

## 変えないもの
- crates/sim-vehicle/** と crates/sim-driver/** を含むレースの計算（Rust）。CLAUDE.md の5節の不変条件。
- assets/vehicles/formula_x.spec.json の値（ホイールベース 3.40 m、トレッド、タイヤの半径と幅、全幅、全高、車高を含む）。
- 4つの車輪の位置と大きさ、車輪の回転とサスペンションの動き（Apply が記録の車輪の姿勢を使う仕組み）。
- ドライバー（ヘルメット、腕と手、ステアリングの位置と操作、Controls と Instruments。Instruments は UpdateMeshSection のため頂点の並びが固定）、車内視点のカメラ（FFormulaGrid::View、docs/formula-art.md の formulaeye）。
- ピット作業員の立つ位置と、タイヤ交換の位置関係（docs/pit-crew-playback.md の AX-26 のタイヤのすき間）。
- 24台の配色の割り当て、ノーズのゼッケン（形は直してよいが、番号の付け方は変えない）、ガレージ（-SimAppGarage=formula）の動き。
- 写真はリポジトリに入れない。target/ 以下に置く。W17 のリバリー、スポンサーの文字、チームのロゴは写さない。

## 写真の使い方（必ず守る）
- 形の合否判定に使うのは、references-f1.json の views で class が outline の写真（今は真横の1枚だけ）と、諸元の寸法だけ。正面・真後ろの輪郭の基準の写真はない（MEASURE-F1.md の4.2）。
- extra_views は、各写真の use に書いた用途だけに使う。outline_check は縮尺と外形の確かめだけ、斜めはカメラを解いて3D の位置を求めることと検証、細部は比率と有無・数・配置だけ。
- checked が「サムネイルで向きを確認」「ファイル名と説明のみ」の写真は、使う前に開いて、撮影日（2026-06-26〜28 か 2026-07-03〜05）・車（W17）・向きを確かめる。違ったら使わず、notes.md に書く。
- 写真ごとに前後の翼の開閉を確かめて wing_states.csv に書き、MEASURE-F1.md の3節に従う（フラップは閉じた写真だけで測る）。走行中の車高・傾き・タイヤのたわみ・前輪の切れ角の扱いも3節に従う。
- 写真が足りないとき（正面・真後ろ・斜め後ろ・真上がない、測りたい部位がどの写真にも写っていない、ページが消えた）は、web 上から写真を探して足してよい。そのときは MEASURE-F1.md の2節に従い、W17 の 2026年オーストリアGP かイギリスGP の週末に撮ったと確かめられる写真だけを使い、根拠と出典を added_views.csv と notes.md に書く。発表時の CG、図解、ゲームの画面、別のレースの写真は使わない。見つからなければ、その部位は写真から測らず今の形を残す。

## 部位ごとの手順
1. 写真をそろえる（MEASURE-F1.md の2節）。views と extra_views の写真を local_file の場所に保存し、sources.csv に出典URL・ファイル名・SHA-256・幅と高さ・撮影日時・レース・セッション・焦点距離を書く。
2. 写真を測る（MEASURE-F1.md の3〜6節）。
   - 真横で縮尺を決め（前後のタイヤの横の直径）、前後の縮尺の差が ±1.0% 以内か調べる（scales.csv）。W17 のホイールベース・全長・全高を測って notes.md に書く。
   - 外形、継ぎ目、塗装の分かれ目、開口、部品に目印を付ける（landmarks.csv、lines.csv）。
   - 斜めの写真でカメラの位置（と車体のピッチ・ロール）を解き（cameras.csv）、点の3D 位置を三角測量する（points_cm.csv、高信頼・低信頼を付ける）。
   - 細部の写真から部品の中の比率と数を測る（ratios.csv）。
   - f1_x03 を検証用に残し、測定にもモデル合わせにも使わない。
   - 測った W17 の点を、MEASURE-F1.md の5節の決まりで AX-26 の諸元に移し、mapping.md に書く。
3. 今のモデルを同じ方法で測る（直す前）。ガレージ（-SimAppGarage=formula -SimAppGarageCar=0）を土台にした撮影用の起動オプションで、真横は正射影、斜めは手順2で解いたカメラと同じ位置・向き・画角で撮り、同じ目印を付けて model_vs_photo.csv に「前」として書く。決まった位置・向き・画角・正射影で撮る仕組みがなければ、描画側だけに作る（レースの計算は変えない）。docs/formula-art.md の venueview の撮り方も参考にする。
4. 作り直す。
   - 車体の面は、測った外形と、高信頼の3D 点から作った断面（ノーズの先端近く、前車軸、コクピットの前端、サイドポッドの吸気口、ロールフープ、サイドポッドの後端、後車軸、少なくとも7か所）を通るように作る。
   - 部品の分かれ目は、測った位置に本物の溝か段差として作る。すき間の幅は写真で測れればその値、測れなければ 3 mm とし、どちらにしたか notes.md に書く。
   - 塗装の分かれ目は、Design Contract で決めた一覧どおりに材質（色の割り当て）を分ける。絵で描かない。
   - 翼は閉じた形で作る。翼の枚数、エンドプレートの形、フラップの後縁の線は、閉じた写真で測った値に合わせる。
   - 開口（サイドポッドの吸気口、エアボックス、エンジンカバーの出口、ルーバー）は、測った外形の位置に作る。奥行きは、2枚以上の写真で決まったものだけを変え、決まらないものは今の形を残す。
   - 一度に1つの部位だけを直す。
5. 測り直す（直した後）。手順3と同じ方法で撮って測り、MEASURE-F1.md の9節の基準で合否を出し、model_vs_photo.csv に「後」として書く。最後に、検証用に残した f1_x03 でも確かめる。不合格なら、下の「Codex での読み替え」の stop rule に従って原因を調べ、次の修正を notes.md に書いてからやり直す。修正するかどうかはユーザーに聞かない。基準を緩めるとき、不合格のまま受け入れるときは、ユーザーに確認する。
6. 記録する。部位ごとにコミットし、CLAUDE.md と TESTING.md が指定するテスト（cargo test --release ほか）を通す。コミットは準備で切った作業用のブランチに積み、master への push やマージはしない。重ねた画像は target/car-references/f1/ax26/overlays/ に置き、コミットしない。

## 確かめ方
- 描画は KJPC でビルドして確かめる（tools/ue_build/ の手順、HANDOFF.md の注意に従う）。
- ガレージ（-SimAppGarage=formula）で、作り直した車を真横・斜め前・斜め後ろ・真上から撮り、写真と並べた画像を target/ に保存する。docs/formula-art.md の formulafront・formulaside・formularear・formulapod・formulaeye の位置からも撮り、直す前と比べる。
- レース（F キーの 5周、G キーの 8周とピットストップ）を1回ずつ動かし、車輪・ドライバーの腕・ピット作業員の位置が崩れていないこと、24台が走ることを確かめる。
- 合否の数値は model_vs_photo.csv と notes.md に書く。

## 報告
第1段のあと、第2段のあと、第3段のあとに、次を報告する。報告のあとは止まって、ユーザーの返事を待つ。
- 直した部位と、外形・継ぎ目と塗装の分かれ目・検証用の写真の数値（前→後）、合否。
- 測った W17 のホイールベース・全長・全高と、AX-26 の諸元との差、5節の移し方で例外にした部位。
- 低信頼のまま残した点、使えなかった写真、web 上から足した写真（撮影日とレースの根拠つき）、翼が開いていて使えなかった写真。
- 諸元と写真の食い違い（spec_file を直すかどうかはユーザーが決める）。
- 緩めた基準や不合格のまま残したもの（あれば）。
- 自己点検の結果（Design Contract と「変えないもの」に照らして外れたところがないか）。
```
