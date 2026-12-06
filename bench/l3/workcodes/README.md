# LMAP-PS · workcodes

Lair 커밋 `330f069f`의 작업 이관 판정을 Pruv와 수기 Rust로 옮겼다. 레코드와 이벤트 생성, 실행 저장소, 날짜·파일, 오류 객체의 필드 추출 및 결과 코드의 문자열 변환은 호스트에서 처리한다.

| 고정 원본 | 줄 | 판정 |
| --- | --- | --- |
| `src/backend/migrate/work-run.ts` | 75–77, 78–94, 95–98 | 오류 코드, i18n 키, 엔진 오류 코드 표 |
| 같은 파일 | 100, 102–113, 115, 118 | 조치 필요 코드, 오류 우선순위, 결과·항목 종류 |
| 같은 파일 | 120–121, 124–137, 139–140 | 메모리 도구·앱, 출처 필드 보존, 규칙 동작·도구 |
| `src/shared/requests/migrate.ts` | 697 | `MEMORY_PASTE_APPS` |

## Step 0 재설계와 진입점

- `code_of(table, name) -> i64`는 세 문자열 키 레코드를 고정 ASCII 표로 바꾼다. 양쪽에서 비공개 `table_count`, `table_name`, `table_code`를 쓰고 `usize` 인덱스로 순회하며 `string_eq`로 비교한다. 표 번호 0은 오류 코드, 1은 i18n 키, 2는 엔진 오류 코드다. 미등록 이름, 빈 이름, 잘못된 표 번호는 0이다.
- `error_code_of(is_abort, is_engine_error, engine_code, error_code, key, problem, fallback) -> i64`는 중단이면 10을 반환한다. 엔진 오류면 표 2 결과 또는 fallback을 즉시 반환한다. 일반 오류는 표 0, 표 1, `problem == "missing"`(3), fallback 순으로 판정한다. 빈 문자열은 필드 부재를 나타내며, fallback은 전체 i64 범위에서 그대로 전달된다.
- `outcome_of(code) -> i64`는 engine-missing, codex-unsupported, folder-outside, folder-broad, project-limit, no-workspace에 1(needs_action), 나머지에 0(failed)을 반환한다.
- `item_kind_of(kind) -> i64`는 thread, mcp, rule-file, common-rule, memory에 순서대로 1–5, 나머지에 0(project)을 반환한다.
- `memory_tool_code(tool) -> i64`는 claude, codex, qwen, gemini, grok, windsurf에 순서대로 1–6을 부여한다. `memory_app_code(app) -> i64`는 chatgpt, claude, gemini, copilot, perplexity, other에 같은 순번을 부여한다. 미등록 값은 0이다.
- `memory_origin_of(is_object, tool, app, has_display, has_section) -> i64`는 보존할 필드의 비트값을 더한다. tool=1, app=2, display=4, section=8이다. 값이 null이나 배열이거나 객체가 아니거나 보존할 필드가 없으면 0이다. 호스트는 비어 있지 않은 문자열에서만 텍스트와 표시 플래그를 얻는다.
- `rule_action_known(name) -> bool` 및 `rule_tool_known(name) -> bool`은 첫 UTF-8 바이트로 분기한 뒤 완전 일치를 검사한다. 동작은 create, append, link-create, link-append, replace-link, strip이다. 도구는 cursor, windsurf, devin, gemini, copilot, aider, cline, roo다.
- 포트는 Set, Map, 예외, instanceof 없이 동작한다. 두 구현은 표에서 빌린 문자열을 사용하며 진입점에서 문자열을 할당하거나 반환하지 않는다. Pruv 문자열 인자는 각 1,048,576바이트 이하이며, 계약은 표의 대표 적중과 빈 문자열·잘못된 표 번호, 오류 분기 경계, 분류 결과 및 출처 비트를 고정한다.

| 코드 | 이름 | 코드 | 이름 |
| --- | --- | --- | --- |
| 0 | 미등록 | 8 | grok-exists |
| 1 | no-workspace | 9 | grok-load-failed |
| 2 | folder-broad | 10 | timeout |
| 3 | folder-missing | 11 | engine-missing |
| 4 | folder-outside | 12 | read-failed |
| 5 | project-limit | 13 | busy |
| 6 | not-found | 14 | folder-refused |
| 7 | codex-unsupported | | |

## 알려진 차이

| 항목 | 원본 TS | 포트 및 판정 |
| --- | --- | --- |
| KD-1 | 레코드가 `constructor`, `__proto__` 등에서 Object.prototype의 함수나 객체를 상속한다. | 표는 자체 키만 조회한다. 모든 사례는 프로토타입의 자체 속성을 먼저 제거한 두 번째 VM과 비교한다. 원본 VM에서는 Object.prototype의 자체 속성 전부와 `__proto__`를 대상으로 비문자열 반환을 확인한다. 조회는 0이고, 일반 오류는 다음 분기로 진행하며, 엔진 오류는 fallback을 반환하는지 검사한다. |

## 실행

`--lair-copy`는 위 두 파일을 원래 저장소 상대 경로로 포함하는 고정 커밋 소스 트리다. 판정기는 `lair-lines.ts`의 각 줄을 해당 파일과 대조한 뒤 Node의 타입 제거 기능으로 실행한다. `EngineImportError`와 `wireOf`는 VM에 제공한다.

```sh
python3 bench/l3/workcodes/run.py --lair-copy <dir> --hand-only
python3 bench/l3/workcodes/run.py --lair-copy <dir> --backend both --pruvc <compiler>
python3 bench/l3/workcodes/run.py --only perf --backend both --rounds 5 --pruvc <compiler>
```

`--only cases|mutants|perf`로 실행 범위를 고를 수 있다. 기본은 세 가지 모두이며 백엔드는 `rust|llvm|both` 중 선택한다. LLVM 링크는 `tests/llvm_lto.py`를 사용한다. 케이스에는 총 15,006개 입력이 있으며, 표별 적중·미등록·프로토타입 건수와 나머지 진입점별 건수가 출력된다. 변이 7개는 표 순회, 오류 우선순위, 비트 보존 및 분류 결과를 바꾼다.

## 성능 스모크와 관련 갭

- `code_of` M은 100만 건, 적중률 70%이며 LMAPEH-P1의 고정 표 순회를 사용한다. rs/llvm 문자열 비교 비용에 대응하는 행은 LMAPCD-P1 / LMAPCI-P1이다.
- `memory_origin_of` L은 262,144개 필드 조합을 사용한다. 이 함수와 `error_code_of`는 여러 인자를 받는 작은 진입점이므로 LMAPJE-P1 / LMAPKR-P1 / LMAPLG-P1의 게이트 외 형태에 해당한다.
- 각 라운드에서 수기와 Pruv의 실행 순서를 바꾸고 체크섬을 비교한다. 호출당 중앙값은 스모크 수치로 기록한다.

로컬 macOS 스모크 2회(회당 5라운드)의 범위다. 비율은 Pruv / 수기 Rust다.

| 셀 | rs/rust | rs/llvm |
| --- | ---: | ---: |
| code_of M | 0.952–1.010x | 2.560–2.678x |
| memory_origin_of L | 0.805–0.835x | 1.036–1.223x |

rs/llvm의 `code_of` M은 LMAPCD-P1 / LMAPCI-P1과 같은 고정 문자열 비교 형태에서 2.560–2.678x를 기록했다. 비교 연산과 호출 경계의 비용은 개별 측정하지 않았다.
