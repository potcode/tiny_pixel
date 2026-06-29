import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readdirSync, rmSync, statSync } from "node:fs";
import { basename, dirname, extname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { presetNames, presets } from "./compression-presets.mjs";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const args = parseArgs(process.argv.slice(2));
const inputDir = args.input ? resolve(args.input) : null;
const presetList = presetNames(args.preset);
const outputDir = args.output
  ? resolve(args.output)
  : join(root, "tmp", "compression-report");

if (!inputDir || !existsSync(inputDir)) {
  console.error("Usage: node scripts/compression-report.mjs <image-dir> [output-dir] [--preset balanced|quality|compact|all]");
  process.exit(1);
}

rmSync(outputDir, { recursive: true, force: true });
mkdirSync(outputDir, { recursive: true });

const files = collectImages(inputDir);
const rows = [];

for (const presetName of presetList) {
  for (const file of files) {
    const ext = extname(file).toLowerCase();
    const relative = file.slice(inputDir.length + 1);
    const output = join(outputDir, presetName, relative);
    mkdirSync(dirname(output), { recursive: true });
    const started = performance.now();
    const result = compress(file, output, ext, presets[presetName]);
    const durationMs = Math.round(performance.now() - started);
    const inputSize = statSync(file).size;
    const outputSize = result.ok && existsSync(output) ? statSync(output).size : null;
    const savings =
      outputSize && outputSize < inputSize
        ? (((inputSize - outputSize) / inputSize) * 100).toFixed(1)
        : null;

    rows.push({
      preset: presetName,
      file: relative,
      format: ext.slice(1),
      inputSize,
      outputSize,
      savings,
      durationMs,
      status: result.ok ? (outputSize < inputSize ? "success" : "skipped") : "failed",
      message: result.message
    });
  }
}

printReport(rows, inputDir, outputDir, presetList);

function collectImages(dir) {
  const images = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) {
      images.push(...collectImages(path));
    } else if (/\.(png|jpe?g|webp)$/i.test(entry.name)) {
      images.push(path);
    }
  }
  return images.sort();
}

function compress(input, output, ext, preset) {
  if (ext === ".png") {
    if (!responds("pngquant")) return { ok: false, message: "pngquant not found" };
    const result = spawnSync(
      "pngquant",
      [
        "--force",
        "--skip-if-larger",
        "--strip",
        "--quality",
        preset.pngQuality,
        "--speed",
        preset.pngSpeed,
        "--output",
        output,
        input
      ],
      { encoding: "utf8" }
    );
    if (result.status !== 0) return { ok: false, message: result.stderr.trim() || "pngquant failed" };
    if (responds("oxipng")) {
      spawnSync("oxipng", ["-o", preset.oxipngLevel, "--strip", "safe", output], { encoding: "utf8" });
    }
    return { ok: true, message: "" };
  }

  if (ext === ".jpg" || ext === ".jpeg") {
    const encoder = responds("cjpeg") ? "cjpeg" : responds("mozjpeg") ? "mozjpeg" : null;
    if (!encoder) return { ok: false, message: "cjpeg/mozjpeg not found" };
    if (!responds("djpeg")) return { ok: false, message: "djpeg not found" };
    const ppm = `${output}.ppm`;
    const decode = spawnSync("djpeg", ["-pnm", "-outfile", ppm, input], { encoding: "utf8" });
    if (decode.status !== 0) {
      return { ok: false, message: decode.stderr.trim() || "djpeg failed" };
    }
    const result = spawnSync(
      encoder,
      ["-quality", preset.jpegQuality, "-progressive", "-optimize", "-outfile", output, ppm],
      { encoding: "utf8" }
    );
    rmSync(ppm, { force: true });
    return result.status === 0
      ? { ok: true, message: "" }
      : { ok: false, message: result.stderr.trim() || `${encoder} failed` };
  }

  if (ext === ".webp") {
    if (!responds("cwebp")) return { ok: false, message: "cwebp not found" };
    const result = spawnSync("cwebp", ["-q", preset.webpQuality, "-m", preset.webpMethod, input, "-o", output], {
      encoding: "utf8"
    });
    return result.status === 0
      ? { ok: true, message: "" }
      : { ok: false, message: result.stderr.trim() || "cwebp failed" };
  }

  return { ok: false, message: "unsupported format" };
}

function responds(command) {
  const result = spawnSync(command, ["--version"], {
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"]
  });
  return !result.error && (result.status === 0 || result.stdout || result.stderr);
}

function printReport(rows, source, output, usedPresets) {
  const inputTotal = rows.reduce((sum, row) => sum + row.inputSize, 0);
  const outputTotal = rows.reduce((sum, row) => sum + (row.outputSize || row.inputSize), 0);
  const totalSavings = inputTotal > 0 ? (((inputTotal - outputTotal) / inputTotal) * 100).toFixed(1) : "0.0";

  console.log(`# Compression Report\n`);
  console.log(`- Source: \`${source}\``);
  console.log(`- Output: \`${output}\``);
  console.log(`- Presets: ${usedPresets.map((name) => `\`${name}\``).join(", ")}`);
  console.log(`- Images: ${new Set(rows.map((row) => row.file)).size}`);
  console.log(`- Runs: ${rows.length}`);
  console.log(`- Total savings: ${totalSavings}%\n`);

  console.log("| Preset | Files | Success | Skipped | Failed | Savings |");
  console.log("| --- | ---: | ---: | ---: | ---: | ---: |");
  for (const presetName of usedPresets) {
    const presetRows = rows.filter((row) => row.preset === presetName);
    const presetInput = presetRows.reduce((sum, row) => sum + row.inputSize, 0);
    const presetOutput = presetRows.reduce((sum, row) => sum + (row.outputSize || row.inputSize), 0);
    const presetSavings =
      presetInput > 0 ? (((presetInput - presetOutput) / presetInput) * 100).toFixed(1) : "0.0";
    console.log(
      `| ${presetName} | ${presetRows.length} | ${count(presetRows, "success")} | ${count(presetRows, "skipped")} | ${count(presetRows, "failed")} | ${presetSavings}% |`
    );
  }

  console.log("\n| Preset | File | Format | Input | Output | Savings | Time | Status |");
  console.log("| --- | --- | --- | ---: | ---: | ---: | ---: | --- |");
  for (const row of rows) {
    console.log(
      `| ${row.preset} | ${row.file} | ${row.format} | ${formatBytes(row.inputSize)} | ${formatBytes(row.outputSize)} | ${row.savings || "-"} | ${row.durationMs}ms | ${row.status}${row.message ? `: ${escapePipes(row.message)}` : ""} |`
    );
  }
}

function parseArgs(argv) {
  const positional = [];
  let preset = "balanced";

  for (let index = 0; index < argv.length; index += 1) {
    const value = argv[index];
    if (value === "--preset") {
      preset = argv[index + 1] || preset;
      index += 1;
    } else {
      positional.push(value);
    }
  }

  return {
    input: positional[0],
    output: positional[1],
    preset
  };
}

function count(rows, status) {
  return rows.filter((row) => row.status === status).length;
}

function formatBytes(value) {
  if (!value) return "-";
  const units = ["B", "KB", "MB", "GB"];
  let size = value;
  let unit = 0;
  while (size >= 1024 && unit < units.length - 1) {
    size /= 1024;
    unit += 1;
  }
  return `${size.toFixed(unit === 0 ? 0 : 1)} ${units[unit]}`;
}

function escapePipes(value) {
  return value.replace(/\|/g, "\\|").replace(/\n/g, " ");
}
