# Tailscale 소유자 판정과 거절 코드

Lair 커밋 `9045eacf`의 `src/remote/refusal.ts`와 `src/remote/tailscale-cli.ts`에서 순수 판정과 로그인 정규화를 가져왔다.

| 파일 | 역할 |
| --- | --- |
| `hand/tsrefuse.rs`, `root.pruv` | 같은 바이트 탐색과 분기를 구현한 Rust 기준 구현과 Pruv 포트 |
| `lair-lines.ts`, `judge.mjs` | 거절 17–50행과 소유자 34–61행을 고정본과 행별로 대조하고 VM에서 실제 TypeScript 함수 실행 |
| `harness.rs` | 입력 사례 실행, 양쪽 구현의 체크섬 비교를 포함한 성능 스모크 측정 |
| `run.py`, `pruv.json` | 사례 생성, Rust·LLVM 백엔드 실행, 변이 확인 및 Pruv 프로젝트 설정 |

## Step 0: redesign

- `code_missing`과 `lower_rules`는 같은 파일에 선언된 코드 집합을 문자열 비교로 구현한다. 누락 코드는 `ENOENT`, `ENOTDIR`이고 규칙 코드는 `rules-conflict`, `rules-revision-required`다. 규칙 코드는 연결 판이 2보다 낮을 때만 `rejected`로 낮춘다.
- `system_code_shape`는 `E[A-Z0-9]{2,20}`(총 3–21바이트) 또는 `ERR_[A-Z0-9_]{2,60}`(총 6–64바이트)를 바이트 루프로 검사한다. `ERR_AB`는 두 번째 식, `ERRAB`는 첫 번째 식에 해당한다. 일치하면 1을, 그 외에는 0을 반환한다.
- 호스트는 `typeof code === 'string'`을 `has_code`로, `REFUSAL_CODES`, `SCREEN_CODES`, `REASON_CODES`(`PHONE_CODES`)의 소속 여부를 각각 불리언 인자로 전달한다. 호스트가 메시지와 상세 정보, i18n 전송 객체와 `isWireText`를 처리한다.
- `refusal_kind`는 문자열 코드가 약속된 코드면 0, 누락 코드면 1(`not-found`), 시스템 코드면 2(코드가 담긴 문구로 `rejected`), 그 외에는 3(호스트 문구로 `rejected`)을 순서대로 반환한다.
- `phone_lower`는 화면 코드가 폰 약속에 없으면 1을 반환한다. 이 경우 이미 `rejected`이므로 후속 규칙 코드 판정은 결과를 바꾸지 않는다. 다른 경우에는 `lower_rules`의 결과를 반환한다. 1은 코드 변경, 0은 코드를 유지한다는 뜻이다.
- `owner_verdict`는 실행 파일 없음(1), 상태 읽기 실패(2), 실행 중 아님(3), 태그 기기(4), 사용자 없음(5)을 순서대로 판정한다. 숫자 또는 문자열 ID와 문자열 `LoginName`의 존재 여부를 각각 `has_user_id`, `has_login`으로 넘긴다. 공백을 제거한 로그인이 비어 있어도 5를 반환한다. 성공 코드는 0이다.
- `owner_login`은 양끝의 ASCII 공백(스페이스와 `\t \n \v \f \r`)을 떼고 ASCII `A`–`Z`를 소문자로 바꾼다. Rust는 `&str`을 받아 용량을 지정한 `String` 하나를 만들고, 기준 구현의 바이트와 위치는 `u8`과 `usize`를 사용한다. 바이트를 `i64`로 넓히지 않는다(LMAPHE-S1). Pruv도 루프 위치를 `usize`로 유지한다.

## 유니코드 예상 차이(KD)

로그인에 대한 일반 비교는 ASCII 입력을 사용한다. 별도 KD 사례는 JavaScript와 포트의 예상값을 각각 검사하고 출력한다. 호스트가 JS의 사용자 없음 판정을 유지하려면 유니코드 공백만으로 이루어진 로그인에 `has_login=false`를 전달해야 한다.

| KD | 입력 | Lair | 포트 |
| --- | --- | --- | --- |
| KD-NBSP | U+00A0으로 감싼 `AZ` | `az` | 양끝 U+00A0을 보존한 `az` |
| KD-EM-SPACE | U+2003으로 감싼 `AZ` | `az` | 양끝 U+2003을 보존한 `az` |
| KD-BOM | U+FEFF로 감싼 `AZ` | `az` | 양끝 U+FEFF를 보존한 `az` |
| KD-E-ACUTE | ` ÉZ ` | `éz` | `Éz` |
| KD-DOTTED-I | `İZ` | `i` + U+0307 + `z` | `İz` |
| KD-BLANK | U+00A0, U+2003, U+FEFF만 있는 로그인 | 5 | 0 |

## 실행

저장소 루트에서 실행한다. Node는 `node:module.stripTypeScriptTypes`를 제공해야 한다.

```sh
python3 bench/l3/tsrefuse/run.py --lair-copy bench/l3/tsrefuse/_lair --hand-only
python3 bench/l3/tsrefuse/run.py --backend both
```

`--only cases|mutants|perf`로 작업 범위를 고른다. `--random`은 무작위 반복 수(기본 1,000), `--seed`는 시드, `--rounds`는 측정 반복 수다. `--pruvc` 또는 `PRUVC_RS`로 Pruv 컴파일러를 지정할 수 있다. 입력 문자열은 `x`와 UTF-8 16진수, 불리언은 0과 1로 표기한다. 출력은 정수 또는 `S`로 시작하는 UTF-8 16진수다. 양쪽 구현을 빌드하면 `Rust|Pruv` 순서로 출력한다.

두 백엔드에서 일곱 변이를 검사한다. 짧은 시스템 코드의 최대 길이, 긴 시스템 코드의 최소 길이, `ENOTDIR` 누락, 연결 판 2의 하향, 태그 우선 판정, 오른쪽 공백 유지, `Z` 변환 누락을 각각 검출한다.

성능 셀은 `system_code_shape M`(혼합 코드 100,000개)과 `owner_login L`(양끝을 길게 패딩한 로그인)이다. 두 셀 모두 성능 기준 판정에서 제외하는 스모크 측정이다. 실행 순서를 번갈아 측정하고 매 라운드 체크섬을 비교한다.
