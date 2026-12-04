// LMAP-EW output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case.
// run.py's lair copy holds lair.ts (a stub header for what the port does not take, then the exact lines 14-190 of
// src/backend/save-commit.ts at 5ee126a9, sha-asserted) and spec.ts (lair.ts with the README KD edits; there are none, so
// the two are the same text). Node strips the types and runs the lines as written.
// The stub header (README "Not ported") scripts the file system: every fs call pops the next answer of its queue (an
// error code, 'ok', a bool for isPlainPath, or a stat) and appends its name to the trace; harness.rs replays the same
// queues through the entries.
// Encodings (harness.rs prints the same):
//   S -> `result|trace`: result `ok`, `<SAVE code>:<wire key>:<detail>` (detail only for unconfirmed) or `raw:<errno>`
//   T -> `create`, `replace:<dev>,<ino>,<size>,<mtimeNs>,<ctimeNs>` or `throw:<code>`
//   A -> `ok` or `throw:<code>`;  R -> `same` (rethrown as is) or `<code>|<key>|<message>|<detail or ->`
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');

const DEST = '/w/out.bin';

function thrown(e) {
  if (e instanceof Error && e.i18n) return `${e.code}:${e.i18n.key}:${e.i18n.args?.detail ?? ''}`;
  return `raw:${e?.code}`;
}

function errorOf(m, s) {
  switch (s.k) {
    case 'wire': return new m.WireError({ key: s.key }, s.sentence ?? undefined, s.code ?? undefined);
    case 'err': return s.code === null ? new Error(s.message) : Object.assign(new Error(s.message), { code: s.code });
    case 'val': return s.v;
    case 'obj': return { code: s.code };
    default: throw new Error('bad error ' + s.k);
  }
}

function value(v) { return v && typeof v === 'object' && !Array.isArray(v) && v.$undef ? undefined : v; }

async function one(m, c0) {
  const c = structuredClone(c0);
  switch (c.p) {
    case 'S': {
      m.setWorld(c.world);
      let res = 'ok';
      try { await m.saveBytes(DEST, new Uint8Array(c.size), c.target, 0o600); } catch (e) { res = thrown(e); }
      return `${res}|${m.trace()}`;
    }
    case 'T': {
      try {
        const t = m.parseSaveTarget(value(c.value));
        return t.mode === 'create' ? 'create' : `replace:${['dev', 'ino', 'size', 'mtimeNs', 'ctimeNs'].map(k => t.expected[k]).join(',')}`;
      } catch (e) { return `throw:${e.code}`; }
    }
    case 'A': {
      try { m.assertNotSource(c.target, { dev: BigInt(c.dev), ino: BigInt(c.ino) }); return 'ok'; } catch (e) { return `throw:${e.code}`; }
    }
    case 'R': {
      const err = errorOf(m, c.error);
      try { m.refusedBeforeWrite(err); return 'none'; } catch (e) {
        if (e === err) return 'same';
        return `${e.code}|${e.i18n.key}|${e.message}|${e.i18n.args?.detail ?? '-'}`;
      }
    }
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const out = [];
for (const c of cases) out.push(`${await one(ts, c)}\t${await one(spec, c)}\n`);
process.stdout.write(out.join(''));
