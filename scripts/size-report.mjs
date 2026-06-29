import { existsSync, readdirSync, statSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");

const targets = [
  ["frontend dist", join(root, "dist")],
  ["sidecars", join(root, "src-tauri", "bin")],
  ["release bundle", join(root, "src-tauri", "target", "release", "bundle")],
  ["release binary", join(root, "src-tauri", "target", "release", binaryName())]
];

console.log("# Size Report\n");
for (const [label, path] of targets) {
  if (!existsSync(path)) {
    console.log(`- ${label}: not built`);
    continue;
  }
  console.log(`- ${label}: ${formatBytes(sizeOf(path))}`);
}

function sizeOf(path) {
  const stats = statSync(path);
  if (stats.isFile()) return stats.size;
  if (!stats.isDirectory()) return 0;
  return readdirSync(path).reduce((sum, entry) => sum + sizeOf(join(path, entry)), 0);
}

function binaryName() {
  return process.platform === "win32" ? "tiny-pixel.exe" : "tiny-pixel";
}

function formatBytes(value) {
  const units = ["B", "KB", "MB", "GB"];
  let size = value;
  let unit = 0;
  while (size >= 1024 && unit < units.length - 1) {
    size /= 1024;
    unit += 1;
  }
  return `${size.toFixed(unit === 0 ? 0 : 1)} ${units[unit]}`;
}
