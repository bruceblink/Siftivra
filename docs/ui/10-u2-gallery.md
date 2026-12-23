# U2.3 离线组件 Gallery 记录

日期：2026-12-23（Asia/Hong_Kong）
状态：**离线 gallery 软件切片通过；Rune Kit 依赖和原生组件验收未完成**。

本切片新增 `ui-gallery` scene。它只构造合成的 UI Kit adapter 状态，不启动 HTTP、爬虫、SQLite 或持久化 worker。默认 Feed、History、ReadingList 和 Hidden 场景不进入 gallery 分支。

## 1. 组件范围

Gallery 使用当前 `rune::El` adapter，覆盖：

- Button：default、selected、disabled。
- IconButton：save、read(selected)、hidden(disabled)，每个控件有完整 label。
- TextInput：单行输入框、label 和 placeholder。
- FocusRing：选中状态的 2px focus ring。
- StatusNotice：Info、Error、Success、Warning 和 Offline。

`rune-kit`/`rune-kit-core` 没有加入 desktop 依赖。该依赖决策和源码能力记录见 [Rune Kit 能力清单](08-rune-kit-inventory.md)。本切片不把当前 adapter 写成 Rune Kit 组件通过。

## 2. 实现边界

- `State::gallery_mode` 默认是 `false`。
- `--scene ui-gallery` 只设置 `gallery_mode=true`。
- `ui::view` 仅在 gallery mode 下调用独立 `ui_gallery::view`。
- gallery 不复用业务 reducer，不修改 FeedItem、ReadingStatus、远程 opt-in 或 worker 状态。
- gallery keys 由 `GALLERY_KEYS` 固定清单检查唯一性和非空。

## 3. 验证命令和结果

```sh
cargo fmt --manifest-path apps/desktop/Cargo.toml -- --check
cargo check --manifest-path apps/desktop/Cargo.toml --locked --all-targets
cargo clippy --manifest-path apps/desktop/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- \
  --scene ui-gallery --size 1280x800 \
  --snap /tmp/siftivra-u2-gallery.png \
  --tree /tmp/siftivra-u2-gallery.json
```

实际结果：

- fmt：PASS。
- desktop check：PASS。
- desktop strict Clippy：PASS。
- desktop tests：`125 passed; 0 failed`，包含 gallery keys 测试。
- gallery probe：进程退出码 `0`。
- tree viewport：`[1280.0, 800.0]`，scale `2.0`，`warnings=[]`。
- PNG：`/tmp/siftivra-u2-gallery.png`，SHA-256 `b59444d721edac15cb509d34b1541ce50cb00e568f34b2e02ce4f099e61ee987`。
- tree：`/tmp/siftivra-u2-gallery.json`，SHA-256 `49acc22fc8fe1b10a52f83a3e812b329048fc64065f006d493abd051c3934186`。

结构检查确认以下 key 各出现一次：

```text
ui-gallery
gallery-button-default
gallery-button-selected
gallery-button-disabled
gallery-icon-save
gallery-icon-read
gallery-icon-hidden
gallery-text-input
gallery-focus-ring
gallery-status-info
gallery-status-error
gallery-status-success
gallery-status-warning
gallery-status-offline
```

语义树角色检查结果：Button/IconButton 为 `button`，TextInput 为 `textbox`，所有 StatusNotice 为 `status`，FocusRing sample 为 `group`。

## 4. 未完成项

- Rune Kit 实际依赖、feature 选择、许可清单和 Kit 组件运行对比仍为 `NOT_RUN`。
- Gallery 尚未取得用户批准的 Rune golden；当前 PNG 只绑定 app commit、Rune rev 和离线 synthetic scene。
- 原生窗口、系统字体、CJK/emoji、IME、Retina、VoiceOver 和真实 focus 仍按 U0/U5 记录为 `NOT_RUN/DEFERRED`。
- light appearance 的实际 UI 切换仍未接入；当前 gallery 固定使用 dark tokens。

因此，本记录只证明 U2.3 的离线软件 gallery 结构和渲染输出。它不代表 U2 整体、Rune Kit 复用或平台发布验收完成。
