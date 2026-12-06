# LMAP-QI · 보드 입력 검증

Lair 커밋 `5f14b25b`의 다음 순수 판정과 이름 정리를 포팅했다. 줄 번호는 고정 소스에서 다시 확인했다.

| 고정 소스 | 내용 |
|---|---|
| `src/backend/boards.ts` 19–20, 26–28, 31, 33–34 | UUID, 이름 길이, 첨부 한도, 임시 파일 이름, 좌표·크기 한도 |
| `src/backend/boards.ts` 38, 41–47, 50–54 | PNG 시그니처·IHDR·크기, WebP 태그 |
| `src/backend/boards.ts` 56–59, 61–64, 66–72, 74–80 | 보드·카드 ID, 카드 배열, 이름, 배치 좌표 |
| `src/backend/boards.ts` 323–328, 345, 354, 549 | 원본 PNG 크기, 원본 바이트 수, 썸네일, 대화 첨부 한도 |
| `src/shared/contracts.ts` 142–149 | 보드 상수. 고정 사본은 이 범위만 원래 줄 번호에 보존한다. |

`judge.mjs`는 고정 줄의 텍스트를 확인하고 타입을 제거한 뒤 원래 함수를 실행한다. 클래스의 순수 메서드와 분기 조건은 작은 함수로 감싼다. `harness.rs`는 두 구현을 같은 사례에서 호출하고, `run.py`는 컴파일·증명·오라클 비교·변이 검사를 실행한다. 파일 I/O, `WireError`의 메시지 생성, `Uint8Array`와 `DataView`는 호스트의 책임이다.

| 엔트리 | 결과와 입력 조건 |
|---|---|
| `uuid_ok(text)` | 8-4-4-4-12자리 ASCII 16진수. 대소문자를 허용한다. |
| `incoming_name_ok(text)` | 소문자 16진수 또는 하이픈 36개 뒤에 `.png` 또는 `.clip` |
| `png_width(head)`, `png_height(head)` | 시그니처·IHDR을 통과하면 빅엔디언 unsigned 32비트 치수, 실패하면 −1. 최소 헤더는 33바이트다. |
| `is_webp(head)` | 처음 12바이트에 RIFF·WEBP 태그가 있는지 판정한다. |
| `board_id_code(text, is_string, is_card)` | 0 성공, 1 보드 오류, 2 카드 오류 |
| `card_ids_code(joined, is_array)` | 0 성공, 2 카드 배열 오류. 500개 한도는 중복 제거 전에 적용한다. |
| `card_ids_dedup(joined)` | 검증된 배열의 최초 등장 순서와 대소문자를 보존한다. 입력은 최대 18,499바이트다. |
| `name_clean(text)`, `name_code(text, is_string)` | 제어 문자 U+0000–001F 및 U+007F를 공백으로 바꾼다. 양쪽 공백을 제거하고 60개 코드 포인트로 자른 뒤 다시 양쪽 공백을 제거한다. 코드는 0 성공, 1 타입 오류, 2 빈 이름이다. |
| `geometry_code(x, y, w, h, kinds)` | 0 성공, 1 오류. 호스트는 유한 정수 4개에 대해 `kinds=true`를 전달한다. |
| `image_limits_ok(bytes, width, height)` | 최대 40 MiB의 바이트 수, 양의 치수, 한 변 16,384 이하, 4천만 픽셀 이하를 판정한다. 하한은 1바이트다. |
| `thumb_ok(head, bytes, present, typed)` | 없음은 성공. 바이트 썸네일은 2 MiB 이하이고 WebP여야 한다. 호스트는 최대 12바이트의 헤더와 전체 바이트 수를 넘긴다. |
| `attach_limits_ok(bytes, width, height)` | 음수 없는 바이트 수와 치수에서 20 MiB, 한 변 16,384, 16,777,216 픽셀 한도를 적용한다. |

Hand Rust walks bytes as u8 / usize, never widened to i64 (LMAPHE-S1). PNG 계산은 네 바이트를 `u32`로 조립하고 완성된 치수를 `i64`로 반환한다. Pruv의 일반 읽기 `[u8]` 인자는 Rust의 `&[u8]`와 같다. 헤더는 직접 슬라이스로 받으며 LMAPGM-G1의 구조체 필드 경계를 건드리지 않는다.

## 알려진 차이

| ID | 종류 | 사양 판정 |
|---|---|---|
| KD-1 | 의도 · UTF-8 경계 | ECMAScript `String.trim`의 공백 집합을 명시한다. 제어 문자를 정규화한 뒤 U+0020, U+00A0, U+1680, U+2000–200A, U+2028–2029, U+202F, U+205F, U+3000, U+FEFF를 제거한다. U+0085와 U+180E는 보존한다. Unicode General Category 테이블(LMAPCF-G1)은 이 규칙에 필요하지 않다. ECMAScript 문자열 반복과 같은 코드 포인트 단위를 사용한다. Rust `str`로 표현할 수 없는 단독 UTF-16 서로게이트는 호스트 영역이다. |
| KD-2 | 의도 · 정수 기하 | Lair는 유한 소수 좌표도 받아들이고 크기는 1 이상을 요구한다. 오라클은 소수 허용 및 거절 경계를 원래 함수로 별도 확인한다. 포트의 두 백엔드는 정수 범위만 비교하며 `f64` 기하 셀은 게이트 범위 밖에 둔다(LG-26). |
| KD-3 | 의도 · 카드 배열 표현 | 호스트는 유효한 UUID를 LF로 구분한다. 빈 목록은 빈 문자열이다. LF가 들어 있는 ID, 빈 ID, 문자열 이외 원소에는 호스트 타입 검사나 오라클의 무효 토큰 `!`을 사용한다. 오라클은 인코딩 전 실제 배열을 검사한다. 항목의 검증 및 중복 제거 판정은 61–64행을 기준으로 한다. 개별 `String`을 담은 벡터 경계(LMAPIZ-P1) 대신 한 번 빌린 문자열과 `HashSet<&str>`를 사용한다(LG-BORROWKEY). |
| KD-4 | 원본 동작 보존 | 설명 주석의 24바이트와 달리 PNG 파서는 33바이트부터 허용한다. 치수 0은 헤더 파싱에서 읽힐 수 있고 원본 크기 판정이 거절한다. 임시 이름의 36자리 부분에는 UUID 하이픈 위치 규칙을 적용하지 않는다. 오라클은 31, 41–47, 323–328행을 각각 적용한다. |

## 실행

저장소 루트에서 실행한다. Node의 `stripTypeScriptTypes`, Rust 툴체인, Z3, LLVM 백엔드 링크용 clang이 필요하다. 기본 소스는 폴더 안의 `_lair/`이며, 없으면 `LAIR_REPO`(기본 `~/Projects/lair`)에서 고정 커밋을 읽는다.

```sh
python3 bench/l3/boardvalid/run.py --lair-copy bench/l3/boardvalid/_lair --random 400
python3 bench/l3/boardvalid/run.py --random 400 --bench 5
```

`--random`은 시드 반복 수이며 반복당 6개 사례를 생성한다. 기본 시드는 1이고 `--backend rust` 또는 `--backend llvm`로 백엔드를 지정할 수 있다. `PRUVC_RS`로 기존 컴파일러를 지정할 수 있다. LLVM 경로는 `tests/llvm_lto.py`의 `bench_link_args`를 사용한다. 스모크 실행은 네 셀의 hand/Pruv 순서를 교대로 바꾸고, 호출당 시간과 측정 구간의 할당 횟수·피크 힙·별도 프로세스의 피크 RSS를 출력한다.
