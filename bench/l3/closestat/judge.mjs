// Output judge for Lair 85998d42. Escapes preserve the original source lines.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const sources = {
  "src/backend/close-status.ts": [
    "import type { Session } from '../shared/contracts';",
    "",
    "export interface BackendStatus { active: number; ending: number; storageError: string; temporary: number; delegations: number }",
    "",
    "/**",
    " * \ub044\uae30\u00b7\ub2e4\uc2dc \uc2dc\uc791\u00b7\uc6d0\uaca9 \ub9c9\ud798\uc774 \uc77d\ub294 \uc2e4\ud589 \uc0c1\ud0dc.",
    " * active \ub294 \ub05d \ucc98\ub9ac \uc911\uc778 \uc694\uccad\ub3c4 \uc13c\ub2e4(active \ubaa9\ub85d\uc5d0\uc11c \ube60\uc9c0\ub294 \uac74 \uc800\uc7a5\uae4c\uc9c0 \ub9c8\uce5c \ub4a4\ub2e4). ending \uc740 \uadf8 \uac00\uc6b4\ub370 \ub05d \uc0c1\ud0dc(completedAt)\uac00 \uc774\ubbf8 \ubd99\uc740 \uc694\uccad \uc218\ub2e4.",
    " */",
    "export function backendStatus(",
    "  active: ReadonlyMap<string, { turnId: string; compactionId?: string }>,",
    "  preparing: number,",
    "  exporting: boolean,",
    "  storageError: string,",
    "  delegationRuns: number,",
    "  sessions: ReadonlyMap<string, Session>,",
    "): BackendStatus {",
    "  // delegations: \ub3c4\ub294 \uc704\uc784(\uc870\uc0ac\u00b7\uc0dd\uc131\u00b7\uc2e4\uc81c \ud655\uc778\u00b7\uc4f0\uae30 \ud6c4\ubcf4\u00b7\uba85\ub839). \uc571 \uc885\ub8cc\u00b7\uc7ac\uc2dc\uc791\uc774 \uc911\ub2e8\uc2dc\ud0a4\ub294 \uc218\ub77c \uc885\ub8cc \ud655\uc778 \ucc3d\uacfc \uc6d0\uaca9 \ub2e4\uc2dc \uc2dc\uc791 \ub9c9\ud798 \uae00\uc774 \uc4f4\ub2e4(docs/notes/delegation-native-2026-10-05.md F9 f-1).",
    "  let ending = 0;",
    "  for (const [sessionId, run] of active) {",
    "    if (run.compactionId) continue;",
    "    const turns = sessions.get(sessionId)?.turns;",
    "    if (!turns) continue;",
    "    // \ub05d \ucc98\ub9ac \uc911\uc778 \uc694\uccad\uc740 \ub300\uac1c \ub9c8\uc9c0\ub9c9\uc774\ub77c \ub4a4\uc5d0\uc11c\ubd80\ud130 \ucc3e\ub294\ub2e4. \ubabb \ucc3e\uc73c\uba74 \uc138\uc9c0 \uc54a\ub294\ub2e4.",
    "    for (let index = turns.length - 1; index >= 0; index -= 1) {",
    "      if (turns[index].id !== run.turnId) continue;",
    "      if (turns[index].completedAt) ending += 1;",
    "      break;",
    "    }",
    "  }",
    "  return { active: active.size + preparing + Number(exporting), ending, storageError, delegations: delegationRuns,",
    "    temporary: [...sessions.values()].filter(session => session.temporary).length };",
    "}",
    ""
  ],
  "src/logic/approval-override.ts": [
    "// \uc124\uc815\uc5d0\uc11c \uc804\uccb4 \ud5c8\uc6a9\uc744 \ubaa8\ub4e0 \ub300\ud654\uc5d0 \uc801\uc6a9\ud560 \ub54c \uc2b9\uc778 \ubc29\uc2dd\uc774 \ubc14\ub00c\ub294 \ub300\ud654(B-1054). \ub370\uc2a4\ud06c\ud1b1 \ud655\uc778 \ucc3d\uacfc \ud3f0 \uc124\uc815 \uc77d\uae30\uac00 \uac19\uc774 \uc4f4\ub2e4.",
    "import type { ApprovalMode } from '../shared/contracts';",
    "",
    "/** \uc804\uccb4 \ud5c8\uc6a9\ubcf4\ub2e4 \uc5c4\uaca9\ud558\uac8c \ub530\ub85c \ub454 \ub300\ud654 \uc218. \uc124\uc815 \ub3c4\uc6b0\ubbf8\uc640 \ucc38\uc5ec\uc790 \uc2e4\ud589(runAs)\uc740 \uac12\uc774 \uace0\uc815\uc774\ub77c \uc138\uc9c0 \uc54a\ub294\ub2e4. */",
    "export function stricterApprovalCount(sessions: Iterable<{ approvalOverride?: ApprovalMode; runAs?: unknown; settingsAssistant?: unknown }>): number {",
    "  let count = 0;",
    "  for (const item of sessions) if (item.approvalOverride && item.approvalOverride !== 'full' && !item.runAs && !item.settingsAssistant) count += 1;",
    "  return count;",
    "}",
    ""
  ]
};

const [copy, casesPath] = process.argv.slice(2);

async function load(path) {
  const expected = sources[path];
  if (copy !== '-') {
    const actual = readFileSync(join(copy, path), 'utf8').split('\n');
    assert.equal(actual.length, expected.length, `${path}: line count`);
    expected.forEach((line, index) => assert.equal(actual[index], line, `${path}:${index + 1}`));
  }
  const js = stripTypeScriptTypes(expected.join('\n'));
  return import('data:text/javascript;base64,' + Buffer.from(js).toString('base64'));
}

const { backendStatus } = await load('src/backend/close-status.ts');
const { stricterApprovalCount } = await load('src/logic/approval-override.ts');

for (const test of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  const sessions = new Map(test.sessions);
  const status = backendStatus(new Map(test.active), test.preparing, test.exporting, '', 0, sessions);
  console.log(JSON.stringify([status.ending, status.active, status.temporary,
    stricterApprovalCount(sessions.values())]));
}
