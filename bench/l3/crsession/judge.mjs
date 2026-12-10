// LMAP-FI / LMAP-ZF judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>\t<spec>` line per case on stdout.
// run.py's lair copy holds lair.ts and spec.ts: a host prelude (wire / wireOf / wireLocal, limitBlocksPicked,
// isLimitedNow, createSessionIssue, cleanWebPolicy, assertFolderChoice, joinCardLines stand-ins driven by the case) and then the exact
// source lines of src/backend/app-action-create-session.ts (13-309), inputs/sessions.ts (21-26) and inputs/common.ts
// (CONTROL_CHARS 26, TEXT_MAX 39) at dc75b4738 (read by run.py, asserted by sha256). spec.ts is lair.ts with the port's rules (README
// KD rows). Value fields: `-` absent (undefined), `#` not a string (5, or null where the TS reads string | null),
// `s<hex>` a string. Output forms: harness.rs `case!`.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const mods = {
  ts: await import(pathToFileURL(join(lair, 'lair.ts')).href),
  spec: await import(pathToFileURL(join(lair, 'spec.ts')).href),
};

const USES = ['ok', 'limited', 'logged-out', 'unusable'];
const unhex = h => Buffer.from(h, 'hex').toString('utf8');
const val = (v, nonString = 5) => v === '-' ? undefined : v === '#' ? nonString : unhex(v.slice(1));
const hexList = h => h === '.' ? [] : h.split(',').map(k => unhex(k.slice(1)));
const valList = h => h === '.' ? [] : h.split(',').map(k => val(k));
const numList = h => h === '.' ? [] : h.split(',').map(Number);
// hex up to 64 UTF-8 bytes, else `#<bytes>:<FNV-1a 32 hex>` (harness.rs dig).
function dig(s) {
  const b = Buffer.from(s, 'utf8');
  if (b.length <= 64) return b.toString('hex') || '-';
  let h = 0x811c9dc5;
  for (const c of b) { h ^= c; h = Math.imul(h, 0x01000193) >>> 0; }
  return `#${b.length}:${h.toString(16).padStart(8, '0')}`;
}
const repr = v => v === undefined ? 'A' : typeof v !== 'string' ? 'N' : 'S' + dig(v);
const put = (o, k, v) => { if (v !== undefined) o[k] = v; return o; };
const parentOf = c => id => c.pexists ? put(put({}, 'engine', val(c.pengine)), 'account', val(c.paccount ?? '-')) : undefined;

async function one(m, c) {
  switch (c.p) {
    case 'R': {
      const args = put({}, 'parentSessionId', val(c.psid));
      m.resolveThisParent(val(c.name), args, 'SID');
      return repr(args.parentSessionId);
    }
    case 'E': {
      const args = put(put(put({}, 'engine', val(c.engine)), 'model', val(c.model)), 'parentSessionId', val(c.psid));
      const r = m.fillCreateEngine('request.create-session', args, 'en', {
        parent: parentOf(c), enginesWithModel: () => hexList(c.owners), newChatEngine: () => val(c.fallback) });
      return r ? 'X' + r.i18n.key : 'K' + repr(args.engine);
    }
    case 'A': {
      const args = put(put(put({}, 'account', val(c.account)), 'engine', val(c.engine)), 'parentSessionId', val(c.psid));
      if (c.preauto) args.accountAuto = true;
      const uk = hexList(c.ukeys), uv = numList(c.uvals);
      m.fillCreateAccount('request.create-session', args, {
        parent: parentOf(c), newChatAccount: () => val(c.fallback, null),
        use: (_e, id) => USES[id === undefined ? c.login : uk.includes(id) ? uv[uk.indexOf(id)] : 0] });
      const auto = args.accountAuto === true ? '1' : args.accountAuto === undefined ? '0' : '?';
      return `${repr(args.account)} auto=${auto}`;
    }
    case 'U': {
      const login = c.login === 0 ? undefined : { removed: c.login === 1 };
      return m.accountUse(val(c.engine), val(c.account), {
        login: () => login, info: () => ({ state: c.state ? 'login-required' : 'ready', lim: !!c.lim, limNow: !!c.limnow }),
        find: () => c.found ? { engine: val(c.fengine) } : undefined, authBlocked: () => !!c.blocked });
    }
    case 'W': {
      const args = put(put({}, 'engine', val(c.engine)), 'account', val(c.account));
      let seen = '';
      const r = m.createSessionLimitWarning('request.create-session', args, 'en', (e, a) => {
        seen = dig(e) + ' ' + repr(a);
        return USES[a === undefined ? c.lu : c.au];
      });
      return seen + ' ' + (r === undefined ? 'N' : 'Y');
    }
    case 'H': {
      const keys = hexList(c.keys), vals = c.vals === '.' ? [] : c.vals.split(',');
      const args = Object.fromEntries(keys.map((k, i) => [k, vals[i] === 'u' ? undefined : 1]));
      const kept = Object.keys(m.stripCreateExtras(val(c.name), args));
      return (m.hasCreateExtras(val(c.name), args) ? 'Y ' : 'N ') + (kept.map(k => 'k' + dig(k)).join(',') || '.');
    }
    case 'P': {
      const args = put(put(put({}, 'title', val(c.title)), 'text', val(c.text)), 'tag', val(c.tag));
      const ids = hexList(c.ids), names = valList(c.names), shown = valList(c.shown);
      let read = false;
      const r = await m.createSessionPrecheck(args, 'en', async () => {
        read = true;
        return c.read ? ids.map((id, i) => put(put({ id }, 'name', names[i]), 'displayName', shown[i])) : undefined;
      });
      return (r.ok ? 'O' + (r.tagId === undefined ? '-' : dig(r.tagId)) : 'X' + r.i18n.key) + (read ? ' r' : '');
    }
    case 'C': {
      const r = m.createSessionCardLines(put(put(put({}, 'title', val(c.title)), 'tag', val(c.tag)), 'text', val(c.text)));
      return r === undefined ? 'U' : r.map(([w]) => w.key.split('.').pop() + '=' + dig(w.args.value)).join(' ');
    }
    case 'Q': {
      globalThis.__ISSUE = c.issue ? put(put(put({}, 'path', c.keys === 'n' ? undefined : hexList(c.keys).map(key => ({ key }))),
        'expected', val(c.exp)), 'received', val(c.rec)) : undefined;
      globalThis.__WK = c.wk; globalThis.__FK = c.fk;
      const args = put({ engine: 'codex' }, 'web', val(c.web));
      try {
        const r = m.createSessionShapeProblem(val(c.name), args, 'en', t => t);
        if (r === undefined) return 'U';
        if (!c.issue) return `V ${r.path} ${r.i18n.key}`;
        return `I ${dig(r.path)} ${dig(r.expected)} ${dig(r.i18n.args.received)} h${r.message.endsWith('ai_targets for model.') ? 1 : 0} ${r.i18n.key}`;
      } catch (e) {
        if (e?.rethrown) return 'T';
        throw e;
      }
    }
    case 'L': {
      const created = c.created ? put(put(put({}, 'projectPath', val(c.pp)), 'noFolder', c.nf ? true : undefined),
        'isolation', c.iso ? {} : undefined) : undefined;
      if (created && c.cf) created.chatFolder = put(put({}, 'made', c.made ? true : undefined), 'fallback', val(c.fb));
      const r = m.createSessionPlace(created);
      return r.workFolderPending ? 'P' : r.workFolder !== undefined ? 'F' + dig(r.workFolder) : '-';
    }
    case 'F': {
      const args = put(put({}, 'title', val(c.title)), 'text', val(c.text));
      const calls = [];
      const r = await m.createSessionFollow('SID', args, val(c.tagid), 'en', async (name) => {
        const k = c.res[calls.length];
        calls.push(name);
        if (k === 'o') return { ok: true, result: put({}, 'status', val(c.st)) };
        return put(put({ ok: false, message: 'm' }, 'unknown', k === 'u' ? true : undefined), 'i18n', k === 'i' ? { key: 'given' } : undefined);
      });
      const x = r.result;
      return [`did=${x.did.join(',') || '.'}`, `step=${x.step ?? '-'}`, `notRun=${x.notRun ? x.notRun.join(',') || '.' : '-'}`,
        `unk=${r.failure ? (r.failure.unknown ? 1 : 0) : '-'}`, `uf=${x.unknown === true ? 1 : 0}`, `key=${r.failure ? r.failure.i18n.key : '-'}`,
        `sent=${x.sent === undefined ? '-' : 'S' + dig(x.sent)}`, `calls=${calls.join(',') || '.'}`].join(' ');
    }
    case 'M': {
      const p = m.createSessionParams('en');
      return `${Object.keys(p).join(',')} ${p.title.maxLength},${p.tag.maxLength},${p.text.maxLength}`;
    }
    default: throw new Error('bad case ' + c.p);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const out = [];
for (const c of cases) out.push(`${await one(mods.ts, c)}\t${await one(mods.spec, c)}\n`);
process.stdout.write(out.join(''));
