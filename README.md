# Tiny Pixel

**English** | [简体中文](README.zh-CN.md)

A fast, local image compressor for macOS and Windows. Drop in PNG, JPEG, or WebP files and Tiny Pixel shrinks them on your machine, no upload, no account, no network. Your originals are kept by default.

![Tiny Pixel](docs/screenshot.png)

## Features

- **Local and private.** All compression runs on-device. Images never leave your computer.
- **Batch friendly.** Add individual images or whole folders; optionally preserve the source folder structure.
- **Three presets.** High quality, balanced, or maximum compression.
- **Metadata control.** Strip EXIF, GPS, and other metadata for smaller, more private files, or keep it.
- **Flexible output.** Write to a `tiny_compressed` folder next to the source, a custom directory, or overwrite in place (a `.bak` backup is created first).
- **Per-batch folders.** Each run can land in its own timestamped subfolder, so results are easy to find.
- **Live feedback.** Real-time progress plus a per-file table showing original size, compressed size, and savings.
- **Bundled engines.** Ships with the compressors it needs, so it works out of the box.

## Tech stack

- [Tauri 2](https://tauri.app/) (Rust core)
- [Svelte 5](https://svelte.dev/) front end
- Compression engines: `pngquant`, `oxipng` (when available), `cjpeg` / `mozjpeg`, `cwebp`

## Development

Install dependencies:

```bash
npm install
```

Check which compressors are available:

```bash
npm run check:compressors
```

Prepare current-platform sidecar compressors (copies engines into `src-tauri/bin/<platform>/`):

```bash
npm run sidecars:prepare
```

Run the app in development:

```bash
npm run tauri:dev
```

Build the front end:

```bash
npm run build
```

Type-check the Rust core:

```bash
cd src-tauri
cargo check
```

### Reporting

Report current build sizes:

```bash
npm run size:report
```

Generate a compression report for a local image folder:

```bash
npm run fixtures:generate
npm run compression:report -- fixtures/images
```

## Bundled compressors

At runtime Tiny Pixel looks for compressor binaries in `src-tauri/bin/<platform>/` first, then falls back to the system `PATH`. Prebuilt binaries are not committed to this repo; run `npm run sidecars:prepare` to populate them locally.

See [src-tauri/bin/README.md](src-tauri/bin/README.md) for binary layout and naming, and [docs/packaging-and-size.md](docs/packaging-and-size.md) for packaging and size notes.

## Validation

See [docs/compression-validation.md](docs/compression-validation.md).

## License note

`pngquant` / `libimagequant` carries GPL / commercial licensing terms. Confirm licensing before bundling it in a closed-source commercial release. The other engines (`oxipng`, `mozjpeg`, `cwebp`) use permissive licenses.
