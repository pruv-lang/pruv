// LMAP-AX output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one result line per case on stdout.
// run.py's lair copy holds fillframe.ts: src/desktop/browser/fill-frame.ts at b90b6c53, lines 1..54 (the header comment
// to the end of frameHolds; the async ownersFocused and its OWNER_FOCUS are left out), asserted line for line. Node strips
// the types and runs the lines. There is no spec column: the port has no known difference (exact text compares only).
// Case kinds (texts are hex UTF-8; a frame is {i, l, o, p}: id, loaderId, origin, parentId hex or null):
//   F                                   FIELD_FOCUS: S<hex>
//   C frames f o                        sameOriginChain({ all: frames }, f, o): 0|1
//   R frames f                          reachesTop({ all: frames }, f): 0|1
//   H now(null | {top, all}) guard      frameHolds(now, guard): 0|1; guard {f, l, tf, tl, o, x (hex, or null: no key)}
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'fillframe.ts')).href);

const unhex = h => Buffer.from(h, 'hex').toString('utf8');
const hx = s => Buffer.from(s, 'utf8').toString('hex');
const frame = f => ({ id: unhex(f.i), loaderId: unhex(f.l), origin: unhex(f.o), parentId: f.p === null ? null : unhex(f.p) });
const b = v => (v ? '1' : '0');

function one(c) {
  switch (c.p) {
    case 'F': return 'S' + hx(m.FIELD_FOCUS);
    case 'C': return b(m.sameOriginChain({ all: c.fr.map(frame) }, unhex(c.f), unhex(c.o)));
    case 'R': return b(m.reachesTop({ all: c.fr.map(frame) }, unhex(c.f)));
    case 'H': {
      const now = c.now === null ? null : { top: frame(c.now.top), all: c.now.all.map(frame) };
      const g = c.g;
      const guard = { frameId: unhex(g.f), loaderId: unhex(g.l), topFrameId: unhex(g.tf), topLoaderId: unhex(g.tl), origin: unhex(g.o) };
      if (g.x !== null) guard.crossTopOrigin = unhex(g.x);
      return b(m.frameHolds(now, guard));
    }
  }
  throw new Error('bad case ' + c.p);
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
process.stdout.write(cases.map(one).join('\n') + '\n');
