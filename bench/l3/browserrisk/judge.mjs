// LMAP-ADM output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>|<spec>` line per case.
// run.py's lair copy holds risk.ts, the judged ranges of Lair dc75b4738 (asserted by number and sha256; Node strips the
// types and runs them as written), and spec.ts, the same text with run.py's regex edits for the known differences:
//   KD-1 trim() and \s are ASCII white space (9..13, 32) in the port;
//   KD-2 a UTF-16 cut that would keep half a surrogate pair stops before the pair.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const R = await import(pathToFileURL(join(lair, 'risk.ts')).href);
const S = await import(pathToFileURL(join(lair, 'spec.ts')).href);
const KINDS = R.BROWSER_ACTION_RISKS;
const MODES = ['ask', 'site', 'allow'];

const hex = s => s === '' ? '-' : Buffer.from(s, 'utf8').toString('hex');
const codes = list => list.length ? list.map(k => { const i = KINDS.indexOf(k); if (i < 0) throw new Error(k); return i; }).join(',') : '-';
const bits = x => { const b = Buffer.alloc(8); b.writeDoubleBE(x); return b.toString('hex'); };

// f: [empty, tag, role, name, inForm, isSubmit, isButton, textual, method, formOrigin, inDialog, context, isSearch, frameOrigin]
const facts = f => f === null ? null : ({ empty: f[0], tag: f[1], role: f[2], name: f[3], type: '', secret: false,
  inForm: f[4], isSubmit: f[5], isButton: f[6], textual: f[7], method: f[8], formOrigin: f[9], dest: '', destKey: '',
  inDialog: f[10], context: f[11], isSearch: f[12], frameUrl: '', frameOrigin: f[13] });

const summary = s => s === undefined ? 'none' : hex(s);
const ratio = r => r === undefined ? 'none' : [r.x, r.y, r.width, r.height].map(bits).join(' ');

// the judged answer of case c by module M (risk.ts or spec.ts)
const answer = (M, c) => {
  if (c.p === 'C') return codes(M.classifyWords(c.t));
  if (c.p === 'F') return codes(c.implicit ? M.judgeFacts(facts(c.f), { implicit: true }) : M.judgeFacts(facts(c.f)));
  if (c.p === 'U') return codes(M.judgeUpload(facts(c.f), c.button));
  if (c.p === 'P') return codes(M.judgePress(facts(c.f), c.kind === 0 ? 'enter' : 'space'));
  if (c.p === 'D') return codes(M.judgeDialog(c.ty, c.t));
  if (c.p === 'G') {
    let modes;
    if (!c.noModes) {
      modes = {};
      c.modes.forEach((m, k) => { if (m >= 0) modes[KINDS[k]] = MODES[m]; });
    }
    return M.grantsCover(c.origin, c.risks.map(k => KINDS[k]), c.hasGrants ? c.grants : undefined, modes) ? '1' : '0';
  }
  if (c.p === 'S') return summary(M.summarizeText(c.t, c.secret));
  if (c.p === 'R') {
    const f = facts([false, '', '', '', false, false, false, false, '', '', false, '', false, '']);
    if (c.rect) f.rect = { x: c.rect[0], y: c.rect[1], w: c.rect[2], h: c.rect[3] };
    if (c.view) f.view = { w: c.view[0], h: c.view[1] };
    return ratio(M.rectRatio(f));
  }
  if (c.p === 'X') return hex(M.dialogSignature(c.ty, c.t));
  throw new Error('bad case ' + c.p);
};

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const lines = cases.map(c => `${answer(R, c)}|${answer(S, c)}`);
process.stdout.write(lines.join('\n') + '\n');
