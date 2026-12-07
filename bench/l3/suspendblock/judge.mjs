import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

const [pinPath, copy, casesPath] = process.argv.slice(2);
const pin = JSON.parse(readFileSync(pinPath, 'utf8'));
for (const [path, ranges] of Object.entries(pin)) {
  const actual = readFileSync(join(copy, path), 'utf8').split(/\r?\n/);
  for (const [range, lines] of Object.entries(ranges)) {
    const [first, last] = range.split(':').map(Number);
    assert.equal(lines.length, last - first + 1);
    lines.forEach((line, offset) =>
      assert.equal(actual[first + offset - 1], line, `${path}:${first + offset}`));
  }
}

// The pinned suspendBlock is executed as it is inside a closure that holds the deps it reads. Electron is not loaded.
const source = Object.values(pin['src/desktop/browser/tab-revive.ts']).map(lines => lines.join('\n')).join('\n');
const make = runInNewContext(stripTypeScriptTypes(`
  (isVisible, lastShow, isWebUrl, boardAreas, parking) => {
    ${source}
    return suspendBlock;
  }
`), {});

// Host side: the tab object and WebContents a fact set stands for. Each fact is read where the TS reads it.
function oracleOf(f) {
  const contents = f.contents_gone
    ? (f.gone_style ? undefined : { isDestroyed: () => true })
    : {
      isDestroyed: () => false,
      getURL: () => (f.not_web_url ? 'about:blank' : 'https://x.example/'),
      isLoading: () => f.contents_loading,
      isCurrentlyAudible: () => f.contents_audible,
      isFocused: () => f.focused,
    };
  const tab = {
    closed: f.closed, suspended: f.suspended, shown: f.shown, starting: f.starting,
    reviving: f.reviving ? Promise.resolve() : null, opening: f.opening ? 'https://o.example/' : undefined,
    calls: f.calls, active: f.active, running: { size: f.running }, run: f.has_run ? {} : null, guard: f.has_guard ? {} : null,
    human: f.human ? {} : null, userTurn: f.user_turn, dialogCallback: f.dialog_callback ? () => {} : null,
    picking: f.picking, pickBusy: f.pick_busy, pickTimer: f.pick_timer ? {} : null,
    remoteLease: f.remote_lease ? {} : null, parked: f.parked, capturing: f.capturing,
    dls: { size: f.downloads }, media: f.media, dispatching: f.dispatching,
    typedDoc: f.has_typed ? f.typed_doc : null, doc: f.doc,
    view: { webContents: contents },
    info: { id: 't1', takeover: f.takeover, handoff: f.handoff ? {} : undefined, dialog: f.dialog ? {} : undefined,
      certificate: f.certificate ? {} : undefined, loading: f.loading, audible: f.audible },
  };
  const suspendBlock = make(() => f.visible, () => ({ tabId: f.last_shown ? 't1' : null }),
    url => /^https?:/.test(url), { has: () => f.board_area }, { has: () => f.parking });
  return suspendBlock(tab);
}

const REASON = { gone: 'Gone', visible: 'Visible', opening: 'Opening', 'agent-call': 'AgentCall', 'human-turn': 'HumanTurn',
  'remote-lease': 'RemoteLease', capture: 'Capture', 'page-busy': 'PageBusy', input: 'Input' };

for (const { f } of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  const reason = oracleOf(f);
  console.log(reason === null ? '-' : REASON[reason]);
}
