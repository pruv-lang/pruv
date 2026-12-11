import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';

const revision = 'a72d4253d93aaa32c1b320870041bf4ed9f6e91c';
const source = 'src/desktop/browser/page-access.ts';
const pin = 'affff3908827905652aeb6d1f6b54d895b70f859b442a91fb41440950bbe653e';
const [mode, location, seedArg, countArg, rust, llvm] = process.argv.slice(2);
function read(path) {
  return mode === 'copy' ? readFileSync(join(location, path)) :
    execFileSync('git', ['-C', location, 'show', `${revision}:${path}`]);
}
const blob = read(source);
assert.equal(createHash('sha256').update(blob).digest('hex'), pin);
console.log(`${mode} pin ${revision}:${source} SHA-256 ${pin}`);
if (!rust) process.exit(0);

const requireTs = createRequire(import.meta.url);
const ts = requireTs(process.env.GROK_TS_TRANSPILER || 'typescript');
function moduleOf(input, imports = {}) {
  const { outputText } = ts.transpileModule(input, {
    compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
  });
  const exports = {};
  new Function('exports', 'require', outputText)(exports, name => {
    assert.ok(Object.hasOwn(imports, name), `unexpected import: ${name}`);
    return imports[name];
  });
  return exports;
}

const captcha = moduleOf(read('src/desktop/browser/captcha.ts').toString());
const { pageAccessOf } = moduleOf(blob.toString(), { './captcha': captcha });
const bound = 'Math.min(frames.length, 20)';
const challenge = 'https://www.google.com/recaptcha/synthetic-test';

function documentFixture(count, omitSrc = false) {
  return Array.from({ length: count }, (_, id) => ({
    id, kind: 'small', src: omitSrc && id % 4 === 0 ? undefined : `https://frames.invalid/${id}`,
  }));
}
function challengeAt(count, index, omitSrc = false) {
  const frames = documentFixture(count, omitSrc);
  const row = frames.filter(frame => frame.src)[index];
  row.kind = 'cover';
  row.src = challenge;
  return frames;
}
const covers = documentFixture(7);
for (let i = 1; i <= 4; i++) covers[i].kind = 'cover';
covers[4].src = challenge;
const mixed = documentFixture(8);
['small', 'hidden', 'none', 'opacity', 'occluded', 'cover', 'small', 'cover'].forEach((kind, i) => {
  mixed[i].kind = kind;
});
mixed[5].src = challenge;
const fixed = [
  ...[0, 1, 19, 20, 21].map(count => ({ name: `count-${count}`, frames: documentFixture(count) })),
  { name: 'challenge-index-19', frames: challengeAt(21, 19), verdict: 'challenge' },
  { name: 'challenge-index-20', frames: challengeAt(21, 20), verdict: undefined },
  { name: 'no-src-interspersed', frames: challengeAt(28, 19, true), verdict: 'challenge' },
  { name: 'style-and-hit', frames: mixed, verdict: 'challenge' },
  { name: 'fourth-after-three-covers', frames: covers, verdict: undefined },
  { name: 'long-raw-body', frames: documentFixture(21), body: 'Access denied Reference #',
    raw: ['x'.repeat(11000), 'y'.repeat(11000)], verdict: undefined },
  { name: 'short-denied', frames: documentFixture(21), body: 'Access denied Reference #',
    verdict: 'blocked' },
  { name: 'network-document', frames: documentFixture(21), records: {
    docLoaderId: 'loader', net: [{ type: 'Document', loaderId: 'loader', main: true, status: 429, n: 1 }],
  }, verdict: 'rate_limited' },
];

let seed = Number(seedArg);
function pick(n) {
  seed ^= seed << 13;
  seed ^= seed >>> 17;
  seed ^= seed << 5;
  return (seed >>> 0) % n;
}
const kinds = ['small', 'small', 'small', 'hidden', 'none', 'opacity', 'occluded', 'cover'];
const bodies = ['', 'access denied ref:', 'access denied', 'Please sign in to continue', 'normal document'];
const fixtures = [...fixed];
for (let i = 0; i < Number(countArg); i++) {
  const frames = documentFixture(pick(44), pick(2) === 1);
  for (const row of frames) {
    row.kind = kinds[pick(kinds.length)];
    if (row.src && pick(12) === 0) row.src = challenge;
  }
  fixtures.push({ name: `seeded-${i}`, frames, body: bodies[pick(bodies.length)] });
}

const compiled = new Map();
async function observe(fixture, limitExpression) {
  const calls = [];
  const candidates = fixture.frames.filter(row => row.src).map(row => ({
    id: row.id, kind: row.kind, src: row.src,
    getBoundingClientRect() {
      calls.push(['rect', row.id]);
      return row.kind === 'small' ? { width: 10, height: 10, left: 0, top: 0 } :
        { width: 900, height: 700, left: row.id - 30, top: 20 };
    },
  }));
  const bodyText = fixture.body ?? 'Ordinary page';
  const rawNodes = fixture.raw ?? [bodyText];
  const body = { get innerText() { calls.push(['innerText']); return bodyText; } };
  let current;
  const document = {
    body,
    createTreeWalker(target, filter) {
      assert.equal(target, body);
      assert.equal(filter, 4);
      let index = 0;
      return { nextNode: () => index < rawNodes.length ? { nodeValue: rawNodes[index++] } : null };
    },
    querySelectorAll(selector) {
      calls.push(['query', selector]);
      assert.equal(selector, 'iframe[src]');
      return new Proxy(candidates, {
        get(target, key, receiver) {
          if (/^\d+$/.test(String(key))) {
            current = target[key];
            calls.push(['index', Number(key), current.id]);
          }
          return Reflect.get(target, key, receiver);
        },
      });
    },
    elementFromPoint(x, y) {
      calls.push(['hit', current.id, x, y]);
      return current.kind === 'occluded' ? null : current;
    },
  };
  function getComputedStyle(frame) {
    calls.push(['style', frame.id]);
    return {
      display: frame.kind === 'none' ? 'none' : 'block',
      visibility: frame.kind === 'hidden' ? 'hidden' : 'visible',
      opacity: frame.kind === 'opacity' ? '0' : '1',
    };
  }
  let raw;
  const verdict = await pageAccessOf({
    records: fixture.records,
    async evaluate(expression) {
      if (limitExpression) {
        assert.equal(expression.split(bound).length, 2);
        expression = expression.replace(bound, limitExpression(candidates.length));
      }
      let evaluate = compiled.get(expression);
      if (!evaluate) {
        evaluate = new Function('document', 'getComputedStyle', 'NodeFilter', 'innerWidth', 'innerHeight',
          `return ${expression};`);
        compiled.set(expression, evaluate);
      }
      raw = evaluate(document, getComputedStyle, { SHOW_TEXT: 4 }, 1000, 800);
      return raw;
    },
  });
  assert.ok(raw, `probe did not run to completion: ${fixture.name}`);
  return { raw, verdict, calls };
}

const oracle = [];
for (const fixture of fixtures) {
  const observed = await observe(fixture);
  if (Object.hasOwn(fixture, 'verdict')) assert.equal(observed.verdict, fixture.verdict, fixture.name);
  oracle.push(observed);
}
const fixedResult = name => oracle[fixtures.findIndex(fixture => fixture.name === name)];
const indexReads = result => result.calls.filter(([method]) => method === 'index');
const hitTests = result => result.calls.filter(([method]) => method === 'hit');
for (const count of [0, 1, 19, 20, 21]) {
  assert.equal(indexReads(fixedResult(`count-${count}`)).length, Math.min(20, count));
}
assert.deepEqual(indexReads(fixedResult('fourth-after-three-covers')).map(row => row[1]), [0, 1, 2, 3]);
assert.deepEqual(hitTests(fixedResult('style-and-hit')).map(row => row[1]), [4, 5, 7]);
assert.ok(!fixedResult('long-raw-body').calls.some(([method]) => method === 'innerText'));

const counts = [...new Set(fixtures.map(({ frames }) => frames.filter(row => row.src).length))]
  .map(BigInt).concat([2n ** 53n, 2n ** 64n - 1n]);
const payload = counts.join('\n') + '\n';
for (const [lane, exe, select] of [['hand', rust, 'hand'], ['Rust', rust, 'gen'], ['LLVM', llvm, 'gen']]) {
  const values = execFileSync(exe, ['cases', select], { input: payload, encoding: 'utf8' }).trimEnd().split('\n');
  assert.equal(values.length, counts.length);
  const lookup = new Map();
  counts.forEach((count, i) => {
    assert.equal(values[i], String(count < 20n ? count : 20n), `${lane}: count ${count}`);
    lookup.set(Number(count), values[i]);
  });
  for (const [i, fixture] of fixtures.entries()) {
    assert.deepEqual(await observe(fixture, count => {
      assert.ok(lookup.has(count), `unprepared count ${count}`);
      return lookup.get(count);
    }), oracle[i], `${lane}: ${fixture.name}`);
  }
  console.log(`${lane}: ${fixtures.length} complete traces, ${counts.length} exact counts, zero differences`);
}
for (const [name, mutant, witness] of [
  ['bound-19', 'Math.min(frames.length, 19)', 'challenge-index-19'],
  ['bound-21', 'Math.min(frames.length, 21)', 'challenge-index-20'],
  ['count-covers', 'frames.length && covers.length < 20 ? frames.length : 0', 'challenge-index-20'],
]) {
  const i = fixtures.findIndex(fixture => fixture.name === witness);
  assert.notDeepEqual(await observe(fixtures[i], () => `(${mutant})`), oracle[i], name);
  console.log(`mutant ${name}: killed by ${witness}`);
}
console.log(`seed ${seedArg}; ${fixed.length} fixed + ${countArg} seeded; ` +
  `${oracle.reduce((sum, result) => sum + indexReads(result).length, 0)} host index reads; ` +
  `${oracle.reduce((sum, result) => sum + hitTests(result).length, 0)} host hit tests`);
