// LMAP-EN / LMAP-AAV output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one line per case.
// run.py's lair copy holds sent.ts: the line ranges of Lair dc75b4738 src/backend/sent-context.ts that run.py RANGES
// names by number and sha256 (judged names: SentContext, ContextBlock, ContextBlocks, contextFingerprint, ContextPick,
// pickContextBlocks, withoutSentContext, SentContexts), plus `any` stand-ins for the two imported types. Node strips
// the types and runs the lines as written.
//
//   P case: pickContextBlocks(engine, resume, binding, blocks) -> send mask | pending mask << 3 | skipped << 6
//           (bit 1 memory, 2 rules, 4 output; a pending print that is not contextFingerprint(text) prints `BADPRINT`)
//   R case: a SentContexts: pick('t1', engine, resume, binding0, blocks); then on a session whose slot 'a' holds
//           binding1 (or none): markCompacted on turn 't1' (compact 1) or 't2' (compact 2); then recordCompleted(session,
//           'a', rec ? 't2' : 't1', thread). Prints slot 'a': `_` no binding, `N` no sentContext field, else
//           `S` + the memory, rules, output values (`-` absent) joined by `,` (control characters as `\<code>`).
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'sent.ts')).href);
const NAMES = ['memory', 'rules', 'output'];
const und = v => (v === null ? undefined : v);
const blocksOf = b => Object.fromEntries(Object.entries(b).filter(([, v]) => v !== null));
const clone = x => (x === null ? undefined : structuredClone(x));

function slot(b) {
  if (!b) return '_';
  if (!('sentContext' in b)) return 'N';
  // a control character in a value would split the output line: written as `\<code>`
  return 'S' + NAMES.map(k => b.sentContext[k] ?? '-').join(',').replace(/[\x00-\x1f]/g, c => `\\${c.charCodeAt(0)}`);
}

function run(c) {
  const blocks = blocksOf(c.blocks);
  if (c.p === 'P') {
    const r = m.pickContextBlocks(c.engine, und(c.resume), clone(c.binding0), blocks);
    let send = 0, pending = 0;
    NAMES.forEach((k, i) => {
      if (r.send[k] !== undefined) send |= 1 << i;
      if (r.pending[k] !== undefined) {
        pending |= 1 << i;
        if (r.pending[k] !== m.contextFingerprint(blocks[k])) send = 'BADPRINT';
      }
    });
    return String(typeof send === 'string' ? send : send | (pending << 3) | ((r.skipped ? 1 : 0) << 6));
  }
  const s = new m.SentContexts();
  s.pick('t1', c.engine, und(c.resume), clone(c.binding0), blocks);
  const session = { engineThreads: c.binding1 === null ? {} : { a: clone(c.binding1) } };
  if (c.compact) s.markCompacted(session, 'a', c.compact === 1 ? 't1' : 't2');
  s.recordCompleted(session, 'a', c.rec ? 't2' : 't1', c.thread);
  return slot(session.engineThreads.a);
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
process.stdout.write(cases.map(run).join('\n') + '\n');
