# U3.1 Refresh 控件语义

日期：2026-12-23（Asia/Hong_Kong）
状态：**软件层验收通过；真实原生窗口交互未执行**。

本切片只处理 workspace 中 Refresh 控件的可用性语义。`Feed` 保留本地测试数据刷新。`History` 保留显式远程历史查询。`ReadingList` 和 `Hidden` 没有刷新数据源，因此显示 disabled 的 Refresh 控件，不注册空回调，也不进入键盘焦点顺序。

## 1. 实现范围

- `apps/desktop/src/ui_components.rs`
  - `Feed`：`key=refresh`、`role=button`、`label=Refresh local fixture`，可聚焦并绑定 `refresh_fixture`。
  - `History`：继续使用 `Search history`，仅通过显式用户操作开始远程历史查询。
  - `ReadingList`、`Hidden`：`key=refresh`、`role=button`、`label=Refresh unavailable`，设置 `disabled=true`、`focusable=false`，不绑定 no-op callback。
- `apps/desktop/src/state.rs`、`apps/desktop/src/main.rs`
  - 增加离线 `reading-list` 和 `hidden` 场景入口，用于复现 workspace 语义和无头结构检查。
- 新增 Rust 单元测试，确保 Refresh 只有在 `Feed` workspace 接受激活。

## 2. 可重复验证

在仓库根目录运行：

```sh
cargo fmt --manifest-path apps/desktop/Cargo.toml -- --check
cargo check --manifest-path apps/desktop/Cargo.toml --locked --all-targets
cargo clippy --manifest-path apps/desktop/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path apps/desktop/Cargo.toml --locked --quiet -- --test-threads=1
```

结果：

- `cargo fmt`：通过。
- `cargo check`：通过。
- `cargo clippy -D warnings`：通过。
- Rust 测试：`130 passed; 0 failed; 0 ignored`。

## 3. 无头场景和结构断言

使用 960x640 视口和 Rune chrome：

```sh
cargo run --manifest-path apps/desktop/Cargo.toml --locked --quiet -- \
  --scene refreshed --size 960x640 --chrome \
  --snap /tmp/siftivra-u3-refreshed.png \
  --tree /tmp/siftivra-u3-refreshed.json
cargo run --manifest-path apps/desktop/Cargo.toml --locked --quiet -- \
  --scene reading-list --size 960x640 --chrome \
  --snap /tmp/siftivra-u3-reading-list.png \
  --tree /tmp/siftivra-u3-reading-list.json
cargo run --manifest-path apps/desktop/Cargo.toml --locked --quiet -- \
  --scene hidden --size 960x640 --chrome \
  --snap /tmp/siftivra-u3-hidden.png \
  --tree /tmp/siftivra-u3-hidden.json
```

对三个 JSON tree 的断言均通过：

| 场景 | `role` | `label` | `focusable` | `disabled` | `warnings` |
| --- | --- | --- | --- | --- | --- |
| `refreshed` | `button` | `Refresh local fixture` | `true` | `false` | `[]` |
| `reading-list` | `button` | `Refresh unavailable` | `false` | `true` | `[]` |
| `hidden` | `button` | `Refresh unavailable` | `false` | `true` | `[]` |

tree SHA-256：

- `refreshed`：`830dd4ccacc7ab90f9d02c3079efddd298a15e40ebf3f5c01080e9b48ecb287e`
- `reading-list`：`b3054cccf78266b879fa5fae0fa30e238b0d151be0eaac6ff8ff1e30cf802c27`
- `hidden`：`734bccd8720ce28b13018346347513a95a9fb3b8a2d7dccfbf0413d26389cc87`

PNG SHA-256：

- `refreshed`：`3d657880607357ee8df086bcf3b890f86bba708c6cf0854fa6196fa025755ccf`
- `reading-list`：`331ce306ca723b849b320931491096f6697a1292d1b4f1bfa936fbde0a12ee67`
- `hidden`：`8a680dc12ed83b1a1244ce4ad7735b31346c7ecef6cb082c5bac1e3a05c191f3`

## 4. 验收边界

- 以上结果证明软件状态、角色、标签和焦点语义。未证明真实 macOS 窗口中的鼠标或键盘行为。
- Rune chrome 日志仍提示 workspace sidebar 与交通灯装饰层重叠。三个 tree 的 `warnings` 均为空；该提示属于 chrome 装饰层边界，不影响本切片的 Refresh 语义。
- 未访问真实远程服务，未改变 State、worker、crawler 或 remote opt-in 行为。
