# Agent wait

Lair `509849fc`의 `src/desktop/browser/agent-wait.ts`에서 브라우저 대기 판정과 문자열 포함 여부를 가져온 벤치마크다.

| 파일 | 역할 |
| --- | --- |
| `root.pruv`, `hand/agentwait.rs` | 같은 분기와 바이트 탐색을 구현한 Pruv 포트와 Rust 기준 구현 |
| `harness.rs` | `cases <file>`의 결과 출력과 `perf <rounds>`의 순서 교대 측정 및 체크섬 비교 |
| `judge.mjs`, `lair-lines.ts` | 원본 4–94행을 고정 커밋 복사본과 대조한 뒤 실제 함수를 VM에서 실행 |
| `run.py`, `pruv.json` | 사례 생성, 양쪽 백엔드 빌드, 변이 검증, 프로젝트 설정 |

## 실행

저장소 루트에서 `node:module.stripTypeScriptTypes`를 제공하는 Node와 Rust를 사용한다.

```sh
python3 bench/l3/agentwait/run.py --lair-copy /path/to/pinned-copy --hand-only
python3 bench/l3/agentwait/run.py --lair-copy /path/to/pinned-copy --backend both
```

복사본에는 `src/desktop/browser/agent-wait.ts`가 원래 경로에 있어야 한다. 기본 복사본 위치는 벤치마크 폴더의 `_lair`다. `--only cases|mutants|perf`로 실행 범위를 선택한다. `--seed`와 `--random`은 무작위 사례를, `--rounds`는 측정 횟수를 정한다. `--pruvc`는 `PRUVC_RS` 또는 저장소의 `pruvc-rs/target/release/pruvc`를 기본으로 사용한다.

사례 파일은 함수 이름과 인자를 공백으로 구분한다. 불리언은 `0` 또는 `1`, 문자열은 `x` 뒤에 UTF-8 바이트의 16진수를 붙여 표현한다. 빈 문자열 토큰은 `x`다. 판정기는 사례별 정수 한 줄을 출력한다. 두 구현을 빌드한 하네스는 `Rust|Pruv`를 출력한다.

## 함수와 코드

| 함수 | Lair 행 | 입력과 반환 |
| --- | --- | --- |
| `wait_text_limit()` | 11 | `204800` |
| `wait_poll_ms()` | 12 | `200` |
| `wait_value_code(kind, value_code)` | 51–68 | 아래 표의 분류 코드 |
| `wait_step(has_text, has_selector, has_ref, gone, found_code, now, deadline)` | 71–91 | 아래 표의 대기 판정. 시각은 각각 0–10¹³ ms |
| `text_found(body, needle)` | 53 | 포함 `1`, 미포함 `0`. 두 문자열은 각각 최대 1,048,576바이트 |

| `value_code` | 텍스트 `kind=0` | 선택자 `kind=1` | ref `kind=2` |
| --- | --- | --- | --- |
| 0 | 불일치 → 0 | false → 0 | shown false → 0 |
| 1 | 일치 → 1 | true → 1 | shown true → 1 |
| 2 | null 읽기 결과 → 2 | 'bad' → 5 | 해석할 노드 없음(`got=null`) → 0 |
| 3 | 문자열 이외의 값 → 2 | 불리언 이외의 값 → 2 | 일반 읽기 오류 → 2 |
| 4 | 일반 읽기 오류 → 2 | null 읽기 결과 → 2 | 오래된 ref → 6 |

| `wait_step` 결과 | 의미 |
| --- | --- |
| 10 | 조건 없이 지정 시간만큼 대기 |
| 1 | 호스트가 만든 거부(`found_code=5`) 또는 오래된 ref(`6`) 결과 반환 |
| 2 / 3 | 텍스트 나타남 / 사라짐 |
| 4 / 5 | 요소 표시 / 숨김 |
| 6 / 7 | 텍스트 / 요소 시간 초과 |
| 1000 + ms | `min(200, max(0, deadline - now))` ms 이후 다시 확인 |

조건이 있으면 객체 결과, 완료, 시간 초과, 다음 확인 순으로 판정한다. `found_code` 2, 3, 4는 방향 일치로 완료되지 않는다. 판정기는 3, 4를 null로 공급한다. 플래그 조합상 실제 `check`에서 만들 수 없는 5, 6은 `waitTab`의 분기 직전에 결과 객체를 공급해 검사한다. 단일 `now`를 쓰므로 다음 확인 분기에 도달하면 남은 시간이 양수이고 코드는 1001–1200이다. 실제 호스트의 두 시각 읽기 사이에 시한이 지나면 1000도 가능하다.

## 범위와 계약

비동기 처리, DOM 평가, ref 조회, 중단 처리, 결과 객체 구성과 현지화, 선택자와 페이지 텍스트 자르기는 호스트에 남긴다. 판정기는 스크립트를 실행하지 않고 미리 준비한 평가 결과를 사용한다. 빈 검색어는 VM에서 문자열 객체로 전달해 실제 `.includes` 호출에 도달시킨다. UTF-8로 표현할 수 있는 문자열을 비교한다.

문자열은 각 시작 위치의 바이트를 차례로 비교한다. LMAPHS-G1에 따라 직접 작성한 루프를 사용한다. hand Rust walks bytes as u8 / usize, never widened to i64 (LMAPHE-S1). 계약은 가능한 시작 위치 가운데 일치하는 위치가 있는지로 결과를 결정한다. 두 루프의 불변식은 앞서 검사한 위치의 불일치와 현재 위치에서 일치한 접두사를 표현한다. 나머지 계약은 판정 결과와 대기 시간을 결정한다.

측정 셀은 `wait_step` 100,000개 튜플, 200 KiB 본문 끝의 일치 및 불일치 검색, `wait_value_code` 15개 조합이다. 네 변이는 방향 반전, 시한 동등 비교 제거, 100 ms 대기 상한, 마지막 검색 위치 누락을 검사한다.
