import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {join} from 'node:path';
import {stripTypeScriptTypes} from 'node:module';

const [pin, copy, casesPath] = process.argv.slice(2);
const {file, ranges} = JSON.parse(readFileSync(pin, 'utf8'));
const source = readFileSync(join(copy, file), 'utf8').split(/\r?\n/);
const pieces = Object.entries(ranges).map(([name, {first, lines}]) => {
  assert.deepEqual(source.slice(first - 1, first - 1 + lines.length), lines, name);
  return lines.join('\n').replace(/^export /gm, '');
});

const oracle = eval(stripTypeScriptTypes(`(({host, kept = 0, keys = [], live = [], confirmed = [], listed = []}) => {
  let entries = new Map(keys.map(key => [key, {image: 'image'}]));
  let entriesRevision = kept;
  let prunePending = false;
  const targetHost = () => host;
  const syncTargetBackgrounds = () => {};
  const isWebClient = () => false;
  const targetWritable = () => true;
  const window = {lair: {request: async () => ({
    sessionsComplete: true, sessions: live.map(id => ({id}))
  })}};
  const paneSetsSynced = async () => true;
  const hostConfirmedSetIds = () => confirmed;
  const listSets = () => listed.map(id => ({id}));
  const forgotten = [];
  const forgetTarget = (_, id) => forgotten.push(id);
  ${pieces.join('\n')}
  return {
    keyOf, hasTargetBackground, idsOf, pruneGoneTargets, forgotten,
    receive(targets) {
      const previous = entries;
      receiveTargets(targets);
      return previous === entries ? null : Array.from(entries.values(), bg => bg.index);
    },
  };
})`));

for (const [op, ...args] of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  let out;
  switch (op) {
    case 'key': out = oracle({}).keyOf(...args); break;
    case 'has': {
      const [id, image] = args;
      out = oracle({keys: image ? ['set:' + id] : []}).hasTargetBackground('set', id);
      break;
    }
    case 'receive': {
      const [revision, kept, host, items] = args;
      out = oracle({host, kept}).receive({revision, items: items.map(
        ([host, kind, id, image], index) => ({host, kind, id, bg: {image: image ? 'img' : '', index}}))});
      break;
    }
    case 'ids': {
      const [kind, keys] = args;
      out = [...oracle({keys}).idsOf(kind)];
      break;
    }
    case 'gone':
    case 'sets': {
      const [candidates, live, listed] = args;
      const kind = op === 'gone' ? 'session' : 'set';
      const o = oracle({host: 'local', keys: candidates.map(id => kind + ':' + id),
                        live, confirmed: live, listed});
      o.pruneGoneTargets();
      await Promise.resolve();
      out = o.forgotten;
      break;
    }
    default: throw new Error(op);
  }
  console.log(JSON.stringify(out));
}
