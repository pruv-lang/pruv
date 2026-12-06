import fs from "node:fs";
import path from "node:path";

const PIN = [
    "// 폴더의 지금 상태(없음·브랜치)를 git을 부르지 않고 읽어 기억한다(docs/notes/projects-slice1-2026-09-27.md 7·8번).",
    "// 예외: 저장소 최상위가 아닌 하위 폴더만 상위 저장소의 무시 경로인지(B-64) 비동기로 한 번 묻고 5분 기억한다. 무시 경로면 빈 상태다.",
    "// 저장소 HEAD가 든 폴더를 운영체제 폴더 감시로 지켜 HEAD가 바뀌면 곧바로 다시 읽고 알린다. 감시는 저장소당 1개, 최대 32개이고,",
    "// 감시하지 않는 폴더는 10초가 지난 값만 다시 읽는다.",
    "import { execFile } from 'node:child_process';",
    "import { type FSWatcher, readFileSync, realpathSync, statSync, watch } from 'node:fs';",
    "import { realpath, stat } from 'node:fs/promises';",
    "import { dirname, isAbsolute, join, relative, resolve, sep } from 'node:path';",
    "import type { FolderStatus } from '../shared/contracts';",
    "import { isBroadRoot, isNeutralFolder } from './broad-scope';",
    "import { findGit, ignoredByTop, ignoredByTopResult } from './git-changes';",
    "import { withinPath } from './path-compare';",
    "",
    "const FRESH_MS = 10_000;",
    "const MAX_WATCHERS = 32;",
    "const MAX_DEPTH = 64;",
    "const NOTIFY_MS = 200;",
    "const IGNORE_MS = 5 * 60_000;",
    "",
    "interface Entry { at: number; value: FolderStatus; gitDir?: string; sub?: true }",
    "",
    "/** 폴더에서 위로 올라가며 저장소를 찾는다. top 은 .git 이 있는 폴더(작업 트리 최상위)다. .git이 파일이면(작업트리·하위 모듈) 그 안의 gitdir을 따라간다. */",
    "function findGitDir(start: string): { gitDir: string; worktree: boolean; top: string } | undefined {",
    "  let dir = start;",
    "  for (let depth = 0; depth < MAX_DEPTH; depth++) {",
    "    const dotGit = join(dir, '.git');",
    "    const info = (() => { try { return statSync(dotGit); } catch { return undefined; } })();",
    "    if (info?.isDirectory()) return { gitDir: dotGit, worktree: false, top: dir };",
    "    if (info?.isFile()) {",
    "      if (info.size > 64 * 1024) return undefined;",
    "      try {",
    "        const match = /^gitdir:\\s*(.+?)\\s*$/m.exec(readFileSync(dotGit, 'utf8'));",
    "        if (!match) return undefined;",
    "        const gitDir = isAbsolute(match[1]) ? match[1] : resolve(dir, match[1]);",
    "        return { gitDir, worktree: /[\\\\/]worktrees[\\\\/][^\\\\/]+[\\\\/]?$/.test(gitDir), top: dir };",
    "      } catch { return undefined; }",
    "    }",
    "    const parent = dirname(dir);",
    "    if (parent === dir) return undefined;",
    "    dir = parent;",
    "  }",
    "  return undefined;",
    "}",
    "",
    "/** HEAD가 브랜치를 가리키면 그 이름, 커밋이면 앞 7자리. 읽지 못하면 빈 값이다. */",
    "function readHead(gitDir: string): FolderStatus {",
    "  let text: string;",
    "  try { text = readFileSync(join(gitDir, 'HEAD'), 'utf8').slice(0, 1024).trim(); }",
    "  catch { return {}; }",
    "  const ref = /^ref:\\s*(\\S{1,255})$/.exec(text);",
    "  if (ref) return { branch: ref[1].replace(/^refs\\/heads\\//, '') };",
    "  if (/^[\\da-f]{40}([\\da-f]{24})?$/i.test(text)) return { commit: text.slice(0, 7).toLowerCase() };",
    "  return {};",
    "}",
    "",
    "/** 부모 환경에서 넘어오면 다른 저장소를 가리키게 되는 Git 변수(git-changes.ts 의 GIT_ENV_DROP 과 같다) */",
    "const GIT_ENV_DROP = ['GIT_DIR', 'GIT_WORK_TREE', 'GIT_INDEX_FILE', 'GIT_OBJECT_DIRECTORY', 'GIT_ALTERNATE_OBJECT_DIRECTORIES',",
    "  'GIT_NAMESPACE', 'GIT_COMMON_DIR', 'GIT_PREFIX', 'GIT_CEILING_DIRECTORIES'];",
    "",
    "/**",
    " * 쓰기 점유의 대상 열쇠(docs/notes/worktree-2026-10-02.md D1). 폴더가 Git 저장소 안이면 그 작업 트리의 최상위, 아니면 폴더 자신의 실제 경로다.",
    " * 폴더가 상위 저장소의 무시 경로 안이면 폴더 자신의 실제 경로(B-63, delegation-write.ts resolveScope 와 같은 규칙)다.",
    " * 호출마다 실제 경로를 다시 풀어 별칭·링크로 우회하지 못하게 한다. Git 이 없거나 5초 안에 답하지 않으면 폴더 자신으로 본다.",
    " * 폴더 자신의 실제 경로를 풀지 못하면 던진다(없는 폴더에는 점유할 수 없다).",
    " */",
    "export async function writeTargetKey(folder: string): Promise<string> {",
    "  const real = await realpath(folder);",
    "  const git = await findGit().catch(() => null);",
    "  if (!git) return real;",
    "  const env: NodeJS.ProcessEnv = { ...process.env, GIT_OPTIONAL_LOCKS: '0', GIT_TERMINAL_PROMPT: '0', LC_ALL: 'C' };",
    "  for (const key of GIT_ENV_DROP) delete env[key];",
    "  const top = await new Promise<string>(done => {",
    "    execFile(git, ['--no-pager', 'rev-parse', '--show-toplevel'], { cwd: real, env, timeout: 5000, windowsHide: true, encoding: 'utf8' },",
    "      (error, stdout) => done(error ? '' : String(stdout).trim()));",
    "  });",
    "  if (!top) return real;",
    "  const topReal = await realpath(top).catch(() => real);",
    "  if (topReal !== real && await ignoredByTop(topReal, relative(topReal, real).split(sep).join('/'))) return real;",
    "  return topReal;",
    "}"
];
const [tree, fixture, ...outputs] = process.argv.slice(2);
const source = fs.readFileSync(path.join(tree, "src/backend/folder-status.ts"), "utf8")
    .split(/\r?\n/, 80);
PIN.forEach((line, i) => {
    if (source[i] !== line) throw new Error("b7af0679 folder-status.ts line " + (i + 1) + " differs");
});
const lines = (start, end) => source.slice(start - 1, end).join("\n");
const maxDepth = Function(lines(16, 16) + "\nreturn MAX_DEPTH;")();
const cap = Function("return " + source[29].match(/info.size > (.*?)\)/)[1])();
const find = Function("join", "statSync", "readFileSync", "isAbsolute", "resolve", "dirname", "initialDepth",
    lines(16, 16) + "\nfunction findGitDir(start) {\n" +
    lines(24, 43).replace("let depth = 0", "let depth = initialDepth") +
    "\nreturn findGitDir('/d');");
const readHead = Function("readFileSync", "join",
    "function readHead(gitDir) {\n" + lines(47, 54).replace("let text: string", "let text") +
    "\nreturn readHead('/d/.git');");
const key = Function("realpath", "findGit", "execFile", "ignoredByTop", "relative", "sep",
    lines(57, 58) + "\nreturn (async function(folder) {\n" +
    lines(67, 80).replace("env: NodeJS.ProcessEnv", "env").replace("Promise<string>", "Promise")
        .replaceAll("return real;", "return 0;").replace("return topReal;", "return 1;") + ")('/input');");
const gitfile = Function("return " + source[31].trim().slice("const match = ".length).split(".exec(")[0] + "d")();
const worktree = Function("return " + source[34].match(/worktree: (.*?)\.test/)[1])();
const ref = Function("return " + source[49].trim().slice("const ref = ".length).split(".exec(")[0] + "d")();
const trimHead = Function("readFileSync", "join", "gitDir", source[47].replace("text =", "return").replace("try {", "").replace(/}\s*$/, ""));
const stripHeads = Function("ref", source[50].trim().replace("if (ref) ", ""));
const hex = s => Buffer.from(s, "utf8").toString("hex") || "-";
const bytesBefore = (s, i) => Buffer.byteLength(s.slice(0, i));
const cases = JSON.parse(fs.readFileSync(fixture, "utf8"));

async function expected([op, ...a]) {
    if (op === "limits") return maxDepth + " " + cap;
    if (op === "walk") {
        const [depth, kind, size] = a;
        let code = 4;
        const stats = new Map();
        if (kind !== 0) stats.set("/d/.git", { size, isDirectory: () => kind === 1, isFile: () => kind === 2 });
        const files = new Map([["/d/.git", "gitdir: /target"]]);
        const result = find(path.posix.join, name => {
            const stat = stats.get(name);
            code = stat?.isFile() ? 3 : 0;
            if (!stat) throw Error("missing");
            return stat;
        }, name => { code = 2; return files.get(name); },
        path.posix.isAbsolute, path.posix.resolve, dir => { code = 0; return dir; }, depth);
        return String(result?.gitDir === "/d/.git" ? 1 : code);
    }
    if (op === "gitfile") {
        const m = gitfile.exec(a[0]);
        return m ? "1 " + m.indices[1].map(i => bytesBefore(a[0], i)).join(" ") : "0 0 0";
    }
    if (op === "worktree") return String(+worktree.test(a[0]));
    if (op === "absolute" || op === "resolve") {
        const host = a[0] ? path.win32 : path.posix;
        return op === "absolute" ? String(+host.isAbsolute(a[1])) : hex(host.resolve(a[1], a[2]));
    }
    if (op === "head") {
        const [content] = a;
        const files = new Map([["/d/.git/HEAD", content]]);
        const read = name => {
            if (!files.has(name)) throw Error("missing");
            return files.get(name);
        };
        const status = readHead(read, path.posix.join);
        const text = trimHead(read, path.posix.join, "/d/.git");
        const base = bytesBefore(content, content.length - content.trimStart().length);
        if ("branch" in status) {
            const m = ref.exec(text);
            const offset = bytesBefore(text, m.indices[1][0] + m[1].length - stripHeads(m).branch.length);
            return "1 " + (base + offset) + " " + Buffer.byteLength(status.branch) + " " + hex(status.branch);
        }
        if ("commit" in status) return "2 " + base + " 7 " + hex(status.commit);
        return "0 0 0 -";
    }
    if (op === "key") {
        const [found, empty, equal, ignored] = a;
        const real = "/repo/folder";
        const facts = new Map([["/input", real], ["/top", equal ? real : "/repo"]]);
        return String(await key(async name => facts.get(name), async () => found ? "/git" : null,
            (_git, _args, _opts, done) => done(null, empty ? "" : "/top\n"),
            async () => ignored, path.posix.relative, path.posix.sep));
    }
    throw Error("unknown case " + op);
}

if (outputs[0] === "--wire") {
    fs.writeFileSync(outputs[1], cases.map(([op, ...args]) => [op, ...args.map(
        arg => typeof arg === "string" ? hex(arg) : Number(arg))].join(" ")).join("\n") + "\n");
} else {
    const want = await Promise.all(cases.map(expected));
    const reports = outputs.map(file => {
        const got = fs.readFileSync(file, "utf8").trimEnd().split("\n");
        if (got.length !== want.length) throw Error(file + ": unexpected number of results");
        const examples = [];
        let differences = 0;
        want.forEach((value, i) => {
            if (value === got[i]) return;
            differences++;
            if (examples.length < 12) examples.push({ index: i, input: cases[i], expected: value, got: got[i] });
        });
        return { differences, examples };
    });
    console.log(JSON.stringify(reports));
}
