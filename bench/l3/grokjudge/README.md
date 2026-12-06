# Grok 작업자 판정 벤치 (LMAP-NH)

기준은 Lair `417befa1`의 `src/backend/grok-worker.ts` 37–125행이다. Node 판정기는 각 행의 SHA-256을 확인한 뒤 TypeScript 타입을 제거해 발췌문을 실행한다.

| 기준 행 | 벤치에 옮긴 동작 |
| --- | --- |
| 37–47 | 읽기·웹·쓰기·셸 도구 이름과 웹 정책 |
| 48–51 | 명령 길이와 실패 진단 상한 |
| 68–76 | 모드와 웹 상태별 경계 표 |
| 82–88 | ACP 종류, 대상 필드 우선순위, 미리보기 절단 |
| 92–100 | 쓰기 도구의 경로 필드 선택과 판정 |
| 106–125 | 도구 판정 순서와 읽기 경로 조건 |

ACP 대상의 500단위 상한은 같은 커밋의 `src/shared/delegation-types.ts` 66행에 정의되어 있다. 호스트는 판정 결과 6에서 경로를 해석하고 실제 경로와 작업 디렉터리 포함 관계를 검사한다. 결과 7에서는 `checkWritePath`를 실행한다. Node의 경로 검사 스텁은 호출을 기록하고 성공을 반환한다.

## 공개 함수

| 함수 | 결과 |
| --- | --- |
| `tool_code` | 기타 0, read_file 1, list_dir 2, grep 3, web_search 4, web_fetch 5, write 6, search_replace 7, run_terminal_command 8 |
| `max_command` | 65536 |
| `max_failures` | 20 |
| `max_failure_text` | 300 |
| `acp_target_max` | UTF-16 단위 500개 |
| `boundary_code` | app 0, engine-rule 1, none 2 |
| `acp_kind_code` | 기타 0, read 1, search 2, execute 3, fetch 4, edit/delete/move 5 |
| `acp_target_field` | command, file_path, path, pattern, url, query 순서로 첫 비어 있지 않은 문자열의 1 기반 위치. 모두 비면 0 |
| `acp_target_end` | 최대 500 UTF-16 단위를 차지하는 완전한 코드 포인트 접두사의 UTF-8 바이트 길이 |
| `path_flags` | 첫 바이트가 `~`이면 1, `$` 또는 `%`가 있으면 2. 두 조건을 만족하면 3 |
| `write_field_pick` | file_path 1, path 2, 둘 다 없으면 0 |
| `judge_verdict` | 허용 0, 텍스트 전용 1, 도구 사용 불가 2, 입력 초과 3, 경로 필요 4, 경로 거절 5, 호스트 읽기 검사 6, 호스트 쓰기 검사 7 |

모드 코드는 research 0, generate 1, write 2, check 3이다. 경계 차원은 read.files, read.shell, write.files, write.shell, shell, network.shell, network.web 순서로 0–6이다. 필드 종류는 `undefined`, `null`, 빈 문자열이면 0, 그 외의 비문자열이면 1, 비어 있지 않은 문자열이면 2다.

## 명세 차이

| 사례 | 고정 커밋의 TypeScript | 벤치 기대값 |
| --- | --- | --- |
| KD-a | `constructor`, `toString`, `hasOwnProperty`, `__proto__`를 프로토타입에서 찾는다. 도구 판정은 생성 모드와 잘린 입력의 우선 분기를 지난 뒤 경로 필요(4)를 반환한다. ACP는 상속된 함수 또는 객체를 얻는다. | 도구 사용 불가(2), ACP 기타(0). 생성 모드는 텍스트 전용(1). |
| KD-b | `slice(0, 500)`이 500번째 UTF-16 단위에서 서로게이트 쌍을 나눌 수 있다. | 쌍을 통째로 제외한다. ASCII 499자 뒤에 이모지가 오면 499바이트를 유지한다. |
| KD-c | `String(raw).slice(0, 300)`으로 진단 메시지의 입력 부분을 만든다. | 판정 코드만 비교한다. 문자열 변환과 메시지 조합은 호스트에서 처리한다. |

## 실행

기존 Pruv 컴파일러, Rust·LLVM 도구와 `stripTypeScriptTypes`를 지원하는 Node가 필요하다. `DIR/src/backend/grok-worker.ts`에 고정 커밋의 파일을 준비한다. 필요하면 `PRUVC_RS`로 컴파일러 실행 파일을 지정한다.

```sh
python3 run.py --lair-copy DIR
python3 run.py --lair-copy DIR --perf --rounds 3
```

`--seed`와 `--random`으로 무작위 케이스를 재현할 수 있다. 각 행은 공백으로 구분되며 마지막 필드가 기대값이다. 문자열은 UTF-8 바이트를 16진수로 직렬화하고 빈 문자열은 `-`로 표시한다. `A` 행의 결과는 필드 위치와 유지 바이트 수를 쉼표로 연결한다.

드라이버는 `rs/rust`와 `rs/llvm`에서 hand와 Pruv 결과를 비교한다. 여덟 변이체는 `rs/rust --no-verify`로 빌드하고, 런타임 불일치가 확인된 경우에만 제거된 것으로 집계한다. 선택 실행하는 타이밍 셀은 Pruv/hand 비율을 출력한다.
