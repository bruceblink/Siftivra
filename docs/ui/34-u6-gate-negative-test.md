# U6 阶段汇总 gate evaluator 负样本记录

状态：**UI-040 软件 PASS**。当前应用候选 SHA 为 `d07daa825bebaa2ea83c5e02de649535aaf6e383`。本记录只覆盖 `ui_gate.py` 的软件规则和直接 Python 回归，不把 U6 整体标记为完成。

## 规则范围

`apps/desktop/tests/visual/ui_gate.py` 对传入的必需用例集合执行 fail-closed 评估：

- `PASS` 必须在 `evidence` 中绑定当前候选 SHA。
- `FAIL`、`NOT_RUN` 和 `BLOCKED` 直接拒绝 gate。
- `PASS` 证据中的候选 SHA 与输入 SHA 不一致时拒绝 gate。
- `NOT_APPLICABLE` 只有在记录了明确理由时才接受。
- 缺少必需用例、重复 ID、未知状态或候选 SHA 格式错误也会拒绝 gate。

评估器只读取矩阵并返回 JSON 结果，不修改矩阵，不执行原生窗口、性能或发布操作。

## 正负样本

下表使用 `UI-040` 和当前候选 SHA。`accepted` 是 evaluator 的返回值。

| 样本 | 输入状态或证据 | 结果 |
| --- | --- | --- |
| 正样本 | `PASS`，证据包含当前候选 SHA | `accepted=True` |
| 负样本 | `FAIL` | `accepted=False`，`status FAIL rejects the gate` |
| 负样本 | `NOT_RUN` | `accepted=False`，`status NOT_RUN rejects the gate` |
| 负样本 | `BLOCKED` | `accepted=False`，`status BLOCKED rejects the gate` |
| 负样本 | `PASS`，证据只有过期 SHA `0000000` | `accepted=False`，`PASS evidence does not bind candidate SHA` |
| 正样本 | `NOT_APPLICABLE`，证据含 `NOT_APPLICABLE: no approved menu path` | `accepted=True` |
| 负样本 | `NOT_APPLICABLE`，只有 `out of scope`，没有适用性理由 | `accepted=False`，`NOT_APPLICABLE has no reason` |

## 直接回归

环境：macOS `Darwin 27.2.0 arm64`，Python `3.13.18`。在仓库根目录执行：

```bash
python3 apps/desktop/tests/visual/test_ui_gate.py
```

输出：

```text
UI gate regression: PASS (positive and negative samples)
```

退出码为 `0`。该测试直接调用 `evaluate_matrix`，覆盖正样本、`FAIL/NOT_RUN/BLOCKED` 负样本、候选 SHA 不匹配、缺少 `NOT_APPLICABLE` 理由，以及仓库矩阵的 JSON 结构和重复 ID 检查。

当前矩阵的 UI-040 评估也返回：

```json
{"accepted": true, "reasons": []}
```

## 验收边界

UI-040 的 `PASS` 只证明软件 gate evaluator 及其正负样本回归通过。U6 的原生窗口矩阵、端到端性能、稳定性、安装/升级/卸载、导出/恢复、回滚、签名和许可检查仍为 `NOT_RUN` 或未完成；U6 整体不能标记为完成，也不能据此发布。
