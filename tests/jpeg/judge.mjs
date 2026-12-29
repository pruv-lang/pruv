// Answers a manifest with jpeg-js, the codec pkgs/jpeg replaces (check.py).
import { readFileSync, writeFileSync } from "node:fs";
import jpeg from "jpeg-js";

for (const line of readFileSync(process.argv[2], "utf8").split("\n")) {
  if (!line) continue;
  const field = line.split("\t");
  const out = field.at(-1);
  try {
    if (field[0] === "D" || field[0] === "R") {
      // "R" reads three components as they are stored, without a colour transform.
      const options = { useTArray: true, formatAsRGBA: false };
      if (field[0] === "R") options.colorTransform = false;
      const image = jpeg.decode(readFileSync(field[1]), options);
      writeFileSync(out, Buffer.concat([Buffer.from(`ok ${image.width} ${image.height}\n`), image.data]));
    } else {
      const [, raw, w, h, channels, quality] = field;
      const pixels = readFileSync(raw);
      let data = pixels;
      if (channels === "3") {
        data = Buffer.alloc(w * h * 4, 255);
        for (let i = 0; i < w * h; i += 1) pixels.copy(data, 4 * i, 3 * i, 3 * i + 3);
      }
      writeFileSync(out, jpeg.encode({ data, width: Number(w), height: Number(h) }, Number(quality)).data);
    }
  } catch (error) {
    writeFileSync(out, `err ${error.message}\n`);
  }
}
