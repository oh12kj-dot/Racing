# agent-slim: Claude Code と Codex のトークン消費を自動で抑える（KJPC 全体、2026-12-30）

入れ方と外し方は、プロジェクトのファイル agent-slim-20261230/SLIM-prompt.txt（KJPC に貼るプロンプト）にある。このブランチは KJPC がファイルを取ってくるためだけのもので、master には入れない。

- agent_slim.py: フックが呼ぶ判定プログラム（%USERPROFILE%\.agent-slim\ に置く）
- install_slim.py: install / uninstall / check（loop-guard と並べて入れる。ほかの設定は変えない）
- test_agent_slim.py: 数秒の試験
- loop-guard-update/loop_guard.py: loop-guard が、agent-slim が包んだ Codex のコマンドを元のコマンドとして数えるための 1 か所の変更（%USERPROFILE%\.agent-guard\ にあるときだけ入れ替える）

元に戻す: python "$env:USERPROFILE\.agent-slim\install_slim.py" uninstall
