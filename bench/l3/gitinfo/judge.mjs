import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { stripTypeScriptTypes } from 'node:module';
import vm from 'node:vm';

const [copy, casesFile] = process.argv.slice(2);
const sourcePath = 'src/backend/migrate/git-info.ts';
const header = '// @source ' + sourcePath + ' 1-71';
const readLines = file => fs.readFileSync(file, 'utf8').replaceAll('\r\n', '\n').split('\n');
const [label, ...excerpt] = readLines(new URL('./lair-lines.ts', import.meta.url));
const pinned = readLines(path.join(copy, sourcePath));
assert.equal(label, header);
assert.equal(excerpt.length, 72);
assert.equal(excerpt[71], '');
for (let i = 0; i < 71; i++) {
    assert.equal(excerpt[i], pinned[i], sourcePath + ':' + (i + 1));
}

const files = new Map();
let flavor = path.posix;
let resolvedOnly = false;
let captured;
let nameProjection = false;
const sandbox = vm.createContext({
    process: { platform: 'linux' },
    lstat: async file => {
        const stat = files.get(file);
        if (!stat) throw new Error('missing ' + file);
        return {
            isFile: () => stat.kind === 2,
            isDirectory: () => stat.kind === 1,
            size: stat.size ?? Buffer.byteLength(stat.text ?? ''),
        };
    },
    readFile: async (file, encoding) => {
        assert.equal(encoding, 'utf8');
        assert.equal(files.get(file)?.kind, 2);
        return files.get(file).text;
    },
    join: (...args) => flavor.join(...args),
    resolve: (...args) => {
        if (resolvedOnly) {
            assert.equal(args.length, 1);
            assert.ok(flavor.isAbsolute(args[0]), args[0]);
            return args[0];
        }
        if (args.length === 2) captured = args[1];
        return flavor.resolve(...args);
    },
    basename: file => {
        // Keep the supplied root when probing the basename/replace expression.
        return nameProjection ? '.git' : flavor.basename(file);
    },
    dirname: file => {
        if (!nameProjection) return flavor.dirname(file);
        nameProjection = false;
        return file;
    },
});

const source = excerpt.join('\n')
    .replace(/^import .+;\n/gm, '')
    .replace(/^export /gm, '');
vm.runInContext(stripTypeScriptTypes(source), sandbox);
const { firstLine, linkedGitDir, branchOf, repoOf, readGitInfo } = sandbox;
const folder = '/sandbox';
const dotGit = '/sandbox/.git';

function regular(file, text, size) {
    files.set(file, { kind: 2, text, size });
}

const handlers = {
    async has_first_line(isFile, size) {
        return Number(await handlers.first_line('', isFile, size) !== undefined);
    },
    async first_line(text, isFile, size) {
        files.set(dotGit, { kind: isFile ? 2 : 1, text, size });
        return firstLine(dotGit);
    },
    async head_branch(text) {
        regular('/sandbox/HEAD', text);
        return branchOf(folder);
    },
    async head_kind(text) {
        const value = await handlers.head_branch(text);
        return value === undefined ? 0 : text.startsWith('ref:') ? 1 : 2;
    },
    async linked_gitdir(text) {
        regular(dotGit, text);
        captured = undefined;
        const linked = await linkedGitDir(folder, dotGit);
        return linked === undefined ? undefined : captured;
    },
    async has_linked_gitdir(text) {
        return Number(await handlers.linked_gitdir(text) !== undefined);
    },
    async verdict(kind, linked) {
        if (kind !== 0) files.set(dotGit, { kind, text: linked ? 'gitdir: worktree' : 'invalid' });
        regular('/sandbox/worktree/commondir', '../shared');
        regular('/sandbox/worktree/HEAD', 'ref: refs/heads/linked');
        regular('/sandbox/.git/HEAD', 'ref: refs/heads/direct');
        const result = await readGitInfo(folder);
        if (!result.repo) {
            assert.equal(result.branch, undefined);
            return 0;
        }
        if (result.repo.key === dotGit) {
            assert.equal(result.branch, 'direct');
            return 1;
        }
        assert.equal(result.repo.key, '/sandbox/shared');
        assert.equal(result.branch, 'linked');
        return 2;
    },
};

for (const field of ['root', 'name', 'key']) {
    handlers['repo_' + field] = (text, win) => {
        flavor = win ? path.win32 : path.posix;
        sandbox.process.platform = win ? 'win32' : 'linux';
        resolvedOnly = true;
        nameProjection = field === 'name';
        return repoOf(text)[field];
    };
}

const asciiTrim = text => text.replace(/^[\x09-\x0d ]+|[\x09-\x0d ]+$/g, '');
function asciiLinked(text) {
    const target = asciiTrim(text.slice(7));
    return /[\r\n\u2028\u2029]/u.test(target) ? '' : target;
}

const specs = {
    'KD-1': {
        first_line: text => asciiTrim(text.split(/\r?\n/, 1)[0]),
        head_branch: text => asciiTrim(text.slice(4)).replace(/^refs\/heads\//, ''),
    },
    'KD-2': {
        linked_gitdir: asciiLinked,
        has_linked_gitdir: text => Number(asciiLinked(text) !== ''),
    },
    'KD-3': {
        repo_key: text => text.replace(/[A-Z]/g, c => c.toLowerCase()),
    },
};

const known = new Map();
for (const [entry, args, kd] of JSON.parse(fs.readFileSync(casesFile, 'utf8'))) {
    files.clear();
    flavor = path.posix;
    sandbox.process.platform = 'linux';
    resolvedOnly = nameProjection = false;
    let result = (await handlers[entry](...args)) ?? '';
    if (kd) {
        const spec = specs[kd][entry](...args);
        assert.notEqual(result, spec, kd + ' fixture must diverge from the pinned implementation');
        result = spec;
        known.set(kd, (known.get(kd) ?? 0) + 1);
    }
    console.log(typeof result === 'string' ? 'x' + Buffer.from(result).toString('hex') : result);
}
for (const [kd, count] of known) console.error(kd + ': ' + count + ' spec-judged differences');
