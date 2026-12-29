---
title: "后台任务与图片"
description: "加载文件、过滤结果和解码图片时保持界面可操作。让旧请求及时失效，把失败和重试作为视图的一部分。"
keywords: "image load thumbnail resource TaskHub jobs background asynchronous 线程 异步 取消"
---

## 从一个文件预览开始

传给 `cx.resource` 的第一个参数标识这个任务，第二个参数决定何时重启。下面把路径和重试次数一起作为依赖，修改任一项就会重新读取。

```rust
use islet_ui::*;
use std::{fs::File, io::Read, path::PathBuf};

fn file_preview(cx: &mut Scope<'_>, path: PathBuf) -> Widget {
    let attempt = cx.state("attempt", || 0u32);
    let work = cx.resource("preview", (path, attempt.get()), |(path, _), cancel| {
        let file = File::open(path).map_err(|e| e.to_string())?;
        if cancel.is_cancelled() { return Err("Cancelled".into()); }
        let mut bytes = Vec::new();
        file.take(4096).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    });

    match work {
        Resource::Idle => text("Waiting for a host"),
        Resource::Pending => text("Loading"),
        Resource::Ready(body) => text(body.as_str()).wrap(),
        Resource::Failed(err) => col![
            text(err.to_string()).wrap(),
            cx.button("Retry", move || attempt.update(|n| *n += 1)),
        ].gap(8.),
    }
}
```

示例最多读 4 KiB，末尾截断的字符可能显示成替换符。生产环境按文件格式选择解码策略。用不存在的文件测试失败路径，在同一位置创建文件，再点击 Retry。改变 `attempt` 就能重新提交同一条路径。

## 理解取消时机

任务的输入与输出要能安全跨线程传递。把 `PathBuf`、查询条件等值交给工作线程。`Scope` 和 `Signal` 留在界面线程。

- 依赖未变时，重建视图复用现有结果。
- 切换依赖或卸载组件后，旧任务返回的结果会被丢弃。
- 已经进入阻塞调用时，取消令牌无法立即终止它。长任务应分批处理并在批次间检查 `is_cancelled()`。
- 取消不会自动撤销写文件等副作用。把写入放在明确的提交动作中，处理重复提交。

## 显示一张缩略图

缩略图在后台解码。`max_edge` 控制解码的最大边长，`size` 设置显示尺寸。放大显示器上可以给解码留出额外像素。

```rust
use islet_ui::*;

fn cover(cx: &mut Scope<'_>, path: &str, revision: u64) -> Widget {
    match cx.image_resource(("cover", revision), path, 960) {
        Resource::Ready(image) => picture(&image)
            .image_fit(ImageFit::Cover)
            .image_position(0.5, 0.3)
            .radius(16.),
        Resource::Failed(_) => text("Cover unavailable"),
        _ => text("Loading cover"),
    }
    .size(320., 180.)
}
```

如果图片原地更新而路径没变，就提升 `revision`。`Cover` 填满并裁切，`Contain` 保留整张图片，`ScaleDown` 只在图片过大时缩小，`Stretch` 分别适配两条轴。像素画可以用 `nearest` 保留硬边。

## 调试加载问题

当前原生解码器读取图片第一帧，输入大小上限为 64 MiB，解码像素上限为 33,554,432。`Image::rgba` 接收直通 Alpha 的字节。传错预乘格式会让透明边缘变暗。

`Window::snapshot` 不启动工作队列。离屏导出时先加载资源。自己管理底层宿主时查看 [TaskHub](../../api/struct-taskhub/) 的 `enter`、`drain` 和[任务测试](https://github.com/streetartist/Islet/blob/main/islet-ui/tests/jobs.rs)。
