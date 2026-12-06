# LMAP-PA · Claude 채널 탐색

Hand Rust는 바이트를 `u8`로 읽고 `usize`로 순회한다. 바이트와 바이트 인덱스는 `i64`로 넓히지 않는다(LMAPHE-S1).

Lair `src/backend/claude-channels.ts` @ `ebf521df`에서 이름, 코드 파일, 플러그인 및 MCP 후보 선택을 옮겼다. 줄 번호는 핀 파일 기준이다.

| 원본 줄 | 엔트리와 호스트 역할 |
| --- | --- |
| 15–16 | `plugin_id_ok`, `server_name_ok`. 플러그인 ID는 구분자 `@`가 하나이고 양쪽이 각각 1–100바이트다. 서버 이름은 1–100바이트다. |
| 30–32 | `file_text_hit(size, max, text)`. 호스트는 크기 상한을 만족할 때만 본문을 읽는다. 코어는 크기를 먼저 검사하고 바이트로 표식을 찾는다. |
| 11–13, 35–54 | `ext_is_code`, `entry_action`, `max_files`, `max_bytes`. 이름 종류는 일반 0, node_modules 1, 숨김 2다. 액션은 건너뜀 0, 하위 폴더 방문 1, 코드 파일 집계 및 본문 검사 2다. 공유 파일 수와 탐색은 호스트가 관리한다. |
| 57–69 | `word_picks(words, command_ok, platform)`, `mcp_pick_limit`. 명령과 문자열 인자 중 앞 40개에서 절대 경로 인덱스를 고른다. 플랫폼 0은 win32, 1은 posix다. |
| 72–91 | `id_pick(ids, present, installs_array, max, have)`. 평행 열에서 이미 추가한 ID와 부적격 ID를 제외하고 여유 슬롯만큼 후보 인덱스를 반환한다. 호스트는 실제 선언을 검사하고 실패한 후보가 있으면 남은 입력에서 다시 선택한다. |
| 94–120 | `max_names`, `max_walk_up`. 파일별 앞 100개, 위로 최대 32개 폴더, 최종 이름 최대 100개를 호스트에서 적용한다. |

Node 판정기는 고정 줄 범위의 SHA-1을 확인한 뒤 TypeScript 타입을 제거해 실행한다. 모듈 케이스는 메모리 파일 트리의 fs 훅으로 `channelPluginIds`와 `channelMcpjsonServers`를 실행하고, Rust 호스트는 같은 트리와 정규화한 입력 열을 사용한다. 케이스마다 캐시를 초기화한다. 직접 케이스도 같은 정규식과 확장자 표를 사용한다.

JS의 `\w`는 이 정규식에서 ASCII다. 확장자 코어는 슬래시와 역슬래시를 모두 구분자로 처리한다. Node 확장자와 모듈 케이스는 역슬래시가 없는 POSIX 경로 범위로 제한한다. 절대 경로 직접 케이스는 Node의 posix와 win32를 각각 사용한다.

```sh
python3 bench/l3/chanwalk/run.py --only cases --lair-copy /path/to/pinned-copy
python3 bench/l3/chanwalk/run.py --only mutants --lair-copy /path/to/pinned-copy
python3 bench/l3/chanwalk/run.py --only perf --rounds 5
node bench/l3/chanwalk/judge.mjs /path/to/pinned-copy /path/to/cases.json
```

핀 복사본에는 `src/backend/claude-channels.ts`가 필요하다. 옵션 생략 시 러너는 설정된 로컬 Lair 경로의 `git show`를 사용한다. Node는 `node:module`의 `stripTypeScriptTypes`를 지원해야 한다. 성능 셀 여섯 개는 스모크 전용이다.
