// LMAP-EM output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case.
// run.py's lair copy holds perm.ts: the exact source lines of Lair 590e20c4 src/desktop/browser/site-permissions.ts
// 13-42 (WAITING_LIMIT, isKind, kindsOfRequest, kindOfCheck), 63 and 66-72 (keyOf and the load row filter, wrapped as
// `loadRows(raw)`), 118-277 (the broker), 157 and 159-169 again (onceKey and decide, wrapped as `makeDecide(store,
// once)`), 269-270 with line 272's test (wrapped as `onceKeyDrop`), and src/shared/preview-tab.ts:172 (the kind table),
// each asserted once. The wrappers, a counting `randomUUID` and type aliases are run.py's EXTRA. Node strips the types
// and runs the lines as written. spec.ts is perm.ts with KD-1 edited in (README.md "Intent / bug / accident").
//
//   K kindsOfRequest(permission, media | undefined) -> kind names joined by ',' or null
//   H kindOfCheck(permission, media | undefined)    -> kind name or null
//   L loadRows(raw)                                 -> the rows map in order: `<partition>,<origin>,<kind>,<value>` hex
//   O onceKeyDrop(key, partition, origin, kind)     -> 1 / 0
//   D decide over a store and once marks            -> allow | block | ask:<kind names>
//   W a broker driven by ops; the log in order:
//     q request: Q- (kindsOfRequest null) or later R<n>:<0|1> (the callback of the n-th op)
//     c allowed: H- (kindOfCheck null) or A<0|1>     a answer: N<0|1>     x remove: X<0|1>
//     p prompt(): P_ or P<id>:<origin hex>:<kind names>     r reset     i invalidate
//     changed(tab): G<tab>
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const mods = [await load('perm.ts'), await load('spec.ts')];
const hx = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const KINDS = ['camera', 'microphone', 'geolocation', 'notifications', 'clipboard-read', 'midi'];
const tkey = (p, o, k) => JSON.stringify([p, o, k]);

function fakeStore() {
  const rows = new Map();
  return {
    get: (p, o, k) => rows.get(tkey(p, o, k))?.value,
    set(p, o, k, value) { rows.set(tkey(p, o, k), { partition: p, origin: o, kind: k, value }); },
    remove(p, o, k) { return rows.delete(tkey(p, o, k)); },
    clearPartition(p) { for (const [key, row] of rows) if (row.partition === p) rows.delete(key); },
    list: p => [...rows.values()].filter(r => r.partition === p).map(r => ({ origin: r.origin, kind: r.kind, value: r.value })),
  };
}

function workflow(m, ops) {
  m.resetIds();
  const log = [];
  const broker = m.createPermissionBroker({ store: fakeStore(), changed: tab => log.push('G' + tab), log: () => undefined });
  ops.forEach((op, n) => {
    const request = kinds => ({ tabId: op.tab, doc: op.doc, partition: op.part, origin: op.origin, kinds });
    if (op.k === 'q') {
      const kinds = m.kindsOfRequest(op.perm, op.media ?? undefined);
      if (!kinds) { log.push('Q-'); return; }
      broker.request(request(kinds), g => log.push(`R${n}:${g ? 1 : 0}`));
    } else if (op.k === 'c') {
      const kind = m.kindOfCheck(op.perm, op.media ? op.media[0] : undefined);
      if (!kind) { log.push('H-'); return; }
      log.push(`A${broker.allowed(request([kind])) ? 1 : 0}`);
    } else if (op.k === 'a') {
      const id = op.cur ? (broker.prompt(op.tab)?.id ?? '') : op.id;
      log.push(`N${broker.answer(op.tab, id, op.answer) ? 1 : 0}`);
    } else if (op.k === 'r') broker.reset(op.tab);
    else if (op.k === 'i') broker.invalidate(op.part);
    else if (op.k === 'x') log.push(`X${broker.remove(op.part, op.origin, op.kind) ? 1 : 0}`);
    else if (op.k === 'p') {
      const p = broker.prompt(op.tab);
      log.push(p ? `P${p.id}:${hx(p.origin)}:${p.kinds.join(',')}` : 'P_');
    } else throw new Error('op ' + op.k);
  });
  return log.length ? log.join(' ') : '_';
}

function run(m, c) {
  if (c.p === 'K') return m.kindsOfRequest(c.perm, c.media ?? undefined)?.join(',') ?? 'null';
  if (c.p === 'H') return m.kindOfCheck(c.perm, c.media ?? undefined) ?? 'null';
  if (c.p === 'L') {
    const rows = m.loadRows(c.raw);
    return rows.size ? [...rows.values()].map(r => [r.partition, r.origin, r.kind, r.value].map(hx).join(',')).join(' ') : '_';
  }
  if (c.p === 'O') return m.onceKeyDrop(c.key, c.part, c.origin, c.kind) ? '1' : '0';
  if (c.p === 'D') {
    const store = { get: (p, o, k) => c.st[KINDS.indexOf(k)] ?? undefined };
    const once = new Map([['t', new Map()]]);
    for (const [i, g] of c.on.entries()) if (g !== null) once.get('t').set(`p\n1\no\n${KINDS[i]}`, g);
    const d = m.makeDecide(store, once)({ tabId: 't', doc: 1, partition: 'p', origin: 'o', kinds: c.kinds }, c.gen);
    return d.result === 'ask' ? 'ask:' + d.kinds.join(',') : d.result;
  }
  if (c.p === 'W') return workflow(m, c.ops);
  throw new Error('case ' + c.p);
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const out = [];
for (const c of cases) out.push(mods.map(m => run(m, c)).join('\t'));
process.stdout.write(out.join('\n') + '\n');
