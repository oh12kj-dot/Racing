# assets/vehicles/ — 車両仕様

各 `*.spec.json` は 1 台の車両を実寸法で記述した数値仕様であり、
**見た目（`tools/blender/build_vehicle.py`）と物理（Phase 1B の `sim-vehicle`）
共通の正**である。スキーマは `tools/blender/vehicle_spec_schema.md`
（原本は `docs/phase-0.5-tasks.md` TASK-05-2）を参照。

| ファイル | 内容 |
|---------|------|
| `gt_proto_a.spec.json` | オリジナルの GT3 クラス車両「GT Proto A」。実在の GT3 カテゴリの公開されている寸法帯を参照して数値を決定したオリジナル車両（実在チーム/ドライバー/スポンサー/リバリーは含まない） |
| `gt_proto_b.spec.json` | 車種差（ADR-0010）: 低ドラッグ・高出力。トルク×1.03、cd×0.95、cl×0.94、質量1250 kg。ほかは A と同一 |
| `gt_proto_c.spec.json` | 車種差（ADR-0010）: 高ダウンフォース。トルク×0.99、cd×1.05、cl×1.07、質量1240 kg。ほかは A と同一 |
| `gt_proto_d.spec.json` | 車種差（ADR-0010）: 軽量・バランス。トルク×0.98、cd×1.00、cl×1.02、質量1225 kg。ほかは A と同一 |

生成物（`.glb`）はここには置かない。`build/vehicles/` に出力され、
`.gitignore` によりコミットされない。`spec.json` から常に再生成できる。

```
py -I tools/blender/generate.py --spec assets/vehicles/gt_proto_a.spec.json
```

Windows（KJPC）では `py` を使う。素の `python` は WindowsApps のスタブ（exit 9009）になる場合がある（CLAUDE.md）。他の OS では `python3 -I`。

b/c/d は BoP 規模（最高速で数 km/h）の性能差を表す設計値（契約:
`docs/phase-5-car-variation.md`、ADR-0010）。追い抜き結果から選んだ値ではない。
寸法・タイヤ・ブレーキ・サスペンション・ギア比は A と同一なので、ビジュアルは A の形状を流用できる。
