import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { runInNewContext } from 'node:vm';

const [pinPath, copy, casesPath] = process.argv.slice(2);
const pin = JSON.parse(readFileSync(pinPath, 'utf8'));
for (const [path, ranges] of Object.entries(pin)) {
  const actual = readFileSync(copy + '/' + path, 'utf8').split(/\r?\n/);
  for (const [range, lines] of Object.entries(ranges)) {
    const [first, last] = range.split(':').map(Number);
    assert.equal(lines.length, last - first + 1);
    lines.forEach((line, offset) =>
      assert.equal(actual[first + offset - 1], line, `${path}:${first + offset}`));
  }
}

const runner = pin['src/renderer/guide-runner.ts'];
const targets = pin['src/shared/guide-targets.ts'];
const range = key => runner[key].join('\n');
const [declaration, ...tableLines] = targets['15:38'];
assert.equal(declaration, 'export const GUIDE_TARGETS = {');
assert.equal(tableLines.pop(), '} as const satisfies Record<string, GuideTarget>;');
const table = '{\n' + tableLines.join('\n') + '\n}';
const limits = targets['42:43'].join('\n').replaceAll('export const ', 'const ');
const make = runInNewContext(stripTypeScriptTypes(`(function (window) {
  const GUIDE_TARGETS = ${table};
  ${limits}
  const t = (key, args) => ({key, args});
  const fail = (status, detail) => ({status, ...detail});
  ${range('41:41')}
  ${range('44:59')}
  ${range('97:97')}
  ${range('109:117')}
  return {bad, parseSteps, inWindow, inView, targetIds: Object.keys(GUIDE_TARGETS)};
})`));

const parse = (oracle, steps) => oracle.parseSteps(JSON.stringify(steps));
const verdict = result => {
  if (Array.isArray(result)) return Object.hasOwn(result[0], 'text') ? 'WithText' : 'WithoutText';
  assert.equal(result.status, 'failed');
  if (result.key === 'guide.error.invalid') return 'Bad';
  assert.equal(result.key, 'guide.error.unknownTarget');
  return 'UnknownTarget';
};

// Synthetic rects use the port's signed extents and binary64 operation order.
const domRect = ([left, top, width, height]) => ({
  left, top, width, height,
  get right() { return this.left + this.width; },
  get bottom() { return this.top + this.height; },
});

function inside(x, y, {left, top, right, bottom}) {
  return left <= x && x <= right && top <= y && y <= bottom;
}

function judge({op, args}) {
  const [a, b, w, h] = args;
  const oracle = make({innerWidth: w, innerHeight: h});
  switch (op) {
    case 'B': {
      const bad = oracle.bad();
      assert.equal(verdict(bad), 'Bad');
      return bad.args.max;
    }
    case 'S': return verdict(parse(oracle, [a]));
    case 'C': return Number(Array.isArray(parse(oracle, Array.from({length: a},
      () => ({target: oracle.targetIds[0]})))));
    case 'W': return Number(oracle.inWindow(domRect(a)));
    case 'V': {
      const rect = domRect(a);
      const bounds = b === null ? null : domRect(b);
      const clip = bounds && {getBoundingClientRect: () => bounds};
      const pinned = oracle.inView(rect, clip);
      const x = rect.left + rect.width / 2;
      const y = rect.top + rect.height / 2;
      const spec = inside(x, y, {left: 0, top: 0, right: w, bottom: h})
        && (bounds === null || inside(x, y, bounds));
      return [Number(pinned), Number(spec)];
    }
    default: throw new Error(op);
  }
}

for (const item of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  const result = judge(item);
  console.log(Array.isArray(result) ? result.join('\t') : result);
}
