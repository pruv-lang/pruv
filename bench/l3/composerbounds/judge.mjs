import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join } from 'node:path';

const PIN = 'fc7754176';
const PATH = 'src/renderer/composer-resize.ts';
const HASH = 'a56c8cb9a83f803f7a708cb8dece2dacaac1cb77116cd2f0eb728122f5e9bc84';
const [copy, seed, count] = process.argv.slice(2);
const blob = copy ? readFileSync(join(copy, PATH)) : execFileSync('git', [
  '-C', process.env.LAIR_REPO ?? join(homedir(), 'Projects/lair'), 'show', PIN + ':' + PATH,
]);
const sha = createHash('sha256').update(blob).digest('hex');
if (sha !== HASH) throw new Error(`Wrong whole-file SHA-256 for ${PATH}: ${sha}`);

const lines = blob.toString('utf8').split('\n');
const cut = [[15, 15], [20, 20], [23, 24], [99, 117], [124, 124]]
  .map(([first, last]) => lines.slice(first - 1, last).join('\n')).join('\n');
let view, area;
const oracle = new Function('document', 'getComputedStyle', stripTypeScriptTypes(cut) + `
  return {
    layout(promptNode, mainNode, min) {
      prompt = promptNode;
      main = mainNode;
      return layoutBounds(min);
    },
    clampTo,
  };
`)({
  getElementById(id) {
    if (id !== 'view-container') throw new Error(`Unexpected ID: ${id}`);
    return view;
  },
}, element => {
  if (element !== area) throw new Error('Unexpected element for computed style');
  return element.style;
});

const data = [];
const buf = Buffer.alloc(8);
function bits(value) {
  buf.writeDoubleBE(value);
  return buf.toString('hex');
}

const number = value => Object.is(value, -0) ? '-0' : String(value);
const browser = {
  hasPrompt: true, hasMain: true, min: 32, mainHeight: 480, mainBottom: 480,
  textarea: 100, hasArea: true, areaTop: 100, areaBottom: 500, margin: '0.5px',
  hasView: true, viewTop: 99, viewHeight: 260, request: 90.5,
};

function add(label, overrides, fixed) {
  const input = { ...browser, ...overrides };
  const {
    hasPrompt, hasMain, min, mainHeight, mainBottom, textarea,
    hasArea, areaTop, areaBottom, margin, hasView, viewTop, viewHeight, request,
  } = input;
  area = hasArea ? {
    style: { marginBottom: margin },
    getBoundingClientRect: () => ({ top: areaTop, bottom: areaBottom }),
  } : null;
  view = hasView ? {
    clientHeight: viewHeight,
    getBoundingClientRect: () => ({ top: viewTop }),
  } : null;
  const promptNode = hasPrompt ? {
    offsetHeight: textarea,
    closest(selector) {
      if (selector !== '#input-area') throw new Error(`Unexpected selector: ${selector}`);
      return area;
    },
  } : null;
  const mainNode = hasMain ? {
    getBoundingClientRect: () => ({ height: mainHeight, bottom: mainBottom }),
  } : null;
  const bounds = oracle.layout(promptNode, mainNode, min);
  const observed = bounds === null ? [] : [bounds.min, bounds.max, oracle.clampTo(request, bounds)];
  if (fixed !== undefined && JSON.stringify(observed) !== JSON.stringify(fixed)) {
    throw new Error(`Bad oracle witness ${label}: ${observed} vs ${fixed}`);
  }

  const fields = [Number(hasPrompt), Number(hasMain), min, mainHeight, mainBottom, textarea,
    Number(hasArea), areaTop, areaBottom, Number.parseFloat(margin), Number(hasView), viewTop,
    viewHeight, request];
  const expected = bounds === null ? 'none' : observed.map(bits).join(' ');
  data.push({ label, input: fields.map(number).join(' '), expected });
}

add('view-above', {}, [32, 139, 91]);
add('same-top', { viewTop: 100 }, [32, 79, 79]);
add('view-below', { viewTop: 100.125 }, [32, 79, 79]);
add('no-prompt', { hasPrompt: false }, []);
add('no-main', { hasMain: false }, []);
add('zero-min', { min: 0 }, []);
add('zero-main-height', { mainHeight: 0 }, []);
add('negative-zero-main-height', { mainHeight: -0 }, []);
add('no-area', { hasArea: false }, [32, 100, 91]);
add('no-area-zero-textarea', { hasArea: false, textarea: 0 }, [32, 32, 32]);
add('no-view', { hasView: false }, [32, 79, 79]);
add('nonnumeric-margin', { margin: 'auto' }, [32, 140, 91]);
add('negative-margin', { margin: '-4.5px' }, [32, 144, 91]);
add('negative-zero-margin', { margin: '-0px' }, [32, 140, 91]);
add('view-199', { viewHeight: 199 }, [32, 78, 78]);
add('view-200', { viewHeight: 200 }, [32, 79, 79]);
add('view-201', { viewHeight: 201 }, [32, 80, 80]);
add('min-dominates', { min: 100, viewTop: 100 }, [100, 100, 100]);
add('request-under', { request: -12.75 }, [32, 139, 32]);
add('request-over', { request: 158.99 }, [32, 139, 139]);
add('request-just-below-half', { request: 90.49999999999999 }, [32, 139, 90]);
add('request-just-above-half', { request: 90.50000000000001 }, [32, 139, 91]);
add('positive-slack', { mainBottom: 532.375, hasView: false, margin: '-2.5px' }, [32, 134, 91]);
add('fractional-top', { areaTop: 100.125, viewTop: 100.0625 }, [32, 139, 91]);

for (const [label, value, min, max, expected] of [
  ['drag-tie', 72.5, 32, 100, 73],
  ['drag-under', -18.25, 32, 100, 32],
  ['drag-over', 150.125, 32, 100, 100],
  ['drag-single-height', 150.125, 64, 64, 64],
]) {
  const actual = oracle.clampTo(value, { min, max });
  if (actual !== expected) throw new Error(`Bad clamp witness ${label}: ${actual} vs ${expected}`);
  data.push({ label, input: ['drag', value, min, max].join(' '), expected: bits(actual) });
}

let state = Number(seed) >>> 0;
function pick(n) {
  state = (Math.imul(1664525, state) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}
const frac = () => (pick(16) - 8) / 16;
for (let i = 0; i < Number(count); i++) {
  const min = 24 + pick(33);
  const textarea = min + pick(421);
  const areaTop = 96 + pick(641) + frac();
  const areaBottom = areaTop + textarea + 18 + pick(121) + frac();
  const mainBottom = areaBottom + pick(241) - 120 + frac();
  const relation = pick(4);
  const distance = (1 + pick(121)) / 8;
  add(`seed-${i}`, {
    hasPrompt: pick(20) > 0,
    hasMain: pick(20) > 0,
    min: pick(20) > 0 ? min : 0,
    mainHeight: pick(20) > 0 ? mainBottom - frac() : 0,
    mainBottom,
    textarea,
    hasArea: pick(12) > 0,
    areaTop,
    areaBottom,
    margin: pick(10) > 0 ? `${pick(641) / 16 - 16}px` : 'auto',
    hasView: pick(12) > 0,
    viewTop: areaTop + [0, distance, -distance, -distance][relation],
    viewHeight: pick(5) > 0 ? 160 + pick(481) : [199, 200, 201][pick(3)],
    request: textarea + pick(481) - 240 + frac(),
  });
}

console.log(JSON.stringify(data));
