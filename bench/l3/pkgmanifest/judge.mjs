import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { posix } from 'node:path';

const { verifyPackageManifest, verifyRequiredLayout } = await import(process.argv[2]);
const root = '/package';
const platform = 'test-platform';
const ptyPrefix = 'app/node_modules/node-pty/';
const sha = 'a'.repeat(64);
const itemBad = '확인표 항목이 맞지 않아: ';
const itemDup = '확인표에 같은 경로가 두 번 있어: ';
const extra = '확인표에 없는 파일이 있어: ';
const missing = '확인표의 파일이 없어: ';
const wrongSize = '크기가 달라: ';
const wrongMode = '권한이 달라: ';
const wrongSha = 'SHA-256 이 달라: ';
const outside = 'node-pty main 이 꾸러미 밖을 가리켜: ';
const layoutLabels = [
  '필수 파일이 없어: ', '필수 파일이 일반 파일이 아니야: ', '필수 파일이 비어 있어: ',
  '필수 파일의 실행 권한이 0755 이 아니야: ', outside,
];

function file(size = 1, mode = 0o755, digest = sha) {
  return { kind: 'file', size, mode, digest };
}

function mount(entries, tree, main, defaultFile = false) {
  const trace = { stats: [], hashed: [] };
  let raw = '';
  globalThis.__fixture = {
    join(...parts) {
      raw = parts[1];
      return posix.join(...parts);
    },
    lstat(path) {
      trace.stats.push(raw);
      const facts = tree.get(path) ?? (defaultFile ? file() : undefined);
      if (!facts) throw Error('missing fixture path');
      return {
        size: facts.size, mode: facts.mode,
        isFile: () => facts.kind === 'file',
        isDirectory: () => facts.kind === 'dir',
        isSymbolicLink: () => facts.kind === 'link',
      };
    },
    readdir(path) {
      const facts = tree.get(path);
      assert.equal(facts.kind, 'dir');
      return [...facts.children];
    },
    readFile(path) {
      if (path === root + '/manifest.json') return JSON.stringify({ format: 1, files: entries });
      assert.equal(path, posix.join(root, ptyPrefix, 'package.json'));
      const facts = tree.get(path) ?? (defaultFile ? file() : undefined);
      if (facts?.kind !== 'file') throw Error('missing package data');
      return facts.size === 0 ? '' : JSON.stringify({ main });
    },
    hash(path) {
      const facts = tree.get(path);
      trace.hashed.push([path.slice(root.length + 1), facts]);
      return facts.digest;
    },
  };
  return trace;
}

function put(tree, rel, facts) {
  let dir = root;
  const parts = rel.split('/');
  for (const part of parts.slice(0, -1)) {
    tree.get(dir).children.add(part);
    dir += '/' + part;
    if (!tree.has(dir)) tree.set(dir, { kind: 'dir', children: new Set() });
  }
  tree.get(dir).children.add(parts.at(-1));
  tree.set(dir + '/' + parts.at(-1), facts);
}

function packageTree() {
  const tree = new Map([[root, { kind: 'dir', children: new Set() }]]);
  put(tree, 'manifest.json', file());
  return tree;
}

function item(flags, path, size, digest, mode) {
  if (!flags) return null;
  return {
    path: flags & 1 ? path : 17, size: flags & 2 ? size : 1.5,
    sha256: flags & 4 ? digest : false, mode: flags & 8 ? mode : '0644',
  };
}

function itemCodes(verdict, entries) {
  if (verdict.ok) return [];
  let index = 0;
  const duplicates = new Set();
  return verdict.errors.map(message => {
    const code = message.startsWith(itemBad) ? 1 : message.startsWith(itemDup) ? 2 : 0;
    if (!code) throw Error(message);
    const label = code === 1 ? itemBad : itemDup;
    const rest = message.slice(label.length);
    while (index < entries.length) {
      const current = entries[index];
      const repr = typeof current?.path === 'string' ? current.path : JSON.stringify(current.original);
      // When a good row and a later bad row have the same display path, use the
      // original function on singletons to identify bad rows before mapping indices.
      if (repr === rest && (code === 1 ? current.bad : duplicates.has(repr) && !current.bad)) {
        return index++ * 16 + code;
      }
      if (!current?.bad) duplicates.add(repr);
      index++;
    }
    throw Error('unmapped item error ' + message);
  });
}

function parse(line) {
  const words = line.split(' ');
  let index = 0;
  const word = () => words[index++];
  const text = () => {
    const hex = word();
    return hex === '-' ? '' : Buffer.from(hex, 'hex').toString('utf8');
  };
  const integer = () => Number(word());
  const column = read => Array.from({ length: integer() }, read);
  const texts = () => column(text);
  const ints = () => column(integer);
  return { word, text, integer, texts, ints, done: () => assert.equal(index, words.length) };
}

const canonicalTrace = mount([], new Map(), '');
await verifyRequiredLayout(root, platform);
const canonical = canonicalTrace.stats;
assert.equal(canonical.indexOf(ptyPrefix + 'lib/index.js'), 22);

function walkCode(message, present, paths) {
  const possibilities = [
    [extra, present, 3], [missing, paths, 4], [wrongSize, paths, 5],
    [wrongMode, paths, 6], [wrongSha, paths, 7],
  ];
  for (const [prefix, names, code] of possibilities) {
    if (!message.startsWith(prefix)) continue;
    const remainder = message.slice(prefix.length);
    const path = code === 5 || code === 6 ? remainder.slice(0, remainder.lastIndexOf(' (')) : remainder;
    const index = names.indexOf(path);
    assert(index >= 0, message);
    return index * 16 + code;
  }
  throw Error(message);
}

async function judge(t) {
  switch (t.word()) {
    case 'S': {
      const text = t.text();
      // The reserved manifest name is valid for safeRelative but has a separate item rule.
      const path = text === 'manifest.json' ? text + '/probe' : text;
      mount([item(15, path, 1, sha, 0o644)], packageTree());
      const verdict = await verifyPackageManifest(root);
      return Number(verdict.ok || !verdict.errors[0].startsWith(itemBad));
    }
    case 'P': {
      const main = t.text();
      const trace = mount([], new Map(), main, true);
      const verdict = await verifyRequiredLayout(root, platform);
      if (!verdict.ok) {
        assert.equal(verdict.errors.length, 1);
        assert(verdict.errors[0].startsWith(outside));
        return -1;
      }
      const selected = trace.stats[22].slice(ptyPrefix.length);
      if (!main) {
        assert.equal(selected, 'lib/index.js');
        return -2;
      }
      const offset = Buffer.byteLength(main) - Buffer.byteLength(selected);
      assert.equal(main.slice(offset), selected);
      return offset;
    }
    case 'R': {
      const slot = t.integer();
      let path = canonical[slot] ?? '';
      if (slot === 22) path = path.slice(0, -'lib/index.js'.length);
      if (slot === 29) path = path.slice(0, -(platform + '/pty.node').length);
      return canonical.length + ':' + Buffer.from(path).toString('hex');
    }
    case 'I': {
      const [flags, paths, sizes, shas, modes] = [t.ints(), t.texts(), t.ints(), t.texts(), t.ints()];
      if ([flags, sizes, shas, modes].some(col => col.length !== paths.length)) {
        return { known: 'KD-1', expected: '-1' };
      }
      const entries = paths.map((path, i) => item(flags[i], path, sizes[i], shas[i], modes[i]));
      mount(entries, packageTree());
      const verdict = await verifyPackageManifest(root);
      if (verdict.ok || !verdict.errors[0].startsWith(itemBad) && !verdict.errors[0].startsWith(itemDup)) return '';
      const classified = [];
      for (const entry of entries) {
        mount([entry], packageTree());
        const one = await verifyPackageManifest(root);
        classified.push({ ...entry, bad: !one.ok && one.errors[0].startsWith(itemBad), original: entry });
      }
      return itemCodes(verdict, classified).join(' ');
    }
    case 'W': {
      const prior = t.integer();
      const [present, paths, sizes, shas, modes, foundSizes, foundModes, foundShas] =
        [t.texts(), t.texts(), t.ints(), t.texts(), t.ints(), t.ints(), t.ints(), t.texts()];
      if ([sizes, shas, modes, foundSizes, foundModes, foundShas].some(col => col.length !== paths.length)) {
        return { known: 'KD-1', expected: '-1' };
      }
      const entries = paths.map((path, i) => item(15, path, sizes[i], shas[i], modes[i]));
      const tree = packageTree();
      // The manifest can be read before taking a walk snapshot which lacks it.
      if (!present.includes('manifest.json')) tree.get(root).children.delete('manifest.json');
      for (let i = 0; i < prior; i++) put(tree, 'prior-' + i, { kind: i % 2 ? 'other' : 'link' });
      for (const path of present) {
        const i = paths.indexOf(path);
        put(tree, path, i < 0 ? file() : file(foundSizes[i], foundModes[i], foundShas[i]));
      }
      const trace = mount(entries, tree);
      const verdict = await verifyPackageManifest(root);
      const errors = verdict.ok ? [] : verdict.errors;
      const priorMessages = errors.slice(0, Math.min(prior, 20));
      assert.equal(priorMessages.length, Math.min(prior, 20));
      assert(priorMessages.every((msg, i) => msg === (i % 2 ? '일반 파일이 아니야: ' : '링크가 있어: ') + 'prior-' + i));
      const codes = errors.slice(prior).map(message => walkCode(message, present, paths));
      const byPath = new Map(entries.map(entry => [entry.path, entry]));
      const accepted = trace.hashed.filter(([path, facts]) => byPath.get(path).sha256 === facts.digest);
      const bytes = accepted.reduce((sum, [, facts]) => sum + facts.size, 0);
      if (verdict.ok) assert.equal(bytes, verdict.bytes);
      assert.equal(verdict.ok, prior === 0 && codes.length === 0);
      let sum = 0n;
      for (const [, facts] of accepted) {
        sum += BigInt(facts.size);
        if (sum > (1n << 63n) - 1n) {
          assert(verdict.ok && verdict.bytes >= 2 ** 63);
          return { known: 'KD-2', expected: '-1' };
        }
      }
      assert.equal(Number(sum), bytes);
      return [sum, ...codes].join(' ');
    }
    case 'L': {
      const main = t.text();
      const [kinds, sizes, modes] = [t.ints(), t.ints(), t.ints()];
      if ([kinds, sizes, modes].some(col => col.length !== 30)) {
        return { known: 'KD-1', expected: '-1' };
      }
      // Discover the selected main by tracing the source with successful facts.
      const probe = mount([], new Map(), main, true);
      const probeVerdict = await verifyRequiredLayout(root, platform);
      const names = [...canonical];
      names[22] = probeVerdict.ok ? probe.stats[22] : probeVerdict.errors[0].slice(outside.length);
      const tree = new Map();
      for (let i = 0; i < names.length; i++) {
        if (kinds[i] === 0 || i === 22 && !probeVerdict.ok) continue;
        const path = posix.join(root, names[i]);
        assert(!tree.has(path), path);
        tree.set(path, kinds[i] === 1 ? file(sizes[i], modes[i]) : { kind: 'other' });
      }
      mount([], tree, main);
      const verdict = await verifyRequiredLayout(root, platform);
      let next = 0;
      return (verdict.ok ? [] : verdict.errors).map(message => {
        const code = layoutLabels.findIndex(label => message.startsWith(label)) + 1;
        assert(code > 0, message);
        const rest = message.slice(layoutLabels[code - 1].length);
        const index = names.findIndex((path, i) => i >= next &&
          (code === 4 ? rest.startsWith(path + ' (') : rest === path));
        assert(index >= 0, message);
        next = index + 1;
        return index * 16 + code;
      }).join(' ');
    }
    default: throw Error('unknown case');
  }
}

for (const line of readFileSync(process.argv[3], 'utf8').trimEnd().split('\n')) {
  const tokens = parse(line);
  const result = await judge(tokens);
  tokens.done();
  console.log(JSON.stringify(typeof result === 'object' ? result : { expected: String(result) }));
}
