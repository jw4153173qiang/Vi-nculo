# Vínculo

Vínculo 是一门葡萄牙语编程语言，用关系、事实和约束描述问题。它的参考实现是一个 C11 解释器，没有宿主语言运行时。

```text
fato saudação ≡ «Olá, mundo!».
revelar saudação.
```

```sh
cd 解释器
./vinculo exemplos/ola.vin
```

## 目录

| 位置 | 内容 |
|---|---|
| `文档/` | 语法与用法，从第一个程序讲到约束求解 |
| `解释器/vinculo` | 可执行文件，macOS ARM64 |
| `解释器/src/` | C11 源码，九个文件 |
| `解释器/exemplos/` | 五个示例，交互模式的 `exemplo` 命令会读这里 |
| `解释器/testes/` | 十一个测试，`.esperado` 是期望输出 |

## 文档怎么读

刚上手读 [`文档/01-快速上手.md`](文档/01-快速上手.md)，然后按顺序读词法、类型、表达式。关系与约束是这门语言的重点，可以单独跳到 [`文档/06-关系与查询.md`](文档/06-关系与查询.md) 和 [`文档/07-约束与求解.md`](文档/07-约束与求解.md)。

要查语法产生式，看 [`文档/语法规则.ebnf`](文档/语法规则.ebnf)。它是照 `解释器/src/parser.c` 写的，终端符号就是解析器实际接受的写法。

要对照原始葡萄牙语规范，看 [`文档/原规范-葡萄牙语.md`](文档/原规范-葡萄牙语.md)。

## 语言长什么样

```text
relação dobro ⟨origem; resultado⟩ ← resultado ≡ origem × 2.
consultar dobro ⟨?origem; 20⟩.
revelar origem.
```

```text
procurar ⟨a; b; c⟩
    domínio inteiros de 20 até 100
    sujeito a «
        a + b + c ≡ 100;
        a ≥ b;
        b ≥ c;
    »
    minimizar a − c
    entregar melhor_solução.
```

第一段是双向关系：知道 `resultado` 求 `origem`，反过来也行。第二段是有限域上的优化，解释器自己搜索、给最优解，并说明它有没有证明最优。

## 边界

0.1.0 实现了词法、语法、求值、精确小数、线性关系、有限域求解、格式化、测试运行器和 REPL。实体、契约、服务、接口只做声明与结构检查，不落库、不发网络请求。完整清单在 [`文档/10-实现说明.md`](文档/10-实现说明.md)。

## 许可

MIT。
