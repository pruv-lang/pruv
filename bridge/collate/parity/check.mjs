// Portable oracle. The order file contains one JSON line per sensitivity and numeric mode.
import { createHash } from 'node:crypto';
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const read = path => JSON.parse(readFileSync(path, 'utf8'));
const runtime = process.versions.electron ? 'electron' : 'node';
const known = read(new URL('./known_diffs.json', import.meta.url));
for (const row of [...known.out_of_domain, ...known.accepted]) {
  assert.ok(typeof row.reason === 'string' && row.reason.trim());
}

function sorted(input, compare, unstable = false) {
  return Array.from(input.keys()).sort((i, j) =>
    compare(input[i], input[j]) || (unstable ? j - i : 0));
}

function moved(a, b) {
  assert.equal(a.length, b.length);
  let count = 0;
  for (let i = 0; i < a.length; i++) count += Number(a[i] !== b[i]);
  return count;
}

export function check(input, bucket, numeric, base, [order, signs], mutants) {
  const sensitivity = base ? 'base' : 'variant';
  const en = new Intl.Collator('en', { numeric, sensitivity });
  const options = en.resolvedOptions();
  const required = { locale: 'en', usage: 'sort', sensitivity,
    ignorePunctuation: false, caseFirst: 'false', numeric };
  for (const [key, value] of Object.entries(required)) assert.equal(options[key], value, key);
  const n = input.length;
  const fixed = bucket === 'fixed';
  assert.equal(order.length, n);
  assert.equal(signs.length, fixed ? n * n : 2 * (n - 1));
  const seen = new Uint8Array(n);
  for (const i of order) {
    assert.ok(Number.isInteger(i) && seen[i] === 0);
    seen[i] = 1;
  }

  // Fingerprint every differing direction and displaced rank in the deterministic
  // scalar sweep. Changing a single endpoint or sign invalidates the exception.
  const compare = en.compare;
  function verify(cmp, expected) {
    const samples = [];
    const diff = createHash('sha256');
    let offset = 0, pairs = 0;
    function pair(i, j) {
      const rust = signs.charCodeAt(offset++) - 49;
      const intl = Math.sign(cmp(input[i], input[j]));
      if (rust !== intl) {
        pairs++;
        diff.update(JSON.stringify([input[i], input[j], rust, intl]));
        if (samples.length < 8) samples.push({ i, j, a: input[i].slice(-80),
          b: input[j].slice(-80), rust, intl });
      }
    }
    if (fixed) {
      for (let i = 0; i < n; i++) for (let j = 0; j < n; j++) pair(i, j);
    } else {
      for (let i = 1; i < n; i++) {
        pair(order[i - 1], order[i]);
        pair(order[i], order[i - 1]);
      }
    }
    const positions = moved(order, expected);
    if (positions) {
      for (let i = 0; i < n; i++) {
        if (order[i] !== expected[i]) diff.update(JSON.stringify([i, order[i], expected[i]]));
      }
    }
    const fingerprint = diff.digest('hex');
    const first = positions ? order.findIndex((v, i) => v !== expected[i]) : -1;
    return { pairs, positions, fingerprint, samples, first: positions ?
      { rank: first, rust: order[first], intl: expected[first] } : null };
  }

  const root = sorted(input, en.compare);
  const result = verify(compare, root);
  const accepted = known.accepted.filter(r =>
    bucket === 'sweep' && r.bucket === bucket && r.runtime === runtime &&
    r.version === process.versions[runtime] && r.numeric === numeric && r.base === base &&
    r.pairs === result.pairs && r.positions === result.positions &&
    r.fingerprint === result.fingerprint);
  const locales = {};
  for (const tag of ['default', 'und', 'ko']) {
    const other = new Intl.Collator(tag === 'default' ? undefined : tag, { numeric, sensitivity });
    const locale = other.resolvedOptions().locale;
    if (tag === 'default' && !/^en(-|$)/i.test(locale)) {
      locales[tag] = { locale, skipped: 'Default locale is not English' };
      console.warn('Skipping default locale:', locale);
      continue;
    }
    if (tag === 'ko') assert.match(locale, /^ko(-|$)/i);
    const positions = moved(root, sorted(input, other.compare));
    // Identical stable orders can hide differences in equality.
    let pairs = 0;
    const differs = (a, b) => Math.sign(en.compare(a, b)) !== Math.sign(other.compare(a, b));
    if (fixed) {
      for (const a of input) for (const b of input) pairs += Number(differs(a, b));
    } else {
      for (let i = 1; i < n; i++) {
        const a = input[root[i - 1]], b = input[root[i]];
        pairs += Number(differs(a, b)) + Number(differs(b, a));
      }
    }
    locales[tag] = { locale, positions, pairs };
  }
  const ok = ((!result.pairs && !result.positions) || accepted.length === 1) &&
    !locales.default.positions && !locales.default.pairs;
  const rejected = [];
  if (ok && fixed && mutants) {
    const variants = {
      numeric_swapped: new Intl.Collator('en', { sensitivity, numeric: !numeric }).compare,
      sensitivity_swapped: new Intl.Collator('en', { numeric, sensitivity: base ? 'variant' : 'base' }).compare,
      sign_inverted: (a, b) => -en.compare(a, b),
      unstable: compare,
      str_cmp: (a, b) => Buffer.compare(Buffer.from(a), Buffer.from(b)),
    };
    for (const [name, cmp] of Object.entries(variants)) {
      const failure = verify(cmp, sorted(input, cmp, name === 'unstable'));
      assert.ok(name === 'unstable' ? failure.positions : failure.pairs, name + ' survived');
      rejected.push(name);
    }
  }
  return { bucket, numeric, base, strings: n, comparisons: signs.length, options,
    ...result, accepted, locales, rejected, ok };
}

export function main() {
  const [dir, bucket, flag] = process.argv.slice(-3);
  const report = { runtime, versions: process.versions, checks: [] };
  if (bucket !== 'versions') {
    const input = read(join(dir, 'input.json'));
    const lines = readFileSync(join(dir, 'order.jsonl'), 'utf8').trim().split(/\r?\n/);
    assert.equal(lines.length, 4);
    for (const base of [false, true]) for (const numeric of [false, true]) {
      report.checks.push(check(input, bucket, numeric, base, JSON.parse(lines[2 * base + numeric]), flag === 'mutants'));
    }
  }
  writeFileSync(join(dir, runtime + '.json'), JSON.stringify(report));
  return report.checks.every(c => c.ok) ? 0 : 1;
}

if (runtime === 'node' && import.meta.main) process.exitCode = main();
