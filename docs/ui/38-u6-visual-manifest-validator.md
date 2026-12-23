# U6 UI-038 视觉 manifest 软件复核工具

状态：**工具软件 PASS；UI-038 仍为 `NOT_RUN`**。

本切片增加 `apps/desktop/tests/visual/visual_regression.py`。该工具只复核已经生成的 PNG/tree manifest，不启动 Rune，不访问网络，也不把 headless 结果写成真实窗口或 release 验收。

## 检查内容

工具要求输入当前候选的完整 app SHA，并检查：

- manifest `schema_version`、状态、候选 app SHA、Rune revision 和 toolchain 字段；
- capture ID 的场景、主题和 viewport 是否一致；
- PNG/tree 文件是否存在、SHA-256 是否匹配、PNG 字节数是否匹配；
- PNG 的实际尺寸、非空内容和受支持的编码；
- tree 的 viewport、scale、`warnings=[]` 和元素结构；
- 已声明的 element key 不重复，manifest `key_count` 与 tree 一致；
- capture ID 不重复。

默认模式只接受 `status=APPROVED`。`--allow-pending` 只允许检查未批准目录的结构完整性，输出中的 `accepted=false` 仍表示不能作为批准证据。

## 两个 manifest 的确定性差分

工具还提供 `compare_manifests` 和对应的 CLI 参数。它先分别验证两个
manifest，再要求 capture ID 集合、viewport 和 scale 一致，最后使用现有
`decode_png` 与 `pixel_diff` 输出每个 capture 的 `changed_pixels`、
`total_pixels`、两份 PNG SHA-256 以及两份 manifest SHA-256。

```text
PYTHONDONTWRITEBYTECODE=1 python3 \
  apps/desktop/tests/visual/visual_regression.py \
  --baseline <approved-manifest.json> \
  --baseline-sha <baseline-app-sha> \
  --manifest <candidate-manifest.json> \
  --candidate-sha <candidate-app-sha>
```

缺少或多出 capture、候选 SHA 不匹配、viewport/scale 不一致、PNG 尺寸不一致
和 PNG 解码失败都会返回失败。工具不设置像素变化阈值，也不根据差分结果自动
批准基线；`comparison_complete=true` 只表示两个 artifact 集合已经完成比较。

## 回归命令

在仓库根目录执行：

```text
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/test_visual_regression.py
```

结果：`11` 个测试通过。回归覆盖候选 SHA 不一致、pending manifest、PNG SHA/字节数、tree warning、重复 key、缺少文件、重复 capture ID、相同 manifest、单像素差分、capture 集合不一致、scale 不一致和损坏 PNG 等失配样本。

对现有临时 UI-015 目录执行结构复核：

```text
PYTHONDONTWRITEBYTECODE=1 python3 \
  apps/desktop/tests/visual/visual_regression.py \
  --manifest /tmp/siftivra-u2-golden-candidate.q9Ova9/manifest-product.json \
  --candidate-sha b37b05649610769d43bd4295f95e891fe528c857 \
  --allow-pending
```

结果：14 个 capture 的文件、哈希、尺寸、tree warning 和 key 计数均通过；manifest 的实际状态仍为 `PENDING_HUMAN_APPROVAL`，工具输出 `validated=true`、`accepted=false`。该目录在 `/tmp`，不是仓库内的可追踪批准 golden。

## 当前候选软件差分

在当前候选 app SHA `a898223a5562f4439ace975e1b4289c7aeac170` 上，重新生成了同一组
14 个 product captures。最终临时目录为：
`/var/folders/w4/9yt8jwwd0_55l5fcs1j14hc80000gn/T/siftivra-u2-current-fixed-day86_nz`。

- 当前 manifest SHA-256：`90b3ffcbe0af581c2ed378d65aa94ec16f3e077b1cd5b1710c6d724b0082b84f`。
- 14 个 capture 均为 `validated=true`，`warnings=[]`，viewport 和 `key_count` 与基线匹配。
- manifest 状态仍为 `PENDING_HUMAN_APPROVAL`，所以 `accepted=false` 只表示未取得新的人工批准。
- 与原候选 manifest `f481d4ffbe2dac8234de8dccf3626e48c98b5842449a6f6fcd52efd94118e36e` 的比较结果为
  `validated=true`、`comparison_complete=true`、`changed_total=0`、`nonzero=[]`；14 个 PNG SHA 全部相同。
- 首次临时生成曾把 selected capture 使用成 refreshed ID，导致两份文件覆盖；该目录已废弃，以上 fixed 目录是重新生成后的有效结果。

## UI-038 当前边界

UI-038 仍保持 `NOT_RUN`，原因如下：

- 仓库没有纳入版本控制的批准 PNG/tree 基线索引；
- 当前候选与原临时基线的 14 个场景像素差分为零，但基线仍未纳入版本控制，也没有完成差异人工审阅和 release SHA 绑定；
- 真实窗口、字体回退、IME、VoiceOver、Retina、GPU、release 包和目标平台仍由 U5/U6 独立验收。

本切片只提供 fail-closed 的 manifest 复核和差分入口，不能单独放行 UI-038 或 U6。
