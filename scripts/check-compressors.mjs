import { spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const platform =
  process.platform === "win32"
    ? "windows"
    : process.platform === "darwin"
      ? "macos"
      : "linux";
const extension = process.platform === "win32" ? ".exe" : "";

const tools = [
  { key: "pngquant", names: ["pngquant"], required: true },
  { key: "oxipng", names: ["oxipng"], required: false },
  { key: "mozjpeg/cjpeg", names: ["cjpeg", "mozjpeg"], required: true },
  { key: "djpeg", names: ["djpeg"], required: true },
  { key: "cwebp", names: ["cwebp"], required: true }
];

function bundledCandidates(name) {
  return [
    join(root, "src-tauri", "bin", platform, `${name}${extension}`),
    join(root, "src-tauri", "bin", `${name}${extension}`)
  ];
}

function responds(command) {
  const result = spawnSync(command, ["--version"], {
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"]
  });
  return !result.error && (result.status === 0 || result.stdout || result.stderr);
}

function findTool(names) {
  for (const name of names) {
    for (const candidate of bundledCandidates(name)) {
      if (existsSync(candidate) && responds(candidate)) {
        return { source: "bundled", path: candidate };
      }
    }

    if (responds(name)) {
      return { source: "PATH", path: name };
    }
  }

  return null;
}

let hasMissingRequired = false;

for (const tool of tools) {
  const found = findTool(tool.names);
  if (found) {
    console.log(`ok       ${tool.key.padEnd(13)} ${found.source} ${found.path}`);
  } else {
    const level = tool.required ? "missing " : "optional";
    console.log(`${level} ${tool.key.padEnd(13)} not found`);
    hasMissingRequired = hasMissingRequired || tool.required;
  }
}

if (hasMissingRequired) {
  process.exitCode = 1;
}
