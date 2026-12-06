import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

// Drives the exact createEngineUpdateBatch source (lines 10-124 of engine-update-batch.ts at the pinned commit) with
// fake deps. Output per case is the oracle observation mapped to the codes of root.pruv.
const [lair, casesPath] = process.argv.slice(2);
const oracle = await import(pathToFileURL(join(lair, 'lair.ts')).href);
const IDS = oracle.ENGINE_IDS;
const STATES = ['queued', 'running', 'updated', 'latest', 'failed', 'cancelled', 'unverified'];
const NOTE = [undefined, undefined, 'updated', 'latest', 'failed', 'cancelled', 'unverified', 'other'];
const tick = () => new Promise(resolve => setImmediate(resolve));

// One fake world: per-engine masks and scripted begin/done promises.
function world(opts) {
  const w = {
    changed: 0, on: opts.on ?? (1 << IDS.length) - 1, app: opts.app ?? (1 << IDS.length) - 1, newer: opts.newer ?? (1 << IDS.length) - 1,
    busy: opts.busy ?? 0, closing: false, notes: {}, dones: new Map(), begun: [], flips: [],
  };
  const bit = (mask, id) => (mask >> IDS.indexOf(id)) & 1;
  w.deps = {
    begin(id) {
      let resolve, reject;
      const done = new Promise((res, rej) => { resolve = res; reject = rej; });
      done.catch(() => {});
      w.dones.set(id, { resolve, reject });
      w.begun.push(id);
      return { jobId: 'job-' + id, done };
    },
    cancel() {},
    note: id => w.notes[id] === undefined ? undefined : { ok: true, text: '', code: w.notes[id] },
    info: id => ({ source: { update: { by: bit(w.app, id) ? 'app' : 'guide' } }, latest: { compare: bit(w.newer, id) ? 'newer' : 'same' } }),
    enabled() {
      const flip = w.flips.shift();
      const on = flip ?? w.on;
      return Object.fromEntries(IDS.map(id => [id, Boolean(bit(on, id))]));
    },
    busy: id => Boolean(bit(w.busy, id)),
    closing: () => w.closing,
    changed() { w.changed++; },
  };
  w.b = oracle.createEngineUpdateBatch(w.deps);
  return w;
}

const items = w => w.b.view().batch?.items ?? [];
const code = state => STATES.indexOf(state);
const mask = word => Number(word);
const maskIds = m => IDS.filter((_, i) => (m >> i) & 1);

async function one(line) {
  const [tag, ...words] = line.split(' ');
  const n = words.map(Number);
  switch (tag) {
    case 'G': { // closing, engine_on
      const [closing, on] = n;
      const w = world({ on: 1, app: 1, newer: 1 });
      w.closing = Boolean(closing);
      // start() reads enabled() once, run() once more for the item: the second answer is the case's engine flag
      w.flips = [1, on ? 1 : 0];
      w.b.start();
      await tick();
      const it = items(w)[0];
      if (it.state === 'running') return 0;
      if (it.state !== 'cancelled') throw new Error('unexpected gate state ' + it.state);
      return w.changed === 1 ? 1 : w.changed === 3 ? 2 : (() => { throw new Error('changed ' + w.changed); })();
    }
    case 'F': { // failed, note code
      const [failed, noteCode] = n;
      const w = world({ on: 1, app: 1, newer: 1 });
      w.notes.codex = NOTE[noteCode];
      w.b.start();
      const d = w.dones.get('codex');
      if (failed) d.reject(new Error('x')); else d.resolve();
      await tick();
      return code(items(w)[0].state);
    }
    case 'S': { // active, busy mask, has_list, on, app, listed, newer
      const [active, busy, hasList, on, app, listed, newer] = n;
      const w = world({ on, app, newer });
      let before;
      if (active) {
        // an unfinished batch: one running engine-0 item
        const first = world({ on: 1, app: 1, newer: 1 });
        first.b.start();
        before = first.b.view().batch.id;
        first.on = on; first.app = app; first.newer = newer; first.busy = busy;
        try {
          first.b.start(hasList ? maskIds(listed) : undefined);
        } catch (error) { return 'threw'; }
        return first.b.view().batch.id === before ? '1:-' : 'new';
      }
      w.busy = busy;
      try {
        w.b.start(hasList ? maskIds(listed) : undefined);
      } catch (error) {
        const key = error.message ?? String(error);
        return key.includes('otherRunning') ? '2:-' : key.includes('nothing') ? '3:-' : 'other:' + key;
      }
      const targets = items(w).map(it => IDS.indexOf(it.engine));
      return `0:${targets.join(',')}`;
    }
    case 'V': { // on, by code, newer, busy for engine index 0 (others off)
      const [on, by, newer, busy, spelling] = n;
      const w = world({ on: on ? 1 : 0, app: by === 2 ? 1 : 0, newer: newer ? 1 : 0, busy: busy ? 1 : 0 });
      const info = w.deps.info;
      w.deps.info = id => {
        const v = info(id);
        if (id === IDS[0]) v.source = by === 0 ? (spelling ? undefined : { update: { by: 'manual' } }) : { update: { by: by === 1 ? 'guide' : 'app' } };
        return v;
      };
      const view = w.b.view();
      return view.guide.includes(IDS[0]) ? 1 : view.eligible.includes(IDS[0]) ? 2 : 0;
    }
    case 'C': { // finished prefix states (2..6), then running flag, queued count: cancel keeps the finished and marks queued
      const [running, queued, ...prefix] = n;
      const total = prefix.length + running + queued;
      const w = world({ on: (1 << total) - 1, app: (1 << total) - 1, newer: (1 << total) - 1 });
      w.b.start();
      for (let i = 0; i < prefix.length; i++) {
        const id = IDS[i];
        w.notes[id] = NOTE[prefix[i]];
        w.dones.get(id).resolve();
        await tick();
      }
      const id = w.b.view().batch.id;
      w.b.cancel(id);
      return items(w).map(it => code(it.state)).join(',');
    }
    default:
      throw new Error('unknown case ' + line);
  }
}

for (const line of readFileSync(casesPath, 'utf8').trimEnd().split('\n')) {
  console.log(await one(line));
}
