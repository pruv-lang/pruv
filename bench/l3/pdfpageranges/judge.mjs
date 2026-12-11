import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync, statSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const revision = 'bdec96293d22c7dbe69f647d5186e995d2643cc8';
const sourcePath = 'src/documents/pdf.ts';
const sourceHash = '3b2b67d2cfceff9d174044b0e1ad46ff4a7cb2bb48d73bf98c29ea7dd7744984';
const [mode, location, seedText, countText] = process.argv.slice(2);
assert.ok(mode === 'git' || mode === 'copy');
const source = mode === 'git'
  ? execFileSync('git', ['-C', location, 'show', `${revision}:${sourcePath}`])
  : readFileSync(statSync(location).isDirectory() ? join(location, sourcePath) : location);
assert.equal(createHash('sha256').update(source).digest('hex'), sourceHash, `full blob ${sourcePath}`);
const declaration = source.toString('utf8').split('\n').slice(71, 81).join('\n');
assert.ok(declaration.startsWith('const rangeText = (pages: number[]): string => {'));
assert.ok(declaration.endsWith('\n};'));
const rangeText = Function(`${stripTypeScriptTypes(declaration)}\nreturn rangeText;`)();

const maxPage = Number.MAX_SAFE_INTEGER;
const fixed = [
  ['empty', [], ''],
  ['singleton', [7], '7쪽'],
  ['mixed-runs', [1, 2, 3, 6, 8, 9], '1~3쪽, 6쪽, 8~9쪽'],
  ['duplicates-and-decrease', [3, 2, 2, 3], '3쪽, 2쪽, 2~3쪽'],
  ['one-page-gap', [1, 3], '1쪽, 3쪽'],
  ['all-equal', [9, 9, 9], '9쪽, 9쪽, 9쪽'],
  ['descending', [3, 2, 1], '3쪽, 2쪽, 1쪽'],
  ['digits-1-to-2', [9, 10], '9~10쪽'],
  ['digits-2-to-3', [98, 99, 100, 102], '98~100쪽, 102쪽'],
  ['digits-15-to-16', [999999999999999, 1000000000000000], '999999999999999~1000000000000000쪽'],
  ['maximum', [maxPage], '9007199254740991쪽'],
  ['maximum-run', [maxPage - 2, maxPage - 1, maxPage], '9007199254740989~9007199254740991쪽'],
  ['repeat-maximum', [maxPage, maxPage, 1, 2], '9007199254740991쪽, 9007199254740991쪽, 1~2쪽'],
];
for (const [name, pages, expected] of fixed) {
  assert.equal(rangeText(pages), expected, name);
}

let state = Number(seedText) >>> 0;
const count = Number(countText);
assert.ok(state !== 0 && Number.isSafeInteger(count) && count >= 0);
function random() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}

function randomPage() {
  return Math.max(1, (random() & 0x1fffff) * 0x100000000 + random());
}

function generated(index) {
  const length = random() % 129;
  const pattern = index % 6;
  let page = Math.max(1, 10 ** (random() % 16) - random() % 12);
  const pages = [];
  for (let j = 0; j < length; j += 1) {
    switch (pattern) {
      case 0: page += 1; break;
      case 1: page += 2 + random() % 23; break;
      case 2: page += random() % 4 === 0 ? 2 + random() % 23 : 1; break;
      case 3: page = Math.max(1, page + random() % 7 - 3); break;
      case 4: page = randomPage(); break;
      case 5: {
        const step = random() % 5;
        page = j === 0 || step === 0 ? maxPage - random() % 10 : Math.min(maxPage, page + step - 1);
        break;
      }
    }
    pages.push(page);
  }
  return [`generated-${index}`, pages];
}

function judgeCase([name, pages]) {
  assert.ok(pages.every(page => Number.isSafeInteger(page) && page > 0), name);
  return { name, wire: pages.join(' '), expected: rangeText(pages) };
}

function fixture(runs, runLength) {
  const pages = [];
  let page = 990;
  for (let run = 0; run < runs; run += 1) {
    for (let offset = 0; offset < runLength; offset += 1) pages.push(page++);
    page += 1;
  }
  return [`${runs}-runs-of-${runLength}`, pages];
}

const cells = [fixture(1, 2), fixture(1, 64), fixture(64, 2), fixture(64, 64)].map(judgeCase);
const cases = [...fixed.map(judgeCase), ...cells, ...Array.from({ length: count }, (_, i) => judgeCase(generated(i)))];
process.stdout.write(JSON.stringify({ revision, sourcePath, sourceHash, fixed: fixed.length + cells.length,
  generated: count, cases, cells }));
