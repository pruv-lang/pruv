# LMAP-RZ 공통 기억 후보

Lair `13c1c163`의 `src/backend/requests/common-memory.ts`에서 후보의 소유자·사용량 키, 같은 글 검색, 만료 경계, 비슷한 기억의 표시 문구, 차단, 후보 상태, 자동 저장 건너뛰기를 옮겼어. `hand/memcandview.rs`는 손 Rust 기준이고, `root.pruv`가 같은 결정 순서를 직접 실행해.

| 진입점 | 하는 일 |
|---|---|
| `candidate_owner`, `usage_key` | 범위별 소유자와 캐시 키를 구해 |
| `same_in` | 범위·소유자가 맞고 정규화한 글이 같은 행의 위치를 입력 순서대로 돌려줘 |
| `last_end`, `earlier` | 모두 기간 한정일 때 마지막 만료 시각, 주어진 두 시각 중 이른 시각을 각각 구해 |
| `similar_clip` | 120 코드 포인트를 넘기면 앞 120자와 `…`를 돌려줘 |
| `candidate_blocked` | 결과 미저장·임시 대화·대화 기억 꺼짐 순서로 차단 사유를 정해 |
| `candidate_state` | 규칙 저장, 일반 저장, 버림, 만료, 중복, 대기 순서로 카드 필드를 결정해 |
| `auto_skip` | 민감, 프로젝트 범위 불가, 글자 수 한도 순서로 건너뛸 사유를 구해 |

## Step 0 재설계

- TS 문자열 판별과 객체 펼침은 enum과 `CandidateView`의 Option 필드로 바꿨어.
- 표·캐시·프로젝트 조회, 자동 저장 설정, 날짜 파싱과 현재 시각은 호스트가 맡아. 호스트가 같은 글의 개수와 그 행들의 마지막 만료 시각, 비슷한 기억의 만료 시각 등을 전달해. 풀 없이 `findSame`으로 찾은 경우 같은 글 개수만 전달하고 마지막 만료 시각은 `None`이야.
- 룰 후보인지, 현재 행이 있는지, 저장한 판과 현재 판이 같은지 등은 `ViewFacts`로 전달해. 현재 행의 존재는 `current_text`의 Option 태그로 표현해. 카드의 턴 ID, 기억 ID, 판 번호, 저장 방식, 소유 대화 ID와 비슷한 기억의 메타데이터는 호스트가 합쳐.
- TS의 코드 포인트 배열은 UTF-8 `chars()` 순회와 문자열 빌더로 바꿨어. 손 Rust의 바이트 순회는 `u8`와 `usize`를 쓰며 `i64`로 넓히지 않아.
- `SkipFacts.project_exists`는 프로젝트 ID가 비어 있지 않고 조회에 성공했다는 호스트 사실이야. `chars`는 `text.chars().count()`으로 세며 한도는 호스트가 넘겨.
- `same_in` returns `Vec<u32>` and the optional blocked / edited / skip reasons are `Option<enum>` fields, as in hand Rust (REPORT-1 re-port, LMAPRZ-G1/G3 closed by GAPFIX-7A/7b). The end-time input `&[Option<i64>]` is still a `Vec<EndTime>` record wrapper at the Pruv boundary; the harness converts it.
- 비동기 요청 실행, 캐시 변경과 이벤트는 호스트에 둬. 진입 계약은 판정 범위의 길이까지만 검사해.

[LMAP-R memtext](../memtext/README.md)의 `normalize_memory_text`와 [LMAP-CF memsimilar](../memsimilar/README.md)의 `find_similar_memory`는 private 함수까지 원본 그대로 복사했어. 정규화는 같은 글과 편집 여부 판정에서 호출해. 유사도 검색은 호스트가 준비한 글을 받는 기존 헬퍼야. `candidate_state`에는 검색 결과에서 얻은 만료 시각을 넘겨. memtext KD-1의 ASCII 공백 정책을 적용한 결과는 Node가 별도로 판정해.

## 실행

Pruv 작업 트리 루트에서 실행해. Node의 `stripTypeScriptTypes`, 빌드한 `pruvc`, Rust와 Clang이 필요해. `--lair-copy`에는 고정 커밋에서 읽은 TS 파일 네 개가 원래 상대 경로로 들어 있는 디렉터리를 주면 돼. 파일과 줄 범위는 `lair-lines.json`에 있어. 로컬 Lair 저장소가 기본 위치에 있으면 옵션 없이 고정 커밋에서 읽어.

```sh
python3 bench/l3/memcandview/run.py cases --lair-copy /path/to/lair-copy
python3 bench/l3/memcandview/run.py mutants --lair-copy /path/to/lair-copy
python3 bench/l3/memcandview/run.py perf --rounds 5 --lair-copy /path/to/lair-copy
```

`PRUVC_RS`, `RUSTC`, `CLANG`으로 도구 경로를 지정할 수 있어. `cases`는 hand·rs/rust·rs/llvm을 비교하고, `mutants`는 정상 rs/rust 기준을 통과시킨 다음 증명 실패나 판정 차이로 변형을 잡아. `perf`는 준비한 입력으로 호출 시간과 프로세스 최대 RSS를 기록해. RSS에는 입력 준비와 런타임도 포함돼. rs/llvm의 `same_in`과 `last_end`는 GAPFIX-3C, `similar_clip`은 LMAPRB-P2 때문에 성능 게이트에서 제외해. [작업 메모](NOTES.draft.md)
