# U3 混合语言与长文本 headless 软件证据

状态：**软件 scene 与 headless 检查通过；原生文字能力仍未执行**。

## 检查范围

新增的 `mixed-language` scene 使用本地合成 `FeedItem`，经过 core reducer 后进入
桌面 `State`。它包含中文、日文、英文、emoji、长标题、长来源和长 HTTPS 路径，默认选中
该 ArticleRow 并显示详情。`capture_u3_mixed.py` 在 `1920×1080`、`960×640` 的 Dark/Light
场景检查 PNG、Rune tree、ArticleRow/detail label、几何边界和安全外链入口。

该记录只证明软件字符串保留、结构树和 headless 几何。它不证明字体 fallback、字形存在、
中文 IME、VoiceOver、Retina、真实窗口像素或原生 renderer。

## 固定边界

- scene 名称：`mixed-language`；不启动 HTTP、crawler worker 或真实来源请求；
- fixture source：`offline-mixed-language-fixture`，不进入 reviewed source catalog；
- title/accessibility label 必须保留 `系统设计：Rust の未来 🚀` 和 `研究`；
- 详情与列表矩形必须有正尺寸，且在 wide/compact 布局下不重叠或横向溢出。

## 验证命令

```text
cargo fmt --all -- --check
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
cargo clippy --workspace --all-targets --locked -- -D warnings
PYTHONDONTWRITEBYTECODE=1 python3 apps/desktop/tests/visual/capture_u3_mixed.py \
  --binary apps/desktop/target/debug/siftivra-desktop \
  --metadata /tmp/siftivra-u3-mixed-metadata2.json \
  --out /tmp/siftivra-u3-mixed-headless-v4
```

## 最终结果

在当前 clean 提交 2eb769239e1d0bcc89511c9a780f274158a320df 上，Dark/Light 与
1920×1080、960×640 共 4/4 captures 通过。PNG/tree warnings 为空；
ArticleRow 与详情保留中文、日文、英文、emoji、长标题和 研究 来源；源侧栏和
source distribution 使用有界显示文本与省略号，完整内容仍保留在 ArticleRow accessible
label。Feed/详情在 wide/compact 下无重叠或横向溢出。

- manifest：/tmp/siftivra-u3-mixed-headless-v4/manifest.json
- manifest SHA-256：8abbd670b4ea849ad98a3ad849ad8f0ec80acb03d1438c86bfe0c375581642e3
- binary/metadata 运行均使用 Rust 1.100.1 和固定 Rune revision。

该结果是软件 headless 证据，不等价于字体 fallback、字形存在、中文 IME、VoiceOver、
Retina、真实窗口像素或原生 renderer 验收。
