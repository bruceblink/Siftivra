# E1 统计修订关系试验验收记录

## 范围与基线

开发基线为 `ce5a03ba057678a7013a86cee68238298bbc5d24`。本次在[统计发布分组试验](e1-statistical-release-acceptance.md)上增加可选的统计修订关系回放。原有 21 条冻结报道、人工分组标签和规则保持不变。三条故事线共有 9 个可见日截点。统计发布分组和修订关系分别处理。新估计仍保留独立发布记录。

[统计修订入口](../crates/siftivra-core/src/event_groups/statistical/revisions.rs)接收调用方提供的已审核测量值和证据位置，在已分组的可见快照上提出关系。当前支持加拿大统计局全国就业月度变化和 Eurostat 欧元区实际 GDP 季度环比。调用方须核对原始公告的指标、地区、统计期、单位、原值和修订值。短标题缺少修订表和必要字段，不能从冻结标题自动恢复这些事实。证据侧车由人工查阅官方公告后整理，人工答案单独保存，匹配入口不读取答案。

## 证据与许可

- [加拿大证据](../crates/siftivra-core/tests/fixtures/e1_revision_evidence/canada/README.md)记录 2020 年 8 月就业增加 246,000 人、9 月公告重述 8 月旧值及报告 9 月增加 378,000 人。2021 年 1 月 25 日历史修订将 8 月增量改为 214,000 人。来源为加拿大统计局公告和历史修订。许可、原文定位及引用见侧车说明。
- [Eurostat 证据](../crates/siftivra-core/tests/fixtures/e1_revision_evidence/eurostat/README.md)记录 2025 年第一季度欧元区季调实际 GDP 环比初估 0.4%，随后改为 0.3%，再改为 0.6%。两份修订表分别列出前值和现值。第二季度初估为 0.1%，同一公告重述第一季度 0.6%，且明确说明此前季度未修订。侧车仅保留许可适用的欧元区汇总单元格及定位说明。

侧车通过报道 ID 关联原始网址和本地版本。加拿大数据以人数表示，Eurostat 数据以 0.1 个百分点为单位。统计期用月或季度首日表示。证据字段保存短原文或经整理的表格单元格，具体处理见各侧车说明。侧车单独记录证据可见日，使用公告发布日期模拟首次可见日。原报道也使用发布日期模拟首次可见日。两者均无法证明实际采集时间或网页从未变动。真实系统须记录各自实际首次获知时间，不能用统计期替代获知时间。

下表为回放前冻结的侧车 SHA-256。原冻结报道与标签的校验值见[完整结构化报告验收记录](e1-complete-report-holdout-acceptance.md)。

| 文件 | SHA-256 |
| --- | --- |
| `canada/measurements.tsv` | `a9e4f0e14ac895d349871d8673ec33c66201b6ab997962c32884b03eca738247` |
| `canada/gold_edges.tsv` | `c5fe4f255082b8f79d2c58dc3f353e7d7296963aa821635805c23742abedcf3c` |
| `eurostat/measurements.tsv` | `b49de9f47aa997be3252a9231f4986a0a8ea8fcbb3f8ed523f84d1644d8231ef` |
| `eurostat/gold_edges.tsv` | `dd31fa365d95ff7eb48bf4df8de50bafd1660ec1423f4379279a9d06fe52678a` |

## 关系规则与反例

修订关系从新修订指向同一指标、同一统计期的前一份发布。新记录须明确给出前值，且前值与前一份发布的数值一致。仅连接相邻的合格发布，不越过中间版本。英法页面属于同一发布，不能增加独立证据数。重复引用旧值不产生修订关系。相邻统计期的首次估计保持独立，即使数值相同也不建立修订关系。

加拿大人工答案为历史修订 → 8 月初值。Eurostat 人工答案为 5 月 15 日 → 4 月 30 日、6 月 6 日 → 5 月 15 日。6 月 6 日到 4 月 30 日只有间接关系。两组的下一统计期公告都重述此前季度或月份的数值，不能误认作修订。每条关系保留两个端点的报道版本、原文位置和各自的证据。关系可见时间取两个端点及其证据的首次可见时间的最大值。历史截点不能使用未来证据。

输入冲突、同日存在竞争发布、无法确认对应发布或分组不一致时，规则保留无关系状态。入口限制输入数量和证据长度。该试验不修改原文、分组、阅读状态或持久记录，也未接入默认采集、界面或提醒流程。

## 回放与验收

使用锁定依赖执行以下检查。

```sh
cargo test --locked -p siftivra-core --lib event_groups::statistical --offline
cargo test --locked -p siftivra-core --test statistical_revisions --offline
cargo test --locked -p siftivra-core --test e1_holdout --offline -- --nocapture
```

回放沿用 21 条记录、9 个故事线截点。以下为[统计发布分组验收](e1-statistical-release-acceptance.md)的原分组指标，供本次候选比较。

| 策略 | 同事件合并 | 漏并 | 不同事件误并 | 未判定合并 | 重要进展首日隐藏 | 已显示修订及延迟 |
| --- | --- | --- | --- | --- | --- | --- |
| `singleton` | 0/29 | 29/29 | 0/29 | 0/6 | 0/9 | 3/3，均为 0 日 |
| `exact_fold` | 0/29 | 29/29 | 0/29 | 0/6 | 0/9 | 3/3，均为 0 日 |
| `rules_replay` | 13/29 | 16/29 | 0/29 | 0/6 | 0/9 | 3/3，均为 0 日 |

本地候选回放沿用上述分组指标。加拿大的 7 条报道中有 3 个英文锚点，Eurostat 的 8 条报道中有 4 个英文锚点。两组共提供 9 条测量记录。其他语言版本通过已确认的同发布分组参与关系范围核对。地震故事线不提供统计修订证据。

| 策略 | 直接关系精确率 | 直接关系召回率 | 按有向链可达的报道对精确率 | 按有向链可达的报道对召回率 |
| --- | --- | --- | --- | --- |
| `singleton` | 不适用 | 0/3 | 不适用 | 0/16 |
| `exact_fold` | 不适用 | 0/3 | 不适用 | 0/16 |
| `rules_replay` | 3/3 | 3/3 | 16/16 | 16/16 |

两个对照不生成修订关系，因此精确率不适用。规则的直接关系误报和漏报均为 0。加拿大有 1 条直接关系，对应 4 对可达报道；Eurostat 有 2 条直接关系，对应 12 对可达报道。可达对包含同发布语言版本和有向链的间接关系，不能当成 16 条直接修订。未发现错误的链关系。

三条直接关系分别于 2021-01-25、2025-05-15 和 2025-06-06 首次可见，延迟均为 0 日。这里的延迟按模拟可见日计算。回放逐截点核对关系及其证据可见时间，不能据此推断真实采集延迟。

统计来源解析单元测试 4 项、独立合成修订测试 10 项、留出测试目标 9 项通过。全工作区格式、全目标检查、严格 Clippy、构建和锁定依赖测试均通过，1 项依赖固定上游材料的既有测试按原配置忽略。桌面格式、检查、严格 Clippy、构建和测试通过，549 项测试通过，1 项按原配置忽略。SQLite 探测两组分别通过 4 项和 16 项。原生界面、真实持续采集及生产运行未验收。

根工作区执行

```sh
cargo fmt --all -- --check
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --workspace --locked
cargo test --workspace --locked
```

在 `apps/desktop` 执行

```sh
cargo fmt --all -- --check
cargo check --all-targets --locked
cargo clippy --all-targets --locked -- -D warnings
cargo build --locked
cargo test --locked --quiet -- --test-threads=1
```

在 macOS 27.2.1 ARM64、Rust 1.101.0 上直接运行预热后的修订回放测试产物，墙钟时间为 0.01 秒，最大常驻内存为 5,619,712 字节。测量包括测试运行器及本地文件读取，仅反映本次小样本。

在 macOS 上获取并测量该测试产物

```sh
binary=$(cargo test --locked -p siftivra-core --test e1_holdout --offline --no-run --message-format=json | python3 -c 'import json,sys; print(next(x["executable"] for x in map(json.loads,sys.stdin) if x.get("reason")=="compiler-artifact" and x["target"]["name"]=="e1_holdout" and x.get("executable")))')
"$binary" --exact statistical_revision_links_on_frozen_holdout
/usr/bin/time -l "$binary" --exact statistical_revision_links_on_frozen_holdout
```

## E2 决策

保持 E1，暂不进入 E2，不启用默认自动归组。按[产品设计第 8 节](09-topic-and-event-tracking.md#8-验收与反例)，固定反例不得出现关键误并、重要进展误隐藏或强制操作。当前证据来自少量官方公告，人工提供了结构化修订依据。发布日期模拟不能证明真实采集延迟，低量逆向核对不能证明大规模检索覆盖、跨机构独立性或完整新闻正文表现。继续验证获准材料、近邻反例和实际采集可见性，再决定是否推进。
