# 車の音を実車並みにするプロンプト（全クラス、KJPC 用）

KJPC の Racing フォルダで Claude Code か Codex を開き、下の「プロンプト」の節を丸ごと貼る。どちらの道具でも同じ文で動く。AI が自分でこのブランチ（`sound-real-prompt-2026-12-25`）から docs/sound/ を取り込み、origin/master から作業用ブランチ `sound-real-YYYYMMDD` を作る。

## どう進むか
- 段階 0: 何も変える前に、テスト・digest・全車の今の音（車内と外）・性能を測る。測るための記録（`engine_tap`、ステム、合成にかかった時間）だけはここで足す。録音しないときの音は変わらない。
- 段階 1: 車ごとにエンジンの形・点火順序と間隔・過給・電動を出典つきで確かめ、ログインなしで手に入る参考録音（車内2本・外2本が目標）を集める。録音はリポジトリに入れない。
- 段階 2: numpy だけで動く解析の道具（次数の分析、音色の重心、不等間隔の強さ、音の高さ、ラウドネス、ドップラー、ミックス）と、耳で聞く用の束を作る道具を作る。
- 1台ずつ: 点火・共鳴・層・変速を実車に合わせ、数値の基準で判定し、耳で聞く用の束を作る。
- 止まるところ: Mustang GT 1台のあと、Road Sport 全部のあと、GT3 のあと。Formula は KJ が言ったときだけ。ほかに、コミットしていない変更があるとき、numpy が無いとき、Mustang GT の参考録音が2本見つからないとき、基準を緩めるとき、範囲の外の修正が要るとき。
- KJ の出番: 報告のあと、target/sound/<class>/<id>/listen/ の A・B・C を聞いて、どれが参考録音に近いか、気になるところを返す（答えは key.txt。聞く前に開かない）。

## ほかのプロンプトとの順番
- RaceAudio.cpp を変える作業（実況の続き COMMENTARY-2、会場の続き VENUE-2 の段階 3、市販車4台の ADD4、軽量化）と同時に走らせない。どれかを master に入れてから次を始める。
- ADD4（draft PR #84）を先に master に入れると、この作業で17台をまとめて合わせられる。この作業を先にしても、車ごとの音は「1行」の形のまま残すので、ADD4 の「音」の節（RoadEngine と RoadFamilies に1行ずつ足す）はそのまま使える。そのあと docs/sound/ADD-A-CAR.md の手順で4台を合わせる。
- 軽量化の検討（PERF-STUDY）は、この作業のあとに測り直すとよい（音の合成はゲームスレッドで動くため）。

## プロンプト

Racing リポジトリ（github.com/oh12kj-dot/Racing）の車の音（エンジン、吸気と過給、変速、排気の破裂音、タイヤと路面、風、車内と外の聞こえ方）を、それぞれの実車の音に近づけてください。今の音は、録音を使わずにアプリの中で作る合成音です（ue/Source/RaceSpectator/RaceAudio.cpp）。この作り方を土台に、車ごとに実車の参考録音を測って合わせ、数値の確認と、KJ が耳で聞く確認の両方で確かめます。

最初は Road Sport の Mustang GT 1台だけを、下の「1台ごとの手順」の最後まで仕上げてください。仕上がったら、2台目に進む前に一度止まって報告してください。これはユーザー（KJ）の指示なので、CLAUDE.md の「次の明確な作業へ自動で進む」より優先します。KJ が続けるよう言ったら、Road Sport の残りを1台ずつ進め、Road Sport を全部終えたら止まって報告してください。GT3 はその次で、終えたら止まって報告します。Formula は KJ が言ったときだけ進めます。

## KJ が決めること（既定値。KJ が書き換えていなければこのとおりに進める）
1. 作り方: 今の合成音を残し、車ごとの値（点火の重み・間隔、共鳴、吸気・過給・電動の層、車内の通り道など）を参考録音で測って合わせる。録音そのものを鳴らす作り方（回転数ごとのループやグレイン）には変えない。録音を鳴らす方が実車に近くなる場合があるが、車ごとにきれいな録音と、アプリに入れてよいライセンスが要る。変えたいときはこの行を書き換える。
2. アプリに入れてよい録音: CC0 か CC BY（出典の表記を assets/audio/ の credits に書く）だけ。今の GT3 の質感の音と同じ扱い。それ以外のライセンスの録音は、測るのにだけ使い、リポジトリにもアプリにも入れない。
3. 参考録音の集め方: ログインもアカウント作成もしないで手に入るものだけを使う（Freesound の公開プレビュー、Wikimedia Commons、メーカーの報道サイト）。YouTube などの動画からは保存しない。有料のライブラリは買わない。KJ が自分で保存した録音を target/sound/refs/inbox/ に置いたら、それも使う（出典とライセンスを KJ に聞いて sources.csv に書く）。
4. 進める順: Road Sport（Mustang GT から）→ GT3 → Formula。2台目からの Road Sport の順は、参考録音が多くそろった車から。
5. 回転数: 音の高さはシミュレーションが記録した回転数にそのまま従う。spec のリミッターが実車のレッドラインと違っても（例: Formula は spec 12,200 rpm）、spec は変えず、音の高さをずらして実車に聞かせることもしない。違いは報告に書く。
6. 車内の擬似音: 実車が車内のスピーカーで音を足している車（Supra、GR86、Civic Type R など、車ごとに確かめる）は、車内の参考録音に聞こえるとおり（足された音も含めて）に合わせる。足された音を除いた「本来の音」にしたいときは、この行を書き換える。
7. 距離による聞こえ方: 放送のための今の決まり（18 m 基準の音圧、220〜640 m でゆるく消える。docs/race-spectator-audio.md）は変えない。実際の距離減衰との差は測って報告するだけにする。
8. ADD4 の4台（296 GTB、765LT、Revuelto、1970 Charger R/T）: origin/master に入っていれば Road Sport の最後に入れる。入っていなければ13台で進め、4台の分は docs/sound/ADD-A-CAR.md の手順であとから合わせる。Charger は映画の音を使わず、実在の 6-71 スーパーチャージャー付き V8 の録音で合わせる。

## 最初にすること（準備は自分で行う。KJ はこのプロンプトを貼るだけ）
1. 今開いているフォルダが Racing の作業ツリーか確かめる（`git remote -v` に github.com/oh12kj-dot/Racing があること）。違えば KJPC の中で Racing の作業ツリーを探して、そこで作業する。見つからなければ止まって、どのフォルダか KJ に聞く。
2. `git status` で、コミットしていない変更や途中のマージ・リベースがないか確かめる。あれば何も変えずに止まり、変更のあるファイルの一覧を KJ に報告する（消したり退避したりしない）。
3. `py -I tools/clean_workspaces.py check` を実行し、FAIL があれば CLAUDE.md の規則どおり容量を是正してから進める。
4. `git fetch origin` のあと、`git checkout -b sound-real-<今日の日付 YYYYMMDD> origin/master` で作業用のブランチを作る（同じ名前があれば末尾に -2 などを付ける）。続けて `git fetch origin sound-real-prompt-2026-12-25` と `git checkout origin/sound-real-prompt-2026-12-25 -- docs/sound/` で、このプロンプトと車ごとの手がかりの表（docs/sound/car-sound-facts.md）を作業ブランチに取り込み、最初のコミットにする。master へのマージ、master への push、配布版（dist/）やデスクトップのショートカットの変更はしない。作業ブランチを origin へ push するのは、KJ が言ったときだけ。
5. ほかの作業で RaceAudio.cpp・RaceAudio.h を変えているローカルのブランチ（実況、会場の場内放送、市販車4台の追加、軽量化など）がまだ master に入っていなければ、取り込まない。その名前を baseline.md に書き、報告で KJ に伝える。
6. `py -I -c "import numpy"` が通るか確かめる（tools/ の既存のスクリプトも numpy を使う）。通らなければ止まり、`py -m pip install numpy` を実行してよいか KJ に聞く。scipy など、ほかのパッケージは入れずに numpy と標準ライブラリだけで解析を書く。
7. 録音の保存、解析、ビルド、テスト、録音の書き出しは自分で行う。KJ に頼むのは、止まると書いたところと、耳で聞く確認だけ。

## 最初に読むもの
1. CLAUDE.md、HANDOFF.md、TODO.md の「既知の失敗テスト」、TESTING.md。このリポジトリには AGENTS.md がないので、CLAUDE.md をこの作業の規則として読み、守る。凍結範囲、CRITICAL の不変条件（5節）、テスト、stop rule（4節）、環境の落とし穴（py を使う、clean_workspaces など）は、このプロンプトより優先する。ただし Opus と Sonnet の役割分担は、下の「役割の読み替え」に従う。グローバル規則（~/.claude/CLAUDE.md）は読めなくてよい。
2. docs/sound/car-sound-facts.md（車ごとのエンジンの形、点火順序、参考録音の探し方の出発点。値は必ず出典を開いて確かめ直す）。
3. 今の音の記録: docs/race-spectator-audio.md、docs/ax26-audio.md、docs/gt3-afterfire.md、docs/broadcast-mix.md、assets/audio/engine-texture-credits.txt、tools/ue_build/build_race_engine_texture.py、tools/road_new_family_audio.py。
4. RaceAudio.cpp の音の作り（全部読む）:
   - 冒頭の FProfile と表 Engine（GT3 の5台）、RoadEngine（Road Sport、RoadSportRoster::FamilyCount と static_assert で結びついている）、FormulaV6 と FormulaProfile（Formula の5種類）。Pulses・Weights・Delay が点火、Low・High・Damping が共鳴、ほかが層の強さ。
   - FFamilyAcoustics の表 Families・FormulaFamilies・RoadFamilies（向きごとの大きさ、変速のときの音）。
   - Init の中の倍音の表づくり（72次まで、回転数の帯は GT3 と Road が GtBandRpm の3つ、Formula が AxBandRpm の5つ）。
   - Update（距離、ドップラー、パン、車内か外か、フェンス、変速と排気の破裂音の受け取り）と Generate（1台ごとの層: 排気、ざらつき、戻し、吸気、ターボ、カマロの過給機、ギア、縁石・砂利・タイヤ、風、変速、破裂音、車内の通り道、反射、5.1 の出力）。**Generate はゲームスレッドで毎フレーム呼ばれる**ので、重くするとフレーム時間が延びる。
   - 録音の書き出しの仕組み: `-SimAppAudioCapture=<wav>`、`-SimAppAudioCaptureSeconds=`、`-SimAppAudioSolo=<car>`、`-SimAppAudioReferenceAcoustics`、`-SimAppAudioCaptureNoDownshift`、`.wav.txt` の記録（engine、shift などの行）。
5. RoadSportRoster.h（車種番号、IsTurbo）、RoadCarGrid.cpp の RpmBand と AddedLimiter（回転計の表示）、assets/vehicles/*.spec.json の engine（idle_rpm、max_rpm、limiter_rpm）と変速機。
6. 実況・無線・場内放送の音の決まり（音を変えても壊さないため）: docs/broadcast-mix.md、docs/commentary/、docs/venue/。声がエンジンより 8 dB 以上大きいこと（ダッキング）、M キーでの消音、一時停止・シーク・4倍速以上で無音になること、バスごとの音量 0〜200%。

## 作業の前に決めること
- コードを変える前に Design Contract を自分で書き、docs/sound/DESIGN-CONTRACT.md に置く。中身: 範囲（下の「1台ごとの手順」と「共通の音」）、変えないもの（下の「変えないもの」）、合格基準（下の「数値の確認」の表をそのまま使う）、確かめ方、参考録音の扱い（「KJ が決めること」の2番と3番）、音の層ごとに何を実車から測り何を推定するか。
- このプロンプトでは、Design Contract を書いたあと KJ の確認を待たずに進めてよい（数値の基準をこのプロンプトで決めてあるため）。合格基準を緩めるとき、不合格のまま受け入れるとき、下の範囲の外の修正が要るときだけ止まって聞く。

## 役割の読み替え（CLAUDE.md の Opus・Sonnet の役割）
- 「Opus の Design Contract を先に確定する」→ 上のとおり、自分で書く。
- 「Sonnet が実装する」→ この作業をしている自分が実装する。
- 「実装後に1回の bounded Opus audit」→ 1台を仕上げるたびに、差分を Design Contract と「変えないもの」に照らして自分で点検し、結果を notes.md と報告に書く。別のモデルに独立して点検させられる環境なら使ってもよい。
- stop rule の「Opus が次の修正を決めて事前登録する」→ 原因の証拠（どの次数・どの回転数・どのカメラで外れたか）を取り、次の修正を notes.md に先に書いてから直す。同じ基準で2回不合格になったら、次の修正の前に、その車の音の作り全体を見直して notes.md に書く。同じ車で5回直しても合格しなければ、そこで止めて KJ に報告する。
- 凍結範囲（crates/sim-vehicle/**、crates/sim-driver/**）、CRITICAL の不変条件、Design Contract の外に及ぶ修正は、自分で決めずに止まって KJ に聞く。

## 変えないもの
- crates/ の全部（シミュレーション、物理、回転数、ギア、ドライバー）。assets/vehicles/*.spec.json の値。音はシミュレーションの記録を読むだけで、レースの結果を変えない。
- 製品プリセットの digest（段階 0 で取る7件は全部一致すること）。ネイティブ ABI（sim_ffi.h、SimRaceSetup の形）。
- 実況・無線・場内放送・観客の音の中身と、その鳴らし方（ダッキング、字幕、リプレイでの扱い）。M キー、一時停止、シーク、4倍速以上の無音、バスごとの音量、5.1 と 2ch の切り替え、雨の音。
- 見た目（車、会場、カメラ）。
- 表の形: 車ごとの音の値は、今と同じく RoadEngine・RoadFamilies・Engine・Families・FormulaProfile などの「車ごとの1行」に置く。欄（フィールド）を足すのはよい。足したら全行に値を入れ、static_assert で車種の数と結びつけたままにする。こうしておくと、あとから車を足す作業（ADD4 など）が1行足すだけで済む。
- 参考録音は、「KJ が決めること」の2番で許したもの以外、リポジトリにもアプリにも入れない。target/sound/refs/ に置く。

## 段階 0（何も変える前に測る。KJ の確認を待たずにしてよい）
結果は target/sound/baseline/ に置き、要点を docs/sound/baseline.md に書く。
1. `cargo test --release` を流し、失敗したテスト名と、それが TODO.md に登録済みの既知の失敗かどうかを記録する。
2. 製品プリセットの digest を取る。下のプログラムを crates/sim-session/examples/audit_digest.rs として置き（コミットしない。最後に消す）、`cargo run --release -p sim-session --example audit_digest -- <case> <ticks>` を case と ticks の組 legacy 9000、app5 30000、gt3_5 30000、gt3_5_rain 30000、gt3_8 48000、road 30000、road_rain 30000 で実行して記録する。gt3_5 は2回流して同じ値になることも確かめる。
   ---- audit_digest.rs ここから ----
   use sim_session::{Pb2Config, RaceSession, StrategyArm};
   use std::collections::hash_map::DefaultHasher;
   use std::hash::{Hash, Hasher};
   const TRACK: &str = include_str!("../../../assets/tracks/aoyama_ring.track.json");
   const SPEC: &str = include_str!("../../../assets/vehicles/gt_proto_a.spec.json");
   const PIT: &str = include_str!("../../../assets/tracks/aoyama_ring.pit.json");
   fn main() {
       let a: Vec<String> = std::env::args().collect();
       let case = a.get(1).map(String::as_str).unwrap_or("app5");
       let ticks: u64 = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(9000);
       let seed = 0x6C0A_0051u64;
       let mut cfg = match case {
           "legacy" => Pb2Config::default(),
           "app5" => Pb2Config::app(true, 5).with_desktop_pits(),
           "gt3_5" | "gt3_5_rain" => Pb2Config::app_gt3(true, 5).with_desktop_pits(),
           "gt3_8" => Pb2Config::app_gt3(true, 8).with_desktop_pits(),
           "road" | "road_rain" => Pb2Config::app_road(),
           c => panic!("unknown case {c}"),
       };
       if case.ends_with("rain") {
           cfg.surface_condition = sim_track::surface::SurfaceCondition::LightRainWithWets;
       }
       let mut race = RaceSession::new_with_config(TRACK, SPEC, PIT, seed, StrategyArm::All, &cfg).expect("race");
       let mut h = DefaultHasher::new();
       let mut done = 0u64;
       while done < ticks { race.step(300); done += 300; format!("{:?}", race.car_status()).hash(&mut h); }
       format!("{:?}", race.passes()).hash(&mut h);
       println!("case {case} ticks {ticks} digest {:016x} passes {}", h.finish(), race.passes().len());
   }
   ---- ここまで ----
   今の master の API と合わずにビルドできなければ、意味を変えずに直し、直した点を baseline.md に書く。
3. 測るための記録を足す（これだけは段階 0 で変えてよい。コミットを分ける）: `-SimAppAudioCapture` を付けたときだけ、`.wav.txt` に `engine_tap` の行を 10 ms ごとに書く。中身は audio_s、car、style、rpm（V.Rev と記録の TRpm の両方）、load、gear、speed、cabin（車内か）、range（耳までの距離 m）、dop（ドップラー比）、rear（後ろ向きの度合い）。あわせて、録音のときだけ使う `-SimAppAudioCaptureStems` を足し、エンジンの層だけ・タイヤと路面と風だけ・それ以外（観客・場内放送・実況・無線・反射）の3本を、同じ長さの別の wav に書く。さらに Generate にかかった時間（1回ごとの ms）を `audio_generate` の行で書く。どれも録音のとき以外は何も変わらないこと（録音なしの Shipping で、音の出力の処理が同じ順番・同じ値になること）を確かめ、baseline.md に書く。
4. UE を Development と Shipping でビルドし（tools/ue_build/ の手順、HANDOFF.md の注意に従う）、全車の「今の音」を録る。Road Sport は13台（ADD4 が入っていれば17台）、GT3 は5台、Formula は5種類それぞれについて:
   - 車内: `-SimAppAudioSolo=<その車>` と車内カメラ（tools/road_new_family_audio.py の `select:<slot>;key:I;play` と同じ）で、スタートから 90 秒。
   - 外: 同じ車を、メインストレートの観客席の近くの固定カメラ（今あるカメラから、車が 10〜60 m を通るものを選び、選び方を baseline.md に書く）で 3 周分。
   - 録るときの決まり: `-SimAppSeed=1812594824`、`-SimAppVenueWalls`、`-NullRHI -nosound`（音は wav に書く）、新しい `-UserDir`、ステムあり。Road は `-SimAppRoad -SimAppLaps=5`、GT3 は何も付けない、Formula は `-SimAppFormula`。
   置き場所は target/sound/baseline/<class>/<id>/。
5. 段階 2 の解析の道具ができたら、この「今の音」も同じ道具で測り、全車の「直す前」の表を baseline.md に書く（直したあとと並べるため）。
6. 性能: Road Sport 24台を 1080p で60秒、`-SimAppTimingReport` で frame p50/p95 と GPU p95 を取る（HANDOFF.md の今までの測り方に合わせる。同じ PC で別の作業が動いているときは測り直す）。あわせて audio_generate の p50/p95 を書く。

## 段階 1（参考録音を集め、車ごとの事実を確かめる）
1. 車ごとに docs/sound/cars/<id>.md を作り、エンジンの形・排気量・気筒の並び・バンク角・クランクの形・点火順序と点火の間隔・排気の分かれ方（どの気筒がどの管とマフラーへ）・過給（ターボの数、スーパーチャージャーの形式とプーリー比）・電動（モーター、回生）・レッドライン・車内の擬似音の有無を、出典つきで書く。出典はメーカーの公式資料を優先し、第三者の資料しかないものはそう書く。確かめられないものは「推定」と書く。car-sound-facts.md の「要確認」もここで確かめ、表を直す。
2. 参考録音は1台につき、車内（オンボード）2本以上と外（通過やコースの脇）2本以上を目標にする。同じ年式・グレード・エンジンの車の、改造していない（社外マフラーでない）録音を選ぶ。選ぶときに確かめること: 1台だけが鳴っているか、風の音や音割れ（波形が平らに切れている）がないか、アクセルを踏み込んで回転が上がる区間・一定に近い区間・戻す区間・変速があるか。
3. 録音は target/sound/refs/<id>/ に保存し、docs/sound/cars/<id>/sources.csv に、URL、録った人、ライセンス、保存した日、ファイルの SHA-256、長さ、車内か外か、マイクの位置（分かれば）、使う区間（秒）、使えない理由（使わないとき）を書く。ログインが要るものは保存しない（「KJ が決めること」の3番）。
4. 参考録音の回転数は、点火の基本周波数（回転数 × 気筒数 ÷ 120）とその倍音を時間ごとに追って推定する。同じ録音で、追った回転数が変速の前後で各ギアの比に合うかを見て、推定が正しいか確かめる。推定に自信がない区間は使わない。
5. 2本以上の参考録音が見つからない車は、その車を後回しにし、報告に書く。最初の Mustang GT で見つからなければ、止まって KJ に聞く。

## 段階 2（測る道具を作る）
tools/sound/ に、numpy と標準ライブラリだけで動く解析の道具を作る。自分で作った合成の信号（気筒数・点火間隔・回転数が分かっている音）で正しく測れることを確かめる自己テストを tools/sound/test_*.py に置き、CI のリポジトリ内チェックにも足す。
1. 次数の分析: 回転数（アプリの録音は engine_tap、参考録音は段階 1 の4番の推定）に合わせて、クランク1回転あたり 0.5 次きざみで、気筒数 × 3 次まで（例: V8 なら 12 次まで）の大きさを取る。点火の基本次数（気筒数 ÷ 2）を 0 dB にそろえた dB で表す。
2. 回転数の点: spec の limiter_rpm の 35%・60%・85% の3点（各点 ±4% の幅）で、アクセルを踏んでいるとき（load 0.8 以上）と戻しているとき（load 0.1 以下）に分けて測る。
3. 音色の重心: 100 Hz〜12 kHz のスペクトルの重心。圧縮音声の参考録音（プレビュー）は 15 kHz より上が切れていることがあるので、比べるのは 12 kHz まで。
4. 不等間隔の強さ: 点火の基本次数より低い半端な次数（0.5 次、1 次、1.5 次 …）のエネルギーの合計と、基本次数のエネルギーの比（dB）。
5. 音の高さの正しさ: アプリの録音で、基本次数の周波数が rpm × 気筒数 ÷ 120 と ±1% で一致するか（外はドップラー比で割ってから）。
6. 大きさの動き: 短時間のラウドネス（400 ms、LUFS の K 特性で近似）で、踏んでいるときと戻したときの差、変速のときの音の途切れの長さ（ms）、シフトダウンの空ぶかしの長さ（ms）。
7. 外の通過: 通過の前後の音の高さの比（ドップラー）が、その時の速さから計算した比と ±1.5% で合うか。通過のときの大きさの立ち上がりと下がりの時間。
8. ミックス: 声の区間でエンジンより 8 dB 以上大きいか、true peak が −1 dBTP 以下で音割れがないか。
9. 耳で聞く用の束を作る道具: 3つの回転数の点ごとに、参考録音・直す前・直したあとを、同じラウドネス（−23 LUFS）にそろえた 4〜6 秒の wav にし、どれがどれか分からない名前（A・B・C）で target/sound/<class>/<id>/listen/ に置く。答えの表は別のファイル（key.txt）に書く。あわせて、車内と外の 60 秒の通しの録音（直す前・直したあと）も置く。

## 数値の確認（合格基準。車内は車内の参考録音と、外は外の参考録音と比べる）
参考録音は録った場所やマイクで違うので、「2本以上の参考録音の幅（いちばん小さい値〜いちばん大きい値）」を基準の幅とし、それに余裕を足した内側に入れば合格とする。
| 項目 | 合格 |
|---|---|
| 次数の分析（3つの回転数の点、踏んでいるとき） | 各次数が参考録音の幅 ±4 dB の内側に、全次数の 80% 以上が入る。大きい方から5つの次数のうち4つ以上が参考録音と同じ次数 |
| 次数の分析（戻しているとき） | 各次数が参考録音の幅 ±6 dB の内側に、全次数の 70% 以上が入る |
| 不等間隔の強さ | 参考録音の幅 ±3 dB |
| 音色の重心 | 参考録音の幅 ±15% |
| 音の高さの正しさ | ±1%（参考録音とは比べない。アプリの中の確かめ） |
| 踏んだとき・戻したときの大きさの差 | 参考録音の幅 ±3 LU |
| 変速の途切れ・空ぶかしの長さ | 参考録音の幅 ±30% |
| ドップラー | 速さからの計算 ±1.5% |
| ミックス | 声がエンジンより 8 dB 以上、true peak −1 dBTP 以下、音割れなし |
| 性能 | audio_generate の p95 が段階 0 の 1.25 倍以下、かつ 1 フレームあたり +0.3 ms 以下。frame p95 と GPU p95 が段階 0 から悪くならない（測り直しのばらつきを baseline.md に書いて、その幅で判断する） |
| 変えないもの | digest 7件が段階 0 と一致。cargo test に新しい失敗がない |
参考録音が幅を作れない項目（例: 外の通過の録音が1本しか使えない）は、その項目を「参考1本」と書き、±の余裕を 1.5 倍にして判定し、報告に書く。

## 1台ごとの手順
1. 段階 1 の docs/sound/cars/<id>.md と参考録音をそろえる。
2. 点火を実車に合わせる: Pulses を気筒数に、Delay を実際の点火の間隔（点火順序とクランクの形から計算した角度を、720° の何割かにしたもの）に、Weights を排気の分かれ方（左右のバンク・マフラーでの聞こえ方）に合わせる。計算の式と値を notes.md に書く。今の値が実車と違っていたら（例: GR86 の不等長の色付け、MC20 の点火間隔）、出典を書いて直す。
3. 共鳴と層を測って合わせる: 段階 2 の次数の分析で外れている次数を見て、Low・High・Damping、帯ごとの倍音の表、吸気（Intake）、ターボ（Spool と逃がし弁の音）、スーパーチャージャー（プーリー比とローターの葉の数から次数を決める。今はカマロだけ）、電動のうなり（ハイブリッドの車だけ）、戻したときの音（Lift、Overrun）、破裂音、車内の通り道（CabinHz）、外の向きごとの大きさ（Families の Front・Side・Rear）を合わせる。回転数の帯が足りずに高回転で外れるなら、その車の帯を増やす（GtBandRpm の3つでは足りない車がある。増やしたら性能を測る）。
4. 変速を合わせる: シフトアップの途切れ、シフトダウンの空ぶかし、ギアの機構の音を、参考録音の長さに合わせる（変速そのもののタイミングはシミュレーションの記録に従い、変えない）。
5. 録る: 段階 0 の4番と同じ決まりで、車内と外を録る。
6. 測る: 「数値の確認」の表で判定し、結果を docs/sound/cars/<id>/check.csv と notes.md に書く。不合格なら「役割の読み替え」の stop rule のとおりに直す。
7. 耳で聞く用の束を作る（段階 2 の9番）。
8. ほかの車が変わっていないことを確かめる: その車の行だけを変えたなら、ほかの車の段階 0 の録音と、同じ決まりで録り直した音を、同じ道具で測って同じ値になること（音の出力は描画の順番で少しずれるので、波形の一致ではなく、測った値の一致で見る。差の許容は段階 0 で同じ録音を2回録ったときの差の 1.5 倍）。全車に効く変更をしたときは、全車を測り直す。
9. 記録する。部位ごとにコミットし、作業ブランチに積む。HANDOFF.md に、変わったこと、確かめたこと、確かめていないことを書く。

## 共通の音（Road Sport を全部終えたあと、GT3 の前）
- タイヤの鳴き（滑り）、路面の音（タイヤの幅と速さ）、縁石と砂利、風（速さ）を、Road Sport の参考録音の車内と外で測り、合わなければ直す。ただし、タイヤが滑っているかの値は今も推定（docs/race-spectator-audio.md）なので、推定のまま合わせたと書く。
- 自動中継・リプレイ・観客の目線・車内の各カメラで、切り替えたときに音が飛ばないか、遠くの車の音（6台より遠い車はまとめて鳴らす）が不自然でないかを、録って確かめる。
- ここで変えるのは全車に効くので、変えたら全車を測り直す。

## 確かめ方（各車の最後と、各クラスの最後）
- `cargo test --release`: 失敗したテスト名と、登録済みの既知の失敗かどうかを書く。既知でない失敗があれば直す。
- digest: 段階 0 の2番と同じ7件が全部一致すること（一致しなければ原因を調べて直す。合格基準は緩めない）。
- UE の Development と Shipping のビルドが通ること。
- Shipping で Road Sport（GT3 のときは GT3）を通しで1レース走らせ、音が途切れない、音割れがない、M キーで消える、一時停止・シーク・4倍速で無音になる、実況と無線と場内放送が今までどおり聞こえる、を録音で確かめる（`-SimAppAudioCaptureSeconds` で通しの録音を取る）。
- 「数値の確認」の表の性能の行。
- tools/sound/ の自己テストと CI のリポジトリ内チェックが通ること。

## 報告
Mustang GT のあと、Road Sport を全部終えたあと、GT3 を終えたあとに、次を報告する。報告のあとは止まって KJ の返事を待つ。
- 車ごとの数値の確認の合否（直す前と直したあとの表。次数の分析は、外れた次数があればどれか）。参考1本で判定した項目。
- 使った参考録音（車ごとに本数、どこのもの、ライセンス）と、見つからなかった・使えなかったもの。
- 実車の事実で、今のコードと違っていたもの（点火の間隔など）と、どう直したか。spec のリミッターと実車のレッドラインの違い。
- 耳で聞く用の束の場所（target/sound/<class>/<id>/listen/）と、KJ への聞き方のお願い: A・B・C のどれが参考録音に近いか、直したあとの音で気になるところ（回転数の点ごと、車内と外で）。答えの表は key.txt にあり、聞く前に開かないでほしいこと。
- 性能（audio_generate の p50/p95、frame p50/p95、GPU p95 の前後）。digest が一致したか。cargo test の結果（失敗したテスト名と既知かどうか）。
- 確かめていないこと（スピーカーやヘッドホンで実際に鳴らしたか、など）。
- 「KJ が決めること」をどう使ったか。決めた方がよいことが新しく出てきたら、それも書く（例: 録音を鳴らす作り方に変えた方がよい車、買う価値がある録音）。
- 自己点検の結果（Design Contract と「変えないもの」に照らして外れたところがないか）。
- 最後に crates/sim-session/examples/audit_digest.rs を消したこと。
- あとから車を足すときの手順を docs/sound/ADD-A-CAR.md に書いたこと（1台目の報告までに書く）: 調べること、参考録音、表に足す1行の決め方、測り方、合格基準。ADD4 の4台が master に入っていなかった場合、4台のときにこの手順を使うことも書く。
