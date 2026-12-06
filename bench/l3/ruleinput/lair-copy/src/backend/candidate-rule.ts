// 기억 후보 카드의 '프로젝트 규칙' 넣을 곳(B-864): 대화 작업 폴더의 AGENTS.md(없으면 CLAUDE.md) 끝에 한 줄을 덧붙인다. 둘 다 없으면 파일을 만들지 않고 file 없이 돌려준다(부르는 쪽이 프로젝트 기억으로 넣는다). 깃과 무관하다.
// 최종 경로가 작업 폴더 밖이거나 쓸 수 없으면 거절한다. 파일은 판(version)을 확인한 뒤 바꿔 쓰고, 그사이 바뀌었으면 쓰지 않고 stale 을 돌려준다.
import { constants } from 'node:fs';
import { access } from 'node:fs/promises';
import { join } from 'node:path';
import { wire, wireOf, type WireText } from '../shared/i18n/wire';
import type { FileAccess } from './files';
import { within } from './workspace';

export type CandidateRuleResult =
  | { ok: true; file?: 'AGENTS.md' | 'CLAUDE.md' }
  | { ok: false; code: 'invalid' | 'stale'; error: string; errorI18n: WireText };

const NAMES = ['AGENTS.md', 'CLAUDE.md'] as const;

export function createCandidateRuleWriter(deps: {
  files: Pick<FileAccess, 'readRuleTarget' | 'replaceRuleFile'>;
  /** 작업 폴더를 확인해 실제 폴더 경로를 준다(서비스 checkedProject). 못 쓰면 던진다. */
  checkedProject(path: string, name?: string): string;
}) {
  const invalid = (error: string, errorI18n: WireText): CandidateRuleResult => ({ ok: false, code: 'invalid', error, errorI18n });

  async function appendRule(folderPath: string, text: string): Promise<CandidateRuleResult> {
    let folder: string;
    try { folder = deps.checkedProject(folderPath, /* i18n-keep: errorI18n 을 모르는 옛 연결용 대체 글 */ '작업 폴더'); }
    catch (error) {
      return invalid(error instanceof Error ? error.message : String(error), wireOf(error) ?? wire('wireWork.rules.projectNotFound'));
    }
    const line = `- ${text}`;
    try {
      for (const name of NAMES) {
        const read = await deps.files.readRuleTarget(join(folder, name));
        if (!read.exists) continue;
        if (read.problem) return invalid(read.problem, read.problemI18n ?? wire('wireWork.rules.targetNotUtf8'));
        return await write(folder, name, read.realPath, read.version!, line);
      }
      return { ok: true };
    } catch (error) {
      const i18n = wireOf(error);
      return invalid(error instanceof Error ? error.message : String(error), i18n ?? wire('wireWork.rules.targetNoFolder'));
    }
  }

  async function write(folder: string, name: typeof NAMES[number], realPath: string, version: string, line: string): Promise<CandidateRuleResult> {
    if (!within(folder, realPath)) return invalid(/* i18n-keep: errorI18n 을 모르는 옛 연결용 대체 글 */ '작업 폴더 밖 파일을 가리키는 링크라 고치지 않아.', wire('wireWork.rules.lockOutsideProject'));
    if (!await access(realPath, constants.W_OK).then(() => true, () => false)) return invalid(/* i18n-keep: errorI18n 을 모르는 옛 연결용 대체 글 */ '쓰기 권한이 없는 파일이라 고치지 않았어.', wire('wireWork.edit.noWrite'));
    const result = await deps.files.replaceRuleFile(realPath, version, (before, bytes) => {
      const eol = before.includes('\r\n') ? '\r\n' : '\n';
      const gap = before === '' || before.endsWith('\n') ? '' : eol;
      return Buffer.concat([bytes, Buffer.from(`${gap}${line}${eol}`, 'utf8')]);
    });
    return result.conflict ? stale() : { ok: true, file: name };
  }

  const stale = (): CandidateRuleResult => ({ ok: false, code: 'stale', error: /* i18n-keep: errorI18n 을 모르는 옛 연결용 대체 글 */ '그사이 규칙 파일이 바뀌었어. 규칙에 넣지 않았으니 다시 눌러 줘.', errorI18n: wire('wireWork.memory.ruleStale') });

  return { appendRule };
}
