import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';

const blob = readFileSync(process.argv[2], 'utf8');
const source = blob.match(/^function sync\(v: Viewer\) \{[\s\S]*?^\}/m)?.[0];
assert.ok(source, 'sync declaration missing');
const js = source.replace('(v: Viewer)', '(v)').replace(' as const', '').replace(' as HTMLButtonElement', '');
const compile = body => vm.runInNewContext(`(${body})`, {
  current: v => v.items[v.index],
  t: (key, { n, total }) => {
    assert.equal(key, 'imageViewer.position');
    return `${n}/${total}`;
  },
});
const sync = compile(js);
const zoom = ['out', 'in', 'fit', 'actual'];

function project(fn, input, prior) {
  const [index, total, download, copy, shown, copying, hasFailed] = input;
  const navWrites = [];
  const control = (initial, name) => new Proxy(initial, {
    set(target, key, value) {
      if (key === 'disabled' && (name === 'prev' || name === 'next')) navWrites.push(name);
      if (key === 'textContent') navWrites.push('ordinal');
      target[key] = value;
      return true;
    },
  });
  const buttons = {
    prev: control({ hidden: total > 1, disabled: prior[0] }, 'prev'),
    next: control({ hidden: total > 1, disabled: prior[1] }, 'next'),
    download: { hidden: download },
    copy: { hidden: copy, disabled: shown === 'original' && !copying },
    ...Object.fromEntries(zoom.map(key => [key, { disabled: shown !== 'none' }])),
  };
  const count = control({ hidden: total > 1, textContent: prior[2] }, 'count');
  const failedDownload = hasFailed ? { hidden: download } : null;
  const state = {
    index, shown, copying, buttons, count,
    items: Array.from({ length: total }, (_, i) => i === index ? { label: 'selected', download, copy } : null),
    root: { setAttribute(key, label) {
      assert.equal(key, 'aria-label');
      assert.equal(label, 'selected');
    } },
    failed: { querySelector(key) {
      assert.equal(key, 'button');
      return failedDownload;
    } },
    doc: { activeElement: null },
  };
  fn(state);
  return {
    snapshot: [
      count.hidden, buttons.prev.hidden, buttons.next.hidden,
      buttons.prev.disabled, buttons.next.disabled, count.textContent,
      buttons.download.hidden, failedDownload?.hidden ?? '-', buttons.copy.hidden, buttons.copy.disabled,
      ...zoom.map(key => buttons[key].disabled),
      navWrites.join(',') || '-',
    ],
    prior: [buttons.prev.disabled, buttons.next.disabled, count.textContent],
  };
}

const cases = [
  [0, 4, true, true, 'thumb', false, true],
  [1, 4, true, true, 'original', false, true],
  [1, 4, true, true, 'original', true, true],
  [1, 4, true, true, 'original', false, true],
  [0, 1, false, false, 'none', false, false],
  [3, 4, false, true, 'none', false, true],
  [0, 2, true, false, 'original', false, true],
  [0, 1, false, false, 'original', false, true],
  [1, 2, true, true, 'thumb', true, false],
];
const mutants = {
  swappedEndpoints: js.replace('v.index <= 0', 'v.index >= total - 1')
    .replace('next.disabled = v.index >= total - 1', 'next.disabled = v.index <= 0'),
  lastOffByOne: js.replace('v.index >= total - 1', 'v.index >= total'),
  thumbEnablesCopy: js.replace("v.shown !== 'original' || v.copying", "v.shown === 'none' || v.copying"),
  writesOnSingleton: js.replace('if (multi)', 'if (total >= 1)'),
  hiddenDisabled: js.replace('v.buttons.copy.hidden = !item.copy', 'v.buttons.copy.disabled = !item.copy'),
};
const initial = input => [input[0] !== 0, input[0] !== input[1] - 1, 'stale'];
const pack = row => row.map(x => typeof x === 'boolean' ? Number(x) : x).join(' ');
for (const [name, body] of Object.entries(mutants)) {
  assert.notEqual(body, js, name);
  const fn = compile(body);
  const witness = cases.findIndex(input => {
    const prior = initial(input);
    return pack(project(fn, input, prior).snapshot) !== pack(project(sync, input, prior).snapshot);
  });
  assert.ok(witness >= 0, `surviving mutant: ${name}`);
  console.error(`KILL ${name} fixed=${witness}`);
}

function emit(input, prior) {
  const result = project(sync, input, prior);
  console.log(`${pack([...input, ...prior])}\t${pack(result.snapshot)}`);
  return result.prior;
}
let prior;
for (const [i, input] of cases.entries()) {
  prior = emit(input, [4, 5, 7, 8].includes(i) ? prior : initial(input));
}

let seed = 0x41484c01;
function next() {
  seed ^= seed << 13;
  seed ^= seed >>> 17;
  seed ^= seed << 5;
  return seed >>> 0;
}
const shownStates = ['none', 'thumb', 'original'];
for (let i = 0; i < 20000; i++) {
  const total = 1 + next() % 75;
  const flags = next();
  const input = [
    next() % total, total, Boolean(flags & 1), Boolean(flags & 2),
    shownStates[next() % shownStates.length], Boolean(flags & 4), Boolean(flags & 8),
  ];
  prior = emit(input, i % 8 === 0 ? initial(input) : prior);
}
console.error(`seed=0x41484c01 fixed=${cases.length} seeded=20000 mutants=5`);
