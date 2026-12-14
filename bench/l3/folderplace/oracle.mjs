import assert from 'node:assert/strict';
import {openSync, readFileSync, writeFileSync, closeSync} from 'node:fs';
import {win32, posix} from 'node:path';
import {pathToFileURL} from 'node:url';
import {registerHooks, stripTypeScriptTypes} from 'node:module';
import {cases} from './generator.mjs';

const base = process.argv[2]+'/src/';
const source = name => readFileSync(base+'backend/'+name+'.ts', 'utf8');
const lines = (name, lo, hi) => source(name).split('\n').slice(lo-1,hi).join('\n');
const declaration = (name, prefix) => {
    const line = source(name).split('\n').find(l => l.startsWith(prefix));
    assert.ok(line, prefix);
    return line;
};
// Use the complete wire renderer and dictionaries from the archive.
const hooks = registerHooks({resolve(spec, ctx, next) {
    return next(spec.startsWith('./') && !spec.endsWith('.ts') ? spec+'.ts' : spec, ctx);
}});
const wire = await import(pathToFileURL(base+'shared/i18n/wire.ts'));
hooks.deregister();

function load(text, imports, names) {
    const body = stripTypeScriptTypes(text).replace(/^export /gm,'');
    return new Function(...Object.keys(imports), '"use strict";\n'+body+'\nreturn {'+names+'};')(...Object.values(imports));
}
let c, inherited = false, last;
function current() { return inherited ? c.inherited : c.target; }
function checked(code) { if (code) throw Object.assign(new Error(code), {code}); }
function setup(platform) {
    const sys = {process:{platform}, posix, win32, ...(platform === 'win32' ? win32 : posix),
        homedir: () => c.home, ...wire};
    const pc = load(lines('path-compare',14,108), sys, 'CASE_MESSAGE, comparePaths, samePath, withinPath, windowsForm');
    const broad = load([lines('broad-scope',12,14), lines('broad-scope',28,32), lines('broad-scope',43,116)].join('\n'),
        {...sys, ...pc, canonicalPath: p => p, systemFolders: () => c.systems,
         sensitiveFolderCheck: () => () => current().secret}, 'checkBroad');
    const common = load([declaration('requests/common','export const message ='),
        declaration('file-targets','export const noWorkspaceError ='), lines('wire-reason',8,13)].join('\n'),
        sys, 'message, noWorkspaceError, wireReason');
    // Node 26 strips types only. Expand TS parameter properties on FolderProblem.
    const workspace = lines('workspace',12,188).replace(/^  constructor.*$/m, line =>
        line.replaceAll('readonly ', '').replace('super(message);',
            'super(message); Object.assign(this, {problem, session, i18n, where});'));
    const ws = load(workspace, {...sys, ...pc, ...broad, ...common,
        canonicalPath(path) {
            if (path === c.home && path !== c.root && path !== (c.place.path ?? c.created)) return c.home;
            last = path === c.root ? c.workspace : current();
            checked(last.errno);
            return last.canonical;
        },
        statSync: () => ({isDirectory: () => last.directory}),
        hasLinkPieceSync(path) {
            const st = path === c.root ? c.workspace : current();
            checked(st.link_errno);
            return st.linked;
        }}, 'within, sessionPathWithin, outsideProblem, validateOutsideProject');
    return load(lines('folder-placement',11), {...sys, ...common, ...broad, ...ws,
        validateOutsideProject(path, data, opts) {
            inherited = opts?.consent === 'inherited';
            return ws.validateOutsideProject(path, data, opts);
        }}, 'placeFolder, projectFolder');
}
const modules = ['win32','darwin','linux'].map(setup);
const hex = s => 's'+Buffer.from(s).toString('hex');
const opt = s => s === undefined ? '-' : hex(s);
const stat = s => [hex(s.canonical),hex(s.errno),+s.directory,hex(s.link_errno),+s.linked,+s.secret];
function fault(f) {
    const args = Object.entries(f.args ?? {});
    return [hex(f.code ?? ''), hex(f.key ?? ''), hex(f.message), args.length, ...args.flat().map(v => typeof v === 'number' ? 'n'+v : hex(v))];
}
const choice = v => v === undefined ? '-' : +v;
function input(c) {
    return [+!!c.direct, +(c.place === 'new'), hex(c.place.path ?? ''), choice(c.place.trust),
        choice(c.place.broad), hex(c.name), opt(c.root ?? undefined), hex(c.data), hex(c.home), c.platform,
        c.systems.length, ...c.systems.map(hex), ...stat(c.workspace), ...stat(c.target), ...stat(c.inherited),
        opt(c.owner?.path), opt(c.owner?.id), opt(c.project?.id), hex(c.created),
        ...[c.outsideError,c.lookupError,c.createError,c.verifyError].flatMap(f => f ? [1,...fault(f)] : [0])];
}
function fail(f) {
    if (f) throw f.key ? new wire.WireError(wire.wire(f.key,f.args), f.message, f.code)
        : Object.assign(new Error(f.message), {code:f.code});
}
const counts = {}, inputs = openSync('work/inputs','w'), outputs = openSync('work/oracle','w');
for (c of cases()) {
    inherited = false;
    const impl = modules[c.platform], log = [];
    const deps = {
        workspaceRoot:c.root, dataDirectory:c.data, broad:c.place.broad,
        projectFor(path) { log.push(['lookup',hex(path),'-']); fail(c.lookupError); return c.project; },
        outsideProject(path) { log.push(['outside',hex(path),'-']); fail(c.outsideError); return c.owner; },
        createRealFolder(name) { log.push(['create',hex(name),'-']); fail(c.createError); return c.created; },
        verifyPlaced(path, project) { log.push(['verify',hex(path),opt(project?.id)]); fail(c.verifyError); },
    };
    let out;
    try {
        const r = c.direct ? {path:impl.projectFolder(c.place.path,c.place.trust === true,deps),created:false}
            : impl.placeFolder(c.place,c.name,deps);
        out = ['ok',hex(r.path),+r.created,opt(r.project?.id)];
    } catch (err) {
        if (!err.i18n && !err.code && err.message !== '') throw err;
        out = ['err', ...fault({code:err.code, message:err.message, ...err.i18n})];
    }
    const group = (c.direct ? 'project' : c.place === 'new' ? 'new' : 'existing')+' '+out[0];
    counts[group] = (counts[group] ?? 0)+1;
    writeFileSync(inputs,input(c).join(' ')+'\n');
    writeFileSync(outputs,[...out, log.length, ...log.flat()].join(' ')+'\n');
}
closeSync(inputs);
closeSync(outputs);
console.log(counts);
