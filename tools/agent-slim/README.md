# agent-slim: Claude Code と Codex のトークン消費を抑える（KJPC 全体、2026-12-30 改訂）

入れ方と外し方は、プロジェクトのファイル agent-slim-20261230/SLIM-prompt.txt（KJPC に貼るプロンプト）にある。このブランチは KJPC がファイルを取ってくるためだけのもので、master には入れない。

- agent_slim.py: Claude Code のフックが呼ぶ判定プログラム（%USERPROFILE%\.agent-slim\ に置く）。成功したコマンドの出力が公式の上限（既定 3 万字）を超えたときだけ、全文のログと要約に分ける。失敗したコマンドは触らない。要約の前に、残すものの指示を出す。
- install_slim.py: install / uninstall / check。Claude Code にはフック 2 つと CLAUDE.md の決まり、Codex には AGENTS.md の決まりだけ（フックなし）。要約の時期は公式の既定のまま。
- test_agent_slim.py: 数秒の試験（偽の設定フォルダで入れて外す）

元に戻す: python "$env:USERPROFILE\.agent-slim\install_slim.py" uninstall
