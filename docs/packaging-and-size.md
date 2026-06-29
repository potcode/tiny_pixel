# 打包与体积优化

## 目标

第 8 步关注两件事：

- 客户端体积可控。
- 打包时只携带目标平台需要的压缩器。

## Release 构建配置

Rust release profile 已启用：

- `opt-level = "z"`：优先体积。
- `lto = true`：链接时优化。
- `codegen-units = 1`：提高优化效果。
- `strip = true`：移除符号。
- `panic = "abort"`：减少 panic unwind 体积。

这些配置会让 release 构建更慢，但适合轻量桌面工具。

## Sidecar 压缩器

开发和打包时，应用会按以下顺序查找压缩器：

1. `src-tauri/bin/<platform>/`
2. `src-tauri/bin/`
3. 打包后的资源目录 `bin/<platform>/`
4. 打包后的资源目录 `bin/`
5. 系统 `PATH`

准备当前平台 sidecar：

```bash
npm run sidecars:prepare
```

这会把当前机器 `PATH` 中能找到的压缩器复制到：

```text
src-tauri/bin/macos/
src-tauri/bin/windows/
src-tauri/bin/linux/
```

具体目录取决于当前平台。

必需工具：

- `pngquant`
- `cjpeg` 或 `mozjpeg`
- `djpeg`
- `cwebp`

可选增强：

- `oxipng`

注意：直接从本机复制二进制不一定可分发，macOS 上尤其要检查动态库依赖。`sidecars:prepare` 会在 macOS 上提示 `/usr/local` 依赖风险。正式发布前应使用可再分发的静态或随包依赖明确的二进制。

## 体积报告

生成体积报告：

```bash
npm run size:report
```

报告会统计：

- 前端 `dist`
- sidecar 压缩器目录
- release 二进制
- release bundle

如果 release 尚未构建，对应项会显示 `not built`。

当前 macOS 基线（2026-06-27）：

| 项目 | 体积 |
| --- | ---: |
| frontend dist | 80.8 KB |
| sidecars | 425.0 KB |
| release binary | 2.9 MB |
| macOS `.app` bundle | 3.3 MB |

这份基线来自 [reports/size-report.md](../reports/size-report.md)。

## 构建命令

代码验证：

```bash
npm run verify
```

压缩器完整性检查：

```bash
npm run check:compressors
```

release 打包：

```bash
npm run tauri:build
```

## UI 性能

结果列表已使用固定高度虚拟滚动。批量压缩几百张图片时，界面只渲染可见行和少量缓冲行，避免大量 DOM 节点拖慢滚动和状态更新。
