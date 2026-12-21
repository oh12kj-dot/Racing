# GT3 の3Dモデル作り直しプロンプト（Codex 版）

2026-12-21 作成。[REBUILD-PROMPT-GT3.md](REBUILD-PROMPT-GT3.md)（Claude Code 向け）を、OpenAI の Codex で動くように書き直したもの。写真の使い方、測り方、合格基準、変えないものは同じ。

Claude Code 版との違い（ロードカーの Codex 版と同じ）：
- CLAUDE.md の「Opus の Design Contract」「Opus audit」「Sonnet が実装」は、Codex では呼べない。代わりに、Codex が自分で Design Contract を書き、**KJ の確認を取ってからコードを変える**。実装後の Opus audit は、Codex の自己点検と報告に置き換える。
- stop rule で「Opus が次の修正を決める」ところは、Codex が原因と次の修正を notes.md に先に書いてから直す形にする。凍結範囲や Design Contract の外に及ぶ修正は、Codex が自分で判断せず KJ に聞く。
- リポジトリに AGENTS.md はない。規則は CLAUDE.md をファイルとして読ませて守らせる。
- サブエージェントなど Claude 専用の機能には頼らない。

## 渡し方
KJPC で Codex（Codex CLI か Codex のデスクトップアプリ）を、Racing の作業フォルダを開いて起動し、下の「プロンプト」の節の中身を最初のメッセージとして貼るだけ。ブランチ car-references-gt3-2026-12-21 の取り込みと資料の読み込みは、Codex がプロンプトの「最初にすること」で自分で行う。写真を足すために web を見られる設定にしておく（描画のビルドと確かめは KJPC でしかできないので、クラウドの Codex は使わない）。

あとは Codex が止まったときに返事をするだけ。Codex は、Design Contract を書いたところ（OK か直してほしい点を返す）と、Ridge 1台が終わったところ（続けるかどうかを返す）で止まる。コミットしていない変更が作業ツリーにあると、何も変えずに止まって報告する。

## プロンプト

```text
Racing リポジトリ（github.com/oh12kj-dot/Racing）のGT3 クラスの5車種（内部の id は crest・flare・ridge・mesa・ion。いまは GT Crest などの架空の名前）の3Dモデルを、実車の参照写真から測った値に合わせて作り直してください。名前は実車名に変え、メーカーのロゴ・エンブレム・車名の文字が実車にある車は、その位置に付けます。リバリーとゼッケンは今のゲームのままです。外形（シルエット）だけでなく、パネルの継ぎ目、材質の分かれ目（カーボンの地と塗装面など）、ライト・グリル・吸気口・排気口、リアウイング・ディフューザー・カナード・ワイドフェンダーなどの空力部品の位置と形も、写真から測りながら合わせます。

各車の実車の基準（docs/car-references/gt3/references-gt3.json の target_spec）と表示名（display_name）：
- ridge：BMW M4 GT3 EVO（2024年発表、2025年から）。表示名「BMW M4 GT3 EVO」
- flare：Porsche 911 GT3 R（992）モデルイヤー2026。表示名「Porsche 911 GT3 R」
- crest：Mercedes-AMG GT3 EVO（2019年発表、2020年からの2代目）。表示名「Mercedes-AMG GT3 EVO」
- mesa：Ford Mustang GT3 EVO（2026年から。2026-12-21 にユーザーが決定）。表示名「Ford Mustang GT3 EVO」
- ion：Lamborghini Huracán GT3 EVO2（2022年発表、2023年から）。表示名「Lamborghini Huracán GT3 EVO2」

まず Ridge（id: ridge）1台だけを、下の「1台ごとの手順」の最後まで仕上げてください。仕上がったら、残り4台に進む前に一度止まって報告してください。これはユーザー（KJ）の指示なので、CLAUDE.md の「次の明確な作業へ自動で進む」より優先します。報告を見たユーザーが続けるよう言ったら、Flare、Crest、Mesa、Ion の順に1台ずつ進めてください。

## 最初にすること（準備は自分で行う。ユーザーはこのプロンプトを貼るだけ）
1. 今開いているフォルダが Racing の作業ツリーか確かめる（`git remote -v` に github.com/oh12kj-dot/Racing があること）。違えば、KJPC の中で Racing の作業ツリーを探して、そこで作業する。見つからなければ、ここで止まって、どのフォルダかユーザーに聞く。
2. `git status` で、コミットしていない変更や途中のマージ・リベースがないか確かめる。あれば何も変えずに止まり、変更のあるファイルの一覧をユーザーに報告する（消したり退避したりしない）。
3. `git fetch origin car-references-gt3-2026-12-21` のあと、`git checkout -b gt3-rebuild-codex origin/car-references-gt3-2026-12-21` で作業用のブランチを作る（同じ名前があれば日付を付けた名前にする）。資料は docs/car-references/gt3/ にある。
4. 作業中にユーザーに用意してもらうもの（ロゴの画像など）が出ても、それを待たずに進める。用意が要るものは、その車の報告にまとめて書いて聞く。
## 最初に読むもの
1. CLAUDE.md と HANDOFF.md。このリポジトリには AGENTS.md がないので、CLAUDE.md をこの作業の規則として読み、守る。凍結範囲、CRITICAL の不変条件（5節）、テスト、stop rule（4節）、環境の落とし穴（py を使う、clean_workspaces の確認など）は、このプロンプトより優先する。ただし CLAUDE.md の Opus と Sonnet の役割分担（2節・3節の Opus の設計判断・Opus audit、Sonnet の実装）は、Codex には当てはまらないので、下の「Codex での読み替え」に従う。CLAUDE.md が参照するグローバル規則（~/.claude/CLAUDE.md）は読めなくてよい。
2. DECISIONS.md の IP Policy（実在チーム名・スポンサーロゴ・特定チームのリバリー配色を製品に入れない）。GT3 の車名とメーカーのロゴについては、下の「名称とロゴ」のとおりユーザーが 2026-12-21 に方針を変えた。
3. docs/car-references/gt3/ の README-GT3.md（正面・真横・真後ろの写真と、各車の目標の仕様・公式の寸法）、EXTRA-VIEWS-GT3.md（斜め・高い位置・真上・細部の写真）、MEASURE-GT3.md（GT3 の測り方、記録の置き場所、許容誤差、食い違ったときの扱い、部位ごとの注意）、references-gt3.json（機械可読版）。どれも「最初にすること」で取り込んだブランチにある。ロードカーの docs/car-references/MEASURE-ROAD.md も土台として読む。
4. docs/road-metrology/README.md、docs/road-metrology/calibrated-views/README.md と check_numbers.py、tools/road_metrology.py。測定の原則、カメラの投影式、目印の付け方はこれに従う。
5. GT3 の車体を作っているコード：tools/blender/README.md、generate.py（--variant）、build_vehicle.py、gt3_body.py・gt3_coachwork.py・gt3_surface.py・gt3_greenhouse.py・gt3_optics.py・gt3_wheelhouse.py・gt3_fidelity.py、expansion_presentation_specs.py（Mesa と Ion の表示用 GLB をホイールベース 2.75 m にそろえる処理）、検査の check_gt3_*.py。取り込みは tools/ue_python/README.md、配布は tools/ue_build/README-distribution.md。
6. これまでの GT3 の外装の記録：docs/gt3-groundup-plan.md、docs/gt3-groundup-verification.md、docs/gt3-surface.md、docs/gt3-fidelity.md、docs/gt3-optics.md、docs/spectator-gt3-exterior-reference.md、docs/spectator-gt3-grid-expansion.md。経緯として読み、そこに出てくる写真や数値を測定値として再利用しない（MEASURE-GT3.md 6節）。
7. assets/vehicles/gt3_*.spec.json と crates/sim-core/src/variants.rs（車種の並びと、ガレージ表示の番号と車種の対応）。

## 作業の前に決めること
- この作り直しは描画側の大きな変更なので、コードを変える前に Design Contract を自分で書き、docs/car-references/gt3/measurements/DESIGN-CONTRACT.md に置く。中身：作り直す範囲（車体の面、継ぎ目、材質の分かれ目、空力部品、部品）、変えないもの（下の「変えないもの」）、合格基準（MEASURE-GT3.md の7節）、確かめ方（下の「確かめ方」）、記録の置き場所（MEASURE-GT3.md の6節）、モデルを撮る仕組みを新しく作るならその形（描画側だけに作ること）。
- 書いたら、コードを変える前に一度止まり、Design Contract の要点をユーザーに示して確認を取る。ユーザーが OK と言うまで、コード（tools/blender/ の車体の生成、ue/ 以下、crates/ 以下、assets/ 以下）は変えない。写真の保存・足すこと・測定（手順1・2）は確認を待たずに進めてよい。ユーザーが直すよう言ったら、直した版をもう一度示す。

## Codex での読み替え（CLAUDE.md の Opus・Sonnet の役割）
- 「Opus の Design Contract を先に確定する」→ 上のとおり、自分で書いてユーザーの確認を取る。
- 「Sonnet が実装する」→ 自分で実装する。
- 「実装後に1回の bounded Opus audit」→ 1台を仕上げるたびに、差分を Design Contract と「変えないもの」に照らして自分で点検し、結果を notes.md と報告に書く。独立した点検が要るとユーザーが言ったら、そのとき従う。
- stop rule の「Opus が次の修正を決めて事前登録する」→ 原因の証拠を取り、次の修正を notes.md に先に書いてから直す。同じ基準で2回不合格になったら、次の修正の前に、その車の作り方全体（断面の取り方、目印、縮尺、合わせた空力の状態）を見直して notes.md に書く。
- 「凍結クレートや契約の範囲外に及ぶ修正は Opus ゲートで判断し、ユーザーに戻さない」→ Opus がいないので、凍結範囲（crates/sim-vehicle/**、crates/sim-driver/**）、CRITICAL の不変条件、Design Contract の範囲の外に及ぶ修正は、自分で決めずに止まってユーザーに聞く。
- 修正するかどうかは、何回目の不合格でもユーザーに聞かない（CLAUDE.md の stop rule のとおり）。聞くのは、合格基準を緩めるとき、不合格のまま受け入れるとき、上の範囲外の修正、ユーザーの要件を変えるときだけ。
- 1台ごとに、合わせる空力の状態（リアウイングの角度・ガーニー、ダイブプレーン、スプリッター、車高）を1つに決めて notes.md に書く。ふつうは輪郭の基準の写真（スタジオ・ピットの静止の写真）の状態にする。
- 合格基準は、直す前に docs/car-references/gt3/measurements/<車種id>/notes.md に書く。

## 変えないもの
- crates/sim-vehicle/** と crates/sim-driver/** を含むレースの計算（Rust）。CLAUDE.md の5節の不変条件。
- assets/vehicles/gt3_*.spec.json の値（物理の値）。形を公式値と写真に合わせた結果 spec の全長・全幅・全高と違っても、spec は変えず、差を notes.md と報告に書く。
- 内部の id（crest・flare・ridge・mesa・ion）、spec の id、テストと検査が使う名前。車輪の位置とホイールベース、Mesa と Ion の表示用 GLB のホイールベース 2.75 m への正規化と表示時の縮め方、当たり判定、ランプの点灯の仕組み、ドライバー・室内・ケージの位置関係、レースの挙動。
- テストと検査（check_gt3_*.py、UE の取り込み）が頼っている部品の名前・スロット・プレフィックス（たとえば rear_lamp_）とその数。
- ゲームのリバリー（24色の塗装と柄）とゼッケンのマスク。実在チームの名前・リバリー配色・スポンサーロゴはモデルにもテクスチャにも入れない。メーカーのロゴ・エンブレム・車名の文字だけは、下の「名称とロゴ」のとおり付ける。
- 写真はリポジトリに入れない。target/ 以下に置く。

## 写真の使い方（必ず守る）
- 形の合否判定に使うのは、references-gt3.json の views で class が outline の写真（正面・真横・真後ろ）と、公式の寸法だけ。class が missing（未確保）の視点は、手順1で写真を足してから測る。足せなければ、その視点のシルエットは今の形を残す。
- extra_views は、各写真の use に書いた用途だけに使う。unusable が true のもの（CG・合成と判断した記録）はどの用途にも使わない。checked が「ファイル名と説明のみ」と、match が「未確認」の写真は、使う前に開いて、車種・目標の仕様・角度を確かめる（見分け方は README-GT3.md の「特定の根拠」）。
- match が「ほぼ一致（違いあり）」の写真は、differences に書いた違いを形に入れない。
- CG・レンダリング・合成、レースゲームの画面、模型、別の仕様（前の Evo・後継車）の写真は使わない。メーカーの発表用画像は CG のことが多いので、実写と確かめられたものだけを使う。
- 写真が足りないとき（未確保の視点、ページが消えた、測りたい部位がどの写真にも写っていない、斜め・高い位置・真上の角度が足りない）は、web 上から写真を探して足してよい。そのときは docs/car-references/gt3/MEASURE-GT3.md の2節「写真を足すとき」に従い、目標の仕様（世代・Evo・年）が同じ車の実写だけを使い、根拠と出典を added_views.csv と notes.md に書く。条件に合う写真が見つからなければ、その部位は写真から測らず今の形を残す。
- リバリー・デカール・ゼッケン・スポンサーロゴの色の境目は測らない。材質が変わる線（カーボンの地、塗装・電着の面、ガラス、メッシュ、ゴム）だけを material の線として測る。メーカーのロゴ・エンブレム・車名の文字は badge として位置と大きさを測る（MEASURE-GT3.md 3節）。
- 走行中の写真は車高と姿勢が静止時と違う。高さの基準にせず、カメラを解くときはタイヤの点を使わない（MEASURE-GT3.md 4.3）。

## 公式の寸法がない車
- Crest のホイールベース、Mesa と Ion の寸法は、公式値が見つかっていない（README-GT3.md の各車の注意）。手順1で、メーカーの資料・ホモロゲーションの資料・メーカーの技術資料を探し、見つかれば出典つきで notes.md に書いて使う。見つからなければ MEASURE-GT3.md 4.1・4.2 のとおり spec のホイールベースと、真横の写真から測った高さで縮尺を決め、そうしたことを scales.csv と notes.md に書く。

## Mesa の仕様の確認
- Mesa は Mustang GT3 EVO（2026年から）に合わせる（2026-12-21 にユーザーが決定）。見分け方は前バンパーの角の2段のダイブプレーン（EVO だけ）。
- 初期型（2024〜2025年）の写真は「ほぼ一致（違いあり）」として、EVO と違う部位（前バンパー下・ダイブプレーン・スプリッター・ディフューザー）には使わない。

## 名称とロゴ
- 表示名：ロードカーの表示名の表（ue/Source/RaceSpectator/RoadSportRoster.h の DisplayNames）と同じ形で、GT3 の表示名を1か所の表にまとめ、ガレージ表示の題（今は「GT3 / CAR n」）や、車名を出しているところはその表から取る。表示名は references-gt3.json の display_name。内部の id は変えない。spec の name を変えるかは、テストと取り込みが name に頼っていないか確かめてから決め、notes.md に書く。
- ロゴ・エンブレム・車名の文字：references-gt3.json の各車の badges にあるものを、実車と同じ場所に付ける。位置と大きさは写真から測る（MEASURE-GT3.md 3節の badge、7節の基準）。形を写真からなぞって作らない。メーカーが報道用に配っているロゴの画像か、ユーザーが用意した画像を使う。どちらもないときは、その場所を空けたまま位置と大きさだけを記録して先に進み、報告でユーザーに画像を用意するか聞く。
- ロゴはアセットとして差し替えられる形にする：ロゴの画像は車ごとに別ファイル（例：assets/vehicles/gt3_badges/<id>/ の下）に置き、どの車のどこに何を付けるかは1つの表（1つのファイル）にまとめる。全部のロゴを1か所の設定で外せるようにする。
- 実車の名称やロゴは、配布するときにメーカーの許諾が要る場合がある。
- DECISIONS.md の IP Policy に、2026-12-21 のユーザーの決定（GT3 は実車名とメーカーのロゴを使う。実在チームの名前・リバリー配色・スポンサーロゴは引き続き入れない）を追記する。

## 1台ごとの手順
1. 写真をそろえる（MEASURE-GT3.md の2節）。views と extra_views の写真を local_file の場所に保存し、sources.csv に出典URL・ファイル名・SHA-256・幅と高さを書く。「ファイル名と説明のみ」の写真を開いて確かめる。未確保の視点の写真を「写真を足すとき」に従って探して足す（added_views.csv）。公式の寸法がない車は、ここで資料も探す。
2. 写真を測る（MEASURE-GT3.md の3〜5節）。
   - 正面・真横・真後ろで縮尺を決め、確かめの寸法が公式値と許容誤差以内か調べる（scales.csv）。
   - 外形、継ぎ目、材質の分かれ目、灯火、開口、窓、アーチ、空力部品、留め具に目印を付ける（landmarks.csv、lines.csv）。
   - 斜め・高い位置・真上の写真でカメラの位置を解き（cameras.csv）、点の3D位置を三角測量する（points_cm.csv、高信頼・低信頼を付ける）。
   - 細部の写真から部品の中の比率と数を測る（ratios.csv）。
   - 斜めの写真のうち1枚（use に pose_holdout があるもの。README-GT3.md・EXTRA-VIEWS-GT3.md に「検証用の第一候補」とあればそれ）を検証用に残し、測定にもモデル合わせにも使わない。
3. 今のモデルを同じ方法で測る（直す前）。generate.py でその車の GLB を作り、どの spec からどの縮尺で作られたかを確かめて notes.md に書く（Mesa と Ion はホイールベース 2.75 m にそろえた GLB なので、実際のホイールベースに直して比べる）。モデルを、正面・真横・真後ろは正射影で、斜め・高い位置・真上は手順2で解いたカメラと同じ位置・向き・画角で撮り、同じ目印を付けて model_vs_photo.csv に「前」として書く。tools/blender/render_views.py は透視投影なので、正射影と任意のカメラで撮る仕組みがなければ、描画側（tools/blender/ の新しいスクリプト）にだけ作る。最終の確かめは UE のガレージ表示（-SimAppGarage=gt3 -SimAppGarageCar=n。番号と車種の対応は variants.rs で確かめる）で行う。
4. 作り直す。
   - 車体の面は、測った外形と、高信頼の3D点から作った断面（前車軸、Aピラーの根元、Bピラー、後ろ車軸、ウイングの取付位置など、少なくとも6か所）を通るように作る。屋根・ボンネット・デッキの面は、高い位置・真上の写真がある車種ではそれも使う。
   - 継ぎ目は、測った位置に本物の溝（すき間と奥の面）として作る。すき間の幅は写真で測れればその値、測れなければ 4 mm とし、どちらにしたか notes.md に書く。テープやリバリーで隠れて測れない継ぎ目は、今の形を残す。
   - 材質の分かれ目は、測った線の位置でマテリアルのスロット（既存のカーボン・塗装・樹脂などのスロット）を分ける。テクスチャの絵で描かない。
   - リアウイング・ディフューザー・カナード（ダイブプレーン）・スプリッター・ワイドフェンダーとその排気口・ルーバーは、手順の前に決めた空力の状態で、測った位置・枚数に作る（MEASURE-GT3.md 9節）。
   - ライト・グリル・吸気口・排気口・窓は、測った外形の位置に作る。奥行きは、2枚以上の写真で決まったものだけを変え、決まらないものは今の形を残す。
   - 1台の中では、一度に1つの部位だけを直す（例：側面シルエット、屋根とガラスの線、ボンネットと排気口、前バンパーと開口・スプリッター・カナード、フェンダーのアーチとルーバー、ドアの継ぎ目、リアウイング、後部とディフューザー、ライト）。
5. 測り直す（直した後）。手順3と同じ方法で撮って測り、MEASURE-GT3.md の7節の基準で合否を出し、model_vs_photo.csv に「後」として書く。既存の GT3 の検査（check_gt3_*.py、Blender 内の check_gt3_mounts.py と audit_wheel_clearance.py。docs/gt3-surface.md の「再現」）も通す。最後に、検証用に残した斜めの写真でも確かめる。不合格なら、上の「Codex での読み替え」の stop rule に従って原因を調べ、次の修正を notes.md に書いてからやり直す。修正するかどうかはユーザーに聞かない。基準を緩めるとき、不合格のまま受け入れるときは、ユーザーに確認する。
6. 記録する。部位ごとにコミットし、CLAUDE.md と TESTING.md が指定するテスト（cargo test --release ほか）を通す。コミットは作業用のブランチに積み、master への push やマージはしない。重ねた画像は target/car-references/gt3/<車種id>/overlays/ に置き、コミットしない。

## 写真と寸法が食い違ったとき
- MEASURE-GT3.md の8節に従う。信頼する順番は、メーカーの公式の寸法、輪郭の基準の写真、斜め・高い位置・真上の写真の三角測量（高信頼の点）、細部の写真の比率、今のモデルの順。spec の寸法は物理用で、この順番に入れない。
- 2枚以上の別々の写真が同じ向きに公式値と違っていたら、notes.md に書いて最後の報告でユーザーに伝える。

## 確かめ方
- 描画は KJPC でビルドして確かめる（tools/ue_python/ の取り込み、tools/ue_build/ の手順、HANDOFF.md の注意に従う）。
- GT3 のガレージ表示で、作り直した車を正面・真横・真後ろ・斜めから撮り、写真と並べた画像を target/ に保存する。昼の光で、走行中の映り込みのちらつきも短く確かめる。
- 合否の数値は model_vs_photo.csv と notes.md に書く。

## 報告
1台目（Ridge）のあとと、全車の最後に、次を報告する。報告のあとは止まって、ユーザーの返事を待つ。
- 車種ごとに作り直した部位と、外形・空力部品・継ぎ目と材質の分かれ目・検証用の写真の数値（前→後）、合否。
- 合わせた空力の状態と、使ったホイールベース・全幅の出典（公式か、spec か）。
- 表示名を変えた場所と、付けたロゴ・エンブレム（使った画像の出典、測った位置と大きさ、合否）。画像がなくて空けた場所。
- 低信頼のまま残した点と、使えなかった写真、web 上から足した写真（仕様の根拠つき）、見つからなかった視点。
- 公式値と spec の食い違い（spec_file を直すかどうかはユーザーが決める）。
- 緩めた基準や不合格のまま残したもの（あれば）。
- 自己点検の結果（Design Contract と「変えないもの」に照らして外れたところがないか）。
```
