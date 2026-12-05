import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [mode, work, source, seed, count] = process.argv.slice(2);
const read = path => readFileSync(path, 'utf8').trimEnd().split('\n');
if (mode === 'check') {
  const expected = read(join(work, 'expected.txt'));
  const actual = read(source);
  const labels = read(join(work, 'labels.txt'));
  const input = read(join(work, 'cases.txt'));
  assert.equal(actual.length, expected.length, 'answer count');
  let differences = 0;
  for (let i = 0; i < expected.length; i++) {
    if (actual[i] !== expected[i] && differences++ < 5) {
      console.error(`case ${i + 1} (${labels[i]}, ${input[i].slice(0, 90)}): expected ${expected[i].slice(0, 80)}, got ${actual[i].slice(0, 80)}`);
    }
  }
  const spec = labels.filter(label => label === 'spec').length;
  console.log(`${expected.length} cases (${expected.length - spec} TS, ${spec} spec), ${differences} differences`);
  process.exit(differences ? 2 : 0);
}

assert.equal(mode, 'prepare');
function pinned(path, start, hashes) {
  const pins = hashes.split('\n');
  const lines = read(join(source, path)).slice(start - 1, start - 1 + pins.length);
  assert.equal(lines.length, pins.length, path);
  lines.forEach((line, i) => {
    assert.equal(createHash('sha256').update(line).digest('base64'), pins[i], `${path}:${start + i}`);
  });
  return lines.join('\n');
}

const recorder = 'src/renderer/clip-recorder.ts';
const board = 'src/shared/board-video.ts';
const constants = pinned(recorder, 29, `0cIcTHUR0vdTTZbrfbD/WdEKz1fdnCs1H/fTCr7kAz0=
yc+9NMmbb3eYaLuC5hH8dQqIn+0fkLaf5mZAbpv0CTI=
1kLhgPw6XioSuRzg+WHPbHwTI+cx66xWnzSstrkA9HU=
PL76t3m4HRe5hDIvfiiPfzFGgBhTu9dqDE5iHgqWtmg=
ikq/U8iigFbt+qz0HdG6dAKxsjD6tTTGWNSCjC1wBEY=
W0Qi8QSzywUn4ab/nzityEXvSHPw6nuMX3LoaJbGK5A=
b69IZDus42Bj/aHcvNCly5exW8/wPhghFRkE+y3PKmY=
wRDvQYUZ6CRiaYLylvQFk3Sx/DS1aC2Otx75FjLNgVY=
mbpULfOgJUgeUwjhFPNytmE39mOLcarRiWkOci+lYzQ=
ydMBoM/Qe3SvDHTerVe0MCrl+qai/bRIkVGhz3FO8eE=
FYjyM7StCIO2+HVU98YibxiBevHJJj23lRVZzh0+JkU=
vFLkwjsa/HWu71ZhXamtBR5QCaJ3UTSj7d5dQHil9as=
4Jwo+QIdAT7H5jgH4Eks4ECKj9ggrBK2yay7vbiFFUI=`);
const trim = pinned(recorder, 130, `poHs9pPCegbrglEW9Ee9gJMij3B62yVyttx4TtK4h6s=
6gKNDxss+A30se38WxDbVgAbppax+6H8+uRgasCF9us=
XJUTGwiRoKdA2OGwZDHhcD0z9T/F0lh3KCOalzXSnyI=
f3O8keeIrKBoO7Hosmnt1xqhyv0qbGPrs90QaRD0BZs=
widmHtCOvFNRim+iH5IitWgF7DEOVrBn7X5qJbIS6Yo=
xR2ITs8on1cDLMOxSyXJcvDm12ksLAu7myNIw+Y7rHY=
7VKeG8tzaJbVBWVDhtaJ8xY9LhM4ZkRGZ9U5Ug8AX7o=
1YS/2dnH+Axvpq5WqNrsv+Yx7P7RJAS1Nl8/Z2vfqfo=
sGB99g4HCL1wFE0lWVVKihN0EsJUhfv5efidzwywKuw=
zYvTWdfUZmKFS0sf6aAwjYV7ciSC1NycZT8p1n0sllc=
9h9bvDef00n/1IR0b5Hc0TLEuwsKkZyn7JRgS/nKJDU=
aFK1sumh166sOOkMM13bXqz6hqwi3p1yqog09OOMyJ4=
bXLIpkUrnPAuj5uNE28aIRtKVLoHetuezE5JSK8KGqQ=
q53ZTxWv1jVonrBdHImfL3xyqXKI8VgQDo6/5ZWfQLY=
KNhneGFfavR7sbxPQPrOdWdJdo5REfEUz6I0pQYMJa8=
XAJUrNAlFhkCm3dCzjPtaS8QmVcc8YIRfrToe3G88DE=`);
const select = pinned(recorder, 148, `31eRcuRDIhPusWB9SHo+O19WYUhbZej1M139Sav7amE=
wOAu7AaQeTpzsTOI2hh9zsO0gCpot+PI2h2Yvrsut8w=
hFXGicvSiXQxxRNKNLq209DlSnYlvBScsKIRK8xjjUo=
bJLa8Yg37tB3zJfNt02OybKoWwvehflVSrqoq3YpP7k=
I/ANM/Jw0og2iWhGCi4J+9gLyQtfFU7n1elgEVYV28U=
i5addzCCJmvFc/iKnktEkDlz2XK+IBehSPSqqZnbjLg=
PwvN96XLN6wizBDcbgKtOT/PS6XvjKa07fb12oULyUQ=
SV5hLCw7gQNAHWo+IXbEKML7oZu8axjfK1cYe8UnlOc=
IAOLd3Q/JF0p4xkFBvnPh+IZgp22DnuIxcyrjwf8c6A=
2NV1f0DhnNwn+was9ZP7ZBUenlEpHMEdWKG8hos6mPY=
9h9bvDef00n/1IR0b5Hc0TLEuwsKkZyn7JRgS/nKJDU=
zddjo80Mhl/NUv6nTZt4EzsQho4goX/ax1MGVQePoqk=
KNhneGFfavR7sbxPQPrOdWdJdo5REfEUz6I0pQYMJa8=
N67gtKapsLt3pZjIefVScFmc3mWlU6K76Ayf5fp6/X8=
M2XRi0U/8g/UvcfeCEGKywcVIJ3HGKzD3Ik4V66+ZtY=
mcBvvwvLc5w+/8qqXdsG1AzqgvjNTgW8UKoVHs/pt/o=
XAJUrNAlFhkCm3dCzjPtaS8QmVcc8YIRfrToe3G88DE=`);
const scoreAndDecision = pinned(recorder, 193, `+5kj6O/ny6d1StPR6Aqfu1zfqsZdPpKxLLs61AJX7lk=
IEKLspX7g8nLuXKSFCRGZxJotDEKD0gDtIfzBqkhVqI=
Wivyltcuv+LtTg1GvSZiNac9omEXrlyNHDet1JC5s1s=
dDWFGi4gZUAtTm6cGp1hKGBQOOjDE8GhoeB8jDRc8eg=
vjjdwnfxHZJBXCa0X1MudBkjkyE/+A6piHMMvlw6LRg=
KNhneGFfavR7sbxPQPrOdWdJdo5REfEUz6I0pQYMJa8=
Z+4soINtiqtT+q9UK2Pucs3+7afSBxME4T/BGCRRrow=
K89RczXlMezubeg50v+C2e55f6urHNEFbUWliOpDVF8=
aVdXb035V2oTtl3db3NUsJ9bo72LZe9WJZPIv6/bxvQ=
zlPa64DXr8lgofiMX5ie9ZD9223ZyLu/87Z2c5u//7Y=
5C6vpKcKElLBzXLtMoaQuwEdlS3hhNiZUMtL7EvgWcg=`);
const poster = pinned(recorder, 226, `UwxAqSsn8BhZy9VhTvPINlQtGf7SsV4H+JagtxRWGss=
GxJF1SfUJBRj5xCjkIp1WEfIq8LsOUzdRAWtMebZs20=`);
const clipFrames = pinned(board, 11, `MBwNxSh6N78umRrxZxE1upRG3MRU4260LY6jj4Z8M4U=`);

const oracle = new Function(stripTypeScriptTypes(`function createOracle() {
${clipFrames.replace(/^export /, '')}
${constants}
function trimRun(kept) {
  const drops = [];
  kept.splice = function (index, count) {
    drops.push(this[index].index);
    return Array.prototype.splice.call(this, index, count);
  };
  ${trim}
  trim();
  return drops;
}
function selectRun(kept, duration) {
  ${select}
  select(duration);
  return kept.map(frame => frame.index);
}
function posterRun(kept) {
  ${poster}
  return best?.index ?? -1;
}
function scoreRun(data, previous, hasPrevious) {
  let current = new Uint8Array(previous.length);
  let encoding = false;
  const ms = 0;
  const lastCandidateMs = 0;
  const begin = () => {};
  ${scoreAndDecision}
  return [score, previous];
}
function candidateRun(score, ms, lastCandidateMs) {
  let encoding = false;
  let result = [-1, 0];
  const begin = (_, kind, score) => { result = [kind === 'change' ? 1 : 2, score]; };
  ${scoreAndDecision.split('\n').slice(8).join('\n')}
  return result;
}
return { trimRun, selectRun, posterRun, scoreRun, candidateRun,
  constants: [COMPARE_W, COMPARE_H, CELL_DIFF, CELL_COUNT, CANDIDATE_GAP_MS,
    INTERVAL_MS, CANDIDATE_POOL, SCENE_SLICES, BOARD_CLIP_FRAMES] };
}`) + "\nreturn createOracle();")();

function array(values) { return values.length ? values.join(',') : '-'; }
const input = [], expected = [], labels = [];
function emit(label, result, ...args) {
  input.push(args.map(value => Array.isArray(value) ? array(value) : value).join(' '));
  expected.push(Array.isArray(result) ? array(result) : String(result));
  labels.push(label);
}

const kinds = ['start', 'change', 'interval', 'end'];
const inner = frame => frame.kind !== 'start' && frame.kind !== 'end';
function frames(ms, scores, kind) {
  return ms.map((time, index) => ({ ms: time, score: scores[index], kind: kinds[kind[index]], index }));
}
const maxMs = 1n << 40n;
const clamp = n => n < 0n ? 0n : n > maxMs ? maxMs : n;
const cmp = (a, b) => a < b ? -1 : a > b ? 1 : 0;
function specTrim(kept) {
  const drops = [];
  while (kept.length > 24) {
    const ordered = kept.filter(inner).sort((a, b) => cmp(a.ms, b.ms));
    if (ordered.length < 2) break;
    const pairs = ordered.slice(1).map((b, i) => {
      const a = ordered[i];
      return { a, b, gap: clamp(b.ms) - clamp(a.ms) };
    });
    pairs.sort((a, b) => cmp(a.gap, b.gap));
    const { a, b } = pairs[0];
    const drop = b.score < a.score ? b : a;
    drops.push(drop.index);
    kept = kept.filter(frame => frame !== drop);
  }
  return drops;
}
function specSelect(kept, duration) {
  const byTime = (a, b) => cmp(a.ms, b.ms);
  if (kept.length <= 8) return kept.sort(byTime).map(frame => frame.index);
  const chosen = new Set(kept.filter(frame => !inner(frame)).slice(0, 8));
  const rest = kept.filter(inner);
  const d = BigInt(Math.max(1, duration));
  for (let i = 0n; i < 6n && chosen.size < 8; i++) {
    const pick = rest.filter(frame => {
      if (chosen.has(frame) || frame.ms < 0n) return false;
      return (frame.ms >= d ? 5n : frame.ms * 6n / d) === i;
    }).sort((a, b) => cmp(b.score, a.score))[0];
    if (pick) chosen.add(pick);
  }
  for (const frame of rest.sort((a, b) => cmp(b.score, a.score) || byTime(a, b))) {
    if (chosen.size === 8) break;
    chosen.add(frame);
  }
  return [...chosen].sort((a, b) => byTime(a, b) || a.index - b.index).map(frame => frame.index);
}

function scenes(ms, scores, kind, dur, kd = false) {
  if (kd) {
    const f = frames(ms.map(BigInt), scores, kind);
    emit('spec', specTrim(f), 'trim', ms, scores, kind);
    emit('spec', specSelect([...f], dur), 'select', ms, scores, kind, dur);
  } else {
    const f = frames(ms, scores, kind);
    emit('ts', oracle.trimRun([...f]), 'trim', ms, scores, kind);
    emit('ts', oracle.selectRun([...f], dur), 'select', ms, scores, kind, dur);
  }
  emit('ts', oracle.posterRun(frames(ms, scores, kind)), 'poster', scores, kind);
}
function pixels(data, previous, hasPrevious) {
  const [score, current] = oracle.scoreRun(Uint8Array.from(data), Uint8Array.from(previous), hasPrevious);
  emit('ts', `${score} ${array(current)}`, 'score', data, previous, Number(hasPrevious));
}
function candidate(score, ms, last) {
  emit('ts', oracle.candidateRun(score, ms, last), 'candidate', score, ms, last);
}

let state = Number(seed) >>> 0;
function pick(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return Math.floor(state / 2 ** 32 * n);
}
const make = (n, f) => Array.from({ length: n }, (_, i) => f(i));
emit('ts', oracle.constants, 'constants');
for (const n of [0, 1, 8, 9, 24, 25, 26]) {
  const kind = make(n, i => i === 0 ? 0 : i === n - 1 ? 3 : 1);
  scenes(make(n, i => n - i), make(n, () => 5), kind, 600000);
  scenes(make(n, i => i % 4), make(n, () => 0), kind, 0);
  scenes(make(n, i => i % 4), make(n, () => -1), make(n, () => 1), -10);
}
for (const innerCount of [0, 1, 2]) {
  scenes(make(26, i => i), make(26, () => 1), make(26, i => i < innerCount ? 1 : 3), 10, true);
}
scenes([10, 3, 10, 10, 10, 10, 10, 10, 10], make(9, i => 10 - i), [1, 1, 0, 3, 0, 3, 0, 3, 0], 10);
scenes(make(26, i => i < 3 ? [-9223372036854775808n, -2n, -1n][i] : maxMs + BigInt(i)),
  make(26, i => i % 4), make(26, () => 1), Number(maxMs), true);
scenes([9223372036854775807n, ...make(25, i => maxMs - BigInt(i))],
  make(26, i => i % 3), make(26, () => 1), Number(maxMs), true);
for (const score of [0, 5, 6, 7]) {
  for (const gap of [-1, 0, 499, 500, 501, 4999, 5000, 5001]) candidate(score, 1 + gap, 1);
  candidate(score, Number(maxMs), 0);
  candidate(score, 0, Number(maxMs));
}
for (const previous of [22, 23, 24, 69, 70]) {
  pixels([0, 0, 0, 111, 46, 46, 46, 255], [previous, previous], true);
}
pixels([], [], false);
pixels([255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255], [0, 0, 0], false);

pixels(make(4 * 96 * 54, i => i * 79 % 256), make(96 * 54, i => i * 37 % 256), true);

// Check both sides and the exact integer boundary for the entire documented duration range.
function boundaries(d) {
  const ms = [];
  for (let k = 1; k <= 6; k++) {
    const edge = Math.ceil(k * d / 6);
    for (let t = edge - 1; t <= edge + 1; t++) {
      const floating = Math.floor(t / (d / 6));
      const integer = Math.floor(t * 6 / d);
      if (floating !== integer) assert.equal(floating, integer, `duration ${d}, boundary ${k}, ms ${t}`);
      ms.push(t);
    }
  }
  return ms;
}
for (let d = 1; d <= 700000; d++) boundaries(d);
for (const dur of [1, 2, 3, 5, 6, 7, 10, 14, 599999, 600000, 699999, 700000,
  ...make(Number(count), () => pick(700000) + 1)]) {
  const ms = boundaries(dur);
  scenes(ms, make(ms.length, () => pick(10)), make(ms.length, i => i % 8 === 0 ? 0 : 1), dur);
}
for (let k = 0; k < Number(count); k++) {
  const n = pick(40);
  const duration = pick(600001);
  let endpoints = 0;
  const kind = make(n, () => {
    const value = pick(4);
    if (value === 0 || value === 3) {
      if (endpoints === 8) return 1;
      endpoints++;
    }
    return value;
  });
  scenes(make(n, () => pick(duration + 100)), make(n, () => pick(10) - 2), kind, duration);
  const size = pick(40);
  pixels(make(size * 4, () => pick(256)), make(size, () => pick(256)), pick(2) === 1);
  candidate(pick(10), pick(12000), pick(6000));
}
for (const [name, lines] of [['cases', input], ['expected', expected], ['labels', labels]]) {
  writeFileSync(join(work, name + '.txt'), lines.join('\n') + '\n');
}
