## 何を変えたか


## 確かめたこと（当てはまらない行は消す）

- [ ] 変えた部品（`docs/ue-architecture.md` の名前）:
- [ ] 起動オプション: 登録表（`SimAppOptionTable.inl`）に足し、`docs/simapp-options.md` を直した
- [ ] 戻すスイッチ: 入れた日と、消してよい条件を登録表に書いた
- [ ] 構造: `py -I tools/check_ue_structure.py` が通る（外したときは、`structure-override` のラベルと、`structure-override: 理由` の行）
- [ ] レース結果: ダイジェストが同じ。変わったなら、なぜ変わってよいか
- [ ] 見た目: `tools/diagnostics/visual_check/visual_check.py` の結果（場所と判定）
- [ ] 重さ: `tools/perf/check_budget.py` の結果（描画・読み込み・パッケージを変えたとき）
- [ ] 素材: 変えたなら `content-manifest.json` を書き直した
- [ ] 文書: 変えた動きに合わせて直した
- [ ] ほかの走っている作業と、同じファイルを変えていない（変えたなら、どれか）

## 確かめていないこと

