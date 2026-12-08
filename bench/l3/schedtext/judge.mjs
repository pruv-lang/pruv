import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// Runs the exact Lair lines (src/backend/schedules.ts + src/shared/schedules.ts constants, assembled and sha256-checked by
// run.py) with host stubs (wire / WireError, wireLocal, engineText, isAbsolute) and prints one answer line per case.
// A case may carry `spec`: the known-difference (KD) spec the Pruv port follows instead of JS (UTF-16 pair split in
// clipValue / headOid.slice, full Unicode toLowerCase); the answer line is the spec answer, and a second file line
// `raw` is printed to stderr-free output only by --raw (run.py counts how many cases JS and the spec disagree).
const [source, data, mode] = process.argv.slice(2);
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const opt = value => value === null || value === undefined ? '~' : hex(value);

globalThis.PATH_MAX = 8192;
globalThis.WireError = class WireError extends Error {
  constructor(wireValue) { super('wire'); this.wire = wireValue; }
};
globalThis.wire = (key, args) => ({ key, args });
globalThis.wireLocal = (w) => w.key.endsWith('outputOmitted') ? `OMIT(${w.args.count})` : 'NOTICE';
globalThis.scheduleStartReason = () => ({ key: 'x' });
globalThis.workText = { in: () => '' };
globalThis.engineText = () => ({ line: () => 'LINE' });
globalThis.ENGINE_TEXT = { scheduleStop: {} };
let absolute = false;
globalThis.isAbsolute = () => absolute;

const javascript = stripTypeScriptTypes(readFileSync(source, 'utf8'), { mode: 'strip' });
const api = await import('data:text/javascript;base64,' + Buffer.from(javascript).toString('base64'));

const KINDS = ['every', 'daily', 'weekdays', 'weekly', 'hourly', 'once', 'github'];
const EVENTS = ['pr-opened', 'checks-failed', 'issue-labeled'];
const SOURCES = ['delegation', 'task', 'webhook', 'connector', 'bogus'];
const REASONS = ['app-off', 'not-checked', 'too-old', 'previous-running', 'too-many', 'changed', 'no-permission', 'precheck-empty', 'partial', 'busy'];
const key = error => {
  if (!(error instanceof WireError)) throw error;
  return error.wire;
};
const slotValue = (slot, text) => slot === 'undefined' ? undefined : slot === 'empty' ? '' : slot === 'text' ? text : 5;
const none = v => v === null ? undefined : v;

function repeatOf(r) {
  return { kind: KINDS[r.kind], seconds: r.seconds, time: r.time, day: none(r.day), minute: r.minute, at: r.at, event: EVENTS[r.event],
    branch: none(r.branch), labels: none(r.labels), authors: none(r.authors), drafts: r.drafts, anyone: r.anyone };
}

// KD spec for sameTrigger: JS toLowerCase is full Unicode; the port folds ASCII only. Map every non-ASCII code point to a
// caseless private-use character so JS's toLowerCase becomes the identity on it.
function asciiOnly(a, b) {
  const map = new Map();
  const mapText = text => [...text].map(ch => {
    if (ch.codePointAt(0) < 128) return ch;
    if (!map.has(ch)) map.set(ch, String.fromCodePoint(0xE000 + map.size));
    return map.get(ch);
  }).join('');
  const lists = repeat => ({ ...repeat, labels: repeat.labels && repeat.labels.map(mapText), authors: repeat.authors && repeat.authors.map(mapText) });
  return [lists(a), lists(b)];
}

// KD spec for clipValue / headOid.slice: cut at the last whole character that fits `max` UTF-16 units.
function specClip(text, max) {
  if (text.length <= max) return text;
  let out = '';
  let units = 0;
  for (const ch of text) {
    if (units + ch.length > max) break;
    out += ch;
    units += ch.length;
  }
  return out + '…';
}
const specSlice = (text, max) => { let out = ''; let u = 0; for (const ch of text) { if (u + ch.length > max) break; out += ch; u += ch.length; } return out; };

function stopParts(parts) {
  if (parts === undefined) return 'none';
  const items = [];
  for (const part of parts.slice(1)) {
    if (typeof part === 'string') continue;
    const name = part.key.split('.').pop();
    if (name === 'scheduleStopRuns') items.push(`runs=${part.args.count}`);
    else if (name === 'scheduleStopUntil') items.push(`until=${hex(part.args.at)}`);
    else items.push(`when=${hex(part.args.text)}`);
  }
  return items.join(';');
}

function run(c, spec) {
  switch (c.op) {
    case 'R': {
      const w = api.repeatText(repeatOf(c.repeat));
      return w.key + Object.entries(w.args ?? {}).map(([k, v]) => `|${k}=${hex(String(v))}`).join('');
    }
    case 'M': {
      try {
        const r = api.checkScheduleModel(slotValue(c.slot === 'missing' ? 'undefined' : c.slot, c.text), 'codex', c.allow);
        return r === '' ? 'empty' : 'keep';
      } catch (error) {
        const w = key(error);
        return w.key.endsWith('modelMissing') ? 'missingBad' : 'bad';
      }
    }
    case 'A': {
      const check = f => { try { f(); return 'ok'; } catch (error) { key(error); return 'bad'; } };
      return check(() => api.checkScheduleEngineAccount(c.any, c.auto ? 'auto' : 'x')) + ',' +
        check(() => api.checkScheduleEngineChat(c.any, c.same ? { kind: 'same' } : { kind: 'new' }));
    }
    case 'N': {
      try {
        api.checkNotifyParent(c.notify === 'unset' ? undefined : c.notify === 'bool' ? true : 'x', c.same ? { kind: 'same' } : { kind: 'new' });
        return 'good';
      } catch (error) {
        return key(error).key.endsWith('chatShape') ? 'shape' : 'needsSameChat';
      }
    }
    case 'T': {
      absolute = c.abs;
      let raw;
      if (!c.shaped) raw = null;
      else {
        raw = { source: SOURCES[c.source] };
        const set = (name, slot, text) => { const v = slotValue(slot, text); if (v !== undefined) raw[name] = v; };
        set('sessionId', c.session[0], c.session[1]);
        set('scheduleId', c.schedule[0], c.schedule[1]);
        if (c.command[0]) raw.command = c.command[1]; else raw.command = 5;
        set('cwd', c.cwd[0], c.cwd[1]);
      }
      try {
        const t = api.checkScriptTrigger(raw);
        return `ok|${t.source}|${opt(t.sessionId ?? t.scheduleId)}|${hex(t.command ?? '')}|${opt(t.cwd)}`;
      } catch (error) {
        const w = key(error);
        const name = w.key.split('.').pop();
        if (name === 'fieldShape') return 'bad=Shape';
        if (name === 'triggerId') return w.args.field.endsWith('sessionId') ? 'bad=SessionId' : 'bad=ScheduleId';
        if (name === 'localCommandLength') return 'bad=CommandLength';
        if (name === 'localCommandOneLine') return 'bad=CommandOneLine';
        if (name === 'triggerCwd') return 'bad=Cwd';
        if (name === 'triggerSource') return 'bad=Source';
        throw new Error('unmapped ' + w.key);
      }
    }
    case 'S': {
      const item = { id: 'i', stop: c.hasWhen ? { when: 'w' } : undefined, stopGen: c.itemUndef ? undefined : c.itemGen,
        done: false, doneReason: c.done ? 'stopped' : undefined, repeat: { kind: 'daily' } };
      const runValue = c.hasRun ? { turnId: c.turnSame ? 't' : 'u', stopGen: none(c.runGen) } : undefined;
      return String(api.scheduleStopContext(item, runValue, 't', 'ko') !== undefined);
    }
    case 'D': {
      const stop = {};
      if (c.maxRuns !== null) stop.maxRuns = c.maxRuns;
      if (c.until !== null) stop.until = c.until;
      if (c.when !== null) stop.when = c.when;
      const answer = stopParts(api.describeStop(stop));
      if (spec && c.when !== null) {
        const squeezed = c.when.replace(/\s+/g, ' ');
        return answer.replace(/when=[0-9a-f-]+$/, `when=${hex(specClip(squeezed, 120))}`);
      }
      return answer;
    }
    case 'Q': {
      let [a, b] = [repeatOf(c.a), repeatOf(c.b)];
      if (spec) [a, b] = asciiOnly(a, b);
      return String(api.sameTrigger(a, b));
    }
    case 'E': {
      const i = c.info;
      const oid = spec ? specSlice(i.headOid, 7) : i.headOid;
      return hex(api.eventPromptText({ kind: i.kind, repo: i.repo, number: i.number, title: i.title, url: i.url, actor: i.actor,
        baseBranch: i.baseBranch, headBranch: i.headBranch, headOid: oid, label: i.label, ready: i.ready, at: i.at }));
    }
    case 'P': return hex(api.precheckPromptText(c.body, 'ko'));
    case 'C': {
      return hex(api.clippedTaskOutput(c.text, c.tail, 'ko', c.notice ? { key: 'notice', args: {} } : undefined, none(c.collected)));
    }
    case 'K': return hex(api.skipText(REASONS[c.reason]));
    default: throw new Error('op ' + c.op);
  }
}

const cases = JSON.parse(readFileSync(data, 'utf8'));
const lines = [];
let differ = 0;
for (const c of cases) {
  const spec = run(c, c.kd === true);
  if (c.kd === true && run(c, false) !== spec) differ += 1;
  lines.push(spec);
}
console.log(lines.join('\n'));
if (mode === '--count') console.error(`kd-differ ${differ}`);
