export const presets = {
  quality: {
    label: "High quality",
    pngQuality: "80-95",
    pngSpeed: "3",
    oxipngLevel: "4",
    jpegQuality: "85",
    webpQuality: "85",
    webpMethod: "5"
  },
  balanced: {
    label: "Balanced",
    pngQuality: "65-85",
    pngSpeed: "3",
    oxipngLevel: "4",
    jpegQuality: "80",
    webpQuality: "80",
    webpMethod: "6"
  },
  compact: {
    label: "Compact",
    pngQuality: "45-75",
    pngSpeed: "2",
    oxipngLevel: "6",
    jpegQuality: "72",
    webpQuality: "72",
    webpMethod: "6"
  }
};

export function presetNames(value) {
  if (!value || value === "balanced") return ["balanced"];
  if (value === "all") return Object.keys(presets);
  if (!presets[value]) {
    throw new Error(`Unknown preset: ${value}. Use one of ${Object.keys(presets).join(", ")} or all.`);
  }
  return [value];
}
