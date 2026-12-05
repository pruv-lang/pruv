import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { isDeepStrictEqual } from 'node:util';

const [tree, fixture, ...outputs] = process.argv.slice(2);

// SHA-256 prefixes for each source line at 6e7cbdaa, including blank lines.
const rendererPins = `
e55db2a8a07314d8
72257f6ad9c8d6bc
020df1e3c76cd18a
d10b36aa74a59bcf
e3b0c44298fc1c14
c7fe2dfadb1c33fb
6ac5a135f3a2af43
1ef4237428f13e11
d10b36aa74a59bcf
e3b0c44298fc1c14
f1987e24431bc1c6
cd6eb6d2cc2520ab
8313e6a4cf889645
aa839f0ef6c69d9c
d10b36aa74a59bcf
e3b0c44298fc1c14
93a1e862814718a4
f8a95d9f99b6dc53
bac565532edf00b3
281174296ffd7c63
db9c0b0b83850ad8
8ac5d2b84586c166
6e1612fe0fc65006
fde07aade7938078
e1696981c7aa32bf
ae748c3c07581d8a
d10b36aa74a59bcf
e3b0c44298fc1c14
0e6666d56668a77c
f2457a908db2baa7
cf58c8ce9e9888a2
d10b36aa74a59bcf
e3b0c44298fc1c14
5c4656410b15842d
d6ad839b5367b481
0d21ec92d6bd9228
44c11c6a0b1bf67a
eb7a0b329db02418
127f057892235471
6cbd294681cb95a0
d0ed3e192847c302
37cafda2dafe702c
995ba245a4b6d196
2c8a9cb7148523a8
c51758180f651c93
a8d3df8560f59872
53fa016e9627055e
207587b37ff05e18
ede9befdbd87a8ce
737db166c79ae98e
16766aa3913c819c
c68bf794f7bafbb2
8797f97e6d08e061
ac3a2a49926e0afb
b7e2cf6bc0e7e29a
f26e27dcd45c2d64
e0ed7c73cf28585a
b9b4b5ef8386f381
932a01bb12f3adfe
5c0254acd0251619
d10b36aa74a59bcf
e3b0c44298fc1c14
3fcfba93565ddea6
9043c6acbb3d281e
40346378a144749a
5c4902a74cf662b5
a73f8f576640d337
6e89447f9dd9aa79
c8374bce7cb84a95
d10b36aa74a59bcf
e3b0c44298fc1c14
8d64a30d9de151b6
d8a8f9a6b89f4a4c
bbdd54d39d746a96
533a9f1155720e5e
25fd9ae4eee85fb7
e3b0c44298fc1c14
5cfc350443905c09
cfea535ce928f8f3
f6604c235e42043a
500710a0a2e634e3
6dbdae3c69eab26a
12058e9ef11c64eb
d10b36aa74a59bcf
e3b0c44298fc1c14
b02a65f9dbb1e323
`;
const typesPins = `
f5dd60cb7f8a3f49
b468633ea4b0ed58
c600ec695afe903b
e205acad7ab043b7
bd148e513e4d5b98
1766fe8776cf457d
fc29e7cbb39abb37
f0b7f2eeb2548c92
c0959e8e8aa89107
b1f70520c853c674
c9d6b2a6629d2e51
b7eddd6dadc5d5e1
df3982fd61017359
e3b0c44298fc1c14
1d46176ccf4700d7
54b9e6962278ad02
d10b36aa74a59bcf
e3b0c44298fc1c14
f6c2b9118b5da49c
f2e07afd08148dc8
d10b36aa74a59bcf
e3b0c44298fc1c14
789a182f21bbc82d
3e82a570532c4465
d10b36aa74a59bcf
e3b0c44298fc1c14
27e92f2ce2349e84
266fbdbad8da9457
ea508067c43f75d4
d10b36aa74a59bcf
`;

function pinned(file, first, pins) {
  const lines = fs.readFileSync(path.join(tree, file), 'utf8').split(/\r?\n/);
  const hashes = pins.trim().split(/\s+/);
  const fragment = lines.slice(first - 1, first - 1 + hashes.length);
  assert.equal(fragment.length, hashes.length, file);
  if (first === 1) assert.deepEqual(lines.slice(hashes.length), [''], file);
  fragment.forEach((line, index) => {
    assert.equal(createHash('sha256').update(line).digest('hex').slice(0, 16),
      hashes[index], file + ':' + (first + index));
  });
  return fragment.join('\n');
}

const shared = pinned('src/shared/file-types.ts', 1, typesPins);
const renderer = pinned('src/renderer/file-library.ts', 270, rendererPins);
const code = (shared + '\n' + renderer)
  .replace(/^export /gm, '')
  .replace(/^const thumbs = createThumbCache\(300, true\);$/m, '')
  .replace(/: Record<string, string>/g, '')
  .replace(/: (?:Session \| null|SessionFileItem|UiLanguage|PreviewContext|FileTarget|string|boolean)(?=[,) {=])/g, '')
  .replaceAll('item.attachmentId!', 'item.attachmentId');
const t = Object.assign(key => key, { in: (_language, key) => key });
const resultText = { in: (_language, key) => key };
const fileNoteText = note => 'note:' + note;
const wireLocal = (value, fallback) => value?.key ?? fallback;
const uiLanguage = () => 'en';
const sourceBoth = callback => ({ sourceKo: callback('ko'), sourceEn: callback('en') });
const oracle = new Function('t', 'resultText', 'fileNoteText', 'wireLocal', 'uiLanguage', 'sourceBoth',
  'let steerJump = null;\n' + code + '\nreturn {sessionHasFiles, itemKey, brokenText, originText, previewContext, '
  + 'fileTarget, wantsThumb, fileExt, fileKind, kinds: KIND_BY_EXT, jump: () => steerJump};'
)(t, resultText, fileNoteText, wireLocal, uiLanguage, sourceBoth);

const vias = [undefined, 'steer', 'queue', 'pending', 'generated'];
const changes = [undefined, 'added', 'modified'];
const origins = ['Generated', 'Steer', 'Queue', 'Pending', 'Reference', 'Copy', 'Changed', 'Mentioned'];
const label = name => 'library.files.' + name;
const bytes = value => Buffer.from(value).toString('hex');
const hex = value => bytes(value ?? '') || '-';
const decode = value => Buffer.from(value, 'hex').toString('utf8');

function specTypes(name) {
  const ext = name.split('.').at(-1).replace(/[A-Z]/g, char => char.toLowerCase());
  return [ext, Object.hasOwn(oracle.kinds, ext) ? oracle.kinds[ext] : 'other'];
}

function evaluate([op, ...args]) {
  switch (op) {
    case 'files': {
      const [rows] = args;
      const session = rows === null ? null : { turns: rows.map(([attachments, resultFiles]) => ({
        attachments: attachments === null ? undefined : Array(attachments),
        resultFiles: resultFiles === null ? undefined : Array(resultFiles),
      })) };
      const counts = rows ?? [];
      return { wire: [counts.length, ...counts.map(row => row[0] ?? 0), ...counts.map(row => row[1] ?? 0)],
        expected: oracle.sessionHasFiles(session) };
    }
    case 'key': {
      const [key, sessionId, turnId, kind, attachmentId, path] = args;
      return { wire: [Number(key != null), ...args.map(hex)], rebuild: decode,
        expected: oracle.itemKey({ key, sessionId, turnId, kind, attachmentId, path }) };
    }
    case 'broken': {
      const [note, denied, translated] = args;
      const noteI18n = translated ? { key: 'note.localized' } : undefined;
      return { wire: [Number(Boolean(note)), Number(denied)],
        expected: oracle.brokenText({ note, noteI18n, problem: denied ? 'denied' : 'missing' }),
        rebuild: code => [wireLocal(noteI18n, fileNoteText(note)), 'library.materials.denied', label('fileMissing')][code] };
    }
    case 'item': {
      const [via, change, result, reference, changed, unused, loose, steerId, turnId, attachmentId, prompt] = args;
      const item = {
        via: vias[via], change: changes[change], kind: result ? 'result' : 'attachment',
        mode: reference ? 'reference' : 'copy', resultSource: changed ? 'changed' : 'mentioned',
        sessionId: 's-1', name: '회의.pdf', path: '/회의.pdf', loose, steerId: steerId ?? undefined,
        turnId: turnId ?? undefined, attachmentId: attachmentId ?? undefined, prompt: prompt ?? undefined,
      };
      const expected = [oracle.originText(item), oracle.previewContext(item, unused), oracle.jump(), oracle.fileTarget(item)];
      return { wire: [via, change, ...[result, reference, changed, unused, loose, steerId, turnId].map(x => Number(Boolean(x)))],
        expected, rebuild: ([origin, jump, context, follow, target]) => {
          assert(Number.isInteger(origin) && origin >= 0 && origin % 16 < origins.length && Math.floor(origin / 16) <= 2);
          assert.equal(typeof jump, 'boolean');
          assert.equal(typeof follow, 'boolean');
          const base = label('origin' + origins[origin % 16]);
          const suffix = ['', ' · result.kind.added', ' · result.kind.modified'][Math.floor(origin / 16)];
          const originLabel = base + suffix;
          const { sessionId, turnId, name: fileName, mode: sourceMode, prompt, attachmentId, path } = item;
          const steerJump = jump ? { sessionId, turnId, fileName, msgId: 'steer:' + item.steerId } : null;
          const contexts = [
            { ...sourceBoth(() => label('srcLoose')), fileName, sourceMode: 'copy' },
            { ...sourceBoth(() => label('srcDeleted')), fileName, sourceMode: 'copy' },
            { sessionId, turnId, jumpKind: 'result', ...sourceBoth(() => originLabel), prompt, fileName, showFollowUp: follow },
            { sessionId, turnId, jumpKind: 'attachment', ...sourceBoth(() => originLabel), sourceMode, prompt, fileName, showFollowUp: follow },
          ];
          const targets = [
            { sessionId, turnId, generatedPath: path },
            { sessionId, turnId, resultPath: path },
            { sessionId, attachmentId, loose: true },
            { sessionId, attachmentId },
            { sessionId, turnId, attachmentId },
          ];
          const preview = contexts[context];
          if (follow && (context === 0 || context === 1)) preview.showFollowUp = follow;
          return [originLabel, preview, steerJump, targets[target]];
        } };
    }
    case 'thumb':
    case 'types': {
      const [name, available, loose] = args;
      const [ext, kind] = specTypes(name);
      const tsExt = oracle.fileExt(name);
      const known = ext !== tsExt ? 'KD-2' : !Object.hasOwn(oracle.kinds, tsExt) && tsExt in oracle.kinds ? 'KD-1' : null;
      if (op === 'types') {
        return { wire: [hex(name)], rebuild: pair => pair.map(decode), known,
          expected: known ? [ext, kind] : [tsExt, oracle.fileKind(name)] };
      }
      const spec = available && !loose && (['image', 'video', 'audio'].includes(kind) || ext === 'pdf');
      const actual = oracle.wantsThumb({ name, available, loose });
      return { wire: [Number(available), Number(loose), hex(name)],
        expected: known ? spec : actual, known: spec !== actual ? known : null };
    }
    default: throw new Error('unknown operation ' + op);
  }
}

const fixtures = JSON.parse(fs.readFileSync(fixture, 'utf8'));
const evaluated = fixtures.map(evaluate);
if (outputs[0] === '--wire') {
  fs.writeFileSync(outputs[1], evaluated.map(({wire}, i) => [fixtures[i][0], ...wire].join(' ')).join('\n') + '\n');
} else {
  console.log(JSON.stringify(outputs.map(file => {
    const got = fs.readFileSync(file, 'utf8').trimEnd().split('\n').map(JSON.parse);
    assert.equal(got.length, fixtures.length);
    let differences = 0;
    const examples = [];
    const known = {};
    evaluated.forEach(({expected, rebuild, known: tag}, i) => {
      if (tag) known[tag] = (known[tag] ?? 0) + 1;
      const actual = rebuild ? rebuild(got[i]) : got[i];
      if (!isDeepStrictEqual(expected, actual)) {
        differences++;
        if (examples.length < 5) examples.push({ case: fixtures[i], expected, actual });
      }
    });
    return { differences, examples, known };
  })));
}
