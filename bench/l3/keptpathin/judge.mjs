import fs from "node:fs";
import path from "node:path";

const [tree, fixture, ...outputs] = process.argv.slice(2);

function pinned(file, blocks) {
    const source = fs.readFileSync(path.join(tree, "src/backend", file), "utf8").split(/\r?\n/);
    for (const [start, lines] of blocks) {
        lines.forEach((line, offset) => {
            if (source[start + offset - 1] !== line) {
                throw new Error(`b7af0679 ${file} line ${start + offset} differs`);
            }
        });
    }
    return (start, end = start) => source.slice(start - 1, end).join("\n");
}

const kept = pinned("kept-files.ts", [
    [
        8,
        [
            "const TURN_LIMIT = 64 * 1024 * 1024;",
            "const PATH_LIMIT = 200;"
        ]
    ],
    [
        11,
        [
            "const safeId = (id: string): boolean => /^[a-z\\d_-][a-z\\d._-]*$/i.test(id) && !id.endsWith('.') && !/^(con|prn|aux|nul|com[1-9]|lpt[1-9])(\\.|$)/i.test(id);"
        ]
    ],
    [
        13,
        [
            "function relativePath(dir: string, path: string): string | undefined {",
            "  if (!path || path.includes('\\0') || path.split(/[\\\\/]/).some(part => part === '..' || part.toLowerCase() === '.git')) return undefined;",
            "  const rel = relative(dir, resolve(dir, path));",
            "  if (!rel || rel === '..' || rel.startsWith(`..${sep}`) || isAbsolute(rel)) return undefined;",
            "  return rel.split(sep).join('/');",
            "}",
            ""
        ]
    ],
    [
        21,
        [
            "export async function keptPath(dir: string, path: string): Promise<string | undefined> {",
            "  const rel = relativePath(dir, path);",
            "  if (!rel) return undefined;",
            "  try {",
            "    let parent = dir;",
            "    for (const part of rel.split('/').slice(0, -1)) {",
            "      parent = join(parent, part);",
            "      if ((await lstat(parent)).isSymbolicLink()) return undefined;",
            "    }",
            "    return rel;",
            "  } catch (error) {",
            "    return (error as NodeJS.ErrnoException).code === 'ENOENT' ? rel : undefined;",
            "  }",
            "}"
        ]
    ],
    [
        58,
        [
            "  private async inspect(dir: string, rel: string, remaining = Infinity): Promise<Probe | undefined> {"
        ]
    ],
    [
        65,
        [
            "      if ((info.isFile() || info.isSymbolicLink()) && info.size > remaining) return { state: { kind: 'skipped', why: 'limit' } };"
        ]
    ],
    [
        134,
        [
            "        if (slot.kept && slot.kept.entries.length >= PATH_LIMIT) {"
        ]
    ],
    [
        151,
        [
            "        const found = await this.inspect(slot.dir, rel, TURN_LIMIT - budget.used);"
        ]
    ],
    [
        177,
        [
            "    if (!safeId(sessionId) || !/^[a-f0-9]{64}$/.test(blob)) return undefined;"
        ]
    ]
]);
const temp = pinned("temp-area.ts", [
    [
        8,
        [
            "const UUID = /^[a-f\\d]{8}-[a-f\\d]{4}-[a-f\\d]{4}-[a-f\\d]{4}-[a-f\\d]{12}$/i;"
        ]
    ],
    [
        11,
        [
            "function requireUuid(value: string, key: 'wireWork.tempArea.bootIdInvalid' | 'wireRequests.service.sessionIdInvalid', label: string): void {",
            "  if (typeof value !== 'string' || !UUID.test(value)) throw new WireError(wire(key), `${label} 번호가 올바르지 않아.`);",
            "}"
        ]
    ],
    [
        16,
        [
            "function strictlyBelow(parent: string, path: string): boolean {",
            "  const rel = relative(parent, path);",
            "  return rel !== '' && rel !== '..' && !rel.startsWith(`..${sep}`) && !isAbsolute(rel);",
            "}"
        ]
    ]
]);

const limits = kept(8, 9);
const constants = Function(limits + "\nreturn [PATH_LIMIT, TURN_LIMIT];")();
const safeId = Function(kept(11).replace("(id: string): boolean", "(id)") + "\nreturn safeId;")();
const relativePath = kept(13, 19).replace("(dir: string, path: string): string | undefined", "(dir, path)");
const makeRelative = Function("relative", "resolve", "isAbsolute", "sep", relativePath + "\nreturn relativePath;");
const makeWalk = Function("join", "relativePath", "lstat",
    kept(21, 34).replace("export async function keptPath(dir: string, path: string): Promise<string | undefined>",
        "return async function keptPath(dir, path)").replace("(error as NodeJS.ErrnoException)", "error"));

const blobOk = Function("blob", "return " + kept(177).match(/!(\/.*\/\.test\(blob\))/)[1]);
const uuidCheck = Function("value", "WireError", "wire", temp(8) + "\n" +
    temp(11, 13).replace(/function requireUuid\(.*\): void/, "function requireUuid(value, key, label)") +
    "\nrequireUuid(value, '', '');");
class WireError extends Error {}
const below = Function("rel", "sep", "isAbsolute", temp(18));
const pathLimitHit = Function("slot", limits + "\nreturn !!(" + kept(134).trim().slice(4, -3) + ");");
const turnLeft = Function("budget", limits + "\nreturn " + kept(151).match(/TURN_LIMIT - budget\.used/)[0]);
const remaining = Function("limited", "left", "return limited ? left : " +
    kept(58).match(/remaining = (\w+)/)[1]);
const overLimit = Function("info", "remaining", kept(65) + "\nreturn undefined;");

const cases = JSON.parse(fs.readFileSync(fixture, "utf8"));
const hex = s => Buffer.from(s, "utf8").toString("hex") || "-";

function checkRelativeDomain(dir, input, win) {
    if (!(win ? /^[\\/](?![\\/])/ : /^\//).test(dir)) throw new Error("base outside judged domain");
    if (win && (/^[a-z]:|^[\\/]{2}/i.test(input) ||
        (/^[\\/]/.test(input) && /[^\x00-\x7f]/.test(dir + input)))) {
        throw new Error("Windows path outside judged domain");
    }
    for (const part of input.split(/[\\/]/)) {
        if ((part.toLowerCase() === ".git") !== (part.replace(/[A-Z]/g, c => c.toLowerCase()) === ".git")) {
            throw new Error("Unicode .git fold outside judged domain");
        }
    }
}

async function expected([op, ...a]) {
    switch (op) {
        case "limits": return constants.join(" ");
        case "id": return String(+safeId(a[0]));
        case "blob": return String(+blobOk(a[0]));
        case "uuid":
            try {
                uuidCheck(a[0], WireError, key => key);
                return "1";
            } catch (error) {
                if (!(error instanceof WireError)) throw error;
                return "0";
            }
        case "relative": {
            const [dir, input, win] = a;
            checkRelativeDomain(dir, input, win);
            const host = win ? path.win32 : path.posix;
            return hex(makeRelative(host.relative, host.resolve, host.isAbsolute, host.sep)(dir, input) ?? "");
        }
        case "walk": {
            let index = 0;
            const walk = makeWalk(path.posix.join, (_dir, name) => name, () => {
                const fact = a[index++];
                if (fact >= 2) throw Object.assign(new Error(), {code: fact === 2 ? "ENOENT" : "EIO"});
                return {isSymbolicLink: () => fact === 1};
            });
            return String(+(await walk("/base", "parent/".repeat(a.length) + "leaf") === undefined));
        }
        case "below": {
            const host = a[1] ? path.win32 : path.posix;
            return String(+below(a[0], host.sep, host.isAbsolute));
        }
        case "path-limit": return String(+pathLimitHit({kept: {entries: {length: a[0]}}}));
        case "turn-left": return String(turnLeft({used: a[0]}));
        case "over-limit": {
            const [size, used, limited] = a;
            const info = {size, isFile: () => true, isSymbolicLink: () => false};
            return String(+(overLimit(info, remaining(limited, turnLeft({used})))?.state.why === "limit"));
        }
        default: throw new Error("unknown case " + op);
    }
}

if (outputs[0] === "--wire") {
    const numeric = new Set(["limits", "walk", "path-limit", "turn-left", "over-limit"]);
    fs.writeFileSync(outputs[1], cases.map(([op, ...a]) => [op, ...a.map(value =>
        typeof value === "boolean" ? +value : numeric.has(op) ? value : hex(value)
    )].join(" ")).join("\n") + "\n");
} else {
    const oracle = await Promise.all(cases.map(expected));
    const reports = outputs.map(output => {
        const actual = fs.readFileSync(output, "ascii").trimEnd().split(/\r?\n/);
        if (actual.length !== oracle.length) throw new Error("wrong result count in " + output);
        let differences = 0;
        let knownDifferences = 0;
        const examples = [];
        for (const [i, want] of oracle.entries()) {
            if (actual[i] !== want) {
                if (rootedWindowsPrefixDifference(cases[i], want, actual[i])) {
                    knownDifferences++;
                    continue;
                }
                differences++;
                if (examples.length < 8) examples.push({input: cases[i], expected: want, actual: actual[i]});
            }
        }
        return {differences, knownDifferences, examples};
    });
    console.log(JSON.stringify(reports));
}

function rootedWindowsPrefixDifference([op, dir, input, win], want, actual) {
    if (op !== "relative" || !win || actual !== "-" || !/^[\\/][^\\/]+$/.test(dir)) return false;
    const base = path.win32.resolve(dir);
    const target = path.win32.resolve(dir, input);
    if (!target.toLowerCase().startsWith(base.toLowerCase())) return false;
    const tail = target.slice(base.length);
    return tail !== "" && !tail.startsWith("\\") && want === hex(".." + target.slice(1).split("\\").join("/"));
}
