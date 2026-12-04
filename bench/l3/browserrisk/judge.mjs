// LMAP-AK output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>|<spec>` line per case on stdout.
// run.py's lair copy holds risk.ts: the fixed tables (BROWSER_ACTION_RISKS, BROWSER_ALWAYS_ASK_RISKS,
// BROWSER_RISK_MODE_DEFAULTS, copied lines of shared/schedule-lists.ts and shared/browser-origins.ts) and the exact
// source lines of SAFE_ORDER, WORDS, classifyWords, ordered, judgeFacts, judgeUpload, judgePress, judgeDialog,
// grantsCover, summarizeText, unit, rectRatio and dialogSignature of desktop/browser/action-risk.ts at 657ef63e
// (asserted line by line), plus one export line. Node strips the types and runs them as written.
// The spec column is the TS column except where README.md lists a known difference:
//   KD-1 trim() and \s are ASCII white space (9..13, 32) in the port;
//   KD-2 a UTF-16 cut (slice(0, 120) / slice(0, 200)) that would keep half a surrogate pair stops before the pair.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const R = await import(pathToFileURL(join(lair, 'risk.ts')).href);
const KINDS = R.BROWSER_ACTION_RISKS;
const MODES = ['ask', 'site', 'allow'];

const hex = s => s === '' ? '-' : Buffer.from(s, 'utf8').toString('hex');
const codes = list => list.length ? list.map(k => { const i = KINDS.indexOf(k); if (i < 0) throw new Error(k); return i; }).join(',') : '-';
const bits = x => { const b = Buffer.alloc(8); b.writeDoubleBE(x); return b.toString('hex'); };

// f: [empty, tag, role, name, inForm, isSubmit, isButton, textual, method, formOrigin, inDialog, context, isSearch, frameOrigin]
const facts = f => f === null ? null : ({ empty: f[0], tag: f[1], role: f[2], name: f[3], type: '', secret: false,
  inForm: f[4], isSubmit: f[5], isButton: f[6], textual: f[7], method: f[8], formOrigin: f[9], dest: '', destKey: '',
  inDialog: f[10], context: f[11], isSearch: f[12], frameUrl: '', frameOrigin: f[13] });

// ---- spec copies (KD-1 / KD-2)
const asciiTrim = s => s.replace(/^[\t\n\v\f\r ]+|[\t\n\v\f\r ]+$/g, '');
const cut = (s, n) => { let t = s.slice(0, n); if (t.length && /[\uD800-\uDBFF]$/.test(t)) t = t.slice(0, -1); return t; };
const specSummarize = (text, secret) => {
  if (secret) return undefined;
  const flat = cut(asciiTrim(text.replace(/[\t\n\v\f\r ]+/g, ' ')), 120);
  return flat || undefined;
};
const specDialog = (type, message) => {
  if (type === 'alert') return [];
  const text = asciiTrim(message);
  if (!text) return ['unknown'];
  return KINDS.filter(k => R.classifyWords(text).includes(k));
};
const specSignature = (type, message) => `dialog|${type}|${cut(asciiTrim(message), 200)}`;

const summary = s => s === undefined ? 'none' : hex(s);
const ratio = r => r === undefined ? 'none' : [r.x, r.y, r.width, r.height].map(bits).join(' ');

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const lines = [];
for (const c of cases) {
  let ts, spec;
  if (c.p === 'C') {
    ts = spec = codes(R.classifyWords(c.t));
  } else if (c.p === 'F') {
    ts = spec = codes(c.implicit ? R.judgeFacts(facts(c.f), { implicit: true }) : R.judgeFacts(facts(c.f)));
  } else if (c.p === 'U') {
    ts = spec = codes(R.judgeUpload(facts(c.f), c.button));
  } else if (c.p === 'P') {
    ts = spec = codes(R.judgePress(facts(c.f), c.kind === 0 ? 'enter' : 'space'));
  } else if (c.p === 'D') {
    ts = codes(R.judgeDialog(c.ty, c.t));
    spec = codes(specDialog(c.ty, c.t));
  } else if (c.p === 'G') {
    let modes;
    if (!c.noModes) {
      modes = {};
      c.modes.forEach((m, k) => { if (m >= 0) modes[KINDS[k]] = MODES[m]; });
    }
    const r = R.grantsCover(c.origin, c.risks.map(k => KINDS[k]), c.hasGrants ? c.grants : undefined, modes) ? '1' : '0';
    ts = spec = r;
  } else if (c.p === 'S') {
    ts = summary(R.summarizeText(c.t, c.secret));
    spec = summary(specSummarize(c.t, c.secret));
  } else if (c.p === 'R') {
    const f = facts([false, '', '', '', false, false, false, false, '', '', false, '', false, '']);
    if (c.rect) f.rect = { x: c.rect[0], y: c.rect[1], w: c.rect[2], h: c.rect[3] };
    if (c.view) f.view = { w: c.view[0], h: c.view[1] };
    ts = spec = ratio(R.rectRatio(f));
  } else if (c.p === 'X') {
    ts = hex(R.dialogSignature(c.ty, c.t));
    spec = hex(specSignature(c.ty, c.t));
  } else {
    throw new Error('bad case ' + c.p);
  }
  lines.push(`${ts}|${spec}`);
}
process.stdout.write(lines.join('\n') + '\n');
