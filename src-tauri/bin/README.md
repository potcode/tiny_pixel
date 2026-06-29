# Bundled Compressors

Tiny Pixel resolves compressors in this order:

1. `src-tauri/bin/<platform>/` during development.
2. `src-tauri/bin/` during development.
3. The packaged app resource directory under `bin/<platform>/`.
4. The packaged app resource directory under `bin/`.
5. The system `PATH`.

Platform directory names:

- `macos`
- `windows`
- `linux`

Expected binary names:

- `pngquant`
- `oxipng`
- `cjpeg` or `mozjpeg`
- `cwebp`

On Windows, use the same names with `.exe`.

`pngquant` / `libimagequant` has GPL / commercial licensing terms. Confirm the license model before bundling it in a closed-source commercial release.
