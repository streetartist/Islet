---
title: "组件与状态"
description: "用稳定的身份把状态留在正确的组件里。理解信号读写、派生值和清理时机，再处理重排、筛选与卸载。"
keywords: "cx.state Signal Memo component key effect remember reactive lifecycle 状态"
---

## 普通函数与独立组件

代码复用只需要普通函数。当一块界面要拥有自己的状态和清理时机，用 `component` 建立独立的作用域。下面每张任务卡都叫 `"done"`，但它们的勾选状态相互独立。

```rust
use islet_ui::*;

fn task(id: u64, label: String) -> Widget {
    component(move |cx| {
        let done = cx.state("done", || false);
        cx.checkbox(label.clone(), &done)
    })
    .key(id)
}

fn tasks() -> Widget {
    col![task(7, "Draft".into()), task(12, "Review".into())]
        .gap(10.)
}
```

把两项交换顺序，勾选应该跟随任务 ID。用当前位置当键时，重新排序就会把原来的状态留在那个位置。过滤掉一项导致组件卸载时，若希望恢复它的状态，需要把值放到外层模型中。

## 读写信号

| 方法 | 实际行为 |
| --- | --- |
| `get()` | 登记依赖并克隆值，适合整数和小对象 |
| `with(closure)` | 登记依赖，在短暂的借用中读取大对象 |
| `peek(closure)` | 只读取，不登记依赖 |
| `set(value)` | 使用 `PartialEq` 比较，相同返回 `false` |
| `update(closure)` | 原地修改，闭包返回后增加版本，即使值恰好没变 |
| `replace(value)` | 换入新值并返回旧值 |

信号内部使用共享的单线程可变借用。不要在 `with` 的闭包内部再次写入同一信号。先取出要用的值，等借用结束再修改。不要把信号直接发送到工作线程。

## 缓存有成本的派生值

标题拼接通常直接算就够了。若每次都要扫描几千行，用 `Memo` 缓存结果。把它放进 `remember`，防止每次构建都丢弃缓存。

```rust
use islet_ui::*;

fn totals(cx: &mut Scope<'_>) -> Widget {
    let prices = cx.state("prices", || vec![140u64, 250, 330]);
    let input = prices.clone();
    let sum = cx.remember("sum", move || {
        Memo::new(move || input.with(|v| v.iter().sum::<u64>()))
    });
    let label = format!("Total {}", sum.get());
    col![
        text(label),
        cx.button("Add 10", move || prices.update(|v| v.push(10))),
    ]
}
```

第一次应该显示 720。点击后增加到 730。`Memo` 只观察最近一次计算真正读取的值。缓存命中时，外层观察者仍会得到这些依赖。`remember` 本身不发出更新，适合缓存、解析结果或稳定的句柄。

## 清理持有的资源

`effect` 接受键、依赖和安装函数。安装函数返回一个清理闭包。改变依赖时先清理旧效果。组件卸载或本轮不再访问该效果时也会清理。

```rust
use islet_ui::*;

fn watch(cx: &mut Scope<'_>, channel: u64) {
    cx.effect("subscription", channel, move || {
        eprintln!("subscribe {channel}");
        Box::new(move || eprintln!("unsubscribe {channel}"))
    });
}
```

用 7、7、12 的顺序调用上面的组件，预期日志为订阅 7、取消 7、订阅 12。卸载后还应看到取消 12。要异步取数据且只保留最新结果，直接看[后台任务](../jobs/)。
