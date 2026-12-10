// Run the Lair ranges after run.py cuts them by number and checks their sha256.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const preview = {};
const app = {};
let view;
let editorFacts;
let editorLine;
let guessedMode;
let current;
let jumped;
const path = '/path-marker';
const name = 'name-marker';
const folder = '/folder-marker';
const rel = 'rel-marker';
const joined = '/joined-marker';
const tool = 'tool-marker';
const block = 'block-marker';
const target = { marker: 'tab-target' };
const modes = ['preview', 'code', 'canvas'];

Object.assign(globalThis, {
    preview, app,
    canJumpToMessage: context => context?.canJump,
    jumpToMessage: context => { jumped = context; },
    saveBlocked: () => bit(view, 5),
    joinFolder: (root, child) => {
        assert.equal(root, folder);
        assert.equal(child, rel);
        return joined;
    },
    attachBlockReason: project => {
        assert.equal(project.rel, rel);
        return block;
    },
    outsideMoreShown: tab => tab.outsideMore,
    toolLabel: () => tool,
    currentDoc: () => current,
    textDoc: (key, title, content) => {
        assert.deepEqual([key, title, content], [-1, name, '']);
        return { mode: guessedMode, markdown: bit(editorFacts, 5), html: bit(editorFacts, 6), origin: 'guess' };
    },
    docModesOf: doc => [doc.origin],
    projectOpensAsText: child => {
        assert.equal(child, rel);
        return bit(editorFacts, 4);
    },
    projectTabLocked: () => bit(editorFacts, 13),
});

const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);
const bit = (n, k) => Boolean(n & (1 << k));
const emit = fields => fields.map(x => typeof x === 'boolean' ? Number(x) : x).join(',');
const modeCode = mode => {
    assert.ok(modes.includes(mode), mode);
    return modes.indexOf(mode);
};
const kindCode = kind => {
    const code = ['file', 'tool', 'source', 'preview'].indexOf(kind);
    assert.ok(code >= 0, kind);
    return code;
};
const labelCode = label => {
    const code = [tool, rel, path, name, ''].indexOf(label);
    assert.ok(code >= 0, label);
    return code === 4 ? 2 : code;
};

function setEditor(hasEditor, isTab, tab) {
    preview.editor = hasEditor ? {
        line: () => editorLine,
        writable: () => bit(view, 3),
        dirty: () => bit(view, 4),
    } : undefined;
    preview.editorTab = isTab ? tab : {};
}

function tabInfo(info) {
    if (info === null) return '-';
    const tab = preview.tabs.find(t => t.key === info.key);
    assert.ok(tab);
    if (info.name !== undefined) assert.equal(info.name, name);
    if (info.jump !== undefined) {
        jumped = undefined;
        info.jump();
        assert.equal(jumped, tab.context);
    }
    const file = info.file;
    let source = 0;
    let targetCode = 0;
    if (file) {
        if (file.source === 'files') {
            source = 1;
            assert.deepEqual([file.folder, file.path, file.abs, file.attach.block], [folder, rel, joined, block]);
        } else {
            assert.equal(file.source, 'path');
            source = 2;
            assert.deepEqual([file.folder, file.path, file.abs], ['', path, path]);
            assert.equal(file.line(), undefined);
            assert.equal(file.attach, undefined);
        }
        if (file.target === target) targetCode = 1;
        else if (file.target !== undefined) {
            assert.deepEqual(file.target, { workspacePath: joined });
            targetCode = 2;
        }
    }
    return emit([info.active, info.count, info.temp === true, info.name !== undefined,
        info.jump !== undefined, info.editorSave === true, info.save ? (info.save.busy ? 2 : 1) : 0,
        source, targetCode, file?.attach?.busy === true]);
}

function infoCase(panel, index, active, count, facts, v, empty) {
    view = v;
    preview.target = bit(v, 0) ? target : undefined;
    app.panel = panel ? 'file' : 'source';
    app.backendUnavailable = bit(v, 6);
    app.restarting = bit(v, 7);
    const tab = {
        name, temp: bit(facts, 0), tool: bit(facts, 1), source: bit(facts, 2),
        project: bit(facts, 3) ? { folder, rel } : undefined,
        target: bit(facts, 4) ? target : undefined, outsideMore: bit(facts, 5),
        path: bit(facts, 6) ? path : (empty ? '' : undefined), context: { canJump: bit(facts, 7) },
    };
    preview.tabs = Array.from({ length: count }, (_, key) => ({ ...tab, key }));
    preview.active = active;
    setEditor(bit(v, 1), bit(v, 2), preview.tabs[index]);
    const indexed = m.viewerTabInfo(index);
    if (indexed) assert.equal(indexed.key, index);
    const indexedCode = tabInfo(indexed);
    setEditor(bit(v, 1), bit(v, 2), preview.tabs[active]);
    const shown = m.shownViewerInfo();
    if (shown) assert.equal(shown.key, active);
    return indexedCode + '|' + tabInfo(shown);
}

function lineCase(front, hasEditorLine, line, hasProjectLine, projectLine, hasEditor) {
    app.panel = 'file';
    preview.tabs = [{ key: 0, name, project: { folder, rel, line: hasProjectLine ? projectLine : undefined } }, { key: 1 }];
    preview.active = +!front;
    editorLine = hasEditorLine ? line : undefined;
    setEditor(hasEditor, false, preview.tabs[0]);
    const file = m.viewerTabInfo(0).file;
    const first = file.line();
    preview.active = +Boolean(front);
    return [first ?? '-', file.line() ?? '-'].join('|');
}

function pathOf(present, empty) {
    return present ? (empty ? '' : path) : undefined;
}

function rowsCase(active, ...masks) {
    preview.active = active;
    preview.tabs = masks.map((flags, key) => ({
        key, name, tool: bit(flags, 0), source: bit(flags, 1),
        project: bit(flags, 2) ? { rel } : undefined,
        path: pathOf(bit(flags, 3), bit(flags, 6)),
        dirty: bit(flags, 4) || (bit(flags, 6) ? 1 : undefined),
        temp: bit(flags, 5) || (bit(flags, 6) ? 1 : undefined),
    }));
    return '[' + m.viewerTabRows().map((row, key) => {
        assert.equal(row.key, key);
        return emit([kindCode(row.kind), labelCode(row.label), row.active, row.dirty, row.temp]);
    }).join(';') + ']';
}

function editorCase(mask, docMode, viewMode, guessMode, tabMode, empty) {
    editorFacts = mask;
    current = bit(mask, 1) ? { mode: modes[docMode], origin: 'doc' } : undefined;
    guessedMode = modes[guessMode];
    const tab = {
        key: 0, name, docView: bit(mask, 2) ? { mode: modes[viewMode], modes: ['view'] } : undefined,
        project: bit(mask, 3) ? { folder, rel } : undefined,
        mode: bit(mask, 7) ? modes[tabMode] : undefined, tool: bit(mask, 8), source: bit(mask, 9),
        path: pathOf(bit(mask, 10), empty), temp: bit(mask, 11), dirty: bit(mask, 12),
    };
    setEditor(bit(mask, 14), bit(mask, 15), tab);
    const row = m.editorRowOf(tab, bit(mask, 0));
    assert.equal(row.key, 0);
    if (row.folder !== undefined) assert.deepEqual([row.folder, row.rel], [folder, rel]);
    const abs = [undefined, path, joined, ''].indexOf(row.abs);
    assert.ok(abs >= 0, row.abs);
    const source = ['', 'doc', 'view', 'guess'].indexOf(row.modes.join(','));
    assert.ok(source >= 0, row.modes);
    if (row.editor !== null) assert.equal(row.editor, preview.editor);
    return emit([kindCode(row.kind), labelCode(row.label), row.folder !== undefined, abs === 3 ? 1 : abs,
        modeCode(row.mode), source, row.temp, row.dirty, row.active, row.locked, row.editor !== null]);
}

const calls = { I: infoCase, L: lineCase, R: rowsCase, E: editorCase };
for (const [op, ...args] of JSON.parse(readFileSync(casesPath, 'utf8'))) {
    process.stdout.write(calls[op](...args) + '\n');
}
