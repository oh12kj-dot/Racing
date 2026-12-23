# findings-67（段階6・段階7 / 担当67）

対象: git ls-files tools gf .github のうち tools/sim_ffi_smoke・tools/build-wasm-mt.sh・tools/race_digest_wasm.mjs を除く 177 ファイル（25,709 行）。対象コミット abd3c6a0。


集計: HIGH 4 / MEDIUM 15 / LOW 15 / INFO 1（計 35 件。CRITICAL なし）。
読んだ範囲: 177 ファイル中 読了 158、部分 13、構造のみ 6（データ）、未読 0。部分の理由は reads-67.csv の note。
安全に直せる: A6-67-08, 09, 10, 11, 12, 13, 18, 26, 28, A7-67-01, 02, 03, 04, 05。一部だけ安全: A6-67-16（README・コメント・py 側）, A6-67-29（docstring・README・argparse）, A6-67-15（コメントのみ）。
PowerShell の指摘（A6-67-01〜07, 20, 21）はクラウドに pwsh が無いため実行確認していない（動作の確認は KJPC で要る）。

## 段階 6: 消す・上書きする処理

### [HIGH] reflect_to_desktop.ps1: 一時ワークツリーの作成・移動の失敗を見ず、merge と push が本体チェックアウトで走りうる（ID: A6-67-01）
- 場所: tools/ue_build/reflect_to_desktop.ps1:17, 34-47
- 該当箇所:
  ```
  $ErrorActionPreference = "Continue"  # native git writes progress to stderr; ...
  if (Test-Path $Tmp) { git worktree remove --force $Tmp }
  git worktree add -q --detach $Tmp master
  Push-Location $Tmp
  ...  git merge --no-edit $Branch 2>&1 | Out-Host
  ...  git push . HEAD:master 2>&1 | Out-Host
  ```
- 何が問題か: `git worktree remove` と `git worktree add` の終了コードを見ていない。`$Tmp`（本体チェックアウトの `build\tmp-reflect-merge`）が前回の失敗で「ワークツリーでないただのフォルダ」として残ると（Windows でファイルロックにより remove が途中で止まった場合など）、remove も add も失敗するが処理は続き、`Push-Location` は成功し、そのフォルダ内の git は親をたどって本体チェックアウトの `.git` を見つける。結果、`git merge $Branch` が本体チェックアウトで今チェックアウト中のブランチ（他セッションのブランチの可能性あり）に対して走り、`git push . HEAD:master` でその HEAD が master に入る。`$Tmp` が存在しない場合でも、add が失敗すれば `Push-Location` が非終了エラーで素通りし、カレントの `$Here`（本体チェックアウト）で同じことが起きる。
- 根拠: 17 行で `Continue` にしているため、`Push-Location` の失敗は非終了エラーで次へ進む。`git` はカレントから上位へ `.git` を探す（`build/` は本体チェックアウト配下）。36 行の直後に `$LASTEXITCODE` の確認がない（45・40 行では確認している）。
- 確度: 可能性高
- 直し方の提案: 35・36 行の後に `$LASTEXITCODE` を確かめて止める。以降の git は `git -C $Tmp ...` にしてカレントディレクトリに依存させない。`$Tmp` が残っていたら `git worktree prune` 後に `Remove-Item` してから add する。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（PowerShell 5.1 での動作。クラウドに PowerShell がない）
- 修正の可否: KJPC確認が要る（PowerShell スクリプトで、クラウドでは構文チェックも実行もできない）

### [HIGH] robocopy に /R /W がなく、起動中のゲームのファイルがロックされていると事実上止まらない（ID: A6-67-02）
- 場所: tools/ue_build/package_app.ps1:209、tools/ue_build/reflect_to_desktop.ps1:62, 90, 92
- 該当箇所:
  ```
  & robocopy (Join-Path $Archive "Windows") $Dist /MIR /XD Saved /NFL /NDL /NJH /NJS /NP | Out-Null
  robocopy $Win $Dist /MIR /XD Saved /NFL /NDL /NJH /NJS /NP | Out-Null
  ```
- 何が問題か: robocopy の既定は失敗したファイルを 1,000,000 回、30 秒おきに再試行する。デスクトップのショートカットから `dist\RaceSpectator\RaceSpectator.exe` を起動中だと exe・dll・pak が上書きできず、ミラーが実質無期限に止まる。出力は `/NP` と `| Out-Null` で捨てているので、止まっている理由も見えない。reflect の場合はその間ロック（`reflect.lock`）を持ち続け、3 時間で「古いロック」とみなされて別の実行が割り込める（A6-67-03）。
- 根拠: robocopy の既定値（/R:1000000 /W:30）。4 か所とも /R・/W の指定がない。製品の配布先 `dist\RaceSpectator` はショートカットの起動先（HANDOFF.md:14）。
- 確度: 可能性高（既定値は確実。ロック発生は実機依存）
- 直し方の提案: すべての robocopy に `/R:2 /W:5` を付け、ミラー前に `Get-Process RaceSpectator*` で起動中なら止めて知らせる。出力はログファイルへ書く（`/LOG+:`）。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（ゲーム起動中にミラーして、待たずに失敗終了すること）
- 修正の可否: KJPC確認が要る（PowerShell。引数追加だけだが実行確認ができない）

### [MEDIUM] reflect_to_desktop.ps1 のロックが原子的でなく、取得失敗でも処理が続き、他の実行のロックを消す（ID: A6-67-03）
- 場所: tools/ue_build/reflect_to_desktop.ps1:24-30, 98-99
- 該当箇所:
  ```
  if (Test-Path $Lock) {
      $Age = (Get-Date) - (Get-Item $Lock).LastWriteTime
      if ($Age.TotalHours -lt 3) { Write-Error "another reflect is running ..."; exit 2 }
      Remove-Item $Lock -Recurse -Force
  }
  New-Item -ItemType Directory $Lock | Out-Null
  ```
- 何が問題か: 「あるか見る」と「作る」が別の操作で、ほぼ同時に始めた 2 つの実行が両方通れる。後から作る側の `New-Item` は既存で失敗するが、`$ErrorActionPreference = "Continue"` のため非終了エラーで先へ進み、終了時の `finally` で相手のロックまで消す。また 3 時間を超えた実行（A6-67-02 の robocopy 待ちや長い cook）を「古い」とみなして消してしまう。HANDOFF.md:26 は「ロックで同時実行を防ぐ」としている。
- 根拠: 17 行の `Continue`、30 行に `-ErrorAction Stop` がない、99 行で無条件に削除。
- 確度: 可能性高
- 直し方の提案: `New-Item -ItemType Directory $Lock -ErrorAction Stop` を try で囲み、失敗したら「実行中」として止める（ディレクトリ作成は原子的）。ロック内に PID と開始時刻を書き、古さはその PID が生きているかで判定する。自分が作ったロックだけを消す。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（2 つ同時に起動して片方が止まること）
- 修正の可否: KJPC確認が要る（PowerShell）

### [MEDIUM] reflect_to_desktop.ps1: ロールバック退避の robocopy の結果を見ずに本番をミラーし、失敗時の自動戻しもない（ID: A6-67-04）
- 場所: tools/ue_build/reflect_to_desktop.ps1:89-95
- 該当箇所:
  ```
  robocopy $Dist $Roll /E /NFL /NDL /NJH /NJS /NP | Out-Null
  }
  robocopy $Win $Dist /MIR /XD Saved /NFL /NDL /NJH /NJS /NP | Out-Null
  if ($LASTEXITCODE -ge 8) { Write-Error "mirror failed"; exit 8 }
  ...
  if ((& $Smoke (Join-Path $Dist "RaceSpectator.exe") @("-SimAppVenueWalls")) -ne 0) { Write-Error "dist smoke start failed (rollback copy kept)"; exit 9 }
  ```
- 何が問題か: 退避コピー（90 行）が容量不足などで失敗しても確認せずに `/MIR` で上書きするので、動いていた配布物の控えがないまま消える。ミラーの途中失敗（exit 8）や起動確認の失敗（exit 9）のときも `dist\RaceSpectator` は壊れたまま残り、自動で戻さない。9 行目のメッセージ「rollback copy kept」は退避が成功したかを確かめていない。
- 根拠: 90 行の後に `$LASTEXITCODE` の確認がない。93・95 行の失敗時は exit するだけ。
- 確度: 可能性高
- 直し方の提案: 90 行の後で `$LASTEXITCODE -ge 8` なら止める。93・95 行の失敗時は `$Roll` から `/MIR` で書き戻す（あるいは新ビルドを別フォルダへ置いてから名前の付け替えで切り替える）。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る
- 修正の可否: KJPC確認が要る（PowerShell）

### [MEDIUM] reflect_to_desktop.ps1: master がどこかのワークツリーでチェックアウト中だと必ず失敗し、表示が「master moved」になる（ID: A6-67-05）
- 場所: tools/ue_build/reflect_to_desktop.ps1:45-46
- 該当箇所:
  ```
  git push . HEAD:master 2>&1 | Out-Host
  if ($LASTEXITCODE -ne 0) { Write-Error "master moved while merging; re-run"; exit 3 }
  ```
- 何が問題か: git は他のワークツリーでチェックアウト中のブランチへの push を拒否する（`refusing to update checked out branch`）。本体チェックアウトが master にいると、この行は毎回失敗し、「再実行せよ」と案内するが再実行しても直らない。
- 根拠: クラウドの一時リポジトリ（/tmp、git 2.43）で同じ手順を再現し、`! [remote rejected] HEAD -> master (branch is currently checked out)`、exit=1 を確認した。
- 確度: 確実（git の挙動として再現。KJPC の運用で本体が master にいるかは要確認）
- 直し方の提案: push の前に `git worktree list --porcelain` で master をチェックアウト中のワークツリーを探し、あればその旨を表示して止める。あるいは `git update-ref refs/heads/master <new> <old>`（旧値つきで原子的）に置き換え、チェックアウト中なら案内する。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る
- 修正の可否: KJPC確認が要る（PowerShell）

### [MEDIUM] reflect_to_desktop.ps1: 配布先を `C:\AI\App_Dev\Racing` に決め打ち（ID: A6-67-06）
- 場所: tools/ue_build/reflect_to_desktop.ps1:15, 82, 89
- 該当箇所: `[string]$DistRoot = "C:\AI\App_Dev\Racing"`
- 何が問題か: リポジトリの場所（`$Here`、`git-common-dir` の親）から求められるのに、配布先だけ固定の絶対パス。別の場所にクローンすると、ビルドはそのクローン、配布は `C:\AI\...` という食い違いになる。package_app.ps1:191 は `$Repo\dist\RaceSpectator` を使っており、2 つの配布経路で基準がずれている。
- 根拠: 23・57 行は `Split-Path $Common -Parent` で本体の位置を求めている。
- 確度: 確実
- 直し方の提案: 既定値を `Split-Path $Common -Parent` にする（引数での上書きは残す）。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る
- 修正の可否: KJPC確認が要る（PowerShell）

### [MEDIUM] package_app.ps1: dist へのミラーにロックがなく、途中失敗時の戻しもない（ID: A6-67-07）
- 場所: tools/ue_build/package_app.ps1:191-213
- 該当箇所:
  ```
  $Dist = Join-Path $Repo "dist\RaceSpectator"
  # Overwrite guard (2026-12-20): dist/RaceSpectator is shared by every session. ...
  & robocopy (Join-Path $Archive "Windows") $Dist /MIR /XD Saved ...
  if ($LASTEXITCODE -ge 8) { Write-Error "robocopy to $Dist failed ($LASTEXITCODE)"; exit 4 }
  ```
- 何が問題か: コメントのとおり `dist\RaceSpectator` は全セッション共有なのに、reflect_to_desktop.ps1 の `reflect.lock` を取らずに `/MIR` する。reflect と package_app（`-NoMirror` なし）が同時に走ると 2 つのビルドが混ざる。途中失敗時は半分だけ置き換わった配布物が残る。上書きガード（195-207 行）は祖先関係だけを見ており、同時実行は防げない。
- 根拠: 191-213 行にロックの取得がない。reflect_to_desktop.ps1:24 のロックは reflect 自身しか見ない。
- 確度: 可能性高
- 直し方の提案: ミラー部分を reflect と共通の関数（ロック・退避・戻しつき）にまとめ、package_app からはそれを呼ぶ。HANDOFF.md:26 の方針どおり、package_app の既定を `-NoMirror` にする案もある。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る
- 修正の可否: 設計判断が要る（配布の入口を reflect に一本化するかどうか）

### [HIGH] clean_workspaces.py: prune-build / prune-worktrees が、作られたばかりのワークツリーや detached のローカルコミットを消しうる（ID: A6-67-08）
- 場所: tools/clean_workspaces.py:418-424, 448-461, 589-597, 322-357
- 該当箇所:
  ```
  elif top_wts:
      # Clean worktree (branch or detached): branch ref survives removal;
      ...
      plan.append(("DELETE-WT", top, size, desc))
  ...
  ["git", "worktree", "remove", "--force", str(wt_path)],
  ...
  def cmd_prune_worktrees(args) -> int:
      candidates = [w for w in worktrees() if w["class"] == "DELETE-CANDIDATE"]
      ...
          git("worktree", "remove", "--force", entry["path"])
  ```
- 何が問題か: (1) 追跡ファイルに変更のないワークツリーは、作成直後でも年齢を見ずに削除対象になる（`DELETE-PLAIN` には「今日なら残す」があるが `DELETE-WT` にはない）。並行セッションが作ったばかりのワークツリーを、そのセッションの作業中に消しうる。(2) detached HEAD のワークツリーにコミット済みでブランチのない作業があると、`backup_worktree` は `git diff HEAD` と未追跡ファイルしか保存せず、コミットは保存しない。ワークツリーを消すとその HEAD の reflog も消えるため、そのコミットはどこからも参照されなくなり、後の gc で失われる。(3) `prune-worktrees --apply` は `--force` で、未追跡ファイルの退避すらせずに消す。(4) 計画を作ってから削除するまでの間に汚れたかを確かめ直さない（prune-dist は 569 行で確かめ直している）。
- 根拠: `worktrees()` の分類（96-103 行）は追跡差分とブランチの有無だけ。`backup_worktree` の保存内容（325-356 行）。`cmd_prune_worktrees` にバックアップの呼び出しがない。`git worktree remove --force` は未追跡ファイルがあっても消す。
- 確度: 可能性高（`--apply` を明示したときだけ。既定は dry-run）
- 直し方の提案: 削除直前にワークツリーごとに (a) `git status --porcelain` を取り直し、(b) HEAD がどのブランチ・リモートにも含まれない（`git branch -a --contains HEAD` が空）なら残す、(c) 最終更新が猶予時間（prune-dist と同じ 6 時間など）以内なら残す。prune-worktrees も同じ判定とバックアップを通す。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない（ロジックは Linux の一時リポジトリで単体テストできる）
- 修正の可否: 安全に直せる（Python。test_clean_workspaces.py に一時 git リポジトリのテストを足してクラウドで検証できる。製品・ダイジェストに無関係）

### [MEDIUM] clean_workspaces.py: release-trunk（reflect の専用ワークツリー）が prune-build の削除対象になりうる（ID: A6-67-09）
- 場所: tools/clean_workspaces.py:253-267, 413-424、tools/ue_build/reflect_to_desktop.ps1:65-66
- 該当箇所:
  ```
  $Keep = Join-Path $Main "build\.keep-workspaces.json"
  if (-not (Test-Path $Keep)) { '{"keep_substrings":["release-trunk"]}' | Set-Content $Keep -Encoding ASCII }
  ```
- 何が問題か: `build/release-trunk` を残す仕組みは、`.keep-workspaces.json` が「まだ無いとき」に書く 1 回だけ。ファイルが既にあれば（HANDOFF.md:95 にあるとおり別セッションが書いている）`release-trunk` は追加されず、`KEEP_BUILD_TOPS` にも入っていないので、追跡差分がなければ `DELETE-WT` になる。消えると次の reflect で `ue\Content` などを数 GB 単位で再シードする。
- 根拠: KEEP_BUILD_TOPS（253-267 行）に `release-trunk` がない。reflect の 66 行は既存ファイルを読まない。
- 確度: 可能性高
- 直し方の提案: `KEEP_BUILD_TOPS` に `"release-trunk"` を加える（reflect が前提とする恒久ワークツリーなので、ツール側で固定する）。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（Python の定数 1 行。単体テストで確認できる）

### [LOW] clean_workspaces.py: コメントが「ブランチのあるワークツリーは残す」と言うがコードは消す（ID: A6-67-10）
- 場所: tools/clean_workspaces.py:251-252, 418-424
- 該当箇所: `# ... Branch-checked-out worktrees are also kept (their` / `# branch ref survives removal, but an intact tree avoids disturbing owners).`
- 何が問題か: 実際は追跡差分のないワークツリーはブランチの有無に関係なく `DELETE-WT`。docs/retention.md:34-35 も「Clean worktrees are removed」としており、このコメントだけが逆。
- 根拠: 418-424 行の分岐。
- 確度: 確実
- 直し方の提案: コメントを実際の規則に合わせる。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（コメントのみ）

### [MEDIUM] Python ツールの単体テストが CI でも test-fast.py でも回らない（ID: A6-67-11）
- 場所: .github/workflows/ci.yml:29-45、tools/test_clean_workspaces.py、tools/test_gt3_shadow_paths.py、tools/test_road_metrology.py、tools/ue_build/test_distribution.py、tools/blender/tests/test_pipeline.py
- 該当箇所: ci.yml の手順は `test-fast.py --check-timed`、`distribution.py preflight`、clippy、header テスト、`test-fast.py` だけ。
- 何が問題か: 削除処理を守る `test_clean_workspaces.py`（docs/retention.md:102 が手動実行を案内）を含む Python テストが自動では一度も回らない。prune-dist の安全判定を壊しても CI は通る。
- 根拠: ci.yml に `unittest` / `pytest` の手順がない。test-fast.py は cargo のテストバイナリだけを集める（96-113 行）。
- 確度: 確実
- 直し方の提案: ci.yml に `python3 -I -B -m unittest discover -s tools -p 'test_*.py'` など、Linux で動くものだけを回す手順を足す（test_clean_workspaces.py は Windows 専用部分を mock / skip 済み）。各テストが Linux で通るかは事前にクラウドで確かめる。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（CI 設定の追加。対象テストがクラウドで通ることを確かめてから入れる）

### [MEDIUM] test_gt3_shadow_paths.py が存在しない名前を import しており、テスト全体が一度も実行できない（ID: A6-67-12）
- 場所: tools/test_gt3_shadow_paths.py:4, 75-76、tools/gt3_shadow_paths.py:111
- 該当箇所: `from gt3_shadow_paths import Body, Car, Rail, TT, assess, candidate, extents, project, wrapped_diff, sustained_in`（4 行）。75 行は `sustained_index(...)` を呼ぶが import していない。
- 何が問題か: gt3_shadow_paths.py に `sustained_in` は無く、定義は `sustained_index`（111 行）だけ。モジュール読み込み時に ImportError となり、13 件のテストがどれも走らない。docs/spectator-gt3-shadow-evaluation.md:42 が案内する `python tools/test_gt3_shadow_paths.py -v` も同じく失敗する。
- 根拠: `python3 -I` の ast で 3 モジュールの最上位名を列挙し、`sustained_in` はどこにも無いことを確認。`git log -S"def sustained_in("` も 0 件で、追加コミット 616f9767（2026-12-12）の時点から壊れている。テスト自体は実行していない。
- 確度: 確実
- 直し方の提案: import を `sustained_index` に直す。そのうえでテストを流し、通らない項目があれば個別に見る（ImportError のせいで一度も検証されていない）。
- ビット一致への影響: 変わらない（オフライン解析ツールのテスト。シミュレータは import しない）
- 凍結クレート: 触れない
- KJPC での確認: 要らない（numpy があれば Linux で実行できる。クラウドの python3 に numpy 2.5.3 あり）
- 修正の可否: 安全に直せる（1 語の修正。クラウドで unittest を実行して確かめられる）

### [MEDIUM] test_distribution.py の包装検査テストが、後から必須になった音声バンクを用意しておらず失敗するはず（ID: A6-67-13）
- 場所: tools/ue_build/test_distribution.py:61-84、tools/ue_build/distribution.py:142-153
- 該当箇所: テストは `RaceSpectator.exe`・`sim_ffi.dll`・Paks・SimAssets だけを作って `d.package(...)` を呼ぶ。distribution.py は `require_paths([speech_manifest], "packaged English speech bank")`（149 行）と件数・二言語字幕の検査を、Paks 検査より前に行う。
- 何が問題か: 音声バンク必須化（9b500104、2026-12-15）の後、テストは更新されていない（最終変更 df28d008、2026-12-13）。最初の `d.package` 呼び出しが「speech bank がない」で RuntimeError になり、`expected.remove(...)` 以降の本来の検査（cooked package の欠落検出）に届かない。CI で回っていないので気づかれない（A6-67-11）。
- 根拠: 132-153 行の実行順と、テストの fixture に `SimAssets/Audio/speech-manifest.json` が無いこと。実行はしていない。
- 確度: 可能性高
- 直し方の提案: fixture に最小のマニフェスト（許容件数の 1 つ、例えば 78 件の file と en/ja 字幕）とダミー WAV を作る補助関数を足す。音声検査そのもののテストも 1 件足す（件数違い・字幕欠落で落ちること）。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない（`subprocess.run` は mock 済みで Linux で実行できる）
- 修正の可否: 安全に直せる（テストのみ。クラウドで unittest を実行して確かめられる）

### [MEDIUM] ホイールベースの検査が、仕様値をそのまま書き戻した値と仕様値を比べており、何も検出できない（ID: A6-67-14）
- 場所: tools/blender/build_vehicle.py:2813-2832、tools/ue_build/distribution.py:88-90、tools/blender/check_gt3_coachwork.py:93、tools/ue_python/import_gt3_openings.py:70
- 該当箇所: `"wheelbase": spec["dimensions"]["wheelbase"],`（build_vehicle.py:2831）。distribution.py は `wb != spec["dimensions"]["wheelbase"]` で不正判定する。
- 何が問題か: length / width / height は頂点から測るが、wheelbase だけは入力仕様をそのまま summary に書く。したがって distribution.py の「invalid Blender output (wheelbase=…)」も check_gt3_coachwork の assert も、モデルの実際の車輪位置がずれても常に通る。import_gt3_openings.py は「viewer applies physical_wheelbase/2.75」の拡縮にこの値を使っており、測った値のつもりで使われている。
- 根拠: 該当関数の全文（2813-2832 行）。test_distribution.py:55-58 は summary を手で 0 に書き換えて検査が動くことを確かめているだけで、実モデルとのずれは見ていない。
- 確度: 確実
- 直し方の提案: 前後の車輪ノード（またはハブ空ノード）の X 座標差から実測し、仕様との差が許容内かを Blender 側で assert する。summary には実測値を書く。
- ビット一致への影響: 変わらない（見た目の資産検査）
- 凍結クレート: 触れない
- KJPC での確認: 要る（Blender での再生成と、全車種で実測値が仕様と合うかの確認）
- 修正の可否: KJPC確認が要る（Blender 実行が必要）

### [MEDIUM] ref_digest.py / app_race_check.py の既定値が UE の製品既定と違うのに、説明文は「UE と同じ」と言う（ID: A6-67-15）
- 場所: tools/ue_build/ref_digest.py:12-14, 76-77、tools/ue_build/app_race_check.py:47, 53, 81、ue/Source/RaceSpectator/RaceSpectatorGameMode.cpp:221, 1495-1497、RaceSpectatorGameMode.h:51
- 該当箇所: ref_digest の説明 `(preset pb2_current, mixed, ...), the same as the UE game mode's defaults`、既定 `--preset 1 --mixed 1`。UE は `constexpr uint32 DefaultPreset = SIM_PRESET_APP;`（=2）、`Mixed = bExpandedGrid ? 3 : 2`。app_race_check は `SimRaceSetup(2 if desktop else 1, ... a.mixed ...)` で、`desktop = a.formula or a.road or a.rain` 以外は preset 1、mixed 既定 1。ヘッダ 51 行も `(default 1 = pb2_current)` のまま。
- 何が問題か: 「アプリと同じ設定の参照ダイジェスト」を取るつもりで既定のまま実行すると、製品（preset 2・mixed 2/3）とは別の経路のダイジェストを得る。UE 側のコメントも古いので、どちらが正か読み手が判断できない。
- 根拠: 各行を開き直して確認。sim_ffi.h:178,184（PB2_CURRENT=1、APP=2）。
- 確度: 確実
- 直し方の提案: ツールの既定を製品既定（preset 2、mixed 3）に合わせるか、説明文を「既定は旧 M2 設定。製品と同じにするには --preset 2 --mixed 3」と正す。ヘッダ 51 行のコメントも直す。docs/app1-results.md に旧既定で記録したダイジェストがあるため、既定を変えるなら記録との対応を書き添える。
- ビット一致への影響: 変わらない（シミュレーションは変えない。どの設定のダイジェストを取るかの話）
- 凍結クレート: 触れない
- KJPC での確認: 既定を変える場合、KJPC の DLL で記録値との対応を取り直すことになる
- 修正の可否: 設計判断が要る（既定を変えるか説明を直すか。コメント修正だけなら安全に直せる）

### [LOW] 音声バンクの許容件数が 2 か所に重複し、コメントの順序・説明文書が実際とずれている（つぎはぎ）（ID: A6-67-16）
- 場所: tools/ue_build/package_app.ps1:114-136、tools/ue_build/distribution.py:142-153、tools/ue_build/README-speech.md:14, 48、tools/ue_build/README-distribution.md:39-41
- 該当箇所: 同じ 12 個の件数 `78,166,1136,1200,1306,1328,1676,1928,1936,2292,2780,3000` が ps1 と py に別々に書かれ、py のコメント（146 行）は 3000 を挙げていない。ps1 のコメントは 1928→1936→2780→2292→1676 の順で、3000 の説明は無い。1200 件のときだけ特別な検査がある（126-135 行）。README-speech は「1328 from the current script」「Every new file is optional」、README-distribution は「optional local English speech bank」と書くが、現在は音声バンクが無い・件数違いだと包装を拒否する。
- 何が問題か: 新しい件数を足すたびに 2 か所＋コメント＋文書を手で揃える必要があり、すでに揃っていない。$Manifest 変数を 62 行（配布マニフェスト）と 114 行（音声マニフェスト）で使い回しているのも読み違いを招く。
- 根拠: 各行を開き直して確認。
- 確度: 確実
- 直し方の提案: 許容件数を distribution.json か 1 つの JSON に置き、ps1 と py の両方がそれを読む。最低限、コメントと README を現状（必須・件数一覧）に合わせ、ps1 の音声側変数名を変える。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: ps1 を触る場合は要る（クラウドに pwsh が無い）
- 修正の可否: 安全に直せる（README・コメントと distribution.py 側の整理。ps1 の変更は KJPC確認が要る）

### [LOW] profile_gpu.py の後始末が、同じ PC 上の他の UnrealEditor-Cmd をすべて強制終了しうる（ID: A6-67-17）
- 場所: tools/ue_python/profile_gpu.py:324-337
- 該当箇所: PID 指定の taskkill の後、まだ生きていれば `["taskkill", "/F", "/T", "/IM", "UnrealEditor-Cmd.exe"]`。
- 何が問題か: 直前のコメント（325-326 行）自身が「無条件の /IM は並行する build_scene.py / measure.py を殺す」と書いており、フォールバックとして結局それを実行している。並行セッションのクック・ビルドが途中で殺される。
- 根拠: 該当行。
- 確度: 確実（条件はまれ：PID 指定 kill の 1 秒後も生存している場合）
- 直し方の提案: /IM のフォールバックをやめ、PID 指定を数回リトライして、それでも残れば警告して終える。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（Windows 専用の経路）
- 修正の可否: KJPC確認が要る

### [LOW] digest-check.sh が前回の digests.txt を自分の入力に数え、テストが落ちても空のダイジェスト同士が「一致」になる（ID: A6-67-18）
- 場所: tools/speedup/digest-check.sh:21-31、tools/speedup/digest-compare.sh:5-15
- 該当箇所: `for t in "$out"/*.txt; do ... [ "$n" = runs ] && continue ... done | sort > "$out/digests.txt"`。除外は runs.txt だけ。
- 何が問題か: (1) 同じ出力先で 2 回目を回すと、前回の digests.txt（およびパイプ先で先に作られた空の digests.txt）が glob に入り、`digests ` という行が増える。digest-compare.sh は 18 行ちょうどを要求するので「expected 18」で止まる。(2) テストが失敗して `^digest` 行が無い場合、そのレースは `名前 ` と空のまま記録され、両側とも失敗なら diff は一致し「ALL 18 EQUAL」と出る。runs.txt の exit コードは比較に使われない。
- 根拠: 該当行。シェルは実行していない。
- 確度: (1) 可能性高（glob 展開とリダイレクトの順序に依存）、(2) 確実
- 直し方の提案: ループで `digests` も除外する（または出力を一時ファイルに書いてから mv）。digest が空の行や exit≠0 があれば digest-compare.sh を失敗にする。
- ビット一致への影響: 変わらない（比較の道具の話）
- 凍結クレート: 触れない
- KJPC での確認: 要らない（stub-exe.sh を使えばクラウドの sh で試せる）
- 修正の可否: 安全に直せる（sh -n と stub を使った実行で確かめられる）

### [LOW] accept-run.sh / accept-6c.sh は不合格でも終了コード 0、`py` ではなく `python` を呼ぶ（ID: A6-67-19）
- 場所: tools/accept-run.sh:77, 85, 161-164, 207, 216-218、tools/accept-6c.sh:39, 末尾
- 該当箇所: `if [ $ok = 1 ]; then echo "RUN PASS ..."; else echo "RUN NOT PASSED"; fi | tee -a ...` の後 `echo DONE` で正常終了。PAY も `echo "PAY FAIL"` の後 `exit 0`。Python は `python -I tools/test-fast.py ...`。
- 何が問題か: 判定は verdict.txt の文字列だけで、呼び出し側（人・別スクリプト）が終了コードで判断すると不合格を見逃す。tools/speedup/accept-run-test.sh も文字列で照合しているので、設計としては一貫しているが、他ツール（build_dist.ps1 は py ランチャーを優先）と Python の呼び方が違う。
- 根拠: 該当行。
- 確度: 確実
- 直し方の提案: 最後に `[ $ok = 1 ] || exit 1`（PAY も同様）を足し、accept-run-test.sh の期待終了コードを合わせる。Python は `${PYTHON:-python3}` などで差し替え可能にする。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない（accept-run-test.sh と stub でクラウド確認できる）
- 修正の可否: 設計判断が要る（終了コードの意味を変えると、既存の使い方に影響する）

### [LOW] build_dist.ps1 の Step: `$ErrorActionPreference="Stop"` 下の Write-Error で止まり、直後の `exit $LASTEXITCODE` に届かない（ID: A6-67-20）
- 場所: tools/ue_build/build_dist.ps1:11, 28-35
- 該当箇所: `Write-Error "FAILED: $Label (exit=$LASTEXITCODE)"` → `exit $LASTEXITCODE`
- 何が問題か: Stop の下では Write-Error が終了エラーになり、スクリプトは終了コード 1 で終わる。元の外部コマンドの終了コード（例: UAT の 25）は失われる。メッセージには出るので致命的ではない。reflect_to_desktop.ps1 は Continue 既定なので同じ書き方でも exit に届く（A6-67-01 とは逆の問題）。
- 根拠: PowerShell 5.1 の ErrorActionPreference=Stop の挙動。クラウドに pwsh が無く実行確認はしていない。
- 確度: 可能性高
- 直し方の提案: `Write-Host`/`Write-Output` に変えてから `exit`、または `Write-Error ... -ErrorAction Continue`。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る
- 修正の可否: KJPC確認が要る

### [LOW] reflect_to_desktop.ps1 の起動確認に時間制限がなく、最新パッケージが見つからない場合も検査しない（ID: A6-67-21）
- 場所: tools/ue_build/reflect_to_desktop.ps1:77-81
- 該当箇所: `$Pkg = Get-ChildItem target/app1 ... | Select-Object -First 1` の直後に `Join-Path $Pkg.FullName "Windows"`。`Start-Process ... -PassThru -Wait`。
- 何が問題か: `-SimAppSeconds=8` が効かずにゲームが終わらない（ダイアログ・ハング）と、reflect 全体が無期限に待ち、ロック（A6-67-03）も持ち続ける。`$Pkg` が空だと Join-Path が失敗するが Continue 既定のため続行し、空パスの Start-Process でようやく失敗する。
- 根拠: 該当行。
- 確度: 可能性高
- 直し方の提案: `Start-Process -PassThru` 後に `$p.WaitForExit(120000)` で待ち、超えたら Kill して失敗にする。`if(-not $Pkg){...; exit 5}` を足す。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る
- 修正の可否: KJPC確認が要る

### [MEDIUM] tools/diagnostics/gt3-contact の解析スクリプトの多くが、追跡されていない compare-candidate.py を exec するため動かない（つぎはぎ）（ID: A6-67-22）
- 場所: tools/diagnostics/gt3-contact/contact_attribution.py:6-7、mirror-pair.py:2、regdiag.py:2、regdiag7.py:2、beach_trace.py:2、diagnose_pair.py:2、compare.py:8
- 該当箇所: `exec(Path(__file__).with_name("compare-candidate.py").read_text().split('seconds = int(sys.argv')[0])` など。regdiag7 は regdiag を、diagnose_pair は beach_trace を、beach_trace は compare.py を、それぞれ「ソース文字列を区切り文字で切って exec」する。compare.py の既定は `dist/RaceSpectator-unified-dust-1213/RaceSpectator`。
- 何が問題か: compare-candidate.py は git 管理外で、contact_attribution・mirror-pair・regdiag・regdiag7 は FileNotFoundError で必ず失敗する。動く 3 本も「別ファイルの本文を、ある文字列の手前で切って実行する」作りで、元ファイルの 1 行が変わるだけで黙って別物になる。compare.py の既定配布先は保持ルールで消される日付つきフォルダ。
- 根拠: `git ls-files | grep compare-candidate` が 0 件。各行を開き直して確認。
- 確度: 確実
- 直し方の提案: 共通部分を 1 つのモジュール（関数）にして import する。compare-candidate.py 依存の 4 本は、必要なら candidate を引数で受けるよう作り直すか、役目を終えたものとして削除する。既定パスは必須引数か環境変数のみにする。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 作り直す場合、実パッケージでの動作確認は KJPC
- 修正の可否: 設計判断が要る（残すか消すかの判断が先）

### [LOW] どこからも参照されないスクリプトが 12 本ある（ID: A6-67-23）
- 場所: gf/sum_rrow.py、tools/audit_start_columns.py、tools/blender/expansion_presentation_specs.py、tools/diagnostics/gt3-contact/{analyze_attribution,contact_attribution,diagnose_pair,mirror-pair,regdiag7}.py、tools/overtaking_strategy.py、tools/test_road_metrology.py、tools/ue_build/{build_race_voices,pack_race_surface,pack_race_wet_visuals}.ps1
- 該当箇所: ファイル名と拡張子なしの名前で `git grep`（target 以外）しても、自分自身以外のヒットが 0 件（mirror-pair は無関係な英語の "mirror-pair ticks" だけ）。
- 何が問題か: 使い方・前提（入力の作り方）がどこにも書かれておらず、壊れても気づけない（A6-67-22 の 4 本はすでに動かない）。pack_race_surface.ps1 と pack_race_wet_visuals.ps1 は容器名・マテリアル名・ログ名以外が同一のコピー。
- 根拠: 上記 grep。docs/evidence から import されるもの（paired_binary_probe 等）や他スクリプトが import するもの（audit_db11_glasshouse 等）は除外済み。
- 確度: 確実（参照がないこと）。不要かどうかは要確認
- 直し方の提案: 使うものは docs に入口を 1 行書く。使わないものは削除。pack_race_*.ps1 は容器名とマテリアル一覧を引数にした 1 本にまとめる。test_road_metrology.py は CI に入れる（A6-67-11）。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: ps1 をまとめる場合は要る
- 修正の可否: 設計判断が要る（残すか消すかは持ち主の判断）

### [LOW] 同じ処理のコピーがツール間に散らばっている（つぎはぎ）（ID: A6-67-24）
- 場所: tools/overtaking_opportunity.py:29-60 と tools/overtaking_passes_sector.py:37-66（区間境界と cross() がほぼ同一）、tools/audit_db11_glasshouse.py:15-61 と tools/audit_mc20_near_arch.py:14-40（array() / rows() / ease() 等の同一コピー）、overtaking_{consistency,encounters,linepasses,strategy}.py の LAPS 行読み込み、tools/ue_python/build_gt3_instruments.py と build_gt3_race_display.py（GT3Cockpit.cpp:706-711 で M_GT3Instruments は M_GT3RaceDisplay が無い時の代替にだけ使われる）、run_m1/m4/m5 系の Add-Type 重複（前回記録）
- 該当箇所: 上記。
- 何が問題か: 片方だけ直してもう片方が古いまま残る。UE ヘッダの数式を Python に写した audit_* は、ヘッダ側の式が変わっても気づけない（audit_mc20_near_arch.py:46-47、audit_camaro_optic_press.py:93 はヘッダの文字列そのものを assert しており、空白 1 つで落ちる）。
- 根拠: 各ファイルを読んで確認。
- 確度: 確実
- 直し方の提案: 解析ツールの共通部分を tools/ の小さなモジュールにまとめる。代替経路だけの M_GT3Instruments は残す理由を文書化するか、配布マニフェストから外す。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: UE 資産を外す場合は要る
- 修正の可否: 設計判断が要る

### [LOW] UE 起動コマンドを文字列連結で組み立てている（ID: A6-67-25）
- 場所: tools/road_finish_ab.py:121-126、tools/road_new_family_audio.py:30-32
- 該当箇所: `command = subprocess.list2cmdline([exe] + args) + ' -ExecCmds="t.MaxFPS 30" -SimAppScript="' + ops + '"'`、`subprocess.run(command, executable=exe, ...)`
- 何が問題か: shell=True ではないので注入にはならないが、ops は内部生成の文字列でも、出力先パス（UserDir 等）に引用符や空白が入ると list2cmdline 部と手書き部の引用規則が混ざる。今の呼び出し元は固定の書式で、実害は確認していない。
- 根拠: 該当行。
- 確度: 要確認（UE の FCommandLine の引用解釈に依存）
- 直し方の提案: `-SimAppScript=` も含めて引数リストで渡し、list2cmdline に任せる。UE 側の解釈と一致するかを 1 回確かめる。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る
- 修正の可否: KJPC確認が要る

### [LOW] 絶対パス・日付つきパスの決め打ち（ID: A6-67-26）
- 場所: tools/gen_emblems.py:49（`"C:/Windows/Fonts/" + font`）、tools/qa_euro_native/euro_release_acceptance.py:26, 31（`C:/AI/App_Dev/Racing/dist`、Path.home() 下のリース）、tools/diagnostics/gt3-contact/compare.py:8、tools/ue_python/build_aoyama_surfaces.py:10（`build/aoyama-road-art-20261211`）、tools/gt3_closed_fixtures.py:10-12（`build/gt3-*-2026121x`）
- 該当箇所: 上記。
- 何が問題か: KJPC 以外や別フォルダ構成では動かず、日付つきの build/dist フォルダは保持ルール（clean_workspaces）で消える。A6-67-06 と同種。EngineDir 既定の `C:\Program Files\Epic Games\UE_5.8` は引数で上書きできるので対象外。
- 根拠: 各行。
- 確度: 確実
- 直し方の提案: 引数または環境変数（既存の RACING_APP_DIR 等）にし、既定はリポジトリ相対にする。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない（Python の引数化。構文チェックで確かめられる）
- 修正の可否: 安全に直せる（引数を足し、既定値は今と同じにすれば挙動は変わらない）

### [LOW] 副作用のある呼び出しを assert の中に書いている（118 か所 / 23 ファイル）（ID: A6-67-27）
- 場所: tools/ue_python 配下を中心に 23 ファイル。例 tools/ue_python/aoyama_environment.py:61、build_aoyama_canopy.py:28, 68
- 該当箇所: `assert lib.save_loaded_asset(mat, False)`、`assert lib.connect_material_expressions(...)` など。
- 何が問題か: Python を `-O` で動かすと assert が丸ごと消え、マテリアル接続や保存そのものが実行されない。UE 内蔵 Python は通常 -O ではないので現状の実害は確認していないが、失敗時のメッセージもない。
- 根拠: `git grep -nE "^\s*assert\s+.*(connect_material|save_loaded_asset|save_current_level|load_level|save_asset)" -- tools` が 118 件、23 ファイル。
- 確度: 確実（書き方）。実害は要確認
- 直し方の提案: `ok = lib.save_loaded_asset(...)` の後に `if not ok: raise RuntimeError(...)` とする小さな補助関数に置き換える。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要る（UE での資産生成の再実行）
- 修正の可否: KJPC確認が要る（機械的な置換だが、UE 内での確認が必要）

### [LOW] Python の呼び方（python / py）と文字コード指定がツールごとにばらばら（ID: A6-67-28）
- 場所: tools/ue_build/README-distribution.md、README-speech.md、tools/speedup/*.sh、tools/accept-*.sh、多くのスクリプトの docstring（`python tools/...`）と、gen_emblems.py:2 / check_trackside_*.py（`py -I`）。read_text() の encoding 省略が 21 ファイル 28 か所（例 audit_mc20_near_arch.py:45、gt3_closed_fixtures.py:17）。
- 該当箇所: 上記。
- 何が問題か: Windows では `python` がストアのスタブに当たることがあり、build_dist.ps1 は py ランチャーを優先して探している。encoding 省略は日本語 Windows で cp932 として読む。現在の入力（仕様 JSON、UE ヘッダ、カメラ JSON）は確認した範囲ですべて ASCII なので今は実害なし。
- 根拠: 各行。入力 6 ファイルの非 ASCII バイト数を python3 -I で数えて 0 を確認。
- 確度: 確実（ばらつき）。実害は今のところなし
- 直し方の提案: 文書の呼び方を `py -I`（Linux は `python3 -I`）に揃える。read_text / open に `encoding="utf-8"` を付ける。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（文書と encoding 引数の追加。構文チェックとクラウドでの実行で確かめられる）

### [LOW] 小さな古い記述・不整合（まとめ）（ID: A6-67-29）
- 場所と内容:
  - tools/ue_build/check_voice_semantics.py:1-7: docstring が `from __future__` の後にあり、`__doc__` が None になる（argparse の説明が空）。
  - tools/blender/check_gt3_greenhouse.py:61、check_gt3_coachwork.py:92: 三角形数の上限を blender_env の定数を使わず数値で再記述。tools/blender/tests/test_pipeline.py の docstring は旧範囲 60,000-150,000 のまま（定数は 2026-12-10 に 250k へ変更、ユーザー指示と記録あり）。
  - tools/blender/tests/test_pipeline.py の TestGridVariants は crest/flare/ridge だけで、mesa/ion を見ていない。
  - tools/ue_python/README.md が名前を挙げる .py は 6 本だけ（ディレクトリの .py は 34 本）。capture.py の docstring 自身が「headless still capture does not yet work」と書き、Phase 0.5 の spike 用（L_Spike 前提）の profile_gpu.py・measure.py が残る。build_scene.py の `_step_stub` は未使用。
  - tools/camera_sight_report.py:119-127: 位置引数から「--moments の値と同じ文字列」を消す自作の引数処理で、数字だけのファイル名を誤って除外する（argparse で足りる）。
  - tools/gt3_shadow_replay.py:14 の `BODY_NAMES=("crest","flare","ridge")` と `bodies[id%3]` は 3 車種時代の割り当てで、製品の 5 車種割り当て `[0,1,2,3,4,2][i%6]`（crates/sim-core/src/variants.rs:66）を使うトレースには合わない。bake_aoyama_rubber.py:18 と audit_launch_pairs.py:23 は 5 車種の割り当てをそれぞれ手で写している。
- 確度: 確実（各行を確認）
- 直し方の提案: 各項目を個別に直す（docstring の位置、定数の import、README の追記、argparse 化、割り当てをトレースの列か variants から読む）。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: Blender / UE のスクリプト本体を変えるものは要る
- 修正の可否: 安全に直せる（docstring 位置・README・camera_sight_report の argparse 化・テスト docstring。Blender/UE 内のスクリプトの挙動変更は KJPC確認が要る）

## 段階 7（CI と test-fast.py）

### [HIGH] #[ignore] 149 件のうち 146 件は CI で一度も回らず、「必ず実行」と書かれたゲートも週次に入っていない（ID: A7-67-01）
- 場所: .github/workflows/ci.yml:12-14, 47-66、crates/sim-core/tests/grid_spawn.rs:452-459、crates/sim-core/tests/world_ai.rs:949-952、crates/sim-core/tests/setup_apex_end.rs:71-72、末尾の付録（全一覧）
- 該当箇所: 週次ジョブ（cron 月曜 3:00、workflow_dispatch）は `perf_budget` の 2 件と `grid_spawn` の `t_core_grid_b2_ten_laps_avoidance_enabled` の計 3 件だけを名前指定で回す。test ジョブの test-fast.py は ignore を回さない。
- 何が問題か:
  - `git grep -nE "^\s*#\[ignore" crates` は 149 件（`git grep -n "#\[ignore" crates` の 164 件は doc コメント中の言及を含む）。CI で回るのは 3 件、残り 146 件は手動のみ。
  - 理由が書かれていない ignore は `setup_apex_end.rs:72 dump_zones` の 1 件だけ（属性にも doc コメントにも理由なし）。理由が属性に無く doc コメントにだけあるのが `overtaking_placed.rs:2437`、`sim-ffi/src/lib.rs:2350` の 2 件。
  - 理由に「必ず実行」「ゲート」とあるのに週次に入っていない: `grid_spawn.rs:459 t_core_grid_b2_ten_laps_varied_abilities_zero_contact_and_gap_report`（「Phase 3 出荷前に必ず実行」。2026-09-27 以降は回避無効側の回帰ゲートと位置づけ直されている）、`world_ai.rs:952 t_core_ai_12_endurance_20_laps`（G-4/G-5 の 20 周耐久）。
  - pb2_acceptance.rs の 40 件は「preregistered, run once」の受け入れ記録が大半で、毎回回すものではない。ただし tools/speedup/digest-check.sh が使う 6B の 18 レース（速度改善でダイジェストが動かないことの確認）も CI には無く、決定性の回帰は手で digest-check を回した時にしか見つからない。
  - 39 件は bake・診断・出力用（理由に bake / writes / report / dump / diagnostic 等）で、CI で回すべきでないものは妥当。
- 根拠: 付録の一覧（/tmp で `git grep` の結果を各行の属性・直前の doc コメントと突き合わせて作成）。ci.yml を開き直して確認。
- 確度: 確実（回っていないこと）。回帰を見逃すかどうかは可能性高
- 直し方の提案: 週次ジョブに少なくとも `world_ai t_core_ai_12_endurance_20_laps` と `grid_spawn ...varied_abilities...` を名前指定で足す。6B ダイジェスト一式（18 レース）を、同一ランナー内で 2 回回して一致を見る週次ジョブにする（ビット一致はマシン依存なので、記録値との比較ではなく同一実行内の再現性で見る）。`dump_zones` に理由を書く。180 分枠に収まるかは一度 workflow_dispatch で測る。
- ビット一致への影響: 変わらない（テストの選び方だけ）
- 凍結クレート: 触れない（ci.yml のみ。sim-driver の ignore 2 件は一覧に載せたが変更不要）
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（ci.yml への名前指定の追加。workflow_dispatch で時間と合否を確かめられる。6B 一式の週次化は所要時間しだいで設計判断）

### [MEDIUM] CI の clippy（三角関数などの禁止メソッド検査）が sim-core / sim-session / sim-ffi / sim-wasm を見ていない（ID: A7-67-02）
- 場所: .github/workflows/ci.yml:35-41
- 該当箇所: `cargo clippy -p sim-math -p sim-track -p sim-vehicle -p sim-line -p sim-race --all-targets --release -- -A clippy::all -D clippy::disallowed_methods`。コメントは「sim-driver に依存するパッケージ（sim-core 等）も clippy が依存側を lint するため、依存しないパッケージのみを対象にする」。
- 何が問題か: 製品の中心である sim-core・sim-session・sim-ffi・sim-wasm に `f64::sin` などが入っても CI は通る。clippy は `--no-deps` を付ければ依存先（sim-driver）を lint しないので、除外の理由は解消できる。
- 根拠: ci.yml を開き直して確認。4 クレートの src を超越関数呼び出しで grep して 0 件（現時点で違反なし。clippy は実行していない）。
- 確度: 確実（検査範囲）。現時点の違反は 0 件の見込み
- 直し方の提案: 手順を 1 つ足す: `cargo clippy -p sim-core -p sim-session -p sim-ffi -p sim-wasm --no-deps --all-targets --release -- -A clippy::all -D clippy::disallowed_methods`。tests 配下に違反があれば `--lib` に絞るか個別に許可する。
- ビット一致への影響: 変わらない（検査のみ）
- 凍結クレート: 触れない（sim-driver は --no-deps で対象外のまま）
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（クラウドで clippy を 1 回回して通ることを確かめてから入れる）

### [MEDIUM] 製品と同じ設定（preset 2・mixed 2/3）のレースで、FFI とセッションの一致やダイジェストを見る既定テストが無い（ID: A7-67-03）
- 場所: crates/sim-ffi/src/lib.rs:2342-2345, 913-928, 1974-1983、ue/Source/RaceSpectator/RaceSpectatorGameMode.cpp:221, 1495、tools/ue_build/ref_digest.py:76-77
- 該当箇所: `app_setup_passes_match_session_short` は `setup(SIM_PRESET_APP, 1, 1, 1, seed, 5)`（mixed=1）で 6000 tick。製品の UE は `Mixed = bExpandedGrid ? 3 : 2`。mixed=3 を使うテストは、設定の対応表を見る `desktop_drive_audit_tracks_the_actual_menu_formats`（レースは走らせない）と、ignore の `desktop_app_8_lap_pit_entries_use_the_native_setup` だけ。
- 何が問題か: 製品経路（拡張 GT3 5 車種・デスクトップのピット規則）で FFI とセッションが同じ結果を出すかは、既定の `cargo test` では確かめられていない。ダイジェストを固定したテスト（blue_flag_b2 の HeadBitwise など）は試験用の設定で、製品設定のダイジェストはどこにも固定されていない。参照ダイジェスト用の ref_digest.py も既定が mixed 1（A6-67-15）。
- 根拠: 各行を開き直して確認。
- 確度: 確実（テストの設定）。経路の違いで実際に差が出るかは要確認
- 直し方の提案: `app_setup_passes_match_session_short` と同じ短いテストを mixed=3（必要なら 2 も）で 1 件足す。ビット一致はマシン依存なので、記録値ではなく「FFI 経由と sim-session 直接の結果が一致する」ことを見る形にする。
- ビット一致への影響: 変わらない（テスト追加のみ）
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（sim-ffi のテスト追加。クラウドで cargo test を回して確かめられる。所要時間は 6000 tick 程度に抑える）

### [MEDIUM] リポジトリ内のファイルだけで回る検査スクリプトと C++ の単体テストが CI に入っていない（ID: A7-67-04）
- 場所: tools/check_trackside_sites.py、tools/check_trackside_sight.py、tools/verify_road_pair.py、tools/audit_db11_glasshouse.py、tools/audit_mc20_wheelhouse.py、tools/audit_mc20_near_arch.py、tools/diagnostics/athlete_kinematics_test.cpp、tools/diagnostics/crew_motion_test.cpp、.github/workflows/ci.yml
- 該当箇所: check_trackside_sites.py は VenueTracksideSites.h と cameras.json のずれで exit 1（docstring「This fails when the two drift apart」）。check_trackside_sight.py も同様に exit 1 を返す。docs/spectator-athlete-motion.md:73-74 が 2 本の C++ テストの実行方法を案内している。
- 何が問題か: いずれも UE や実行ファイルなしで、追跡済みファイルだけを読んで合否を返す「ずれ検出」なのに、手で回したときしか働かない。カメラ表やヘッダを変えた PR が通ってしまう。
- 根拠: ci.yml に該当手順がない。2 本の C++ は `g++ -std=c++17 -fsyntax-only` で構文が通ることを確認（実行はしていない）。Python 側は numpy を要するもの（check_trackside_sight、verify_road_pair、audit_mc20_near_arch）がある。
- 確度: 確実（CI にないこと）
- 直し方の提案: ci.yml に「repo-only checks」手順を足し、`pip install numpy` の後に上記を回す。C++ 2 本は `g++ -O2 -std=c++17` でビルドして実行する。各スクリプトが Linux で今通るかを先にクラウドで確かめる（通らないものは理由を確認してから入れる）。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（CI 手順の追加。クラウドで各スクリプトを実行して確かめられる）

### [LOW] test-fast.py と CI の細部（ID: A7-67-05）
- 場所: tools/test-fast.py:25-27, 40-62, 137, 146、.github/workflows/ci.yml:26, 44-45
- 該当箇所と内容:
  - TIMED のコメントは「crates/*/tests and src」を走査したと書くが、`check_timed()` は crates/*/tests の直下だけを見る（41 行の docstring は正しい）。src に壁時計の assert を足しても検出されない（現状 src に該当なしを grep で確認）。
  - 結果は `results[name]`（テストターゲット名のみ）で持つ。今はクレートをまたいだ同名ターゲットは無いが、同名を足すと片方の結果が上書きされる。
  - テストバイナリごとの時間制限がなく、1 本が固まると CI の 60 分枠まで待つ。
  - CI は rustfmt を入れているが `cargo fmt --check` を回していない。
- 確度: 確実
- 直し方の提案: コメントを実装に合わせる。結果のキーをパッケージ名つきにする。`subprocess.run(..., timeout=...)` を足す。fmt を回すかどうかは方針次第。
- ビット一致への影響: 変わらない
- 凍結クレート: 触れない
- KJPC での確認: 要らない
- 修正の可否: 安全に直せる（コメント・キー・timeout。クラウドで test-fast.py を回して確かめられる。fmt の追加は設計判断）

### [INFO] 合格基準を緩めた痕跡の確認結果（ID: A7-67-06）
- 確認した内容:
  - 799eed07「relax FFI test」: 実際は ignore の診断テスト zz_drive_trace の入力（操舵 0.15）と player.rs の TC 定数の変更で、合否の閾値を下げたものではない。
  - dc99c852: 高速安定性仕様に許容幅（5%＋0.02 rad/s）を追加。文書化あり。78c13695 では許容幅案を試して不採用。
  - tools/blender/blender_env の TRIANGLE_BUDGET_MAX を 150k→250k（2026-12-10、ユーザー指示と記録あり）。テストの docstring が旧値のまま（A6-67-29）。
  - crates 配下にコメントアウトされた assert は 0 件。
  - crates/sim-core/tests/blue_flag_b2/spec_v13.rs:558 に「30d5fb3a が意図的にトレースを変えたのに再固定を忘れた」との記録があり、固定ダイジェストのずれは後から再固定されている（非 ignore のテストなので CI で検出されたと見られる。経緯の確認はしていない）。
- 確度: 確実（各コミットの差分を確認）
- 修正の可否: 対象なし

## 付録: #[ignore] の全一覧（149 件）

列: 場所 | テスト名 | 理由（属性の文字列。無ければ直前の doc コメント。110 字で切り詰め）

| 場所 | テスト名 | 理由 |
|---|---|---|
| crates/sim-core/tests/bake_dive_limits.rs:197 | bake | G2 amendment 2 bake tool: writes crates/sim-core/src/baked_dive_limits.rs |
| crates/sim-core/tests/bake_lines.rs:199 | bake | S3 bake tool: writes crates/sim-core/src/baked_lines.rs |
| crates/sim-core/tests/bake_lines.rs:308 | polish | S3 polish tool: rewrites the local offsets in crates/sim-core/src/baked_lines.rs |
| crates/sim-core/tests/bake_lines.rs:402 | report | S3 rows 3 and 5 |
| crates/sim-core/tests/bake_lines.rs:414 | mask_local | straight tie: edits crates/sim-core/src/baked_lines.rs |
| crates/sim-core/tests/blue_flag_b2_fixtures_v13.rs:1476 | fixture_08 | preregistered fixture FAILED on its v10, v11, v12 and v13 runs: SfWrap not observed (wrap_crossed false); s... |
| crates/sim-core/tests/controller_high_speed_stability.rs:747 | controller_high_speed_lateral_stability_spec_by_x0_8 | informative per third ruling 2026-10-28: x0.8 24/30 pass (overshoot <=0.579 m vs 0.5, tracking <=0.333 m vs... |
| crates/sim-core/tests/controller_high_speed_stability.rs:760 | controller_high_speed_lateral_stability_spec_by_x0_6 | informative per third ruling 2026-10-28: x0.6 right 4-6 m steps at 50-60 m/s leave the track (5 gated fails... |
| crates/sim-core/tests/divider_recovery.rs:150 | other_angles_and_both_sides_of_the_timing_line | 70 additional full-physics releases; run in release mode |
| crates/sim-core/tests/grid_spawn.rs:459 | t_core_grid_b2_ten_laps_varied_abilities_zero_contact_and_gap_report | Phase 3 の long-run ゲート（約190〜225秒）。TASK-3-9 完了前・Phase 3 出荷前に必ず実行 |
| crates/sim-core/tests/grid_spawn.rs:471 | t_core_grid_b2_ten_laps_avoidance_enabled | long-running gate (avoidance=on B2, ~190-225s). TASK-4-7c で F-4-7-12 是正済み・B2-4=0で緑。 |
| crates/sim-core/tests/grip_belief_world.rs:266 | s1_neg_constant_grip_new_tyres_give_few_slide_events | Amendment 2 S1-neg instrument; run with --ignored --nocapture |
| crates/sim-core/tests/grip_belief_world.rs:286 | s1_pos_constant_grip_worn_tyres_are_felt | Amendment 2 S1-pos instrument; run with --ignored --nocapture |
| crates/sim-core/tests/grip_belief_world.rs:301 | s1_in_window_tyres_give_few_slide_events_and_a_calm_c_feel | run after the Amendment 2 calibration is accepted; --ignored --nocapture |
| crates/sim-core/tests/overtaking_follow.rs:165 | follow | overtaking v3: what holds the follower (measurement) |
| crates/sim-core/tests/overtaking_placed.rs:129 | ceiling_on_the_straight | overtaking v3 step 7 ceiling |
| crates/sim-core/tests/overtaking_placed.rs:245 | braking_use | overtaking v3 step 8 measurement |
| crates/sim-core/tests/overtaking_placed.rs:338 | dive_gain | overtaking v3 step 8 measurement |
| crates/sim-core/tests/overtaking_placed.rs:391 | weave | overtaking v3 step 8 measurement |
| crates/sim-core/tests/overtaking_placed.rs:433 | two_car_dive | overtaking v3 design measurement |
| crates/sim-core/tests/overtaking_placed.rs:680 | line_deviation | overtaking v3 design measurement |
| crates/sim-core/tests/overtaking_placed.rs:1130 | two_car_ownership_p_row | overtaking v3 G2 P row |
| crates/sim-core/tests/overtaking_placed.rs:2270 | two_car_ownership | overtaking v3 G2 rows |
| crates/sim-core/tests/overtaking_placed.rs:2407 | two_car_g1_scripted | overtaking v3 G1 row G1-1 |
| crates/sim-core/tests/overtaking_placed.rs:2437 | inside_room_at_the_zones | doc: Diagnostic (amendment 4 check): the racing line and the track limits from 300 m before each braking po... |
| crates/sim-core/tests/overtaking_placed.rs:2483 | two_car_realistic | overtaking: realistic two-car case |
| crates/sim-core/tests/overtaking_placed.rs:2773 | broken_lead | overtaking: realistic R4 broken lead |
| crates/sim-core/tests/overtaking_placed.rs:2934 | late_brake_probe | late-brake probe |
| crates/sim-core/tests/pb2_acceptance.rs:45 | pb2_r1 | PB-2 acceptance R1 |
| crates/sim-core/tests/pb2_acceptance.rs:51 | pb2_r2 | PB-2 acceptance R2 |
| crates/sim-core/tests/pb2_acceptance.rs:57 | pb2_mixed | PB-2 acceptance mixed |
| crates/sim-core/tests/pb2_acceptance.rs:141 | pb2_6a_r1 | Phase 6A race R1 (consumables on): preregistered, run once explicitly (docs/phase-6a-fixtures.md) |
| crates/sim-core/tests/pb2_acceptance.rs:147 | pb2_6a_r2 | Phase 6A race R2 (consumables on): preregistered, run once explicitly (docs/phase-6a-fixtures.md) |
| crates/sim-core/tests/pb2_acceptance.rs:153 | pb2_6a_mixed | Phase 6A mixed race (consumables on): preregistered, run once explicitly (docs/phase-6a-fixtures.md) |
| crates/sim-core/tests/pb2_acceptance.rs:201 | pb2_6b_perf | perf row, run alone |
| crates/sim-core/tests/pb2_acceptance.rs:231 | pb2_6b_t1 | procedure acceptance T1 |
| crates/sim-core/tests/pb2_acceptance.rs:236 | pb2_6b_t2 | procedure acceptance T2 |
| crates/sim-core/tests/pb2_acceptance.rs:241 | pb2_6b_t3 | procedure acceptance T3 |
| crates/sim-core/tests/pb2_acceptance.rs:246 | pb2_6b_t4 | procedure acceptance T4 |
| crates/sim-core/tests/pb2_acceptance.rs:251 | pb2_6b_t5 | procedure acceptance T5 |
| crates/sim-core/tests/pb2_acceptance.rs:256 | pb2_6b_t6 | procedure acceptance T6 |
| crates/sim-core/tests/pb2_acceptance.rs:262 | pb2_6b_t7 | procedure acceptance T7, run 2 |
| crates/sim-core/tests/pb2_acceptance.rs:267 | pb2_6b_t8 | procedure acceptance T8, run 2 |
| crates/sim-core/tests/pb2_acceptance.rs:273 | pb2_6b_t9 | procedure acceptance T9, run 3 |
| crates/sim-core/tests/pb2_acceptance.rs:278 | pb2_6b_t10 | procedure acceptance T10, run 3 |
| crates/sim-core/tests/pb2_acceptance.rs:284 | pb2_6b_t11 | procedure acceptance T11, run 4 |
| crates/sim-core/tests/pb2_acceptance.rs:289 | pb2_6b_t12 | procedure acceptance T12, run 4 |
| crates/sim-core/tests/pb2_acceptance.rs:295 | pb2_6b_t1_again | procedure acceptance F4, T1 rerun |
| crates/sim-core/tests/pb2_acceptance.rs:300 | pb2_6b_reg | procedure acceptance REG, the named regression check |
| crates/sim-core/tests/pb2_acceptance.rs:307 | pb2_6b_pool | procedure acceptance verdict: after the races |
| crates/sim-core/tests/pb2_acceptance.rs:367 | pb2_6b_r1 | Phase 6B race R1: preregistered, run once |
| crates/sim-core/tests/pb2_acceptance.rs:373 | pb2_6b_r2 | Phase 6B race R2: preregistered, run once |
| crates/sim-core/tests/pb2_acceptance.rs:379 | pb2_6b_mixed | Phase 6B mixed race: preregistered, run once |
| crates/sim-core/tests/pb2_acceptance.rs:397 | pb2_6b_reg_hard | acceptance option 2: REG on the hard rows |
| crates/sim-core/tests/pb2_acceptance.rs:436 | pb2_c8_run | acceptance option 2: one C8 half |
| crates/sim-core/tests/pb2_acceptance.rs:469 | pb2_c8_check | acceptance option 2: C8 from the two halves |
| crates/sim-core/tests/pb2_acceptance.rs:575 | pb2_pooled | A+B+R pooled verdict: run after pb2_r1, pb2_r2 and pb2_mixed (R.1a) |
| crates/sim-core/tests/pb2_acceptance.rs:734 | pb2_6c_run | Phase 6C acceptance race, preregistered in section 10 |
| crates/sim-core/tests/pb2_acceptance.rs:1142 | pb2_6c_failfast | acceptance interim check, run by tools/accept-6c.sh |
| crates/sim-core/tests/pb2_acceptance.rs:1156 | pb2_6c_failfast_a | acceptance interim check, design A, run by tools/accept-run.sh |
| crates/sim-core/tests/pb2_acceptance.rs:1169 | pb2_6c_failfast_o2 | acceptance interim check, option 2, run by tools/accept-run.sh |
| crates/sim-core/tests/pb2_acceptance.rs:1182 | pb2_6c_pool_o2 | Phase 6C pool, option 2, after the races |
| crates/sim-core/tests/pb2_acceptance.rs:1196 | pb2_6c_pool_a | Phase 6C pool, design A, after the races |
| crates/sim-core/tests/pb2_acceptance.rs:1213 | pb2_6c_perf_arm | Phase 6C perf, one arm |
| crates/sim-core/tests/pb2_acceptance.rs:1242 | pb2_6c_perf | Phase 6C perf |
| crates/sim-core/tests/pb2_acceptance.rs:1452 | pb2_6c_pool | Phase 6C pool, after the races |
| crates/sim-core/tests/pb2_acceptance.rs:1781 | pb2_6c_pay | one-off does-it-pay check, after the races |
| crates/sim-core/tests/pb2_acceptance.rs:1796 | pb2_session_equivalence | Phase 6D: session wiring equals the pb2 runner (run once explicitly) |
| crates/sim-core/tests/perf_budget.rs:173 | t_perf_tick_budget_24_cars | perf 実測ゲート。release ビルドで明示実行すること（TASK-3-9） |
| crates/sim-core/tests/perf_budget.rs:346 | t_race_60min_no_nan_bounded_memory | Phase 3 long-run ゲート（60 分・216,000 tick）。TASK-3-9 完了確認時・Phase 3 出荷前に必ず実行 |
| crates/sim-core/tests/phase5_p5b_fixtures.rs:836 | s03_straight_pass | preregistered S-03: run once explicitly, see docs/phase-5-overtaking-results.md |
| crates/sim-core/tests/phase5_p5b_fixtures.rs:842 | s04_braking_pass | preregistered S-04: run once explicitly, see docs/phase-5-overtaking-results.md |
| crates/sim-core/tests/phase5_p5b_fixtures.rs:848 | s09_equal_cars | preregistered S-09 (redesign, negative): run once explicitly |
| crates/sim-core/tests/phase5_p5b_fixtures.rs:854 | s10_slower_follower | preregistered S-10 (redesign, negative): run once explicitly |
| crates/sim-core/tests/phase5_p5b_fixtures.rs:1355 | s11a_defender_room | preregistered S-11a (A+B+R, defender room, r = 0): run once explicitly |
| crates/sim-core/tests/phase5_p5b_fixtures.rs:1361 | s11b_not_qualified | preregistered S-11b (A+B+R, negative, not qualified): run once explicitly |
| crates/sim-core/tests/phase5_p5b_fixtures.rs:1367 | s12_high_risk | preregistered S-12 (A+B+R, high risk r = 1): run once explicitly |
| crates/sim-core/tests/phase5_p5b_fixtures.rs:1781 | s13_braking_duel | preregistered S-13 (GT-style braking duel): run once explicitly |
| crates/sim-core/tests/phase5_p5b_fixtures.rs:1787 | s13b_lead_brakes_early | preregistered S-13b (GT-style negative, the lead brakes early): run once explicitly |
| crates/sim-core/tests/phase5_variants.rs:102 | probe_spec_stretch_times | probe: per-stretch planned times of the four specs (report only) |
| crates/sim-core/tests/phase6a_calibration.rs:88 | calibration_run | Phase 6A-5 calibration instrument; env-driven, run with --ignored --nocapture |
| crates/sim-core/tests/phase6a_fixtures.rs:482 | f1_tyre_only | Phase 6A F1 (tyre on, fuel off): preregistered, run once explicitly (docs/phase-6a-fixtures.md) |
| crates/sim-core/tests/phase6a_fixtures.rs:510 | f2_fuel_only | Phase 6A F2 (fuel on, tyre off): preregistered, run once explicitly (docs/phase-6a-fixtures.md) |
| crates/sim-core/tests/phase6a_fixtures.rs:547 | f3_f5_f6_both_on | Phase 6A F3/F5/F6/F-REP (both on, 60 min, run twice): preregistered, run once explicitly (docs/phase-6a-fix... |
| crates/sim-core/tests/phase6a_fixtures.rs:638 | f4_cold_start | Phase 6A F4 (30 C start): preregistered, run once explicitly (docs/phase-6a-fixtures.md) |
| crates/sim-core/tests/phase6a_fixtures.rs:686 | f7_other_specs | Phase 6A F7 (gt_proto_b/c/d, both on): preregistered, run once explicitly (docs/phase-6a-fixtures.md) |
| crates/sim-core/tests/phase6a_fixtures.rs:747 | a6_grip_perception_robustness | Phase 6A A6' (grip-perception robustness, 3 laps x 2 variants): preregistered, run once explicitly (docs/ph... |
| crates/sim-core/tests/phase6b_fixtures.rs:196 | p1_solo_stop | preregistered fixture |
| crates/sim-core/tests/phase6b_fixtures.rs:204 | p2_service_results | preregistered fixture |
| crates/sim-core/tests/phase6b_fixtures.rs:220 | p3_fresh_tyres_are_faster | preregistered fixture |
| crates/sim-core/tests/phase6b_fixtures.rs:237 | p4_other_specs | preregistered fixture |
| crates/sim-core/tests/phase6b_fixtures.rs:249 | p5_adjacent_boxes | preregistered fixture |
| crates/sim-core/tests/phase6b_fixtures.rs:458 | p6_small_race | preregistered fixture |
| crates/sim-core/tests/phase6b_fixtures.rs:466 | p8_far_box | fixture added after the fact, Amendment 3 |
| crates/sim-core/tests/phase6b_fixtures.rs:483 | probe_explore | exploration, not preregistered |
| crates/sim-core/tests/phase6b_fixtures.rs:532 | diag_small_race | diagnostic |
| crates/sim-core/tests/phase6b_fixtures.rs:644 | diag_where_wheels_leave | diagnostic |
| crates/sim-core/tests/phase6b_fixtures.rs:683 | probe_a2_small_races | exploration, not preregistered |
| crates/sim-core/tests/phase6b_procedure.rs:230 | s1_every_box_solo | preregistered fixture |
| crates/sim-core/tests/phase6b_procedure.rs:274 | s2_parked_neighbours | preregistered fixture |
| crates/sim-core/tests/phase6b_procedure.rs:317 | s2b_intruding_neighbours | preregistered fixture |
| crates/sim-core/tests/phase6b_procedure.rs:348 | p9_off_mark_poses | preregistered fixture |
| crates/sim-core/tests/phase6b_procedure.rs:425 | p10_dead_car | preregistered fixture |
| crates/sim-core/tests/phase6b_procedure.rs:544 | p11_weave_guard | preregistered fixture |
| crates/sim-core/tests/phase6b_procedure.rs:557 | p12_the_latched_car_drives_off | preregistered fixture |
| crates/sim-core/tests/phase6b_procedure.rs:636 | p14_car_stands_just_past_the_zone | preregistered fixture |
| crates/sim-core/tests/phase6b_procedure.rs:689 | p13_called_car_stands_before_the_zone | preregistered fixture |
| crates/sim-core/tests/phase6c_fixtures.rs:73 | f_p_pace_modes | preregistered fixture |
| crates/sim-core/tests/phase6c_fixtures.rs:149 | f_u_undercut_in_the_physics | preregistered fixture |
| crates/sim-core/tests/phase6c_fixtures.rs:216 | f_h_hold_with_a_car_on_the_tail | preregistered fixture |
| crates/sim-core/tests/pl_scan.rs:8 | pl_scan | scratch |
| crates/sim-core/tests/predictive_safety_fixture.rs:358 | anomaly_fixture | preregistered fixture: run once (cargo test --release --test predictive_safety_fixture -- --ignored --nocap... |
| crates/sim-core/tests/rejoin_fix_fixtures.rs:984 | f_strand_s1 | S1 from the D1 pose (docs/rejoin-fix.md 11.4) |
| crates/sim-core/tests/rejoin_fix_fixtures.rs:1004 | f_strand_s2 | S2 from the D1 pose (docs/rejoin-fix.md 11.4) |
| crates/sim-core/tests/rejoin_fix_fixtures.rs:1062 | f_beach | F-BEACH (docs/rejoin-fix.md 11.3) |
| crates/sim-core/tests/rejoin_fix_fixtures.rs:1117 | f_d1_g060_report | D1 pose g 0.60, report only (docs/rejoin-fix.md 11.3) |
| crates/sim-core/tests/rejoin_fix_fixtures.rs:1145 | f_run | F-RUN g 0.93 (docs/rejoin-fix.md 10.4) |
| crates/sim-core/tests/rejoin_fix_fixtures.rs:1162 | f_run_g076 | F-RUN g 0.76, report (docs/rejoin-fix.md 10.4) |
| crates/sim-core/tests/rejoin_fix_fixtures.rs:1184 | f_dense | F-DENSE from the D1 pose (docs/rejoin-fix.md 11.4) |
| crates/sim-core/tests/rejoin_fix_fixtures.rs:1207 | f_grass | F-GRASS control (docs/rejoin-fix.md 10.4) |
| crates/sim-core/tests/rejoin_fix_fixtures.rs:1237 | f_off | F-OFF (docs/rejoin-fix.md 10.4) |
| crates/sim-core/tests/rejoin_fix_fixtures.rs:1324 | f_touch | F-TOUCH (docs/rejoin-fix.md 10.4) |
| crates/sim-core/tests/rejoin_fix_fixtures.rs:1372 | probe_grip_factors | probe: prints the grip factor of the registered tyre states |
| crates/sim-core/tests/rejoin_fix_fixtures.rs:1385 | probe_f_off_trace | probe: per-tick trace of the F-OFF set-up (report only) |
| crates/sim-core/tests/rejoin_fix_fixtures.rs:1443 | probe_f_off_control | probe: F-OFF control from the racing line (report only) |
| crates/sim-core/tests/rejoin_fix_fixtures.rs:1487 | probe_regressions_long | probe: regression fixtures over a long window (report only) |
| crates/sim-core/tests/rejoin_fix_fixtures.rs:1511 | f_edge | F-EDGE (docs/rejoin-fix.md 12.5) |
| crates/sim-core/tests/rejoin_fix_fixtures.rs:1558 | p7_beached_is_dnf | preregistered Phase 6B fixture P7 |
| crates/sim-core/tests/s3_lines.rs:67 | no_constant_inside_offset_is_faster | S3 row 4 measurement |
| crates/sim-core/tests/setup_apex_end.rs:72 | dump_zones | **理由なし** |
| crates/sim-core/tests/task4_5_grid_widen.rs:115 | t_core_task4_5_debug_geometry_scan | diagnostic: TASK-4-5 grid geometry scan |
| crates/sim-core/tests/task4_6_aero_wake_s02.rs:527 | t_diag_task4_6_s02_circle_wake_off_baseline | S-02 circle baseline: run wake-off before wake-on and record result. |
| crates/sim-core/tests/task4_6_aero_wake_s02.rs:581 | t_core_task4_6_s02_circle_wake_on_is_safe_and_observed | S-02 circle acceptance: run after the recorded wake-off baseline. |
| crates/sim-core/tests/task4_6_aero_wake_s02.rs:607 | t_core_task4_6_s02_dirty_air_does_not_fully_close_gap | S-02: long-running (2 x 6-lap 2-car runs). Run explicitly and record results. |
| crates/sim-core/tests/task4_7_s08.rs:1293 | t_core_task4_7_s08_matrix | long-running: TASK-4-7b Q2 S-08 matrix (108 episodes x several variants). Run explicitly and record results. |
| crates/sim-core/tests/task4_7_s08.rs:1850 | t_diag_4_7c_step0_d_mb | diagnostic: TASK-4-7c Step 0 (d) — T-12/T-other classification for Q2's M-B late-incursion spins |
| crates/sim-core/tests/task4_7_s08.rs:1935 | t_core_task4_7_s08_a1_mb_slow_partial_straight_reproducer | known limitation: avoidance-OFF only (M-B/F-4-7-15); default avoidance-ON unaffected, see TODO |
| crates/sim-core/tests/venue_fast_runoff.rs:144 | seeded_race_keeps_the_corner_exit_spin_inside_the_extended_barrier | fixture obsolete as seeded: under the current driver no car exceeds the white line in the s1140-1260 window... |
| crates/sim-core/tests/world_ai.rs:952 | t_core_ai_12_endurance_20_laps | #[ignore = "壁時計 120 s を超える長時間テスト（G-4: 20 周×3 seed + G-5: 20 周×5 seed）。\ |
| crates/sim-driver/src/lateral_control.rs:969 | design_table | prints the design-check table for the results document |
| crates/sim-driver/src/lateral_control.rs:1330 | robustness_design_check_seven_state_plant_stiffness_sweep | informative per third ruling 2026-10-28: 7-state eigen bound zeta>=0.45 not met (0.31-0.35); superseded by ... |
| crates/sim-ffi/src/lib.rs:1975 | desktop_app_8_lap_pit_entries_use_the_native_setup | end-to-end 24-car race, minutes of simulation |
| crates/sim-ffi/src/lib.rs:2350 | pb2_current_passes_match_session_race12 | doc: Race 12 with `pb2_current` to the runner's 93600 ticks: the rows of the demo evidence (023a816c: 17 `p... |
| crates/sim-ffi/tests/header.rs:53 | write_header | writes crates/sim-ffi/include/sim_ffi.h — run explicitly to regenerate |
| crates/sim-line/tests/envelope_vs_vehicle.rs:533 | s0_steady_capacity | overtaking v3 S0 measurement |
| crates/sim-line/tests/envelope_vs_vehicle.rs:585 | s0_steer_map | overtaking v3 S0 measurement |
| crates/sim-session/src/lib.rs:2184 | zz_drive_trace | diagnostic print |
| crates/sim-session/src/pit_timing.rs:5 | gt3_pit_timing_matrix | full desktop race; see docs/gt3-pit-timing.md |
| crates/sim-session/src/pit_timing.rs:231 | road_desktop_two_complete_races | full 24-car road field; run under --release |
