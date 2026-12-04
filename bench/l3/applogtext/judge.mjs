// LMAP-DB output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case on stdout.
// run.py's lair copy holds lair.ts and spec.ts: src/backend/app-log.ts at 0db0d8f2 (whole file, sha256 asserted) with the
// two redaction imports as identity stubs (the host redacts first), probe edits (the stamp is `probe.at`; `append` records
// its text in `probe.out` and throws while `probe.fail`; the stream object gets `get rest()`) and one export line. spec.ts
// is lair.ts with the port's rule (README KD-1). Node strips the types and runs the lines as written. readEnd and
// readLogTail run for real on files the judge writes in a temp folder. Output forms: harness.rs `case!`.
import { readFileSync, mkdtempSync, mkdirSync, writeFileSync, rmSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';
import { tmpdir } from 'node:os';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const ts = await load('lair.ts');
const spec = await load('spec.ts');

const SOURCES = ['main', 'backend', 'speech', 'screen', 'terminal'];  // LogSource (app-log.ts:9), asserted by run.py
const unhex = h => h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8');
// chunks `<hex>*<count>` joined by `+` (harness.rs text_of)
const textOf = t => t === '-' ? '' : t.split('+').map(c => { const [h, k] = c.split('*'); return unhex(h).repeat(Number(k)); }).join('');
// hex up to 64 UTF-8 bytes, else `#<bytes>:<FNV-1a 32 hex>` (harness.rs dig). A lone surrogate encodes as EF BF BD.
function dig(s) {
  const b = Buffer.from(s, 'utf8');
  if (b.length <= 64) return b.toString('hex');
  let h = 0x811c9dc5;
  for (const c of b) { h ^= c; h = Math.imul(h, 0x01000193) >>> 0; }
  return `#${b.length}:${h.toString(16).padStart(8, '0')}`;
}
const hx = s => Buffer.from(s, 'utf8').toString('hex');
const tmp = mkdtempSync(join(tmpdir(), 'lmapdb-judge-'));
let serial = 0;
for (const m of [ts, spec]) m.openAppLog('/judge/data');

function one(m, c) {
  switch (c.p) {
    case 'C': return `${m.MAX_LINE}|${m.LOG_FILES.join(',')}|${SOURCES.join(',')}`;
    case 'P': return hx(m.logDirectory(unhex(c.dir)));
    case 'B': {
      m.probe.at = unhex(c.at); m.probe.out = []; m.probe.fail = false;
      m.logLine(SOURCES[c.source], textOf(c.text));
      if (m.probe.out.length > 1) throw new Error('body wrote twice');
      return dig(m.probe.out.join(''));
    }
    case 'D': {
      m.probe.at = unhex(c.at); m.probe.out = []; m.probe.fail = true;
      for (const n of c.fails) m.logLine('speech', 'x\n'.repeat(n));
      m.probe.out = []; m.probe.fail = false;
      m.logLine('main', 'y');
      if (m.probe.out.length !== 2) throw new Error('no dropped notice');
      return hx(m.probe.out[0]);
    }
    case 'S': {
      let got = [];
      const stream = m.logStream('backend', line => { got.push(line); return false; });
      const out = [];
      for (const ch of c.chunks) {
        got = [];
        stream.write(textOf(ch));
        out.push(`L${got.map(dig).join(',')}|${dig(stream.rest)}`);
      }
      got = [];
      stream.end();
      if (got.length > 1) throw new Error('end flushed two lines');
      out.push(got.length ? `E${dig(got[0])}` : 'N');
      return out.join(';');
    }
    case 'T': {
      // readEnd on a file holding `junk + text`; the limit is the text's bytes, so a cut read starts inside the file
      const text = Buffer.from(textOf(c.text), 'utf8');
      const file = join(tmp, `t${serial++}`);
      writeFileSync(file, c.cut ? Buffer.concat([Buffer.from(unhex(c.junk), 'utf8'), text]) : text);
      const lines = m.readEnd(file, c.cut ? text.length : text.length + 7);
      rmSync(file);
      return lines.map(dig).join(',');
    }
    case 'R': {
      const data = join(tmp, `r${serial++}`);
      const folder = m.logDirectory(data);
      mkdirSync(folder, { recursive: true });
      c.files.forEach((f, k) => { if (f !== '!') writeFileSync(join(folder, m.LOG_FILES[k]), textOf(f)); });
      const tail = m.readLogTail(data, c.count);
      rmSync(data, { recursive: true, force: true });
      if (tail.error) throw new Error(tail.error);
      return tail.lines.map(dig).join(',');
    }
    default: throw new Error('bad case ' + c.p);
  }
}

try {
  const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
  const out = [];
  for (const c of cases) out.push(`${one(ts, c)}\t${one(spec, c)}\n`);
  process.stdout.write(out.join(''));
} finally {
  rmSync(tmp, { recursive: true, force: true });
}
