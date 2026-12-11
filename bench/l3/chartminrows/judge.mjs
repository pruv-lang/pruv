import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join, posix } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';
import { performance } from 'node:perf_hooks';
import { createContext, SourceTextModule } from 'node:vm';

const pin = 'a72d4253d93aaa32c1b320870041bf4ed9f6e91c';
const entry = 'src/renderer/reply-blocks.ts';
const hashes = {
  [entry]: 'bbffbee1359d8d7201128abc7033797631e502329d6e8afeebe5a4d6bc40c5fa',
  'src/renderer/reply-chart.ts': 'c354351ffdbd9c6604e77645f1820b09f3ddbe7f3c0974a0c827e15a599d5de8',
  'src/shared/i18n/reply-blocks.ts': 'aefd905d10f5d5d383a7d0575f2a6f201502113903f6408ddf96c580abb3143e',
  'src/shared/i18n/core.ts': '10d0125d7a524e699201402cdbf9dac6cf88924d3a93ce4b1c57fa4d5237cda3',
};
const [mode, location, seed, count, ...runners] = process.argv.slice(2);
assert(['git', 'copy'].includes(mode));
const sources = new Map();
for (const [path, sha256] of Object.entries(hashes)) {
  const blob = mode === 'git'
    ? execFileSync('git', ['-C', location, 'show', `${pin}:${path}`])
    : readFileSync(join(location, path));
  assert.equal(createHash('sha256').update(blob).digest('hex'), sha256, path);
  sources.set(path, blob.toString());
}

const source = sources.get(entry);
const threshold = 'Math.ceil(rows.length * 0.8)';
assert.equal(source.split(threshold).length, 2);
let nativeThreshold;
const context = createContext({ lair: { uiLanguage: 'en' }, minimumFilled: rows => nativeThreshold(rows) });
const dependencies = new Map();
const jsModule = (path, ts) => new SourceTextModule(stripTypeScriptTypes(ts), { identifier: path, context });

function link(specifier, importer) {
  const path = posix.join(posix.dirname(importer.identifier), specifier.replace(/\.js$/, '') + '.ts');
  if (!dependencies.has(path)) {
    assert(sources.has(path), path);
    dependencies.set(path, jsModule(path, sources.get(path)));
  }
  return dependencies.get(path);
}

async function load(body) {
  const testModule = jsModule(entry, body + '\nexport { chartData };\n');
  await testModule.link(link);
  await testModule.evaluate();
  return testModule.namespace.chartData;
}

// Synthetic HTML uses only these tags and escaped text. The table fixture exposes
// the same child/text and selector surface used by the pinned chartData function.
const escape = text => String(text).replace(/[&<>]/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;' })[c]);
const decode = text => text.replace(/&(amp|lt|gt);/g, (_, c) => ({ amp: '&', lt: '<', gt: '>' })[c]);
function table(heads, rows) {
  const row = (tag, cells) => '<tr>' + cells.map(value => `<${tag}>${escape(value)}</${tag}>`).join('') + '</tr>';
  const html = '<table>' + (heads ? '<thead>' + row('th', heads) + '</thead>' : '') +
    '<tbody>' + rows.map(cells => row('td', cells)).join('') + '</tbody></table>';
  const section = tag => {
    const content = new RegExp(`<${tag}>(.*?)</${tag}>`, 's').exec(html)?.[1] ?? '';
    return Array.from(content.matchAll(/<tr>(.*?)<\/tr>/gs), ([, text]) => ({
      children: Array.from(text.matchAll(/<(th|td)>(.*?)<\/\1>/gs),
        ([, , value]) => ({ textContent: decode(value) })),
    }));
  };
  const header = section('thead')[0] ?? null;
  const body = section('tbody');
  return {
    querySelector(selector) {
      assert.equal(selector, 'thead tr');
      return header;
    },
    querySelectorAll(selector) {
      assert.equal(selector, 'tbody tr');
      return body;
    },
  };
}

function tableWithCount(rows, count, shift = 0) {
  const labels = Array.from({ length: rows }, (_, n) => String(2020 + n));
  const values = labels.map((_, n) => {
    const slot = (n + rows - shift) % rows;
    return slot < count ? slot * 3 : null;
  });
  const htmlTable = table(['Year', 'A & B'], labels.map((label, n) =>
    [label, values[n] === null ? '' : `${values[n]}kg`]));
  return {
    htmlTable,
    chart: [{ labels, series: [{ name: 'A & B', values }], kind: 'line', ariaLabel: 'Chart of A & B' }],
  };
}

const original = await load(source);
const port = await load(source.replace(threshold, 'minimumFilled(rows.length)'));
const exact = [];
const oneShort = [];
// These thresholds and complete chart expectations are independent of the native expression.
for (const [rows, need] of [[5, 4], [6, 5], [10, 8], [20, 16]]) {
  const accepted = tableWithCount(rows, need, rows - 1);
  const rejected = tableWithCount(rows, need - 1, 1);
  assert.deepEqual(structuredClone(original(accepted.htmlTable)), accepted.chart);
  assert.deepEqual(structuredClone(original(rejected.htmlTable)), []);
  exact.push(accepted.htmlTable);
  oneShort.push(rejected.htmlTable);
}

const outOfRange = [1, 21].map(rows => tableWithCount(rows, rows).htmlTable);
const noHead = table(null, [['x', '1'], ['y', '2']]);
const noSeries = table(['Label'], [['x'], ['y']]);
const mixed = table(['Label', 'Mixed'], [['a', '1%'], ['b', '2kg'], ['c', '3%'], ['d', '4%'], ['e', '5%']]);
const trailing = table(['Label', 'Missing'], [['a', '0'], ['b', '4'], ['c', '8'], ['d', '12'], ['e']]);
const capped = table(
  ['Label', 'Year', 'Historical', 'A', 'B', 'C', 'Group full', 'D', 'E', 'F', 'Global full'],
  Array.from({ length: 5 }, (_, n) => [
    'item ' + n, 2020 + n, 1991 + n, `${n}%`, `${n + 1}%`, `${n + 2}%`, `${n + 3}%`,
    '$' + (n + 1), `${n}kg`, `${n + 1}kg`, `${n}mm`,
  ]),
);
for (const fixture of [...outOfRange, noHead, noSeries, mixed]) {
  assert.deepEqual(structuredClone(original(fixture)), []);
}
assert.deepEqual(structuredClone(original(trailing)), [{
  labels: ['a', 'b', 'c', 'd', 'e'],
  series: [{ name: 'Missing', values: [0, 4, 8, 12, null] }],
  kind: 'bar', ariaLabel: 'Chart of Missing',
}]);
assert.deepEqual(structuredClone(original(capped)).map(chart => chart.series.map(s => s.name)),
  [['A', 'B', 'C'], ['D'], ['E', 'F']]);

const fixed = [...exact, ...oneShort, ...outOfRange, noHead, noSeries, mixed, trailing, capped];
for (let rows = 2; rows <= 20; rows++) {
  for (let populated = 0; populated <= rows; populated++) {
    for (let shift = 0; shift < rows; shift++) {
      fixed.push(tableWithCount(rows, populated, shift).htmlTable);
    }
  }
}

let state = Number(seed) >>> 0;
function next() {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return state >>> 16;
}
const units = ['%', 'kg', '', 'mm', '℃'];
const cases = fixed.concat(Array.from({ length: Number(count) }, () => {
  const rows = 2 + next() % 19;
  const width = 1 + next() % 9;
  const schema = Array.from({ length: width }, (_, n) => ({
    head: `Series ${n}${n % 3 === 0 ? ' (measure)' : ''}`,
    unit: units[next() % units.length],
    missing: next() % 7,
  }));
  const ordered = next() % 2 === 0;
  const body = Array.from({ length: rows }, (_, n) => {
    const values = schema.map(({ unit, missing }, col) => {
      const roll = next() % 20;
      if (roll < missing) return roll % 2 === 0 ? '' : '—';
      const value = n === 0 ? 0 : n * (col + 1) - (next() % 20);
      return `${value}${roll === 19 ? 'g' : unit}`;
    });
    if (next() % 11 === 0) values.pop();
    return [ordered ? 2000 + n : `part ${n}`, ...values];
  });
  return table(['Label', ...schema.map(col => col.head)], body);
}));

const start = performance.now();
const expected = cases.map(fixture => original(fixture));
console.log(`Original JS host: ${(performance.now() - start).toFixed(2)} ms on prepared HTML table fixtures`);
const inputs = [];
nativeThreshold = rows => {
  assert(rows >= 2 && rows <= 20);
  inputs.push(rows);
  return Math.ceil(rows * 0.8);
};
cases.forEach((fixture, n) => assert.deepEqual(port(fixture), expected[n], `traced table ${n}`));

const domain = Array.from({ length: 19 }, (_, n) => n + 2);
const payload = [...domain, ...inputs].join('\n') + '\n';
for (const [index, runner] of runners.entries()) {
  const values = execFileSync(runner, { input: payload, encoding: 'utf8', maxBuffer: 16 * 1024 * 1024 })
    .trim().split('\n').map(Number);
  assert.equal(values.length, domain.length + inputs.length);
  const least = rows => {
    let count = 0;
    while (5 * count < 4 * rows) count++;
    return count;
  };
  domain.forEach((rows, n) => assert.equal(values[n], least(rows), `row domain ${rows}`));
  let cursor = 0;
  nativeThreshold = rows => {
    assert.equal(rows, inputs[cursor], `call ${cursor}`);
    const value = values[domain.length + cursor++];
    assert.equal(value, values[rows - 2], `result for ${rows} rows`);
    return value;
  };
  cases.forEach((fixture, n) => assert.deepEqual(port(fixture), expected[n], `table ${n}`));
  assert.equal(cursor, inputs.length);
  console.log(`${['hand', 'rust', 'llvm'][index]}: ${cases.length} full chart results, ${cursor} thresholds and ${domain.length} domain values matched`);
}

const nonNullCount = 'values.filter(v => v !== null).length';
const mutants = [
  ['rounded down', source.replace(threshold, 'Math.floor(rows.length * 0.8)'), oneShort[1]],
  ['exact threshold rejected', source.replace(`${nonNullCount} <`, `${nonNullCount} <=`), exact[0]],
  ['zero excluded', source.replace(nonNullCount, 'values.filter(Boolean).length'), exact[0]],
];
for (const [name, body, witness] of mutants) {
  const mutant = await load(body);
  assert.notDeepEqual(mutant(witness), original(witness), name);
  console.log(`Killed ${name}`);
}
console.log(`Checked full SHA-256 pins for all 4 blobs (${mode}); seed ${seed}; ${fixed.length} fixed + ${count} seeded`);
