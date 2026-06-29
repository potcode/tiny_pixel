# Tiny Pixel

[English](README.md) | **简体中文**

一款快速、纯本地的图片压缩工具,支持 macOS 与 Windows。拖入 PNG、JPEG、WebP,Tiny Pixel 直接在你的电脑上压缩:不上传、不登录、不联网,并且默认保留原图。

![Tiny Pixel](docs/screenshot.png)

## 功能特性

- **本地、私密**:全部压缩在本机完成,图片不会离开你的电脑。
- **批量处理**:可添加单张图片或整个文件夹,并可选择保留源文件夹结构。
- **三档预设**:高质量、均衡、极限压缩。
- **元数据控制**:一键移除 EXIF、GPS 等元数据,文件更小、更私密;也可尽量保留。
- **灵活输出**:输出到源目录旁的 `tiny_compressed` 文件夹、自定义目录,或覆盖原图(会先生成 `.bak` 备份)。
- **每批独立文件夹**:每次压缩可落在以时间戳命名的子文件夹中,方便找到这一批结果。
- **实时反馈**:整体进度条 + 逐文件表格(原大小、压缩后、节省比例)。
- **内置引擎**:自带所需压缩器,开箱即用。

## 技术栈

- [Tauri 2](https://tauri.app/)(Rust 内核)
- [Svelte 5](https://svelte.dev/) 前端
- 压缩引擎:`pngquant`、`oxipng`(可用时)、`cjpeg` / `mozjpeg`、`cwebp`

## 开发

安装依赖:

```bash
npm install
```

检测当前可用的压缩器:

```bash
npm run check:compressors
```

准备当前平台的内置压缩器(把引擎拷贝到 `src-tauri/bin/<平台>/`):

```bash
npm run sidecars:prepare
```

以开发模式运行:

```bash
npm run tauri:dev
```

构建前端:

```bash
npm run build
```

检查 Rust 内核:

```bash
cd src-tauri
cargo check
```

### 报告

输出当前构建体积报告:

```bash
npm run size:report
```

对本地图片文件夹生成压缩报告:

```bash
npm run fixtures:generate
npm run compression:report -- fixtures/images
```

## 内置压缩器

运行时,Tiny Pixel 会优先在 `src-tauri/bin/<平台>/` 查找压缩器二进制,找不到再回退到系统 `PATH`。预编译二进制不入库,请用 `npm run sidecars:prepare` 在本地生成。

二进制的目录结构与命名见 [src-tauri/bin/README.md](src-tauri/bin/README.md);打包与体积优化说明见 [docs/packaging-and-size.md](docs/packaging-and-size.md)。

## 验证

见 [docs/compression-validation.md](docs/compression-validation.md)。

## 许可说明

`pngquant` / `libimagequant` 采用 GPL / 商业 双授权。若要内置进闭源商业版本,请先确认授权。其余引擎(`oxipng`、`mozjpeg`、`cwebp`)均为宽松许可。
