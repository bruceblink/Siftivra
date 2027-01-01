# E1 统计发布分组试验验收记录

## 范围和基线

本次以 `f5681150f83419aa40e44385ac2922a07b479b6d` 为基线，在现有事件分组回放上增加可选的统计发布分组建议。原有分组逻辑和冻结样本保持不变。试验识别同一官方发布的英法页面，不推断两段文字含义相同，也不确认两个统计估计相同。没有接入默认运行流程、界面、采集或持久化。

发布身份与统计期有不同用途。同一统计期可能先后发布初步估计、快速估计和常规估计。各阶段须保留独立记录。两种语言共享官方发布编号时，也只能说明它们属于同一发布，不能增加独立证据数。

## 冻结样本审查

按原有事件标签，逐对核对加拿大统计局和 Eurostat 的 23 个同事件对。原有标签和正文均未修改。来源、发布日期及修订依据见[加拿大冻结样本](../crates/siftivra-core/tests/fixtures/e1_holdout/canada/README.md)和 [Eurostat 冻结样本](../crates/siftivra-core/tests/fixtures/e1_holdout/eurostat/README.md)。

| 故事线 | 同一发布的英法版本 | 跨发布阶段 | 同事件对 |
| --- | --- | --- | --- |
| 加拿大统计局 | 3 对，包括修订公告的英法版本 | 4 对，分别连接原版和修订公告 | 7 |
| Eurostat | 4 对 | 12 对，分别连接第一季度的三个估计阶段 | 16 |
| 合计 | 7 对 | 16 对 | 23 |

加拿大的原版和修订公告有不同的发布日期与页面编号。Eurostat 2025 年第一季度的 4 月 30 日、5 月 15 日和 6 月 6 日公告分别使用不同产品编号。后两次公告的修订表将欧元区季度 GDP 环比从 0.4% 改为 0.3%，再改为 0.6%。同一统计期的跨阶段记录应保留修订进展，不能当作同一发布折叠。另有加拿大 6 个未判定记录对，继续单独统计。

## 规则和限制

[统计发布回放](../crates/siftivra-core/src/event_groups/statistical.rs)先执行原有分组，再尝试补充同一发布的英法版本。调用方提供授权资料、来源编号和首次可见时间。规则只识别[加拿大统计局](../crates/siftivra-core/src/event_groups/statistical/canada.rs)和 [Eurostat](../crates/siftivra-core/src/event_groups/statistical/eurostat.rs)的指定官方 HTTPS 路径。加拿大核对目录日期、页面日期和项目字母。Eurostat 核对完整产品编号、日期和语言路径。不同编号不因统计期相同而合并。

补充分组要求同一机构来源编号、相同本地版本号、各有一个不同语言的候选，且每条报道只有一个非空原文段落。网址存在多个版本、来源冲突、候选重复、有效拆分或原有组无法完整保留时，保留原有结果。只使用截点前可见的记录和拆分。各报道保留自己的网址、版本、首次可见时间及 UTF-8 字节区间。规则允许单段摘录，完整正文仍须满足原有输入大小限制。相同本地版本号不能证明两种语言同步修订，也不能证明内容等价。

此试验依赖官方发布编号，无法识别跨网站转载、任意新闻正文或不同机构的独立证据。分组不生成事实结论，不修改阅读状态，也不自动建立统计修订关系。

## 独立调试材料

调试样本使用加拿大统计局 2025 年 12 月和 2026 年 1 月劳动力调查，以及 Eurostat 2024 年第三、第四季度 GDP 初步快估的英法主体文字。两组与冻结留出样本的统计期及发布编号均不同。它们提供同发布语言版本和相邻统计期的对照，不包含同一统计期的后续修订。合成测试另覆盖不同发布阶段及冲突。后一份 Eurostat 公告重述上季度数据，仍按本次发布单独分组。

来源、许可、完整文字范围、规范化方式和 SHA-256 见[加拿大调试材料](../crates/siftivra-core/tests/fixtures/e1_statistical_debug/canada/README.md)和 [Eurostat 调试材料](../crates/siftivra-core/tests/fixtures/e1_statistical_debug/eurostat/README.md)。加拿大依机构开放许可使用，Eurostat 依据欧盟网站编辑内容的 CC BY 4.0 许可使用。两组只保存获准的主体文字，排除图表、导航、联系方式等附属内容及未获准材料。完整性仅指各说明列明的编辑正文范围。正文按单行存储，空白合并，原文版本和位置按本地文本计算。调试材料不计入冻结留出指标。

## 回放与验证

在仓库根目录使用项目固定 Rust 工具链运行

```sh
cargo test --locked -p siftivra-core --lib event_groups::statistical --offline
cargo test --locked -p siftivra-core --test statistical_release_grouping --offline
cargo test --locked -p siftivra-core --test e1_holdout statistical_release_full_reports --offline
cargo test --locked -p siftivra-core --test e1_holdout --offline -- --nocapture
```

三种策略共用同一冻结留出集。按首次可见日回放，标签只用于评分。`singleton` 独立展示每条记录，`exact_fold` 使用逐字折叠，`rules_replay` 在原有分组上为统计故事线启用发布补充，为地震故事线启用跨机构补充。分别统计同事件对、不同事件对、未判定对、重要进展误隐藏及修订显示延迟。调试集单独测试，不进入冻结指标。

### 冻结留出结果

21 条记录共 9 个故事线截点，其中 6 条为完整结构化地震单元。加拿大和 Eurostat 的冻结记录仍为摘录。最终快照的记录对按原有事件标签计数，重要进展和修订按各自首次可见日检查。

| 策略 | 同事件已合并 | 漏并 | 不同事件误并 | 未判定合并 | 首日隐藏重要进展 | 修订显示及延迟 |
| --- | --- | --- | --- | --- | --- | --- |
| `singleton` | 0/29 | 29/29 | 0/29 | 0/6 | 0/9 | 3/3，均为 0 日 |
| `exact_fold` | 0/29 | 29/29 | 0/29 | 0/6 | 0/9 | 3/3，均为 0 日 |
| `rules_replay` | 13/29 | 16/29 | 0/29 | 0/6 | 0/9 | 3/3，均为 0 日 |

| 故事线 | 同事件 / 不同事件 / 未判定对 | 独立展示漏并 | 逐字折叠漏并 | 规则合并 | 规则漏并 | 规则误并 |
| --- | --- | --- | --- | --- | --- | --- |
| 加拿大统计局 | 7 / 8 / 6 | 7/7 | 7/7 | 3/7 | 4/7 | 0/8 |
| Eurostat | 16 / 12 / 0 | 16/16 | 16/16 | 4/16 | 12/16 | 0/12 |
| 地震 | 6 / 9 / 0 | 6/6 | 6/6 | 6/6 | 0/6 | 0/9 |

[上一版验收](e1-cross-agency-seismic-acceptance.md)的规则仅合并地震 6/6 对，总漏并为 23/29。本次增加 7 对同发布英法版本，仍保留 16 对跨发布记录。重要进展隐藏数按每组稳定代表计算，不能代替实际界面曝光。无尚未显示的修订。

候选前八名的同事件方向命中 58/58，跨语言命中 38/38，跨机构命中 8/8，截断 0/21。每条故事线至多 8 条记录，方向可能重叠。候选命中不能证明精确率或大样本覆盖。

### 软件检查

统计来源解析单元测试 4 项、合成分组测试 6 项、真实调试测试 3 项通过。`e1_holdout` 测试目标共 8 项通过。根工作区格式、全目标检查、严格 Clippy、构建和锁定依赖测试均通过，1 项依赖固定上游材料的测试按既有配置忽略。桌面格式、检查、严格 Clippy、构建和测试通过，549 项测试通过，1 项按既有配置忽略。SQLite 探测两组分别通过 4 项和 16 项。原生界面、真实持续采集及生产运行未验收。

根工作区检查命令如下

```sh
cargo fmt --all -- --check
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --workspace --locked
cargo test --workspace --locked
```

桌面检查在 `apps/desktop` 目录执行。根工作区和桌面检查均针对本次本地候选。

```sh
cd apps/desktop
cargo fmt --all -- --check
cargo check --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked
cargo test --locked --quiet -- --test-threads=1
```

在 macOS 27.2.1 ARM64、Rust 1.101.0 上，直接运行已预热的调试测试产物，`/usr/bin/time -l` 测得墙钟时间 0.01 秒，最大常驻内存 5,373,952 字节。测量包含测试运行器和本地文件读取，仅代表本次小样本回放。可按以下方式取得测试产物并测量

```sh
binary=$(cargo test --locked -p siftivra-core --test e1_holdout --offline --no-run --message-format=json | python3 -c 'import json,sys; print(next(x["executable"] for x in map(json.loads,sys.stdin) if x.get("reason") == "compiler-artifact" and x["target"]["name"] == "e1_holdout" and x.get("executable")))')
"$binary" --exact replay_frozen_holdout --nocapture
/usr/bin/time -l "$binary" --exact replay_frozen_holdout
```

## E2 决策

保持 E1，暂不进入 E2，不启用默认自动归组。按[产品设计第 8 节](09-topic-and-event-tracking.md#8-验收与反例)，固定反例须无关键误并、重要进展误隐藏和强制操作。还须验证独立来源、真实覆盖、修订可见性及用户流程。官方双语页面不能证明跨机构独立报道能力。少量样本上的分组收益和零误并不足以证明生产效果。后续继续补充获准材料和近邻反例，再决定是否推进。
