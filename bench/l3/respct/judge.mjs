import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// Runs the exact Lair lines (src/logic/resource-percents.ts:5-32, sha256-checked by run.py; the type import on
// line 3 is not needed once types are stripped) as a module and prints the cases as JSON [{label, input, expected}].
// Floats travel as their 16 hex digit bit patterns, `-` is null. Known difference (README): NaN / infinite inputs
// are outside the judged domain; cpu / GPU busy values within +-2^52.
const [source, seedText, randomText] = process.argv.slice(2);
const javascript = stripTypeScriptTypes(readFileSync(source, 'utf8'), { mode: 'strip' });
const lair = await import('data:text/javascript,' + encodeURIComponent(javascript));

const view = new DataView(new ArrayBuffer(8));
const bits = x => { view.setFloat64(0, x); return view.getBigUint64(0).toString(16).padStart(16, '0'); };
const wire = x => (x === null ? '-' : bits(x));
const cell = x => (x === null ? '-' : String(x));
const domain = x => {
  if (x !== null && !Number.isFinite(x)) throw new Error('outside the judged domain');
  return x;
};

const cases = [];
const add = (label, fields, expected) => cases.push({ label, input: fields.join('\t'), expected: String(expected) });

function used(label, u, t) {
  const r = lair.usedPercent(domain(u), domain(t));
  if (!(r >= 0 && r <= 100)) throw new Error('used out of range ' + label);
  add(label, ['U', wire(u), wire(t)], bits(r));
}
function disk(label, free, total) {
  const r = lair.diskUsedPercent({ diskFree: domain(free), diskTotal: domain(total) });
  add(label, ['D', wire(free), wire(total)], r === null ? '-' : bits(r));
}
function percents(label, s) {
  for (const x of [s.cpuPercent, s.memoryUsed, s.memoryTotal, s.diskFree, s.diskTotal, ...s.gpus.map(g => g.busyPercent)]) domain(x);
  const summary = { ...s, gpus: s.gpus.map(g => ({ name: 'g', vendor: 'unknown', busyPercent: g.busyPercent, memoryUsed: null, memoryTotal: null, unified: false })) };
  const r = lair.resourcePercents(summary);
  if (lair.memoryPercent(summary) !== lair.usedPercent(s.memoryUsed, s.memoryTotal)) throw new Error('memory');
  if ((lair.primaryGpu(summary) === null) !== (!s.gpuKnown || s.gpus.length === 0)) throw new Error('primary');
  add(label, ['P', wire(s.cpuPercent), wire(s.memoryUsed), wire(s.memoryTotal), s.gpuKnown ? '1' : '0', wire(s.diskFree),
    wire(s.diskTotal), s.gpus.length, ...s.gpus.map(g => wire(g.busyPercent))],
  `${cell(r.cpuPercent)}|${r.memoryPercent}|${cell(r.gpuPercent)}|${cell(r.diskPercent)}`);
}

let seed = Number(seedText) >>> 0;
const rand = () => {
  seed = (seed + 0x6d2b79f5) >>> 0;
  let t = seed;
  t = Math.imul(t ^ (t >>> 15), t | 1);
  t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
const int = n => Math.floor(rand() * n);
const pick = list => list[int(list.length)];

const B52 = 2 ** 52;
// Round edges (JS Math.round: ties toward +inf, 0.49999999999999994 -> 0, -0.4 -> -0) and range ends.
const ROUND = [0, -0, 0.49999999999999994, 0.5, -0.5, -0.49999999999999994, 1.5, 2.5, -2.5, -1.5, -0.4, 0.4, 99.5,
  99.49999999999999, 100, 100.4, 100.5, 150, -1, -150, 5e-324, -5e-324, 1e-300, B52, -B52, B52 - 0.5, -B52 + 0.5,
  2 ** 51 + 0.5, -(2 ** 51) - 0.5, 4503599627370495.5, 12.345, 63.5, 64.5];
const BYTES = [0, -0, 1, -1, 5e-324, 0.5, 1e9, 1.7e10, 3.4e10, 2 ** 53, -(2 ** 53), 1e300, -1e300, 1.7976931348623157e308, 1e-300, 7, 3];
const number = () => (rand() < 0.3 ? pick(BYTES) : rand() < 0.5 ? rand() * 1e12 - 1e11 : int(1e6));
const percent = () => (rand() < 0.4 ? pick(ROUND) : rand() < 0.5 ? rand() * 400 - 150 : (int(4001) - 1000) / 20);
const maybe = f => (rand() < 0.2 ? null : f());

for (const u of BYTES) for (const t of BYTES) used(`used ${u} ${t}`, u, t);
for (let i = 1; i <= 200; i++) used(`used step ${i}`, i * 0.5, 200);
for (const f of [null, ...BYTES]) for (const t of [null, ...BYTES]) disk(`disk ${f} ${t}`, f, t);

const base = { cpuPercent: null, memoryUsed: 0, memoryTotal: 0, gpuKnown: false, gpus: [], diskFree: null, diskTotal: null };
percents('percents empty', base);
for (const x of ROUND) {
  percents(`percents cpu ${x}`, { ...base, cpuPercent: x });
  percents(`percents gpu ${x}`, { ...base, gpuKnown: true, gpus: [{ busyPercent: x }, { busyPercent: 50 }] });
  percents(`percents gpu unknown ${x}`, { ...base, gpuKnown: false, gpus: [{ busyPercent: x }] });
  // memory / disk cells: a used share that lands on x percent.
  percents(`percents memory ${x}`, { ...base, memoryUsed: x, memoryTotal: 100 });
  percents(`percents disk ${x}`, { ...base, diskFree: 100 - x, diskTotal: 100 });
}
percents('percents gpu null first', { ...base, gpuKnown: true, gpus: [{ busyPercent: null }, { busyPercent: 40 }] });
percents('percents gpu known empty', { ...base, gpuKnown: true, gpus: [] });
for (let r = 0; r < Number(randomText); r++) {
  const gpus = Array.from({ length: int(9) }, () => ({ busyPercent: maybe(percent) }));
  percents(`percents random ${r}`, {
    cpuPercent: maybe(percent), memoryUsed: number(), memoryTotal: number(), gpuKnown: rand() < 0.8, gpus,
    diskFree: maybe(number), diskTotal: maybe(number),
  });
  if (r % 4 === 0) used(`used random ${r}`, number(), number());
  if (r % 4 === 1) disk(`disk random ${r}`, maybe(number), maybe(number));
}
process.stdout.write(JSON.stringify(cases));
