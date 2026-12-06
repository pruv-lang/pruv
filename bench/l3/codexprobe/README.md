# Codex 계정과 사용 한도 판정 · LMAP-QK

오라클은 Lair 커밋 `5f14b25b`의 `src/backend/codex-account.ts`다. `judge.mjs`는 각 줄의 번호와 본문을 대조한 뒤, 고정된 함수 본문의 TypeScript 타입을 제거해 실제 함수를 실행한다.

| Lair 줄 | 판정 |
|---|---|
| 17, 59–61 | 순수 함수에 필요한 타입과 객체 검사 |
| 73–77 | 오류 코드와 데이터의 다섯 필드에서 인증 거절 판정 |
| 82–96 | 계정 형식 오류, 계정 종류, 이메일과 요금제 텍스트 |
| 99–113 | 한도 형식 오류, 일반 사용 허용 여부, 창 종료 시각, ISO 출력 |

프로세스 관리, RPC, JSON 파싱, 창과 크레딧 객체 구성, WireError 문구는 호스트 범위다. 오라클의 크레딧·초기화권·창 헬퍼에는 입력을 전달하는 스텁을 사용한다. 포트에는 호스트에서 읽은 값 종류와 창의 스칼라 필드만 전달한다.

| 엔트리 | 입력과 결과 |
|---|---|
| `auth_rejection` | 여섯 개의 (기타 0 / 숫자 401이면 1 / 텍스트 2, 빌린 문자열) 쌍. ASCII 대소문자 무시 인증 판정 |
| `account_kind` | 인증 필요 여부가 불리언인지, 계정 없음 0 / 객체 1 / 형식 오류 2, 타입 chatgpt 0 / apiKey 1 / amazonBedrock 2 / 기타 3. 결과는 형식 오류 −1 / 없음 0 / 각 타입 1–4 |
| `text_keep` | 빌린 UTF-8에서 UTF-16 200단위 이내의 완전한 스칼라 접두사를 소유 문자열로 반환. 빈 결과는 선택 필드 생략 |
| `limited_code` | 형식 유효 여부, 사용 허용 값의 불리언 여부와 값, 도달 종류의 문자열 여부. 형식 오류 −1 / 허용 0 / 제한 1 |
| `window_end` | 바닥값, 백분율 종류 0 / 유한 1 / 양의 무한대 2, 초기화 시각, 정수 여부. 없음 0 또는 양의 epoch 초 |
| `limits_resets_at` | 제한 여부와 두 창의 종료 초. 없음은 빈 문자열, JS 날짜 범위 오류는 `!`, 나머지는 UTC ISO. 10000년 이후는 400년 주기로 이동해 공유 포맷터를 호출한 뒤 연도를 복원한다 |

`isotime.pruv`는 `bench/l3/lib/isotime.pruv`의 변경 없는 로컬 사본이다(LG-TIME-F). Hand Rust walks bytes as u8 / usize, never widened to i64 (LMAPHE-S1). ISO 연도 숫자 네 개는 `u16`으로 조립한 뒤 연도 값만 `i64`로 변환한다.

## 알려진 차이

| ID | 분류 | 명세 판정 |
|---|---|---|
| KD-1 | 의도적 UTF-8 경계 | ECMAScript `slice(0, 200)`은 UTF-16 코드 유닛을 기준으로 잘라 단독 상위 서로게이트를 남길 수 있다. 포트는 유효한 UTF-8 안에서 200단위 이내의 가장 긴 스칼라 접두사를 보존한다. 입력의 단독 서로게이트는 호스트의 UTF-8 변환에서 U+FFFD로 치환한다. 오라클은 이 경우에만 스칼라 접두사 명세를 사용한다. |
| KD-2 | 호스트 수치 표현 | 유한한 `p`에서 `p >= 100`과 `floor(p) >= 100`은 동일하다. 호스트는 바닥값을 i64로 포화시키며 양의 무한대는 별도 태그로 전달한다. NaN, 음의 무한대, 숫자 이외의 값은 실패한다. LG-26의 f64 경로를 쓰지 않는다. |
| KD-3 | 오류 표현 | ECMAScript TimeClip 상한 8,640,000,000,000초를 넘는 안전 정수는 창 판정을 통과하지만 제한 중이고 선택된 종료 시각이라면 `toISOString()`이 RangeError를 던진다. 포트는 같은 조건에서 `!`를 반환한다. 두 형식 오류는 각각 별도의 판정 엔트리에서 −1이다. |

## 실행

저장소 루트에서 Node의 `stripTypeScriptTypes`, 빌드된 `pruvc-rs`, Rust와 Clang을 사용한다.

```sh
python3 bench/l3/codexprobe/run.py --lair-copy bench/l3/codexprobe/_lair --random 400
python3 bench/l3/codexprobe/run.py --random 400 --bench 5
```

기본 백엔드는 Rust와 LLVM이다. LLVM은 `tests/llvm_lto.py`의 `bench_link_args`로 링크한다. `--backend`, `--seed`, `--random`으로 실행 범위를 바꿀 수 있다. `--lair-copy` 생략 시 폴더의 `_lair`를 사용하고, 없으면 `LAIR_REPO`에서 고정 커밋의 소스를 읽는다. 기본 컴파일러를 바꾸려면 `PRUVC_RS`를 지정한다. 스모크는 각 셀에서 호출당 시간, 계수 할당자의 할당 건수와 추가 피크 힙, 프로세스 최대 RSS를 보고한다.
