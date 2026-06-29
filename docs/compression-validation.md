# 压缩验证说明

## 目标

每次进入发布前，都要用同一组图片验证压缩效果，避免压缩率、输出质量和稳定性在迭代中退化。

## 工具检查

先检查本机或 sidecar 目录是否有压缩器：

```bash
npm run check:compressors
```

要求：

- `pngquant` 必须可用，否则 PNG 压缩不可用。
- `djpeg` 以及 `cjpeg` 或 `mozjpeg` 必须可用，否则 JPEG 压缩不可用。
- `cwebp` 必须可用，否则 WebP 压缩不可用。
- `oxipng` 是可选增强，有则 PNG 会多做一次无损优化。

## 测试图片集

建议将测试图片放在不提交隐私素材的目录中，例如：

```text
fixtures/images/
  png-icons/
  png-alpha/
  jpeg-photos/
  webp/
  already-compressed/
  broken/
```

每类至少 3 到 5 张图片。不要使用客户图片、个人照片或商业授权不清晰的图片。

## 手动验收流程

1. 启动应用：

   ```bash
   npm run tauri:dev
   ```

2. 拖入测试图片目录。
3. 使用“均衡”预设压缩一轮。
4. 检查结果列表：
   - PNG、JPEG、WebP 是否有成功结果。
   - 已经压缩过的图片是否可能被跳过。
   - 失败项是否显示明确错误。
5. 打开输出目录，确认图片能被系统预览打开。
6. 对透明 PNG 做肉眼检查，确认透明区域没有丢失。
7. 换成“高质量”和“极限压缩”各跑一轮，对比输出体积。

## 发布前记录

发布前至少记录这些数据：

| 项目 | 记录 |
| --- | --- |
| 测试图片总数 | |
| PNG 成功数 / 失败数 | |
| JPEG 成功数 / 失败数 | |
| WebP 成功数 / 失败数 | |
| 总原始体积 | |
| 总压缩后体积 | |
| 总节省比例 | |
| 最大单图耗时 | |
| 明显画质问题 | |
| 输出损坏数量 | |

## 与 TinyPNG 对比

选 10 到 20 张典型图片，分别用 Tiny Pixel 和 TinyPNG 压缩，记录：

- 原图大小。
- Tiny Pixel 输出大小。
- TinyPNG 输出大小。
- 肉眼质量差异。
- 是否保留透明度。

不要用单张图片判断整体效果。最终以固定样本集的平均表现为准。

## 命令行报告

准备好测试图片集后，可以生成 Markdown 格式的压缩报告：

```bash
npm run fixtures:generate
npm run compression:report -- fixtures/images
```

如果要指定输出目录：

```bash
npm run compression:report -- fixtures/images tmp/compression-report
```

报告会输出每张图片的原始大小、压缩后大小、节省比例、耗时和状态。缺少某个压缩器时，对应格式会标记为失败。
