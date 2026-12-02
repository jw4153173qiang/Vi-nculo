# 浏览器源码

这是一个独立的 Cargo 工作区。构建目标是 macOS 的 `navegador-mosaico`，以及页面命令行工具 `mosaico`。

## 构建

```sh
cargo build --release --offline
```

```text
target/release/navegador-mosaico   窗口浏览器
target/release/mosaico             验证、捕获、编译、格式化
```

首次构建需要联网拉依赖；如果本机已有缓存，`--offline` 可用。依赖只有 `objc2` 系列、`serde` / `serde_json`。

## crate 分工

| crate | 作用 |
|---|---|
| `nucleo` | 源文件位置、诊断、NFC、定点小数 |
| `motor` | 有限域约束引擎，布局之外的通用求解 |
| `ponte` | Vínculo 与 Mosaico 之间的 JSON 信封 |
| `mosaico` | 页面语言、空间求解、渲染、字体、PNG、`.mosaib` |
| `navegador` | AppKit 窗口、事件循环、命令执行 |

依赖方向是单向的：

```text
nucleo ← motor ← ponte
nucleo ← mosaico ← navegador
```

`navegador` 只做窗口和事件；页面语义全部在 `mosaico` 里。想移植到别的窗口系统，重写 `crates/navegador/src/main.rs` 即可，其余 crate 不依赖 AppKit。

## 测试

```sh
cargo test --workspace --offline
```

当前 47 个测试全部通过。`mosaico` 覆盖词法、解析、空间求解、渲染、PNG、`.mosaib`；`motor` 有求解器验收测试。

## 命令行工具

```sh
cargo run --release -p mosaico -- verificar pagina.mosaico
cargo run --release -p mosaico -- capturar pagina.mosaico -o pagina.png
cargo run --release -p mosaico -- compilar pagina.mosaico
cargo run --release -p mosaico -- examinar-espaço pagina.mosaico
cargo run --release -p mosaico -- abrir pagina.mosaico
```

`abrir` 会在同目录找 `navegador-mosaico` 并启动它。

## 平台

构建和运行都要求 macOS。窗口层使用 AppKit；渲染器、解析器、求解器是纯 Rust，没有平台调用。

Rust 版本要求 1.97 或更新（工作区使用了 2021 edition 和 `let ... else` 等语法）。

## 许可

MIT。
