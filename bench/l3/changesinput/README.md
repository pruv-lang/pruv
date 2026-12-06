# 변경 보기 입력 판정의 Pruv 이식

Lair 커밋 `8bd72631`의 판정 결과를 기준으로 삼는다. `judge.mjs`는 `lair-lines.ts`의 각 줄을 지정된 Lair 사본과 대조한 뒤 Node에서 타입 표기만 제거해 Valibot 1.5.0과 함께 실행한다. 이식 대상은 판정 코드다. 기준 판정기는 원본 읽기 함수의 반환 객체에서 판정 코드를 추출한다. 요청 분기표와 오류 생성은 범위 밖이다.

## 이식 범위

| Lair 함수·스키마 | Hand Rust / Pruv |
|---|---|
| `noNulTextSchema`, `plainTextSchema` 및 15–27행의 별칭 | `text_ok`와 길이·빈 문자열·줄바꿈 인자 |
| `writeSchema.text` | `text_units`와 `write_max` |
| `versionOrEmptySchema`, `oidSchema`, `writeSchema.version` | `version_or_empty_ok`, `oid_ok`, `version_hex_ok` |
| `countSchema`, `idSchema` | `count_ok`, `id_ok` |
| `pushUrlsSchema`, stage-files의 경로 배열 | `list_ok`와 URL·경로 종류 코드 |
| stage-all / stage-files의 `Object.entries` 검사 | `entries_ok` |
| `folderOnly`, `folderAndPath` | `folder_only_verdict`, `folder_and_path_verdict` |
| `readGeneratedCommon`, `readIssueNumber` | `generated_verdict`, `issue_number_verdict` |
| `readFileVersion`, `readWrite`, `readPush` | `file_version_verdict`, `write_verdict`, `push_verdict` |
| `readStageAll`, `readStageFiles` | `stage_all_verdict`, `stage_files_verdict` |

`id_ok`의 실행부는 `bench/l3/browargs/`의 `session_id_ok`, `is_hex`, `uuid_byte`를 재사용했다. 두 보조 함수는 비공개다.

## 판정 의도와 알려진 차이

| 분류 | 동작 |
|---|---|
| 의도 | 길이는 UTF-16 코드 단위다. 경로·일반 글은 NUL, plain 글은 NUL·CR·LF를 거절한다. 쓰기 본문은 길이만 검사하므로 NUL을 허용한다. |
| 의도 | 버전·OID는 소문자 16진수다. UUID는 대문자도 허용한다. 이슈 번호는 1–2,147,483,647이다. |
| 의도 | 선택 필드의 값이 `undefined`면 생략 코드, `null`이면 거절 코드다. `versions`의 배열은 거절한다. |
| 원본 동작 | Valibot의 `v.object`는 필요한 속성이 붙은 배열도 받아들이므로 push의 대상 객체 플래그는 이 경우도 참이다. |
| 우연 / KD | JS의 `every`는 희소 배열의 구멍을 건너뛴다. 호스트는 조밀한 목록을 전달하며 구멍이 있는 입력은 전체 문자열 플래그를 거짓으로 표시한다. |
| 표현 차이 / KD | 짝이 없는 UTF-16 서로게이트는 UTF-8 문자열로 전달할 수 없어 Node에서만 검사한다. |
| 버그 | 실행한 비교 사례에서 설명되지 않는 판정 차이는 없었다. |

호스트는 필드마다 문자열 여부와 문자열 뷰를 넘기며, 문자열이 아니면 빈 뷰를 넘긴다. 숫자는 안전한 정수일 때만 정수 플래그를 세우고, 그 외에는 0을 전달한다. 선택 필드의 존재 플래그는 값이 `undefined`가 아닐 때 세운다. 배열 여부와 모든 원소의 문자열 여부를 별도로 전달한다. `versions`는 배열이나 null이 아닌 객체의 열거 가능한 자체 문자열 키를 `Object.entries` 순서대로 분리한 키·값 목록이다. 판정 코드는 0 거절, 1 기본 모양 또는 이미지 저장, 2 선택 필드가 있는 모양 또는 이미지 첨부다.

## 계약과 실행 구조

| 항목 | 적용 |
|---|---|
| 형태 | Rust는 바이트 `u8`, 길이·카운터·인덱스·목록 종류 `usize`를 사용한다. Pruv의 대응 위치는 `i64`이고 목록은 빌린 `Vec<String>`이다. |
| LGCF-E1 | 루프 함수의 호출 대신 `count`, `forall`과 순수 술어로 공개 판정 계약을 표현한다. |
| LG-9 계열 (언어 빈틈) | `Vec<String>` 인자를 받는 `pred fn`은 `type/pred_signature`로 거절된다(PC Linux에서 최소 예제로 재현). 계약에서 원소를 첨자로 읽는 `forall`을 사용 위치마다 직접 썼다. 계약 자체는 빈 목록·길이·각 원소를 양방향으로 고정하므로 계약 빈틈(LMAPKF-C1)은 없다. |
| 비공개 UUID 도우미 | 공개 계약에서 비공개 함수를 참조할 수 없어 계약에 UUID 바이트 조건을 전개했다. |
| LMAPHE-S1 (형태) | Pruv는 바이트와 인덱스를 `i64`로 읽는다(`let b: i64 = s[i]`). Hand Rust는 `u8`/`usize`로 걷고 성능도 그 hand와 비교했다. |
| LMAPJE-P1 | 여러 불리언을 받는 작은 `push_verdict` 호출을 Linux 성능 스모크에 포함했다. |

양쪽 실행부는 함수 순서, 빌린 입력, 루프와 조기 반환을 맞췄다. 구조 검사는 함수 이름·가시성·정규화한 인자 타입·제어 흐름과 명시적 할당 표식을 비교한다. 유효성 검사 실행부는 할당을 요청하지 않는다. 실제 할당 호출 수는 성능 스모크에서 입력 준비를 제외하고 센다.

## 실행과 측정

Lair 체크아웃이 있는 곳에서는 `python3 bench/l3/changesinput/run.py`가 `git show 8bd72631:<경로>`와 Lair의 valibot을 `work/lair/`에 모아 쓴다. PC에는 Lair 저장소가 없으므로 `src/backend/inputs/changes.ts`, `src/backend/inputs/common.ts`, `src/backend/requests/common.ts`, `valibot/index.mjs`를 담은 폴더를 트리에 잠시 두고 `--lair-copy`로 넘긴다(커밋하지 않는다).

```sh
bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C "$PWD" -- 'python3 bench/l3/changesinput/run.py --lair-copy <폴더>'
bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C "$PWD" -- 'python3 bench/l3/changesinput/run.py --only perf --lair-copy <폴더>'
```

기본 실행은 구조 비교, hand와 `rs/rust`·`rs/llvm`의 판정 비교, hand Rust 변이 3종 검사다(변이는 판정기가 차이를 잡는지 본다). 판정 사례는 경곗값과 시드 1 무작위 1,000건을 포함한다.

### 결과 (PC Linux)

| 항목 | 결과 |
|---|---|
| 구조 | 함수 34개 일치(함수 이름·인자·제어 흐름·할당 표식) |
| 판정 | hand, `rs/rust`, `rs/llvm` 각 1,744건, 설명되지 않는 차이 0 (희소 배열 KD 2건, Node 전용 서로게이트 1건) |
| 변이 | NUL 허용, `-remote` 허용, stage-all 상한 완화 3/3 검출 |

### 성능 (smoke, PC Linux; smoke only, owed to REMEAS-n)

| 칸 | `rs/rust` Pruv/hand | `rs/llvm` Pruv/hand | 할당 hand / Pruv |
|---|---|---|---|
| text_ok L | 1.004x | 0.997x | 0 / 0 |
| entries_ok M | 0.996x | 1.14x | 0 / 0 |
| entries_ok L | 1.004x | 1.08x | 0 / 0 |
| push_verdict tiny | 1.17x | 1.09x | 0 / 0 |

1.5x 이상 칸은 없다. 1.0x를 넘는 칸은 `rs/rust` text_ok L 1.004x, entries_ok L 1.004x, push tiny 1.17x, `rs/llvm` entries_ok M 1.14x, L 1.08x, push tiny 1.09x다. 원인은 따로 분리하지 않았다. push tiny는 LMAPJE-P1 형태의 칸이고(약 21~27 ns), `Vec<String>` 칸에서 우려한 LMAPIZ-P1 / LMAPGC-P1 / LMAPEK-P1 수준의 격차는 이번 스모크에서 보이지 않았다.

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with the harness's default round count; WSL 1-min load 9.8-11.2 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | text_ok L | 1.003 (0.964-1.049) | noise band (over median) |
| rs/rust | entries_ok M | 1.003 (0.972-1.022) | noise band (over median) |
| rs/rust | entries_ok L | 0.998 (0.968-1.025) | noise band (under median) |
| rs/rust | push_verdict tiny (LMAPJE-P1) | 1.193 (1.177-1.319) | over hand in every run |
| rs/llvm | text_ok L | 0.993 (0.977-1.005) | noise band (under median) |
| rs/llvm | entries_ok M | 1.063 (1.041-1.169) | over hand in every run |
| rs/llvm | entries_ok L | 1.102 (1.039-1.138) | over hand in every run |
| rs/llvm | push_verdict tiny (LMAPJE-P1) | 1.163 (1.145-1.171) | over hand in every run |
