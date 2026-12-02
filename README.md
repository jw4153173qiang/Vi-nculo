# Vínculo 与 Mosaico

两门以葡萄牙语为母语的语言，一套可以跑起来的工具链。

Vínculo 管后台：事实、关系、约束、求解。Mosaico 管界面：面板、部件、空间约束，由自带的渲染器逐像素画出来，再由原生浏览器显示。

这个目录是发行包，不是开发仓库的快照。里面有：

- Vínculo 的 C11 解释器，源码、可执行文件、示例和测试；
- 教得会的语法文档，从词法一直讲到约束求解；
- Mosaico 的原生 macOS 浏览器（可执行文件 + 源码）；
- Mosaico 的语法文档和可以直接打开的示例页面。

## 先跑起来

```sh
cd Vínculo/解释器
make testar                 # 11 个测试
./vinculo exemplos/ola.vin  # Olá, mundo!
./vinculo                   # 交互模式
```

浏览器需要 macOS（ARM64）：

```sh
cd Mosaico
./浏览器/navegador-mosaico 示例/inventario.mosaico
```

## 目录

```text
Vínculo/
├── 文档/            语法、类型、表达式、关系、约束、错误码、命令行、实现
└── 解释器/
    ├── vinculo      可执行文件（macOS ARM64，其他平台用 make 重建）
    ├── src/         C11 源码
    ├── exemplos/    示例程序
    └── testes/      测试与期望输出

Mosaico/
├── 文档/            语法、属性、空间约束、渲染、浏览器
├── 浏览器/
│   ├── navegador-mosaico
│   └── 源码/        浏览器与页面引擎的完整源码
└── 示例/            可以直接打开的页面
```

## 两条硬规矩

**解释器不靠宿主语言。** `Vínculo/解释器` 是一个自包含的 C11 程序，编译时只连 `libm`，运行时不需要 Rust、Python、Node、JVM、数据库或任何脚本。删掉仓库里其他所有东西，它照样能编译、能跑。

**浏览器不是网页壳。** 它开一个 AppKit 窗口，把 Mosaico 渲染出的 RGBA framebuffer 当作图像贴上去。没有 WebView、DOM、HTML、CSS、JavaScript，也没有网络栈。

## 实现状态

这份包对应 0.1.0，是一个能用的子集，不是完整产品。已经能跑的：

- `.vin` 的词法、语法、求值、精确小数、双向线性关系、`procurar` 有限域求解；
- 实体、契约、事务、服务和接口的声明与结构检查；
- `.mosaico` 的面板、部件、外观、空间约束、渲染、PNG 与 `.mosaib` 资源格式；
- 原生浏览器：点击、命中测试、窗口缩放、执行页面声明的本地命令。

还没做的：网络与服务端、完整静态类型检查、GPU、Windows/Linux 版浏览器、多页面导航、输入法、无障碍。细节写在各自的 `文档/10-实现说明.md` 与 `文档/06-浏览器.md` 里，没有藏在别处。

## 许可

MIT，见 [LICENSE](LICENSE)。
