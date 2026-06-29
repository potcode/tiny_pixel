import { copyFileSync, existsSync, mkdirSync, realpathSync, statSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const platform =
  process.platform === "win32"
    ? "windows"
    : process.platform === "darwin"
      ? "macos"
      : "linux";
const extension = process.platform === "win32" ? ".exe" : "";
const targetDir = join(root, "src-tauri", "bin", platform);

const tools = [
  { key: "pngquant", names: ["pngquant"], required: true },
  { key: "oxipng", names: ["oxipng"], required: false },
  { key: "cjpeg", names: ["cjpeg", "mozjpeg"], required: true },
  { key: "djpeg", names: ["djpeg"], required: true },
  { key: "cwebp", names: ["cwebp"], required: true }
];

mkdirSync(targetDir, { recursive: true });

let missingRequired = false;

for (const tool of tools) {
  const found = findOnPath(tool.names);
  if (!found) {
    console.log(`${tool.required ? "missing " : "optional"} ${tool.key} not found`);
    missingRequired = missingRequired || tool.required;
    continue;
  }

  const destination = join(targetDir, `${tool.key}${extension}`);
  copyFileSync(found, destination);
  console.log(`copied   ${tool.key.padEnd(8)} ${found} -> ${destination}`);

  if (process.platform !== "win32") {
    spawnSync("chmod", ["755", destination], { stdio: "ignore" });
  }

  if (process.platform === "darwin") {
    const deps = spawnSync("otool", ["-L", destination], { encoding: "utf8" });
    if (!deps.error && deps.stdout.includes("/usr/local/")) {
      console.log(`warn     ${tool.key} links to /usr/local libraries; verify portability before release`);
    }
  }
}

if (missingRequired) {
  console.log("Some required compressors are missing. The app can still run, but the packaged build will not cover every format.");
}

function findOnPath(names) {
  for (const name of names) {
    const lookup = process.platform === "win32" ? "where" : "which";
    const result = spawnSync(lookup, [name], { encoding: "utf8" });
    const candidate = result.stdout.trim().split("\n")[0];
    if (candidate && existsSync(candidate)) {
      const path = realpathSync(candidate);
      if (statSync(path).isFile()) return path;
    }
  }
  return null;
}
