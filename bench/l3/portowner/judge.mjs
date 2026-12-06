import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { parseArgs } from 'node:util';

const HERE = dirname(fileURLToPath(import.meta.url));
const COMMIT = '8bd72631';
const SOURCE = 'src/remote/port-owner.ts';
const PINNED = [
  [16, "export interface PortListener { pid: number; name: string; user: string }"],
  [30, "export function parseLsof(text: string): PortListener[] {"],
  [31, "  const found: PortListener[] = [];"],
  [32, "  let current: Partial<PortListener> | null = null;"],
  [33, "  const flush = () => { if (current && current.pid !== undefined) found.push({ pid: current.pid, name: current.name ?? '', user: current.user ?? '' }); };"],
  [34, "  for (const line of text.split('\\n')) {"],
  [35, "    const tag = line[0];"],
  [36, "    const value = line.slice(1);"],
  [37, "    if (tag === 'p') { flush(); current = { pid: Number(value) }; }"],
  [38, "    else if (tag === 'c' && current) current.name = value;"],
  [39, "    else if (tag === 'u' && current) current.user = value;"],
  [40, "  }"],
  [41, "  flush();"],
  [42, "  return found;"],
  [43, "}"],
  [56, "  const found: PortListener[] = [];"],
  [57, "  for (const line of text.split(/\\r?\\n/)) {"],
  [58, "    const [pid, name, domain, user] = line.split('\\t');"],
  [59, "    if (!pid || !/^\\d+$/.test(pid)) continue;"],
  [60, "    found.push({ pid: Number(pid), name: (name ?? '').replace(/\\.exe$/i, ''), user: user ? `${domain ?? ''}\\\\${user}`.toLowerCase() : '' });"],
  [61, "  }"],
  [62, "  return found;"],
];

const { values: options } = parseArgs({ options: {
  'lair-copy': { type: 'string' },
  random: { type: 'string', default: '100' },
  seed: { type: 'string', default: '1' },
} });

const fullSource = options['lair-copy']
  ? readFileSync(join(resolve(options['lair-copy']), SOURCE), 'utf8')
  : execFileSync('git', ['-C', '/Users/spica4345/Projects/lair', 'show', COMMIT + ':' + SOURCE], { encoding: 'utf8' });
const lines = fullSource.split('\n');
for (const [number, expected] of PINNED) {
  assert.equal(lines[number - 1], expected, 'Pinned Lair line ' + number);
}
const copied = (from, to) => lines.slice(from - 1, to).join('\n');
const identity = lines[59].split('user: ')[1].slice(0, -4);
const lair = [
  copied(16, 16), copied(30, 43), 'export function parseWindows(text: string): PortListener[] {',
  copied(56, 62), '}',
  'export function windowsUser(domain: string, user: string): string { return ' + identity + '; }',
].join('\n') + '\n';

const SPEC_EDITS = [
  ['KD-1', 'current = { pid: Number(value) };',
    "current = value === '' || /^[0-9]{1,15}$/.test(value) ? { pid: Number(value) } : null;"],
  ['KD-2', String.raw`!/^\d+$/.test(pid)`, String.raw`!/^\d{1,15}$/.test(pid)`],
  ['KD-3', '.toLowerCase()', ".replace(/[A-Z]/g, c => c.toLowerCase())"],
];
function edit(source, [id, before, after]) {
  const parts = source.split(before);
  assert.equal(parts.length - 1, id === 'KD-3' ? 2 : 1, id + ' source match count');
  return parts.join(after);
}

const hex = value => Buffer.from(value).toString('hex') || '-';
const span = (value, offset) => value.length ? [offset, offset + Buffer.byteLength(value)] : [0, 0];

// Compute positions independently of the copied result. Check the projected
// fields against that result before using these positions as expectations.
function positions(op, text, spec) {
  const rows = [];
  const flat = [];
  let current = null;
  let offset = 0;
  const flush = () => {
    if (current) {
      rows.push({ pid: current.pid, name: current.name, user: current.user });
      flat.push(current.pid, ...current.nameSpan, ...current.userSpan);
    }
  };
  for (const match of text.matchAll(/([^\n]*)(\n|$)/g)) {
    const [, raw, newline] = match;
    if (op === 'lsof') {
      const tag = raw[0];
      const value = raw.slice(1);
      if (tag === 'p') {
        flush();
        current = /^(?:[0-9]{1,15})?$/.test(value)
          ? { pid: Number(value), name: '', user: '', nameSpan: [0, 0], userSpan: [0, 0] }
          : null;
      } else if (current && (tag === 'c' || tag === 'u')) {
        const key = tag === 'c' ? 'name' : 'user';
        current[key] = value;
        current[key + 'Span'] = span(value, offset + 1);
      }
    } else {
      const line = newline ? raw.replace(/\r$/, '') : raw;
      const [pid, rawName = '', domain = '', user = ''] = line.split('\t');
      if (/^[0-9]{1,15}$/.test(pid)) {
        const name = rawName.replace(/\.exe$/i, '');
        rows.push({ pid: Number(pid), name, user: spec.windowsUser(domain, user) });
        const nameAt = offset + Buffer.byteLength(pid) + 1;
        const domainAt = nameAt + Buffer.byteLength(rawName) + 1;
        const userAt = domainAt + Buffer.byteLength(domain) + 1;
        flat.push(Number(pid), ...span(name, nameAt), ...span(domain, domainAt), ...span(user, userAt));
      }
    }
    offset += Buffer.byteLength(match[0]);
  }
  if (op === 'lsof') flush();
  return { rows, expected: flat.join(',') || '-' };
}

function inputs() {
  const lsof = [
    '', 'p', 'p0', '\n\n', 'cPRE\nuPRE\np1\ncA\ncB\nuX\nuY',
    'p1\ncgood\np-3\ncignored\nuignored\np2\nuend',
    'p1\nc\r\nu😀\t\r\np2\ncvalue\nc\nuvalue\nu',
    'p999999999999999\ncé\np1000000000000000\nuBAD\np0001',
    'p0x20\np1e2\np+7\np \npNaN\np1.5\np١\np2\r\np',
    'p4\nuEND\np5\np6\n', 'p2\nc한글😀\nothertag\nunúll\0',
  ];
  const windows = [
    '', '0', '\n\r\n', '1\tAPP.ExE\tDOM\tUSER\textra',
    '2\t.exe\tÉX\tİA\r\n3\ta.exe.exe\t\tBOB\r',
    '4\tname.exe\r', '4\tname.exe\r\n', '5\r', '5\r\n',
    '6\t\tDOMAIN', '7\t漢😀.EXE\tÓRG\t', '8\tX\t\tÜSER',
    '999999999999999\tA\n1000000000000000\tB\n0000000000000000\tC\n0009',
    ' 1\tA\n+2\tB\n٣\tC\n\tD\n0x1\tE\n1.0\tF',
    '9\tA.EXE\tDOM\tUSER\r\r\n10\tM\tD\rOM\tU\0',
    '11\tDATA.EXEX\tDOMAIN\tUSER\n12\tNAME\n13\t\t\tEND',
  ];
  const users = [['', ''], ['DOMAIN', ''], ['', 'ABC'], ['Abé😀Z', 'İΣAb'],
    ['UNCHANGED', 'USER'], ['a\\b', 'X\tY\r\nZ'], ['ß한', 'é😀'], ['', 'xyz']];
  const cases = [];
  function add(op, args, label) { cases.push({ op, args, label: op + '/' + label }); }
  lsof.forEach((s, i) => add('lsof', [s], i));
  windows.forEach((s, i) => add('windows', [s], i));
  users.forEach((s, i) => add('user', s, i));

  let state = Number(options.seed) >>> 0;
  const count = Number(options.random);
  assert(Number.isSafeInteger(count) && count >= 0);
  const next = n => ((state = (Math.imul(state, 1664525) + 1013904223) >>> 0) >>> 8) % n;
  const pick = xs => xs[next(xs.length)];
  const fields = ['', 'APP', 'a.ExE', '.exe', 'ÉA', 'İ', 'ab😀Z', '한글', '\r', '\t', 'x\0Z', 'U\rX'];
  const pids = ['', '0', '0001', '999999999999999', '1000000000000000', '42', '-3', '1e2', '+8', '١', '4\r'];
  const list = (n, f) => Array.from({ length: next(n) }, f);
  for (let i = 0; i < count; i++) {
    add('lsof', [list(30, () => pick(['', 'p' + pick(pids), 'p' + next(100000),
      'c' + pick(fields), 'u' + pick(fields), 'x' + pick(fields)])).join('\n')], 'random-' + i);
    add('windows', [list(20, () => [pick([...pids, String(next(100000))]), ...list(5, () => pick(fields))]
      .join('\t') + pick(['', '\r'])).join('\n')], 'random-' + i);
    add('user', [list(8, () => pick(fields)).join(''), list(8, () => pick(fields)).join('')], 'random-' + i);
  }
  return cases;
}

const work = mkdtempSync(join(HERE, '.judge-'));
try {
  const load = async (name, source) => {
    const file = join(work, name + '.ts');
    writeFileSync(file, source);
    return import(pathToFileURL(file).href);
  };
  const original = await load('lair', lair);
  const spec = await load('spec', SPEC_EDITS.reduce(edit, lair));
  const variants = await Promise.all(SPEC_EDITS.map(([id]) =>
    load('spec-' + id, SPEC_EDITS.filter(([tag]) => tag !== id).reduce(edit, lair))));
  const cases = inputs().map(({ op, args, label }) => {
    const evaluate = m => m[{ lsof: 'parseLsof', windows: 'parseWindows', user: 'windowsUser' }[op]](...args);
    const expected = evaluate(spec);
    const kd = SPEC_EDITS.filter((_, i) => JSON.stringify(evaluate(variants[i])) !== JSON.stringify(expected))
      .map(([id]) => id);
    if (!kd.length) assert.deepEqual(evaluate(original), expected, label + ' unattributed source difference');
    let wire;
    if (op === 'user') {
      wire = hex(expected);
    } else {
      const positioned = positions(op, args[0], spec);
      assert.deepEqual(positioned.rows, expected, label);
      wire = positioned.expected;
    }
    return { label, input: [op, ...args.map(hex)].join(' '), expected: wire, kd };
  });
  console.log(JSON.stringify(cases));
} finally {
  rmSync(work, { recursive: true });
}
