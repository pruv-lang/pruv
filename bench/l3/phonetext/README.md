# 폰 글 모양 판정

LMAP-TN. Lair `0e7fe6e4b`의 `src/remote/phone-shapes.ts`를 기준으로 한다. `hand/phonetext.rs`와 `root.pruv`는 한 줄 자르기(`cut`), 첫 줄 뽑기(`firstLine`), 계획 단계 줄(`planStepLine`), 미리보기 줄 고르기와 필수 줄 예산(`planPreviewLines`, `planPreviewKeepSize`), 폰 명령 글 상한(`phoneCommandText`), 상태 단어(`statusText`), 대기 갈래(`waitKindOf`), 경로·주소 가림(`scrub`), 기억 소유 대화(`ownedByHidden`, `memoryOwnerOf`, `memorySessionIds`), 폰에 보이는 확인할 일과 문제(`phoneAttention`, `attentionProblemsOf`, `attentionDiffers`)를 판정한다.

호스트는 글 조립, i18n 인자 선택, 숨긴 대화 집합의 구성, JSON 항목 조립을 맡는다. 판정 입력은 호스트가 이미 고른 값(문자열, 종류, 플래그)이다. `Set`은 선형 탐색하는 목록으로 받는다.

글은 UTF-8이다. Lair의 `.length`와 같은 UTF-16 단위로 센다. 손 Rust는 바이트를 `u8`, 위치와 수량을 `usize`로 걷고 `i64`로 넓히지 않는다(LMAPHE-S1). Pruv는 같은 바이트를 `i64(t[k])`로 읽는 자리가 있는데, 이는 인덱스 읽기가 `i64`를 주는 현재 문법 때문이다.

## Lair와 다른 점(범위 밖 또는 KD)

- KD-TN1: UTF-16 절단점이 서로게이트 쌍 한가운데면 Lair의 결과에는 외톨이 상위 서로게이트가 남고, UTF-8 결과에는 U+FFFD를 쓴다. 판정기는 `toWellFormed()`로 명세 값을 만들고 다르면 KD 행으로 센다.
- JS `\s`와 `trim()`의 공백 집합(U+0009-000D, 0020, 00A0, 1680, 2000-200A, 2028, 2029, 202F, 205F, 3000, FEFF)을 바이트 표로 옮겼다. U+0085는 들어 있지 않다. 판정 사례에 U+0085를 넣어 확인한다.
- `ROW_STATUS[status]`는 `constructor`처럼 `Object.prototype`에 있는 이름이면 문자열이 아닌 함수를 돌려준다. 닫힌 상태 집합 밖의 입력이라 판정 범위에서 뺀다(호스트가 받는 상태는 닫힌 집합이다).
- 입구 요구는 판정 범위(글 길이 ≤ 1,000,000 바이트, 목록 길이 ≤ 100,000 등)에 둔다. 상태 `Other(raw)`가 100,000바이트를 넘으면 그 글은 넣지 않는다. 같은 가드를 손 Rust도 가진다.
- `firstLine`의 `max`는 1 이상이다(`max = 0`이면 `slice(0, -1)`의 JS 특성이 걸린다).

## 실행

Pruv 전체 작업트리의 이 디렉터리에서 실행한다. 기본 컴파일러는 `pruvc-rs/target/release/pruvc`다. `PRUVC_RS`, `RUSTC`, `CLANG`, `LAIR_REPO`로 실행 환경을 지정할 수 있다. 판정기는 `stripTypeScriptTypes`와 `String.prototype.toWellFormed`를 지원하는 Node가 필요하다. LLVM 하네스의 링크는 `tests/llvm_lto.py`를 사용한다.

```sh
python3 run.py --only cases
python3 run.py --only mutants
python3 run.py --only structure
python3 run.py --only perf --rounds 5
```

Lair Git 저장소에 접근할 수 없는 환경에서는 `--lair-copy DIR`로 해당 커밋의 `src/remote/phone-shapes.ts`가 들어 있는 디렉터리를 지정한다(Lair 소스는 이 저장소에 넣지 않는다). 판정기는 파일 해시를 확인하고 지정한 줄 범위를 Node로 실행한다. `work/`에 생성 Rust·LLVM, 하네스 바이너리, 스모크 수치를 기록한다. 스모크는 교대 실행한 중앙값과 할당 수·피크 힙을 기록한다. `--seed`, `--random`, `--rounds`로 무작위 사례의 씨앗과 수, 스모크 반복을 정한다.
