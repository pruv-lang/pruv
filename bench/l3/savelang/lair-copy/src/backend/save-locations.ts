// 설정 '결과 폴더 위치'·'새 작업트리 위치'(B-958)가 쓰는 폴더 확인. 이 위치는 앱 작업 루트 밖일 수 있어 범위 검사와 따로 본다.
// 지정 위치는 이미 있는 폴더여야 한다. 없으면 만들지 않는다(외장 볼륨이 빠졌을 때 같은 경로를 내장에 새로 만들지 않기 위해). 기본 위치로 조용히 돌아가지도 않는다.
import { realpath, stat } from 'node:fs/promises';
import { WireError, wire } from '../shared/i18n/wire';
import { samePath } from './path-compare';
import { checkFolderRoot } from './workspace';

/** 설정에 저장하기 전 확인: 전체 경로·링크 없음·넓은 범위 아님·데이터 폴더와 겹치지 않음, 그리고 이미 있는 폴더. 정본 경로를 돌려준다. */
export function checkSaveRoot(path: string, dataDirectory: string): string {
  const checked = checkFolderRoot(path, dataDirectory);
  // 설정을 다시 읽는 쪽(store.ts readSaveRoot)이 거절하는 경로는 저장 전에 거절한다. 저장만 되고 재시작 뒤 설정이 사라지는 일을 막는다.
  if (/[\u0000-\u001f\u007f-\u009f\u2028\u2029]/.test(checked.path)) throw new WireError(wire('wireWork.saveRoot.control'), '이름에 제어 문자가 든 위치는 쓸 수 없어. 다른 폴더를 골라 줘.');
  if (!checked.exists) throw new WireError(wire('wireWork.saveRoot.missing', { path }), `지정한 위치(${path})가 없어. 폴더를 먼저 만들거나 외장 디스크를 연결해 줘.`);
  return checked.path;
}

/** 쓰기 직전 확인: 저장된 위치가 지금도 실제 폴더이고 링크가 아닌지 본다. 아니면 던진다(만들지 않고 기본 위치로 돌아가지 않는다). */
export async function realSaveRoot(path: string): Promise<string> {
  try {
    const real = await realpath(path);
    if (!(await stat(real)).isDirectory()) throw new Error('not directory');
    if (!samePath(real, path)) throw new WireError(wire('wireWork.saveRoot.linked', { path }), `지정한 위치(${path})가 링크이거나 다른 폴더를 가리켜서 쓸 수 없어.`);
    return real;
  } catch (error) {
    if (error instanceof WireError) throw error;
    throw new WireError(wire('wireWork.saveRoot.missing', { path }), `지정한 위치(${path})가 없어. 폴더를 먼저 만들거나 외장 디스크를 연결해 줘.`);
  }
}
