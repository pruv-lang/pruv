import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [sourceDir, casesPath] = process.argv.slice(2);
const lair = await import(pathToFileURL(join(sourceDir, 'lair.ts')).href);
const text = token => Buffer.from(token.slice(1), 'hex').toString('utf8');
const kinds = ['', 'added', 'deleted', 'modified', 'renamed'];

async function verdict(line) {
  const [op, ...words] = line.split(' ');
  const number = () => Number(words.shift());
  const ids = () => Array.from({ length: number() }, () => text(words.shift()));

  if (op === 'H') {
    const known = ids(), incoming = ids(), overflow = !!number();
    const slot = { concurrent: known.map(holdId => ({ holdId })) };
    const peers = new Map(incoming.map((holdId, index) => [index, { holdId, index }]));
    lair.mergeConcurrentInto(slot, peers, overflow);
    return [...slot.concurrent.slice(known.length).map(item => item.index), +!!slot.concurrentOverflow];
  }
  if (op === 'P') {
    const peers = ids(), sessions = ids();
    const record = { peers };
    const slot = { concurrent: sessions.map(sessionId => ({ sessionId })) };
    slot.concurrentOverflow = !!number();
    record.peersOverflow = !!number();
    const result = lair.mergedPeersRecord(record, slot);
    if (!result) return [];
    const all = [...peers, ...sessions];
    return [...result.peers.map(id => all.indexOf(id)), +!!result.peersOverflow];
  }

  let status;
  if (op === 'K') status = text(words.shift());
  let peerIds, holdIds;
  if (op === 'S') {
    peerIds = ids();
    holdIds = ids();
  }
  const n = words.map(Number);
  const b = n.map(Boolean);
  const path = '/repo/x';
  const session = { id: 'session' };
  const turn = { id: 'turn', changes: [] };
  const slot = { before: 'before', key: '/repo' };
  const before = { sessionId: session.id, turnId: turn.id, stage: 'before', key: slot.key };
  const after = { ...before, stage: 'after', owner: 'request', dir: '/repo', prev: 'before', changes: [] };
  const records = new Map([['before', before]]);
  const store = { readCheckpoint: id => records.get(id) };
  let compares = 0;
  let compared = [];
  const vault = {
    diffDirect: async () => { compares++; return { overflow: false, changes: compared }; },
    diffNumstat: async () => undefined,
  };
  let direct;
  const list = () => lair.checkpointFiles(store, vault, session, turn, slot, after, direct);
  const diff = () => lair.directChanges(store, vault, session, turn, slot, after);
  const observe = (status = 'M') => { after.changes = [{ path: 'x', status }]; };
  const hold = (sessionId, holdAboveSlot, slotAboveHold, below = false) =>
    ({ sessionId, key: [Number(holdAboveSlot), Number(slotAboveHold), Number(below)].join(':') });
  const applied = () => {
    after.prev = 'foreign';
    records.set('foreign', { stage: 'op', owner: 'apply', opId: 'op', prev: 'before', changes: [{ path: 'x' }] });
    compared = after.changes;
  };
  const report = (kind = 'modified') => ({ path, kind, added: 3, removed: 2 });

  switch (op) {
    case 'A': {
      if (!b[0]) delete slot.before;
      if (!b[1]) after.sessionId = 'other';
      if (!b[2]) after.turnId = 'other';
      if (!b[3]) after.stage = 'op';
      if (!b[4]) after.owner = 'apply';
      [after.broken, after.unconfirmed] = b.slice(5);
      after.interleaved = true;
      const directPass = !!await diff();
      const listPass = !!await list();
      if (directPass !== listPass) throw new Error('after gates disagree');
      return +directPass;
    }
    case 'B': {
      if (!b[0]) records.delete('before');
      if (!b[1]) before.sessionId = 'other';
      if (!b[2]) before.turnId = 'other';
      if (!b[3]) before.stage = 'op';
      if (!b[4]) before.key = '/other';
      after.interleaved = true;
      const directPass = !!await diff();
      const listPass = !!await list();
      if (directPass !== listPass) throw new Error('before gates disagree');
      return +directPass;
    }
    case 'U':
      after.interleaved = b[0];
      after.peers = b[1] ? ['peer'] : [];
      after.peersOverflow = b[2];
      slot.concurrent = b[3] ? [{}] : [];
      slot.concurrentOverflow = b[4];
      before.interleaved = b[5];
      before.peers = b[6] ? ['peer'] : [];
      before.peersOverflow = b[7];
      return +!!await diff();
    case 'C':
      direct = b[0] ? { overflow: b[1], changes: b[2] ? [{}] : [] } : undefined;
      [after.interleaved, , after.changesOverflow] = b.slice(3);
      after.changes = b[4] ? [{}] : [];
      after.prev = b[6] ? (b[7] ? 'before' : 'other') : undefined;
      [after.broken, after.unconfirmed] = b.slice(8);
      return lair.changed(slot, after, direct);
    case 'G':
      direct = b[0] ? { before, overflow: b[1], changes: [] } : undefined;
      if (!b[2]) delete after.prev;
      after.changesOverflow = b[3];
      return +!!await list();
    case 'W':
      direct = b[0] ? { before, overflow: false, changes: [] } : undefined;
      if (!b[1]) {
        after.prev = 'middle';
        records.set('middle', { ...after, stage: 'op', prev: 'before' });
      }
      if (!await list()) throw new Error('walk probe failed');
      return compares;
    case 'T': {
      const step = n[0];
      after.prev = '0';
      for (let i = 0; i < step; i++) {
        records.set(String(i), { ...after, stage: 'op', prev: String(i + 1) });
      }
      if (b[1]) records.set(String(step), {
        owner: b[3] ? 'request' : 'apply', sessionId: b[4] ? session.id : 'other',
        turnId: b[5] ? turn.id : 'other', stage: b[6] ? 'op' : 'after',
        changesOverflow: b[2], broken: b[7], unconfirmed: b[8], opId: b[9] ? 'op' : undefined,
        prev: 'before', changes: [{ path: 'x' }],
      });
      compared = [{ path: 'x', status: 'M' }];
      const result = await list();
      return result ? (result.files.length ? 1 : 2) : 0;
    }
    case 'K':
      observe(status);
      [before.excludedTruncated, after.excludedTruncated, before.excluded, after.excluded] = b;
      return kinds.indexOf((await list()).files[0]?.kind ?? '');
    case 'E': {
      if (b[0]) observe();
      before.excluded = !b[1];
      turn.changes = [report(kinds[n[2]])];
      const file = (await list()).files[0];
      return !file ? -1 : file.source === 'both' ? 0 : kinds.indexOf(file.kind);
    }
    case 'R':
      observe();
      slot.concurrent = [hold('peer', ...b)];
      return +!!(await list()).files[0].uncertain;
    case 'S':
      observe();
      after.peers = peerIds;
      slot.concurrent = holdIds.map(id => hold(id, true, false));
      if (b[0]) slot.concurrent.push(hold('unrelated', false, false));
      return +!!(await list()).files[0].uncertain;
    case 'F': {
      const [source] = n;
      const [, below, reported, beside, foreign] = b;
      if (source !== 2) observe();
      if (source !== 1) turn.changes = [report()];
      before.excluded = true;
      if (below) slot.concurrent = [hold('below', false, true, true)];
      slot.concurrentOverflow = beside;
      // Expose the later reported-path read independently. With an ordinary
      // turn, reporting an observed path promotes its source to both.
      if (source === 1 && reported) {
        let reads = 0;
        Object.defineProperty(turn, 'changes', { get: () => reads++ ? [report()] : [] });
      }
      if (foreign) applied();
      const file = (await list()).files[0];
      return !file ? 0 : file.uncertain ? 2 : 1;
    }
    case 'L': {
      after.changes = Array.from({ length: n[0] }, (_, index) => ({ path: String(index), status: 'M' }));
      const { files, dropped } = await list();
      return [files.length, dropped];
    }
    case 'X': {
      // Two uncovered engine rows alone promote the first row to both.
      before.excluded = true;
      turn.changes = [report('added'), report('deleted')];
      const { files, dropped, partial } = await list();
      if (files.length !== 1 || files[0].source !== 'both' || files[0].kind !== 'added' ||
          dropped !== 0 || partial !== false) {
        throw new Error('duplicate engine rows changed');
      }
      return 1;
    }
    default: throw new Error('unknown case: ' + line);
  }
}

for (const line of readFileSync(casesPath, 'utf8').trimEnd().split('\n')) {
  const result = await verdict(line);
  console.log(Array.isArray(result) ? result.join(',') || '-' : result);
}

