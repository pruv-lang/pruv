// LMAP-TX output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>\t<row>\t<aux>` line per case.
// run.py's lair copy holds the exact source blocks of Lair 5144fa1c7 transfer/sessions.ts (transferSessionDeps, FINISHED, time,
// collectSessions, localOf, unreceived, previewSessions), transfer/schema.ts (ID, UNSAFE_CHARS, RESERVED, plainFileName,
// transferFileName) and transfer/pane-sets.ts (read, isObject, panesOf, collectPaneSets, previewPaneSets), each after a preamble
// standing in for the imports (sha256 sums are checked by run.py). The spec column equals the TS column: this port has no KD
// (the host throws stay host throws and are written `ERR`). Texts are `x` + UTF-8 hex, lists comma-joined or `_`.
//   C collectSessions   -> ERR | <session>;...;#<new blob names>   session = id^parent^excluded^turns^delegations^texts^attachments^modes
//   V previewSessions   -> <item>;...;T:<default target>           item = key|bytes|turns|parentKey|updatedAt|excluded|state|default|choices|new|existing
//   P collectPaneSets   -> ERR | ids=<the session ids it hands to collectSessions, first-seen order>
//   W previewPaneSets   -> <paneCount,sessionPaneCount,overLimit>;...
// aux: C = per attachment `sent:plain:onDisk` (host facts the Rust side is handed), V = per item the JSON byte length of its turns.
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';
import { readFileSync } from 'node:fs';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const sess = await load('sessions_ts.ts');
const pane = await load('panes_ts.ts');
const cases = JSON.parse(readFileSync(casesPath, 'utf8'));

const hx = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const lst = xs => (xs.length ? xs.join(',') : '_');
const opt = v => (v === undefined ? '-' : hx(String(v)));

function sessionOf(s) {
  return { id: s.id, parent: s.parent === null ? undefined : { sessionId: s.parent }, temporary: s.temporary ? true : undefined, title: 't', projectPath: '/p', model: 'm',
    createdAt: '2020-01-01T00:00:00.000Z', updatedAt: '2020-01-01T00:00:00.000Z', turns: s.turns ?? [] };
}

function collect(c) {
  const sessions = new Map(c.sessions.map(s => [s.id, sessionOf(s)]));
  const byId = new Map(c.sessions.map(s => [s.id, s]));
  const disk = new Set();
  const aux = [];
  for (const s of c.sessions) for (const t of s.turns) for (const a of t.attachments ?? []) if (a.disk) disk.add(join('/d', 'attachments', s.id, a.id, a.name));
  for (const s of c.sessions) for (const t of s.turns) for (const a of t.attachments ?? []) {
    const sent = sess.transferFileName(a.name);
    const path = join('/d', 'attachments', s.id, a.id, a.name);
    aux.push([hx(sent), sess.plainFileName(sent) ? 1 : 0, disk.has(path) ? 1 : 0].join(':'));
  }
  sess.setDisk(disk);
  const store = {
    directory: '/d',
    withDetails: s => ({ ...s, turns: byId.get(s.id).turns, delegations: byId.get(s.id).delegations }),
    readDelegationText: (sid, did) => byId.get(sid).texts[did],
    readDelegationTask: (sid, did) => byId.get(sid).tasks[did],
  };
  const deps = sess.transferSessionDeps({ sessions, folders: new Map(), projects: new Map(), tags: () => [], busy: id => byId.get(id).busy, workRoot: () => null });
  let out;
  try {
    const r = sess.collectSessions(store, deps, { kind: 'sessions', ids: c.ids, withChildren: c.withChildren });
    const heads = r.sessions.map((h, i) => {
      const modes = h.turns.map(t => (t.attachments ?? []).map(a => (a.mode === 'copy' ? 'c' : 'r')).join('')).join('');
      return [hx(h.sourceId), opt(h.parentSourceId), h.excluded ?? '-', lst(h.turns.map(t => hx(t.id))), lst(h.delegations.map(d => hx(d.id))),
        lst(h.delegationTexts.map(d => hx(d.delegationId))), lst(h.attachments.map(a => [hx(a.turnId), hx(a.attachmentId), hx(a.blob)].join(':'))), modes || '_'].join('^');
    });
    out = heads.join(';') + ';#' + lst(r.files.map(f => hx(f.name)));
  } catch (e) {
    out = 'ERR';
  }
  return [out, aux.join(',')];
}

function preview(c) {
  const locals = new Map(c.locals.map(l => [l.id, { id: l.id, title: 'lt', temporary: l.temporary ? true : undefined, turns: l.turns.map(id => ({ id })), updatedAt: '2020-01-02T00:00:00.000Z' }]));
  const store = { transfer: {
    origins: (_k, _c, src) => c.origins[src] ?? [],
    receivedTurns: (_c, src, _local) => new Set(c.received[src] ?? []),
  } };
  const deps = { session: id => locals.get(id), projects: () => c.projects };
  const manifest = { source: { computerId: 'pc', computerName: 'PC', sentAt: 1 }, blobs: c.blobs,
    sessions: c.sessions.map(s => ({ ...s, turns: s.turns.map(id => ({ id })), attachments: s.attachments.map(blob => ({ blob })) })) };
  const r = sess.previewSessions(store, deps, manifest, 'ko');
  const aux = c.sessions.map(s => Buffer.byteLength(JSON.stringify(s.turns.map(id => ({ id })))));
  const rows = r.items.map(i => [i.key.replace(/^session:(.*)$/, (_m, id) => 'session:' + hx(id)), i.bytes, i.turnCount, i.parentKey === undefined ? '-' : hx(i.parentKey), i.updatedAt,
    i.excluded ?? '-', i.state, i.defaultChoice, i.choices.join('+'), i.newTurnCount ?? '-', i.existing ? hx(i.existing.id) : '-'].join('|'));
  return [rows.join(';') + ';T:' + (r.projectTargets.defaultTarget === 'none' ? 'none' : hx(r.projectTargets.defaultTarget)), aux.join(',')];
}

function panes(c) {
  const sets = c.sets.map(s => ({ id: s.id, name: 'n', layout: { panes: s.panes } }));
  const known = new Map(c.sessions.map(s => [s.id, s]));
  const asked = [];
  const deps = { session: id => known.get(id) ? { id, temporary: known.get(id).temporary ? true : undefined } : undefined };
  const paneSets = _req => ({ sets });
  pane.setSpy(ids => asked.push(ids));
  try {
    pane.collectPaneSets({}, deps, paneSets, { kind: 'pane-sets', ids: c.ids });
    return ['ids=' + lst(asked[0].map(hx)), ''];
  } catch (e) {
    return ['ERR', ''];
  }
}

function paneItems(c) {
  const paneSets = _req => ({ sets: Array.from({ length: c.current }, (_x, i) => ({ id: 's' + i })) });
  const manifest = { source: { computerId: 'pc', computerName: 'PC', sentAt: 1 }, sessions: c.carried.map(sourceId => ({ sourceId })),
    paneSets: c.sets.map(s => ({ sourceId: s.id, name: 'n', layout: { panes: s.panes } })) };
  const r = pane.previewPaneSets({}, {}, paneSets, manifest, 'ko');
  return [r.items.map(i => [i.paneCount, i.sessionPaneCount, i.overLimit ? 1 : 0].join(',')).join(';') + ';', ''];
}

const out = [];
for (const c of cases) {
  let a, aux;
  switch (c.k) {
    case 'C': [a, aux] = collect(c); break;
    case 'V': [a, aux] = preview(c); break;
    case 'P': [a, aux] = panes(c); break;
    case 'W': [a, aux] = paneItems(c); break;
    default: throw new Error('kind ' + c.k);
  }
  out.push([a, a, '', aux].join('\t'));
}
process.stdout.write(out.join('\n') + '\n');
