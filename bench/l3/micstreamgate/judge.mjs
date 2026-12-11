import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const source = readFileSync(process.argv[2], 'utf8').split('\n').slice(249, 257).join('\n');
const pageNames = ['speech', 'appearance', 'Speech', ''];
const wire = (value) => value ?? '-';

function observe(oracle, fixture) {
  const { mineId, streamId, current, page, visible, changeAt, replacement, tracks } = fixture;
  const events = [];
  const tests = new Map();
  for (const id of [mineId, current, replacement]) {
    if (id !== null && !tests.has(id)) tests.set(id, { id });
  }
  const mine = tests.get(mineId);
  const stream = {
    id: streamId,
    getTracks() {
      events.push(`tracks:${streamId}`);
      return tracks.map((id) => ({
        stop() {
          events.push(`stop:${id}`);
          if (id === changeAt) state.value = tests.get(replacement) ?? null;
        },
      }));
    },
  };

  const state = { value: tests.get(current) ?? null, level: 73, redraws: 0 };
  Object.defineProperty(state, 'test', {
    get() {
      events.push('current');
      return state.value;
    },
    set(value) {
      if (value === null) events.push('clear');
      state.value = value;
    },
  });
  Object.defineProperty(mine, 'stream', {
    set(value) {
      events.push(`attach:${mineId}:${value.id}`);
      this.attached = value;
    },
  });

  Object.assign(state, {
    mine, stream,
    settingsPageNow() { events.push('page'); return pageNames[page]; },
    settingsPageVisible() { events.push('visible'); return visible; },
    setLevel(value) { events.push(`level:${value}`); state.level = value; },
    renderDictationMicrophone() { events.push('redraw'); state.redraws++; },
  });
  oracle(state);
  const attached = wire(mine.attached?.id);
  return [attached, wire(state.value?.id), attached, state.level, state.redraws, events.join(',')].join(' ');
}

// A non-strict function resolves the original free names through the fixture.
// The test accessor observes both reads and assignments, including after stop().
function executable(body) {
  return new Function('fixture', 'with (fixture) {\n' + body + '\n}');
}

const fixture = (extra = {}) => ({
  mineId: 7, streamId: 11, current: 7, page: 0, visible: true,
  changeAt: null, replacement: null, tracks: [3, 5], ...extra,
});
const fixed = [
  ['replaced', fixture({ current: 8 }), '- 8 - 73 0 current,tracks:11,stop:3,stop:5'],
  ['other-page', fixture({ page: 1 }),
    '- - - 0 1 current,page,tracks:11,stop:3,stop:5,current,clear,level:0,redraw'],
  ['hidden', fixture({ visible: false }),
    '- - - 0 1 current,page,visible,tracks:11,stop:3,stop:5,current,clear,level:0,redraw'],
  ['replaced-in-stop', fixture({ visible: false, changeAt: 3, replacement: 8 }),
    '- 8 - 73 0 current,page,visible,tracks:11,stop:3,stop:5,current'],
  ['cleared-in-stop', fixture({ visible: false, changeAt: 5 }),
    '- - - 73 0 current,page,visible,tracks:11,stop:3,stop:5,current'],
  ['visible', fixture(), '11 7 11 73 0 current,page,visible,attach:7:11'],
  ['empty-tracks', fixture({ visible: false, tracks: [] }),
    '- - - 0 1 current,page,visible,tracks:11,current,clear,level:0,redraw'],
  ['empty-current', fixture({ current: null }), '- - - 73 0 current,tracks:11,stop:3,stop:5'],
  ['page-case', fixture({ page: 2, tracks: [] }),
    '- - - 0 1 current,page,tracks:11,current,clear,level:0,redraw'],
  ['duplicate-track', fixture({ current: 8, tracks: [3, 5, 3] }),
    '- 8 - 73 0 current,tracks:11,stop:3,stop:5,stop:3'],
];

const oracle = executable(source);
for (const [name, item, expected] of fixed) assert.equal(observe(oracle, item), expected, name);

const mutations = [
  ['second-identity', 'if (test === mine)', 'if (true)', 'replaced-in-stop'],
  ['visibility-order', "settingsPageNow() === 'speech' && settingsPageVisible()",
    "settingsPageVisible() && settingsPageNow() === 'speech'", 'other-page'],
  ['early-return', 'track.stop(); return;', 'track.stop();', 'replaced'],
  ['stop-order', 'stream.getTracks()', 'stream.getTracks().reverse()', 'replaced'],
];
for (const [name, before, after, witness] of mutations) {
  const [, item, expected] = fixed.find(([label]) => label === witness);
  const changed = source.replace(before, after);
  assert.notEqual(changed, source, name);
  assert.notEqual(observe(executable(changed), item), expected, name);
  console.error(`MUTANT killed ${name}: ${witness}`);
}

let seed = 0x41485901;
function draw(n) {
  seed ^= seed << 13;
  seed ^= seed >>> 17;
  seed ^= seed << 5;
  return (seed >>> 0) % n;
}

function emit(name, item) {
  const { mineId, streamId, current, page, visible, changeAt, replacement, tracks } = item;
  const input = [mineId, streamId, wire(current), page, +visible,
    wire(changeAt), wire(replacement), ...tracks].join(' ');
  console.log(JSON.stringify([name, input, observe(oracle, item)]));
}
for (const [name, item] of fixed) emit(name, item);
for (let index = 0; index < 20000; index++) {
  const mineId = draw(100000) - 50000;
  const tracks = Array.from({ length: draw(19) }, () => draw(13));
  emit(`seed-${index}`, fixture({
    mineId,
    streamId: draw(100000) - 50000,
    current: [mineId, mineId, null, mineId + 1][draw(4)],
    page: draw(4),
    visible: !!draw(2),
    tracks,
    changeAt: tracks[draw(tracks.length + 1)] ?? null,
    replacement: [null, mineId, mineId + 1][draw(3)],
  }));
}
