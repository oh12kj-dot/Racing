# セッションごとの作業フォルダ

AI のセッションは、本体のフォルダ（`C:\AI\App_Dev\Racing`）でブランチを切り替えない。1 セッションに 1 つ、自分の作業フォルダを作る。

## 始める（3 行）

```powershell
powershell -ExecutionPolicy Bypass -File tools\worktree\new_worktree.ps1 -Name sound
cd C:\AI\App_Dev\Racing\build\wt-sound
. .\.session-env.ps1
```

`build\wt-sound` ができ、`origin/master` から新しいブランチ `sound-<日付>` が切られる。ブランチ名は `-Branch`、起点は `-Base` で変えられる。

git に入っていない物は、写さずにジャンクションで指す。

| 作業フォルダでの場所 | 実物 |
|---|---|
| `ue\Content` | `build\shared\ue-Content` |
| `build\distribution` | `build\shared\distribution` |
| `build\venue-pa` | `build\shared\venue-pa` |
| `build\race-speech-generated` | 本体の `build\race-speech-generated` |

本体と `build\release-trunk` も、同じ所を指す（2026-12-27 から）。`reflect_to_desktop.ps1` は素材を作り直さず、目録と違えば組み立ての前に止まる。

音声バンクを別の場所から使うときは、これまでどおり `RACE_SPEECH_ASSETS` で指定する。

## 素材を変えるとき

実物は 1 つなので、変えるとすべての作業フォルダに効く。変えてよいのは同時に 1 セッションだけ。

```powershell
py -I tools\worktree\content_lock.py take "雨の材質を直す"
# スクリプト、または UE エディタで変える
py -I tools\ue_build\check_content.py --write     # 目録を書き直し、素材を変えたコミットに入れる
py -I tools\worktree\content_lock.py release
```

- 印は `build\locks\content.lock`。素材を書くスクリプト（`tools/ue_python`、`build_dist.ps1` が呼ぶ `distribution.py generate` と `run_ue_steps.py`、`render_race_speech.py`、`render_venue_pa.py`）は、書く先が共有の場所で、自分の印が無いときに止まる。Blender の道具を直接呼んで共有の場所を出力先にしたときは、止まらない。
- **UE エディタは印を見ない。** 手で変えるときは、開く前に自分で印を取る。
- 12 時間より古い印は `status` が `OLD` と知らせ、そのフォルダで動いているプロセスの数も出す。勝手に消さず、そのセッションか KJ に確かめる。
- **試したいだけのとき**は、共有の実物に触らない。ジャンクションを外して、写しに置き換える。印は要らない。

  ```powershell
  cmd /c rmdir ue\Content                                          # ジャンクションだけが消える。Remove-Item -Recurse は使わない
  robocopy C:\AI\App_Dev\Racing\build\shared\ue-Content ue\Content /E
  ```

## パッケージ

Shipping のパッケージは本体の `target\app1` に置く。作業フォルダを消しても残る。

```powershell
tools\ue_build\package_app.ps1 -Config Shipping -NoMirror -ArchiveDir $env:RACE_PACKAGES
```

別のセッションのビルドが動いているときは、終わるまで待つ（UE のビルドは 1 台で同時に 1 つ）。

`package_app.ps1` は、素材が目録（`tools/ue_build/content-manifest.json`）と違うと知らせる（止めない）。

## 終わる

本体か、別の作業フォルダから実行する。

```powershell
powershell -ExecutionPolicy Bypass -File tools\worktree\remove_worktree.ps1 -Name sound -WhatIf   # 何を消すかを見るだけ
powershell -ExecutionPolicy Bypass -File tools\worktree\remove_worktree.ps1 -Name sound
```

次のときは何も消さずに止まる:
- コミットしていない変更や、git が知らないファイルがある
- git が無視するファイルのうち、ビルドの生成物でないもの（`ue\Content` を写しに置き換えたときなど）がある。要らなければ `-Discard ue/Content` のように名前を書く
- どのブランチにも無いコミットがある
- `git worktree lock` が掛かっている
- 素材の印を持ったまま
- そのフォルダのプログラムが動いている、フォルダの中にいるターミナルがある、ファイルを開いているプログラムがある

消す順番は、ジャンクション → 作業フォルダ → 目印（`build\.keep-workspaces.json`）。最後に、共有の素材のファイル数と大きさが変わっていないことを確かめる。ブランチは残る。途中で止まったとき（`NOT CLEAN`）は、同じコマンドをもう一度実行すると続きから片付ける。

**手で消さない。** `git worktree remove` だけだと、ジャンクションとフォルダが残る（git 2.54 で確かめた。先の素材は無事だった）。消し方によってはジャンクションの先まで消すものもあるので、必ずこのスクリプトを使う。

## 大きさの目安

| もの | 大きさ |
|---|---|
| 作った直後 | 約 0.2 GB |
| `ue\Intermediate` + `Binaries` + `Saved`（ビルドの後） | 約 6〜9 GB |
| `target`（Rust、Development 版のパッケージ、画像） | 約 2〜10 GB。画像や計測を溜めると 30 GB 近くになった例がある |

`build\` 全体の上限は 40 GB（[retention.md](retention.md)）。同時に使う作業フォルダは 2〜3 個まで。測った表は [03c-worktrees.md](optimize/2026-12-26/03c-worktrees.md)。

## 共有の場所を作り直すとき

`build\shared` が無いと `new_worktree.ps1` は止まる。目録と同じ素材を持つフォルダを探して写す。

```powershell
py -I tools\ue_build\check_content.py --content <フォルダ>\ue\Content     # 0 missing, 0 extra, 0 changed のもの
robocopy <フォルダ>\ue\Content C:\AI\App_Dev\Racing\build\shared\ue-Content /E
```

見つからないときは、控えの `build\retention-manifests\shared-assets-20261227.zip`（`ue/Content`、`build/distribution`、`build/venue-pa`。2026-12-27 の中身）を使う。
