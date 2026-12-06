// LMAP-OL. Usage: node judge.mjs <lair copy dir> <cases.json> [harness-cases.txt]
import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

// Exact excerpts from Lair ea9c703a.
const excerpts = [
  ["src/desktop/provider-keys.ts", 9, [
    "const ACCOUNT_ID = /^acc_[0-9a-f]{16}$/;",
    "const MAX_KEY = 4096;",
  ]],
  ["src/desktop/provider-keys.ts", 12, [
    "export const keyUnavailableReason = (): string => t('desktopSystem.keys.unavailable');",
  ]],
  ["src/desktop/provider-keys.ts", 16, [
    "export function providerKeyStatus(): ProviderKeyStatus {",
    "  try {",
    "    if (!safeStorage.isEncryptionAvailable()) return { available: false, reason: keyUnavailableReason() };",
    "    if (process.platform === 'linux' && safeStorage.getSelectedStorageBackend() === 'basic_text') return { available: false, reason: keyUnavailableReason() };",
    "    return { available: true };",
    "  } catch { return { available: false, reason: keyUnavailableReason() }; }",
    "}",
  ]],
  ["src/desktop/provider-keys.ts", 24, [
    "export function validAccountId(value: unknown): value is string { return typeof value === 'string' && ACCOUNT_ID.test(value); }",
  ]],
  ["src/desktop/provider-keys.ts", 27, [
    "export function cleanProviderKey(value: unknown): string {",
    "  if (typeof value !== 'string') throw new Error(t('desktopSystem.keys.badFormat'));",
    "  const key = value.trim();",
    "  if (!key) throw new Error(t('desktopSystem.keys.empty'));",
    "  if (key.length > MAX_KEY) throw new Error(t('desktopSystem.keys.tooLong', { max: MAX_KEY }));",
    "  // eslint-disable-next-line no-control-regex",
    "  if (/[\\u0000-\\u001f\\u007f-\\u009f\\u2028\\u2029]/.test(key)) throw new Error(t('desktopSystem.keys.control'));",
    "  return key;",
    "}",
  ]],
  ["src/desktop/participant-keys.ts", 11, [
    "const PERSON_ID = /^[a-f\\d]{8}-[a-f\\d]{4}-[a-f\\d]{4}-[a-f\\d]{4}-[a-f\\d]{12}$/i;",
    "const PROVIDERS: readonly ParticipantKeyProvider[] = ['anthropic', 'openai'];",
    "const MIN_KEY = 20;",
    "const MAX_KEY = 400;",
  ]],
  ["src/desktop/participant-keys.ts", 16, [
    "const validPerson = (value: unknown): value is string => typeof value === 'string' && PERSON_ID.test(value);",
    "const validProvider = (value: unknown): value is ParticipantKeyProvider => typeof value === 'string' && (PROVIDERS as readonly string[]).includes(value);",
  ]],
  ["src/desktop/participant-keys.ts", 21, [
    "export function cleanParticipantKey(value: unknown): string {",
    "  if (typeof value !== 'string') throw new Error(t('desktopSystem.keys.badFormat'));",
    "  const key = value.trim();",
    "  if (key.length < MIN_KEY || key.length > MAX_KEY) throw new Error(t('desktopSystem.keys.participantLength', { min: MIN_KEY, max: MAX_KEY }));",
    "  // eslint-disable-next-line no-control-regex",
    "  if (/[\\u0000-\\u001f\\u007f-\\u009f\\u2028\\u2029]/.test(key)) throw new Error(t('desktopSystem.keys.control'));",
    "  return key;",
    "}",
  ]],
  ["src/desktop/participant-keys.ts", 42, [
    "        const [personId, provider, ...rest] = name.split(':');",
    "        if (!rest.length && validPerson(personId) && validProvider(provider) && typeof sealed === 'string') keys[name] = sealed;",
  ]],
];

const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
function unhex(value) {
  const text = value === '-' ? '' : Buffer.from(value, 'hex').toString('utf8');
  assert.equal(hex(text), value, 'expected canonical UTF-8 hex');
  return text;
}

function buildCases(seed, count) {
  const cases = ['C'];
  const add = (kind, value) => cases.push(kind + ' ' + hex(value));
  for (let bits = 0; bits < 16; bits++) {
    cases.push('S ' + [0, 1, 2, 3].map(i => (bits >> i) & 1).join(' '));
  }

  const account = 'acc_0123456789abcdef';
  for (const id of [account, 'acc_0123456789ABCDEF', 'acct0123456789abcdef',
    account.slice(0, -1), account + 'a', account.slice(0, -1) + 'g',
    account.slice(0, -1) + 'é', account + '\n', '']) add('A', id);
  const uuid = '01234567-abcd-ABcd-9876-abcdef012345';
  const people = [uuid, uuid.toLowerCase(), uuid.toUpperCase(), uuid.replaceAll('-', ''),
    uuid.replace('-a', 'a-'), uuid.slice(0, -1), uuid + '1', 'g' + uuid.slice(1),
    'é' + uuid.slice(1), uuid + '\n', ''];
  const providers = ['anthropic', 'openai', 'Anthropic', 'openai2', '', 'open', 'openai\n'];
  for (const person of people) add('P', person);
  for (const provider of providers) add('V', provider);
  for (const name of [...people.flatMap(person => [person, person + ':openai']),
    ...providers.map(provider => uuid + ':' + provider), uuid + ':openai:x',
    uuid + ':anthropic:', ':openai', ':', 'é결😀:openai', 'é결😀', 'a;b:c']) {
    add('L', name);
    add('E', name);
  }

  const controls = [
    ...Array.from({ length: 32 }, (_, i) => String.fromCharCode(i)),
    ...Array.from({ length: 33 }, (_, i) => String.fromCharCode(127 + i)),
    '\u2028', '\u2029',
  ];
  const neighbours = [' ', '\u00a0', '\u00a1', '\u2027', '\u202a'];
  const whitespace = ' \t\n\r\v\f\u00a0\u1680\u2000\u200a\u2028\u2029\u202f\u205f\u3000\ufeff';
  let state = (seed >>> 0) || 1;
  function next() {
    state ^= state << 13;
    state ^= state >>> 17;
    state ^= state << 5;
    return state >>> 0;
  }

  for (const [kind, min, max] of [['K', 1, 4096], ['Q', 20, 400]]) {
    const put = raw => add(kind, raw);
    const base = 'a'.repeat(min + 1);
    for (const raw of ['', whitespace, whitespace + base + whitespace]) put(raw);
    for (const n of [min - 1, min, min + 1, max - 1, max, max + 1]) {
      for (const ch of ['a', 'é', '결', '😀']) {
        put(ch.repeat(Math.floor(n / ch.length)) + 'a'.repeat(n % ch.length));
      }
      if (n >= 2) put('a'.repeat(n - 2) + '😀');
    }
    for (const ch of [...controls, ...neighbours]) {
      put(base + ch + base);
      put(ch + base);
      put(base + ch);
    }
    put('a\0' + 'a'.repeat(max));
    put(min > 1 ? 'a\0b' : '\0');
    const alphabet = ['a', 'Z', '9', 'é', '결', '😀', ...neighbours];
    for (let i = 0; i < count; i++) {
      const target = next() % 2 ? next() % (max + 9) : Math.max(0, min - 3) + next() % 8;
      let key = '';
      while (key.length < target) {
        const ch = alphabet[next() % alphabet.length];
        key += key.length + ch.length <= target ? ch : 'a';
      }
      if (key && i % 3 === 0) {
        const chars = Array.from(key);
        chars.splice(next() % chars.length, 0, controls[next() % controls.length]);
        key = chars.join('');
      }
      put(i % 4 === 0 ? whitespace + key + whitespace : key);
    }
  }
  return cases;
}

function judge(lair, casesPath, harnessPath) {
  const sourceLines = new Map();
  const pieces = new Map(excerpts.map(([file, first, lines]) => {
    if (!sourceLines.has(file)) {
      sourceLines.set(file, readFileSync(join(lair, file), 'utf8').split(/\r?\n/));
    }
    lines.forEach((line, i) => assert.equal(sourceLines.get(file)[first + i - 1], line, file + ':' + (first + i)));
    return [file + ':' + first, lines.join('\n')];
  }));
  const providerPiece = first => pieces.get('src/desktop/provider-keys.ts:' + first);
  const participantPiece = first => pieces.get('src/desktop/participant-keys.ts:' + first);
  let status, branch;
  const storage = {
    isEncryptionAvailable() {
      branch = 1;
      if (status.threw && !(status.ok && status.linux)) {
        branch = 3;
        throw new Error('fake encryption query failure');
      }
      return status.ok;
    },
    getSelectedStorageBackend() {
      branch = 2;
      if (status.threw) {
        branch = 3;
        throw new Error('fake backend query failure');
      }
      return status.basic ? 'basic_text' : 'keyring';
    },
  };
  const platform = { get platform() { return status.linux ? 'linux' : 'darwin'; } };
  function load(source, names) {
    return new Function('safeStorage', 'process', 't',
      stripTypeScriptTypes(source.replace(/^export /gm, '')) + '\nreturn { ' + names + ' };'
    )(storage, platform, key => key);
  }
  const provider = load([9, 12, 16, 24, 27].map(providerPiece).join('\n'),
    'MAX_KEY, providerKeyStatus, validAccountId, cleanProviderKey');
  // Reuse the exact filter with a string bound to its host's sealed variable.
  const slot = 'function slotProvider(name: string) {\nconst sealed = "";\nconst keys = {};\n'
    + participantPiece(42) + '\nreturn Object.hasOwn(keys, name) ? provider : undefined;\n}';
  const participant = load([11, 16, 21].map(participantPiece).concat(slot).join('\n'),
    'MIN_KEY, MAX_KEY, validPerson, validProvider, cleanParticipantKey, slotProvider');
  const providerCodes = new Map([['anthropic', 1], ['openai', 2]]);
  const reasonCodes = {
    K: { empty: 1, tooLong: 2, control: 3, badFormat: 4 },
    Q: { participantLength: 1, control: 2, badFormat: 4 },
  };

  function one(kind, value, words) {
    switch (kind) {
      case 'C': return [provider.MAX_KEY, participant.MIN_KEY, participant.MAX_KEY].join('|');
      case 'S': {
        assert.ok(words.length === 4 && words.every(word => /^[01]$/.test(word)));
        const [ok, linux, basic, threw] = words.map(word => word === '1');
        status = { ok, linux, basic, threw };
        branch = undefined;
        const result = provider.providerKeyStatus();
        if (result.available) return 0;
        assert.equal(result.reason, 'desktopSystem.keys.unavailable');
        assert.ok(branch);
        return branch;
      }
      case 'A': return Number(provider.validAccountId(value));
      case 'P': return Number(participant.validPerson(value));
      case 'V': return participant.validProvider(value) ? providerCodes.get(value) : 0;
      case 'L': return providerCodes.get(participant.slotProvider(value)) ?? 0;
      case 'E': return Buffer.byteLength(value.split(':')[0], 'utf8');
      case 'K':
      case 'Q': {
        const clean = kind === 'K' ? provider.cleanProviderKey : participant.cleanParticipantKey;
        let cleaned;
        try {
          cleaned = clean(value);
        } catch (err) {
          const prefix = 'desktopSystem.keys.';
          if (!(err instanceof Error) || !err.message.startsWith(prefix)) throw err;
          const code = reasonCodes[kind][err.message.slice(prefix.length)];
          if (typeof code !== 'number') throw err;
          return code;
        }
        assert.equal(cleaned, value.trim());
        return 0;
      }
      default: throw new Error('unknown case ' + kind);
    }
  }

  const { cases } = JSON.parse(readFileSync(casesPath, 'utf8'));
  const harnessRows = [];
  const output = cases.map(line => {
    const [kind, ...words] = line.split(' ');
    const value = kind === 'C' || kind === 'S' ? undefined : unhex(words[0]);
    const code = one(kind, value, words);
    harnessRows.push(kind === 'K' || kind === 'Q' ? kind + ' ' + hex(value.trim()) : line);
    return [code, code, '-'].join('\t') + '\n';
  });
  if (harnessPath) writeFileSync(harnessPath, harnessRows.join('\n') + '\n');
  process.stdout.write(output.join(''));
}

const [mode, first, second, third] = process.argv.slice(2);
if (mode === '--generate') {
  const seed = Number(second);
  const count = Number(third);
  assert.ok(Number.isSafeInteger(seed) && Number.isSafeInteger(count) && count >= 0);
  writeFileSync(first, JSON.stringify({ cases: buildCases(seed, count) }) + '\n');
} else {
  judge(mode, first, second);
}
