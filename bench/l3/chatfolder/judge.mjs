import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';

const [lair, mode, wire, ...outputs] = process.argv.slice(2);
const source = fs.readFileSync(path.join(lair, 'src/backend/chat-folder-projects.ts'), 'utf8').split(/\r?\n/);
const pinned = [
  "export function chatFolderProjectCandidates(projects: Iterable<Project>, folders: Iterable<SessionFolder>, history: string[]): ChatFolderProjectsInspection {",
  "  const candidates: ChatFolderProjectCandidate[] = [];",
  "  const folderList = [...folders];",
  "  for (const project of [...projects].sort((a, b) => a.createdAt.localeCompare(b.createdAt) || a.id.localeCompare(b.id))) {",
  "    const folder = folderList.find(item => item.path === project.path);",
  "    if (folder && history.some(root => within(root, project.path))) {",
  "      candidates.push({ projectId: project.id, name: project.name, path: project.path, folderName: folder.name });",
  "    }",
  "  }",
  "  return { candidates };",
  "}",
];
pinned.forEach((line, i) => assert.equal(source[i + 8], line, `Lair line ${i + 9}`));
const oracle = new Function('within', source.slice(8, 19).join('\n')
  .replace(pinned[0], 'function chatFolderProjectCandidates(projects, folders, history) {')
  .replace(': ChatFolderProjectCandidate[]', '')
  + '\nreturn chatFolderProjectCandidates;');

const hex = s => Buffer.from(s).toString('hex') || '-';
const fields = xs => [xs.length, ...xs];
const strings = xs => fields(xs.map(hex));
const date = n => new Date(1700000000000 + n).toISOString();
const project = (createdAt, id, name, path) => ({ createdAt, id, name, path });
const folder = (path, name) => ({ path, name });
const bytes = (a, b) => Buffer.compare(Buffer.from(a), Buffer.from(b));

function fixtures() {
  const rows = [];
  let kd = 0;
  const add = (op, args, expected) => rows.push([op, ...args, JSON.stringify(expected)].join(' '));
  function sample(keys, paths, projectsPaths, matrix, knownDifference = false) {
    const projects = keys.map(([created, id], i) => project(created, id, String(i), projectsPaths[i]));
    const folders = paths.map((p, i) => folder(p, String(i)));
    const roots = matrix.map((_, i) => String(i));
    const within = oracle((root, p) => matrix[Number(root)].has(p));
    const flags = projectsPaths.map(p => Number(matrix.some(row => row.has(p))));
    const picks = projectsPaths.map(p => paths.indexOf(p));

    const all = projects.map((p, i) => ({ ...p, path: String(i) }));
    const jsOrder = oracle(() => true)(all, all.map(p => folder(p.path, p.name)), ['all'])
      .candidates.map(p => Number(p.name));
    const byteOrder = projects.map((_, i) => i).sort((a, b) =>
      bytes(keys[a][0], keys[b][0]) || bytes(keys[a][1], keys[b][1]) || a - b);
    if (knownDifference) {
      assert.notDeepEqual(jsOrder, byteOrder);
      kd++;
    } else {
      assert.deepEqual(jsOrder, byteOrder);
    }
    add('order', [...strings(keys.map(x => x[0])), ...strings(keys.map(x => x[1]))], byteOrder);
    projects.forEach((p, i) => {
      const hit = oracle(() => true)([p], folders, ['all']).candidates[0];
      assert.equal(hit ? Number(hit.folderName) : -1, picks[i]);
      add('pick', [...strings(paths), hex(p.path)], picks[i]);
    });
    const rowsFor = order => order.filter(i => picks[i] >= 0 && flags[i] === 1).map(i => ({
      projectId: projects[i].id, name: projects[i].name, path: projects[i].path, folderName: folders[picks[i]].name,
    }));
    const expected = within(projects, folders, roots).candidates;
    assert.deepEqual(rowsFor(jsOrder), expected);
    const intended = knownDifference ? rowsFor(byteOrder) : expected;
    add('flags', [...fields(byteOrder), ...fields(picks), ...fields(flags)], intended.map(x => Number(x.name)));
    add('pipeline', [...strings(keys.map(x => x[0])), ...strings(keys.map(x => x[1])),
      ...strings(paths), ...strings(projectsPaths), ...fields(flags)],
      intended.map(x => [Number(x.name), Number(x.folderName)]));
  }

  sample([], [], [], []);
  sample([[date(0), 'id']], [], ['/a'], [new Set(['/a'])]);
  sample([[date(0), 'id']], ['/a'], ['/a'], []);
  sample([[date(0), 'id']], ['/a', '/a'], ['/a'], [new Set(), new Set(['/a'])]);
  sample([[date(1), 'a'], [date(0), 'b'], [date(1), 'a'], [date(1), '0']],
    ['', '/a', '/한', '/한', '/a/'], ['/한', '', '/한', '/a/'], [new Set(['', '/a/', '/한'])]);
  sample([[date(0), 'a'], [date(0), 'Z']], ['/a'], ['/a', '/a'], [new Set(['/a'])], true);
  sample([['é', '0'], ['z', '1']], ['/a'], ['/a', '/a'], [new Set(['/a'])], true);
  sample([[date(0), 'a']], Array.from({length: 4096}, (_, i) => `/long/${i}`),
    ['/long/4095'], [new Set(['/long/4095'])]);
  sample([[date(0), 'a']], ['/é', '/e\u0301', '/😀'], ['/e\u0301'], [new Set(['/e\u0301'])]);
  sample([[date(0), 'a']], ['/x\0\n'], ['/x\0\n'], [new Set(['/x\0\n'])]);
  add('pick', [...strings(['', '/a']), hex('/A')], -1);
  add('flags', [...fields([-1, 3, 1, 0, 1, 2]), ...fields([0, 2, 1]), ...fields([1, 1, 2])], [1, 0, 1]);

  let state = 20261206;
  const rand = n => {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return Math.floor(state / 2 ** 32 * n);
  };
  const names = ['', '/a', '/a/', '/a/b', '/ab', '/A', '/a\\b', '/😀', '/한', '/é', '/e\u0301'];
  const pick = () => names[rand(names.length)];
  for (let i = 0; i < 240; i++) {
    const n = i === 0 ? 64 : rand(17);
    const keys = Array.from({ length: n }, () => [date(rand(200)), rand(32).toString(16).padStart(2, '0')]);
    sample(keys, Array.from({ length: rand(16) }, pick), Array.from({ length: n }, pick),
      Array.from({ length: rand(5) }, () => new Set(Array.from({ length: rand(9) }, pick))));
  }
  return { rows, kd };
}

if (mode === 'prepare') {
  const { rows, kd } = fixtures();
  fs.writeFileSync(wire, rows.join('\n') + '\n');
  const counts = {};
  for (const row of rows) {
    const kind = row.split(' ', 1)[0];
    counts[kind] = (counts[kind] ?? 0) + 1;
  }
  console.log(`Node oracle: ${rows.length} cases ${JSON.stringify(counts)}, ${kd} KD witnesses`);
} else if (mode === 'compare') {
  const rows = fs.readFileSync(wire, 'utf8').trimEnd().split('\n');
  console.log(JSON.stringify(outputs.map(file => {
    const lines = fs.readFileSync(file, 'utf8').trimEnd().split('\n');
    assert.equal(lines.length, rows.length, file);
    const differences = rows.flatMap((row, i) => {
      const expected = JSON.parse(row.slice(row.lastIndexOf(' ') + 1));
      const got = JSON.parse(lines[i]);
      return JSON.stringify(got) === JSON.stringify(expected) ? [] :
        [{ row: i + 1, kind: row.split(' ', 1)[0], expected, got }];
    });
    return { count: rows.length, differences: differences.length, examples: differences.slice(0, 3) };
  })));
} else {
  throw new Error('Expected prepare or compare');
}
