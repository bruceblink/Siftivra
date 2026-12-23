# U2.2 组件状态增强记录

日期：2026-12-23（Asia/Hong_Kong）
状态：**软件状态映射已完成；真实 hover、鼠标按下和原生焦点仍未完成**。

本切片扩展现有 `rune::El` UI Kit adapter，不引入 `rune-kit`，不改变 Cargo.lock、业务 reducer、网络或存储。

## 1. 状态映射

`ControlSemantics` 现在包含 `selected`、`pressed`、`disabled` 和 `loading`。

- `selected` 和 `pressed` 使用 `ThemeTokens.accent`。
- `disabled` 和 `loading` 共同进入 inert 状态。控件不可聚焦、不可用，并且 adapter 不创建命令回调。
- `loading` 的可访问名称增加 `Loading` 后缀，避免只通过颜色表达状态。
- `NoticeTone` 继续覆盖 Info、Error、Success、Warning 和 Offline。

Gallery 新增 `gallery-button-pressed` 和 `gallery-button-loading`，并保留 default、selected、disabled、IconButton、TextInput、FocusRing 和状态提示样本。

## 2. 验证

```sh
cargo fmt --manifest-path apps/desktop/Cargo.toml -- --check
cargo check --manifest-path apps/desktop/Cargo.toml --locked --all-targets
cargo clippy --manifest-path apps/desktop/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path apps/desktop/Cargo.toml --locked -- --test-threads=1
cargo run --manifest-path apps/desktop/Cargo.toml --locked -- \
  --scene ui-gallery --size 1280x800 --chrome \
  --snap /tmp/siftivra-u2-gallery-states.png \
  --tree /tmp/siftivra-u2-gallery-states.json
```

实际结果：

- desktop fmt/check/strict Clippy：PASS。
- desktop tests：`128 passed; 0 failed`。
- gallery probe：退出码 `0`，tree `warnings=[]`。
- PNG：`/tmp/siftivra-u2-gallery-states.png`，SHA-256 `35e886d239bf70f0d337965f09e216356e8fddae63d546edd42ee5ba62bb3022`。
- tree：`/tmp/siftivra-u2-gallery-states.json`，SHA-256 `51db56bd65bdbc711f630ec41d69023364551866ea5a86ac0bb17ff096d9c1be`。
- 结构断言通过：default、selected、pressed、disabled、loading、error、success、warning 和 offline key 均存在，tree `warnings=[]`。

### 合成默认按钮激活回归

单元测试调用 `State::record_gallery_activation("gallery-button-default")`，确认只更新
gallery action 计数和状态文本，不修改 Feed 数据。默认按钮在 gallery view 中绑定该
回调；disabled 和 loading 控件没有命令回调，并由 `ControlSemantics::accepts_activation`
保持 fail-closed。此证据是合成回调证据，不是全局 Enter 或真实焦点激活证据。

真实鼠标 hover/press、键盘焦点路径、原生焦点和辅助技术仍为 `NOT_RUN`。

原生 hover、真实鼠标按下、IME、VoiceOver、Retina、Rune Kit 组件运行和人工 golden 仍保持 `NOT_RUN`。
