// LMAP-F output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one expected line per case on stdout.
// zoom.ts runs as written (Node strips the types; its only import is a type). The select-window geometry of
// capture/overlay.ts and the CPU ratio of backend/system-resources/sample.ts sit inside DOM / node:os code, so they are
// transcribed here with line citations (Lair 657ef63e). Every f64 is printed as its 16 hex digit bit pattern.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const { zoomLayout, stepZoom, sameZoom } = await import(pathToFileURL(join(lair, 'src/desktop/browser/zoom.ts')).href);

const view = new DataView(new ArrayBuffer(8));
const bits = x => { view.setFloat64(0, x); return view.getBigUint64(0).toString(16).padStart(16, '0'); };
const int = x => { if (!Number.isInteger(x)) throw new Error(`not an integer: ${x}`); return String(x === 0 ? 0 : x); };

// src/shared/board-video.ts CAPTURE_MIN_SELECTION, src/capture/overlay.ts:28
const MIN_SELECTION = 4;

// src/capture/overlay.ts:139-142 (scale), :146 (point), :152-155 (rect), :167 (size label), :197-203 (crop on
// pointerup), :206 (record region). The pointer event is given as clientX/clientY.
function select(fw, fh, viewW, viewH, ax, ay, cx, cy) {
  const scaleX = fw / Math.max(1, viewW);
  const scaleY = fh / Math.max(1, viewH);
  const point = (x, y) => ({ x: Math.max(0, Math.min(viewW, x)), y: Math.max(0, Math.min(viewH, y)) });
  const anchor = point(ax, ay);
  const current = point(cx, cy);
  const left = Math.min(anchor.x, current.x);
  const top = Math.min(anchor.y, current.y);
  const r = { x: left, y: top, w: Math.abs(current.x - anchor.x), h: Math.abs(current.y - anchor.y) };
  const size = `${int(Math.round(r.w * scaleX))} ${int(Math.round(r.h * scaleY))}`;
  if (r.w < MIN_SELECTION || r.h < MIN_SELECTION) return `${size} none`;
  const x = Math.min(fw - 1, Math.max(0, Math.round(r.x * scaleX)));
  const y = Math.min(fh - 1, Math.max(0, Math.round(r.y * scaleY)));
  const w = Math.max(1, Math.min(fw - x, Math.round(r.w * scaleX)));
  const h = Math.max(1, Math.min(fh - y, Math.round(r.h * scaleY)));
  const region = [x / fw, y / fh, w / fw, h / fh].map(bits).join(' ');
  return `${size} ${int(x)} ${int(y)} ${int(w)} ${int(h)} ${region}`;
}

// src/capture/overlay.ts:233-236 (grab mode with a preset 0..1 crop)
function grab(fw, fh, crop) {
  const x = Math.min(fw - 1, Math.max(0, Math.round(crop.x * fw)));
  const y = Math.min(fh - 1, Math.max(0, Math.round(crop.y * fh)));
  const w = Math.max(1, Math.min(fw - x, Math.round(crop.w * fw)));
  const h = Math.max(1, Math.min(fh - y, Math.round(crop.h * fh)));
  return [x, y, w, h].map(int).join(' ');
}

// src/backend/system-resources/sample.ts:13-28 (readCpuPercent with cpus() given as two samples of per-core times).
function cpu(seen, before, now) {
  let previousCpu;
  const round1 = value => Math.round(value * 10) / 10;
  function readCpuPercent(cores) {
    let idle = 0;
    let total = 0;
    for (const { times } of cores) {
      idle += times.idle;
      total += times.user + times.nice + times.sys + times.idle + times.irq;
    }
    const before = previousCpu;
    previousCpu = { idle, total };
    if (!before || total <= before.total) return null;
    return round1(Math.min(100, Math.max(0, 100 * (1 - (idle - before.idle) / (total - before.total)))));
  }
  if (seen) readCpuPercent(before);
  const p = readCpuPercent(now);
  return p === null ? 'null' : bits(p);
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const out = [];
for (const cs of cases) {
  switch (cs.p) {
    case 'Z': {
      const z = zoomLayout(cs.width, cs.height, cs.target, cs.user);
      out.push(`${bits(z.viewWidth)} ${int(z.offset)} ${bits(z.factor)} ${int(z.css.width)} ${int(z.css.height)}`);
      break;
    }
    case 'S': out.push(bits(stepZoom(cs.current, cs.step))); break;
    case 'E': out.push(sameZoom(cs.a, cs.b) ? 'true' : 'false'); break;
    case 'P': out.push(select(cs.fw, cs.fh, cs.vw, cs.vh, cs.ax, cs.ay, cs.cx, cs.cy)); break;
    case 'G': out.push(grab(cs.fw, cs.fh, cs.crop)); break;
    case 'C': out.push(cpu(cs.seen, cs.before, cs.now)); break;
    default: throw new Error(`bad case ${cs.p}`);
  }
}
process.stdout.write(out.join('\n') + '\n');
