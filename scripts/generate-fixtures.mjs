import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import zlib from "node:zlib";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const fixtureDir = join(root, "fixtures", "images");

rmSync(fixtureDir, { recursive: true, force: true });

writePng(join(fixtureDir, "png-alpha", "transparent-badge.png"), 128, 128, (x, y) => {
  const dx = x - 64;
  const dy = y - 64;
  const distance = Math.sqrt(dx * dx + dy * dy);
  const alpha = distance < 46 ? 255 : distance < 58 ? Math.max(0, Math.round((58 - distance) * 21)) : 0;
  return [31, 111, 95, alpha];
});

writePng(join(fixtureDir, "png-icons", "flat-grid.png"), 160, 120, (x, y) => {
  const checker = (Math.floor(x / 16) + Math.floor(y / 16)) % 2;
  return checker ? [238, 245, 242, 255] : [48, 77, 86, 255];
});

writePng(join(fixtureDir, "png-screenshot", "dashboard-like.png"), 320, 200, (x, y) => {
  if (y < 34) return [31, 37, 43, 255];
  if (x < 72) return [238, 242, 241, 255];
  if ((x > 96 && x < 292 && y > 58 && y < 88) || (x > 96 && x < 220 && y > 112 && y < 148)) {
    return [220, 230, 226, 255];
  }
  return [250, 252, 251, 255];
});

writePpm(join(fixtureDir, "jpeg-photos", "gradient-photo.ppm"), 320, 220, (x, y) => {
  return [
    Math.round(42 + (x / 319) * 180),
    Math.round(80 + (y / 219) * 120),
    Math.round(120 + ((x + y) / 539) * 90)
  ];
});

writePpm(join(fixtureDir, "jpeg-photos", "noisy-photo.ppm"), 320, 220, (x, y) => {
  const noise = pseudoNoise(x, y);
  return [
    Math.round(80 + (x / 319) * 100 + noise * 30),
    Math.round(70 + (y / 219) * 110 + noise * 24),
    Math.round(90 + noise * 70)
  ];
});

convertPpmToJpeg(join(fixtureDir, "jpeg-photos", "gradient-photo.ppm"), join(fixtureDir, "jpeg-photos", "gradient-photo.jpg"));
convertPpmToJpeg(join(fixtureDir, "jpeg-photos", "noisy-photo.ppm"), join(fixtureDir, "jpeg-photos", "noisy-photo.jpg"));
removeIfExists(join(fixtureDir, "jpeg-photos", "gradient-photo.ppm"));
removeIfExists(join(fixtureDir, "jpeg-photos", "noisy-photo.ppm"));

writeWebpSample(join(fixtureDir, "webp", "tiny-sample.webp"));

console.log(`Generated fixtures at ${fixtureDir}`);

function writePng(path, width, height, pixelAt) {
  mkdirSync(dirname(path), { recursive: true });
  const rows = [];
  for (let y = 0; y < height; y += 1) {
    const row = Buffer.alloc(1 + width * 4);
    row[0] = 0;
    for (let x = 0; x < width; x += 1) {
      const [r, g, b, a] = pixelAt(x, y);
      const offset = 1 + x * 4;
      row[offset] = clamp(r);
      row[offset + 1] = clamp(g);
      row[offset + 2] = clamp(b);
      row[offset + 3] = clamp(a);
    }
    rows.push(row);
  }

  const png = Buffer.concat([
    Buffer.from("\x89PNG\r\n\x1a\n", "binary"),
    chunk("IHDR", Buffer.from([...u32(width), ...u32(height), 8, 6, 0, 0, 0])),
    chunk("IDAT", zlib.deflateSync(Buffer.concat(rows), { level: 9 })),
    chunk("IEND", Buffer.alloc(0))
  ]);
  writeFileSync(path, png);
}

function writePpm(path, width, height, pixelAt) {
  mkdirSync(dirname(path), { recursive: true });
  const header = Buffer.from(`P6\n${width} ${height}\n255\n`);
  const body = Buffer.alloc(width * height * 3);
  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) {
      const [r, g, b] = pixelAt(x, y);
      const offset = (y * width + x) * 3;
      body[offset] = clamp(r);
      body[offset + 1] = clamp(g);
      body[offset + 2] = clamp(b);
    }
  }
  writeFileSync(path, Buffer.concat([header, body]));
}

function convertPpmToJpeg(input, output) {
  const encoder = responds("cjpeg") ? "cjpeg" : responds("mozjpeg") ? "mozjpeg" : null;
  if (!encoder) return;
  spawnSync(encoder, ["-quality", "92", "-outfile", output, input], { stdio: "ignore" });
}

function removeIfExists(path) {
  if (existsSync(path)) {
    rmSync(path);
  }
}

function writeWebpSample(path) {
  mkdirSync(dirname(path), { recursive: true });
  if (responds("cwebp")) {
    const ppm = join(dirname(path), "tiny-sample.ppm");
    writePpm(ppm, 64, 64, (x, y) => [40 + x * 2, 90 + y * 2, 140]);
    spawnSync("cwebp", ["-q", "90", ppm, "-o", path], { stdio: "ignore" });
    return;
  }

  const base64 =
    "UklGRiIAAABXRUJQVlA4IBYAAAAwAQCdASoBAAEADsD+JaQAA3AAAAAA";
  writeFileSync(path, Buffer.from(base64, "base64"));
}

function responds(command) {
  const result = spawnSync(command, ["--version"], {
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"]
  });
  return !result.error && (result.status === 0 || result.stdout || result.stderr);
}

function pseudoNoise(x, y) {
  const n = Math.sin(x * 12.9898 + y * 78.233) * 43758.5453;
  return n - Math.floor(n);
}

function chunk(type, data) {
  const name = Buffer.from(type);
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(Buffer.concat([name, data])));
  return Buffer.concat([len, name, data, crc]);
}

function crc32(buffer) {
  let crc = 0xffffffff;
  for (const byte of buffer) {
    crc ^= byte;
    for (let i = 0; i < 8; i += 1) {
      crc = crc & 1 ? 0xedb88320 ^ (crc >>> 1) : crc >>> 1;
    }
  }
  return (crc ^ 0xffffffff) >>> 0;
}

function u32(value) {
  return [(value >>> 24) & 255, (value >>> 16) & 255, (value >>> 8) & 255, value & 255];
}

function clamp(value) {
  return Math.max(0, Math.min(255, Math.round(value)));
}
