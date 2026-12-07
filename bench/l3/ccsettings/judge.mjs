// Usage: node judge.mjs <lair-copy> <cases.json> [--print-cuts]
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [copy, casesFile, flag] = process.argv.slice(2);
const renderer = readFileSync(join(copy, 'src/renderer/completion-settings.ts'), 'utf8').split('\n');
const shared = readFileSync(join(copy, 'src/shared/code-completion.ts'), 'utf8').split('\n');
const lines = (source, first, last = first) => source.slice(first - 1, last).join('\n');
const r = (first, last) => lines(renderer, first, last);
const blocked = lines(shared, 13, 19);
const functions = [
  lines(shared, 4, 5), r(13), r(16, 19), r(22, 24), r(47, 50), r(56, 65),
  r(76), r(78, 80), r(92, 103), r(106, 110), r(119, 125), r(136, 145),
];
const disabled = r(190);
const providers = [r(198, 199), r(201, 202)];
const models = r(214, 215);
const load = r(228);
const status = r(234);
const discard = r(260, 261);
const cuts = [blocked, ...functions, disabled, ...providers, models, load, status, discard];
if (flag === '--print-cuts') {
  process.stdout.write(JSON.stringify(cuts));
  process.exit(0);
}

const prelude = `
const t = (key, args = {}) => key + '|' + JSON.stringify(args);
let markMode = false;
const wireLocal = (key, text) => markMode ? { key, text } : text;
const ENGINE_LABELS = { codex: 'Codex', grok: 'Grok', claude: 'Claude' };
const app = {};
const window = { lair: { remote: {} } };
let supports, input, edited, busy, statusText;
const hostSupports = key => key === 'remote-tools' && supports;
const inputOpen = () => input;
const asciiLower = text => text.replace(/[A-Z]/g, c => c.toLowerCase());
`;
const wrappers = `
export function evaluate(c) {
  const mode = c.local || c.open ? 'local' : (c.remote || c.shown ? 'remote' : 'other');
  window.lair.remote.mode = mode;
  supports = c.supports ?? c.shown;
  input = c.input;
  edited = c.edited;
  busy = c.busy;
  statusText = c.status ?? '';
  markMode = c.k === 'mark';
  app.backendUnavailable = c.backend;
  const setting = c.has === false ? undefined : {
    enabled: c.enabled,
    format: c.sf,
    source: c.account ? { kind: 'account', accountId: c.id, model: c.sm }
      : { kind: 'address', baseUrl: c.url ?? '', model: c.sm },
  };
  const view = { ready: c.ready, setting, host: c.host, problem: c.problem, problemI18n: 'problem' };
  const engines = {};
  for (const [engine, id, kind, messages, models] of c.accounts ?? []) {
    (engines[engine] ??= { accounts: [] }).accounts.push({
      id, name: id, provider: kind === 'absent' ? undefined : { kind, api: messages ? 'messages' : 'responses', models },
    });
  }
  app.snapshot = c.snapshot === false ? undefined : {
    codeCompletion: (c.view ?? c.shown ?? true) ? view : undefined, engines,
  };
  Object.assign(form, { provider: c.provider, baseUrl: c.address, model: c.model, format: c.format });
  switch (c.k) {
    case 'address': return ADDRESS;
    case 'blocked': return completionBlockedName(c.path);
    case 'shown': return completionShown();
    case 'open': return completionOpen();
    case 'active': return completionActive(c.path);
    case 'mark': {
      const result = completionMark(c.path, c.failure === null ? null : { text: c.failure, i18n: 'failure' });
      if (result === null) return ['Hidden', null, null, null];
      const detail = JSON.parse(result.text.slice(result.text.indexOf('|') + 1)).detail;
      if (detail === t('settings.completion.markBlocked')) return ['Blocked', null, null, null];
      if (detail === t('settings.completion.markNotReady')) return ['NotReady', c.problem, null, null];
      if (detail?.key === 'problem') return ['NotReady', detail.text, null, null];
      if (detail?.key === 'failure') return ['Failure', detail.text, null, null];
      if (detail !== c.host + ' · ' + c.sm) throw new Error('unexpected mark detail');
      return ['Fine', null, c.host, c.sm];
    }
    case 'accounts': return usableAccounts().map(({ account }) => account.id);
    case 'form': return formOfSetting(setting);
    case 'dirty': return draftDirty();
    case 'current': {
      const result = currentSetting(c.enabled);
      if (result === t('settings.completion.needModel')) return ['NeedModel', null];
      if (result === t('settings.completion.needAddress')) return ['NeedAddress', null];
      return result.source.kind === 'address' ? ['Address', result.source.baseUrl] : ['Account', result.source.accountId];
    }
    case 'providers': {
      const accounts = c.ids.map(id => ({ engine: 'codex', account: { id, name: id } }));
      ${providers.join('\n')}
      return providers.map(([id]) => id);
    }
    case 'models': {
      const accounts = [{ account: { id: form.provider, provider: { models: c.listed } } }];
      ${models}
      return models;
    }
    case 'disabled': {
      ${disabled}
      return disabled;
    }
    case 'load': {
      const disabled = c.disabled;
      const load = {};
      ${load}
      return load.disabled;
    }
    case 'status': {
      const status = {};
      ${status}
      return status.textContent || null;
    }
    case 'discard': {
      ${discard}
      return form;
    }
    default: throw new Error('unknown entry ' + c.k);
  }
}
`;

const specBlocked = blocked.replace(/\((path\.split\(.*\)\.pop\(\) \?\? '')\)\.toLowerCase\(\)/, 'asciiLower($1)');
if (specBlocked === blocked) throw new Error('missing KD-2 substitution');
const build = source => import('data:text/javascript,' + encodeURIComponent(stripTypeScriptTypes(
  [prelude, source, ...functions, wrappers].join('\n'),
)));
const [lair, spec] = await Promise.all([build(blocked), build(specBlocked)]);
const txt = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const opt = s => s == null ? '-' : txt(s);
const bit = b => Number(Boolean(b));
const vec = values => [values.length, ...values.map(txt)];
const settings = c => [bit(c.account), txt(c.id), opt(c.url), txt(c.sm), c.sf];
function renderAnswer(k, value) {
  if (typeof value === 'boolean') return String(bit(value));
  if (k === 'mark' || k === 'current') return [value[0], ...value.slice(1).map(opt)].join(' ');
  if (k === 'form' || k === 'discard') return [txt(value.provider), txt(value.baseUrl), txt(value.model), value.format].join(' ');
  if (Array.isArray(value)) return vec(value).join(' ');
  return opt(value);
}
function packet(c) {
  switch (c.k) {
    case 'address': return [];
    case 'blocked': return [txt(c.path)];
    case 'shown': return [bit(c.local), bit(c.remote), bit(c.supports), bit(c.view)];
    case 'open': return [bit(c.local), bit(c.shown), bit(c.input)];
    case 'active': return [bit(c.open), bit(c.ready), bit(c.enabled), txt(c.path)];
    case 'mark': return [bit(c.open), bit(c.enabled), txt(c.path), bit(c.ready), opt(c.failure), opt(c.problem), txt(c.host), txt(c.sm)];
    case 'accounts': {
      const rows = c.accounts.filter(([, , kind]) => kind !== 'absent');
      return [rows.length, ...rows.flatMap(([engine, id, kind, messages, models]) =>
        [engine, txt(id), bit(kind === 'local'), bit(kind === 'custom'), bit(messages), ...vec(models)])];
    }
    case 'form': return settings(c);
    case 'dirty': return [bit(c.edited), bit(c.has), ...settings(c), txt(c.provider), txt(c.address), txt(c.model), c.format, txt('address')];
    case 'current': return [txt(c.provider), txt(c.model), txt(c.address), txt('address')];
    case 'providers': return [txt(c.provider), ...vec(c.ids)];
    case 'models': return [opt(c.model), ...vec(c.listed)];
    case 'disabled': return [bit(c.snapshot), bit(c.backend), bit(c.busy), bit(c.input)];
    case 'load': return [bit(c.disabled), txt(c.address)];
    case 'status': return [txt(c.status), bit(c.enabled), bit(c.ready), opt(c.problem)];
    case 'discard': return [bit(c.has), ...settings(c)];
    default: throw new Error('unknown packet ' + c.k);
  }
}
for (const c of JSON.parse(readFileSync(casesFile, 'utf8'))) {
  process.stdout.write([
    renderAnswer(c.k, spec.evaluate(c)), renderAnswer(c.k, lair.evaluate(c)), [c.k, ...packet(c)].join(' '),
  ].join('\t') + '\n');
}
