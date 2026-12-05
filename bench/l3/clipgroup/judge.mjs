import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';

const [copy, seed, rounds] = process.argv.slice(2);
const path = 'src/renderer/attachment-clips.ts';
const commit = '8bd726318597f67d989e4899e36a423cdec03a51';
const actual = (copy ? readFileSync(join(copy, path), 'utf8') : execFileSync(
  'git', ['-C', join(homedir(), 'Projects/lair'), 'show', `${commit}:${path}`], { encoding: 'utf8' }
)).split(/\r?\n/);

const expected = `export function groupAttachments(pending: readonly Attachment[], excluded: readonly Attachment[] = []): AttachmentEntry[] {
  const groups = new Map<string, ClipGroup>();
  const entries: AttachmentEntry[] = [];
  const groupOf = (attachment: Attachment): ClipGroup => {
    const scene = attachment.scene!;
    let group = groups.get(scene.clipId);
    if (!group) {
      group = { clipId: scene.clipId, durationMs: scene.durationMs, sent: [], off: [], all: [] };
      groups.set(scene.clipId, group);
      entries.push({ clip: group });
    }
    return group;
  };
  for (const attachment of pending) {
    if (!attachment.scene) entries.push({ attachment });
    else groupOf(attachment).sent.push(attachment);
  }
  for (const attachment of excluded) {
    if (attachment.scene) groupOf(attachment).off.push(attachment);
  }
  for (const group of groups.values()) group.all = [...group.sent, ...group.off].sort((a, b) => a.scene!.ms - b.scene!.ms);
  return entries;
}`;
const source = actual.slice(37, 60);
assert.equal(source.length, 23);
for (const [offset, line] of expected.split('\n').entries()) {
  assert.equal(source[offset], line, `${path}:${offset + 38}`);
}
// LMAP-O: after checking the original range, strip only the type syntax.
const js = source.join('\n')
  .replace('export function', 'function')
  .replace('pending: readonly Attachment[], excluded: readonly Attachment[] = []): AttachmentEntry[]', 'pending, excluded = [])')
  .replace('new Map<string, ClipGroup>()', 'new Map()')
  .replace('entries: AttachmentEntry[]', 'entries')
  .replace('(attachment: Attachment): ClipGroup =>', 'attachment =>')
  .replaceAll('scene!', 'scene');
const groupAttachments = Function(`${js}\nreturn groupAttachments;`)();

const fixtures = [];
const hex = key => Buffer.from(key, 'utf8').toString('hex') || '-';
const scene = (key, ms, duration) => [1, key, ms, duration];
const plain = (key = '', ms = 0, duration = 0) => [0, key, ms, duration];

function fixture(label, pending, excluded = []) {
  const rows = [...pending, ...excluded];
  const attachments = rows.map(([hasScene, key, ms, durationMs]) => {
    assert(Number.isSafeInteger(ms) && Number.isSafeInteger(durationMs));
    return hasScene ? { scene: { clipId: key, ms, durationMs } } : {};
  });
  const input = [pending.length, ...rows.flatMap(([hasScene, key, ms, duration]) =>
    [hasScene, hex(key), ms, duration])].join(' ');
  const entries = groupAttachments(attachments.slice(0, pending.length), attachments.slice(pending.length));
  const indexByAttachment = new Map(attachments.map((attachment, index) => [attachment, index]));
  const indexOf = attachment => {
    assert(indexByAttachment.has(attachment));
    return indexByAttachment.get(attachment);
  };
  const durations = [], sentEnds = [], offEnds = [], sent = [], off = [], all = [];
  const codes = entries.map(entry => {
    if (!entry.clip) return indexOf(entry.attachment);
    const group = entry.clip;
    durations.push(group.durationMs);
    sent.push(...group.sent.map(indexOf));
    off.push(...group.off.map(indexOf));
    all.push(...group.all.map(indexOf));
    sentEnds.push(sent.length);
    offEnds.push(off.length);
    return -durations.length;
  });
  fixtures.push({ label, input, expected: [codes.length, durations.length, ...codes, ...durations,
    ...sentEnds, ...offEnds, ...sent, ...off, ...all].join(',') });
}

fixture('empty input', []);
fixture('plain attachments only', [plain('clip', 3, 7), plain()], [plain(), plain('clip', 3, 7)]);
fixture('plain attachment only in the excluded list', [], [plain('clip', 3, 7)]);
fixture('one pending scene', [scene('x', 23, 100)]);
fixture('one excluded scene', [], [scene('x', 23, 100)]);
fixture('first scene position and length, excluded-only group order',
  [plain(), scene('b', 50, 100), scene('a', 5, 200), scene('b', 2, 999), plain()],
  [scene('d', 99, 500), plain('d'), scene('b', 0, 800), scene('c', 3, 600), scene('d', 7, 700)]);
fixture('input order in each list, pending first on ties',
  [scene('x', 8, 10), scene('x', 4, 11), scene('x', 8, 12), scene('x', 4, 13)],
  [scene('x', 8, 14), scene('x', 0, 15), scene('x', 4, 16), scene('x', 8, 17)]);
fixture('exact Unicode keys and the empty key',
  [scene('', 1, 11), scene('é', 2, 12), scene('e\u0301', 3, 13), plain(''), scene('😀', 4, 14)],
  [scene('😀', 1, 15), scene('\0', 2, 16), scene('', 3, 17), scene('__proto__', 4, 18)]);
const min = Number.MIN_SAFE_INTEGER;
const max = Number.MAX_SAFE_INTEGER;
fixture('both ends of the JS safe integer range', [scene('x', max, min), scene('x', min, max)], [scene('x', min, 0), scene('y', max, max)]);
fixture('200 scenes of one clip in reverse time order',
  Array.from({ length: 100 }, (_, i) => scene('x', 200 - i, i)),
  Array.from({ length: 100 }, (_, i) => scene('x', 100 - i, i + 100)));
fixture('200 scenes of 200 different clips',
  Array.from({ length: 100 }, (_, i) => scene(`sent${i}`, i, i + 1)),
  Array.from({ length: 100 }, (_, i) => scene(`off${i}`, i, i + 1)));

let state = Number(seed) >>> 0;
function pick(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}
const keys = ['', 'a', 'b', '😀', '한국어', 'é', 'e\u0301', '\0', 'a b', '__proto__', '\n'];
const times = [0, 1, -1, 2, 5, 5, 10, min, max, min + 1, max - 1];
for (let round = 0; round < Number(rounds); round++) {
  const count = pick(round % 10 === 0 ? 201 : 33);
  const pending = pick(count + 1);
  const rows = Array.from({ length: count }, () => {
    const key = keys[pick(keys.length)];
    const ms = times[pick(times.length)];
    const duration = pick(8) ? pick(2000) : times[pick(times.length)];
    return (pick(4) ? scene : plain)(key, ms, duration);
  });
  fixture(`random ${round}`, rows.slice(0, pending), rows.slice(pending));
}

process.stdout.write(JSON.stringify(fixtures));
