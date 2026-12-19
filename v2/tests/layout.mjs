// Compare the same paused frame, scale, font and project at both sizes.
// Run from a directory with pixelmatch and pngjs installed.
import { createRequire } from "node:module";
import { readFileSync } from "node:fs";
const require = createRequire(process.cwd() + "/package.json");
const { default: pixelmatch } = await import(require.resolve("pixelmatch"));
const { PNG } = require("pngjs");
const [, , reference, candidate] = process.argv;
if (!candidate) throw new Error("Pass reference and candidate directories");
for (const w of [960, 1280]) {
  const [a, b] = [reference, candidate].map(dir =>
    PNG.sync.read(readFileSync(dir + "/ready-" + w + ".png")));
  const h = w === 960 ? 640 : 800;
  if ([a, b].some(frame => frame.width !== w || frame.height !== h))
    throw new Error("Capture size mismatch");
  const preview = w === 960 ? w : w - 336;
  const regions = [
    ["header", 0, 0, w, 47],
    ["preview", 0, 47, preview, h - 174],
    ["controls", 0, h - 127, preview, 80],
    ["footer", 0, h - 47, w, 47],
  ];
  if (w > preview) regions.push(["inspector", preview, 47, w - preview, h - 94]);
  for (const [name, x, y, width, height] of regions) {
    const [c, d] = [a, b].map(image => {
      const out = new PNG({width, height});
      PNG.bitblt(image, out, x, y, width, height, 0, 0);
      return out;
    });
    const diff = pixelmatch(c.data, d.data, null, width, height, {threshold: 0.1});
    const percent = diff * 100 / (width * height);
    console.log(w, name, percent.toFixed(3) + "%");
    if (percent > 0.5) process.exitCode = 1;
  }
}
