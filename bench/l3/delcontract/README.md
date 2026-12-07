# 위임 계약 판정

LMAP-TO. Lair `0e7fe6e4b`의 `src/backend/delegation/contract.ts`(332줄)를 기준으로 한다. `hand/delcontract.rs`와 `root.pruv`는 도구 입력 검사(`parseContractInput`), 방법 줄(`methodLines`), 끝내는 법 줄과 작업 지시 구획 순서(`workerTask`), 이어 맡기기 보고 줄이기(`carryReport`), 보고 줄(`reportLines`), 받는 쪽 규칙(`receivingRule`), 계보 줄 게이트(`followupChainLine`), 남은 횟수·경과 분 줄(`remainingLines`, `stillRunningLines`)을 판정한다. 남은 횟수 규칙(`remainingFollowups`, `delegation/followup.ts`)은 `bench/l3/followline`과 같은 규칙을 복사해 쓴다.

호스트는 모든 문구(`engineText`/`DELEGATION_TEXT`), 실행 번호 생성, `Date.parse`, `unknown` 읽기(`runs`·`report`·`missing`의 모양 확인)를 맡는다. 길이가 루프를 움직이는 이어 맡기기 라벨 9개만 글 인자로 받는다. 판정 입력은 호스트가 이미 고른 값(플래그, 종류, 글)이다.

글은 UTF-8이다. Lair의 `.length`와 같은 UTF-16 단위로 센다. 손 Rust는 바이트를 `u8`, 위치와 수량을 `usize`로 걷고 `i64`로 넓히지 않는다(LMAPHE-S1). Pruv는 같은 바이트를 `i64(t[k])`로 읽는 자리가 있는데, 이는 인덱스 읽기가 `i64`를 주는 현재 문법 때문이다.

## Lair와 다른 점(범위 밖 또는 KD)

- KD-TO1: `slice(0, n)`이 UTF-16 서로게이트 쌍 한가운데를 자르면 Lair 결과에는 외톨이 상위 서로게이트가 남고, UTF-8 결과에는 U+FFFD를 쓴다(이어 맡기기 요약·본문, 남은 횟수 줄의 번호 앞 8자). 판정기는 `toWellFormed()`로 명세 값을 만들고 다르면 KD 행으로 센다. 길이는 같아서(외톨이 1단위 = U+FFFD 1단위) 줄이기 루프는 같다.
- JS `trim()`의 공백 집합(U+0009-000D, 0020, 00A0, 1680, 2000-200A, 2028, 2029, 202F, 205F, 3000, FEFF)을 바이트 표로 옮겼다. U+0085, U+180E, U+200B는 공백이 아니며 판정 사례에 넣었다.
- 보고 줄 판정기는 Lair 글 대신 고정 글(`LINE`, `ISSUE`)을 쓰는 스텁으로 실제 `reportLines` 줄을 평가한다. 빠진 것 목록은 `"; "`로 이은 글 한 덩어리로 비교한다.
- 입구 요구는 판정 범위(글 ≤ 1,000,000 바이트, 항목 ≤ 100,000개, 빠진 것·근거 ≤ 10,000개, 한 글 100,000바이트)에 둔다. 범위를 넘는 항목은 건너뛰는 가드를 손 Rust도 같게 가진다. `still_running_minutes`의 입력은 ±4.5e15(JS 정수 정확 범위 안)다.
- `remaining_followups`의 `count <= -9223372036854775805`는 `i64::MAX`로 포화시킨다(followline과 같음). Lair는 `number`라 이 범위가 없다. 판정 범위는 ±1e9다.

## 실행

Pruv 전체 작업트리의 이 디렉터리에서 실행한다. 기본 컴파일러는 `pruvc-rs/target/release/pruvc`다. `PRUVC_RS`, `RUSTC`, `CLANG`, `LAIR_REPO`로 실행 환경을 지정할 수 있다. 판정기는 `stripTypeScriptTypes`와 `String.prototype.toWellFormed`를 지원하는 Node가 필요하다. LLVM 하네스의 링크는 `tests/llvm_lto.py`를 사용한다.

```sh
python3 run.py --only cases
python3 run.py --only mutants
python3 run.py --only mutants --mutant carry_total
python3 run.py --only structure
python3 run.py --only perf --rounds 5
```

Lair Git 저장소에 접근할 수 없는 환경에서는 `--lair-copy DIR`로 해당 커밋의 `src/backend/delegation/contract.ts`와 `src/backend/delegation/followup.ts`가 같은 상대 경로로 들어 있는 디렉터리를 지정한다(Lair 소스는 이 저장소에 넣지 않는다). 판정기는 두 파일의 해시를 확인하고 지정한 줄 범위를 Node로 실행한다. `work/`에 생성 Rust·LLVM, 하네스 바이너리, 스모크 수치를 기록한다.
