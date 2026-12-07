# 서버 갱신 기록·옵션·check 판정

LMAP-TV. Lair `813f560de`의 `src/server/update.ts` 기록·옵션·check 쪽을 기준으로 한다. `hand/updcheck.rs`와 `root.pruv`는 갱신 기록 합치기(`recordHistory`의 남길 줄·실패 줄 추가 여부), 실패한 판 찾기(`isFailedRelease`), 상태 요약(`describeUpdateState`), 셸 따옴표(`shq`)와 recover 명령 글, 옵션 판정(`requireDataDir`, `feedFlag`, `absoluteFlag`), check 안내 갈래(`cmdCheck`), settle의 단계·정리 갈래, stuck의 백업·서비스 갈래와 실패 이유 200단위 자르기, settled 일지 보충 판정(`supplementHistory`), 하위 명령 갈래(`cmdUpdate`)를 판정한다.

호스트는 파일 읽기·쓰기, 시계, 로그 출력, `Number(waitFlag)`(숫자 변환), 실제 폴더 정리를 맡는다. 판정 입력은 호스트가 이미 고른 값(문자열, 개수, 플래그, 행 목록)이다. 기록 항목은 판정에 쓰는 `id`, `at`, 대상 판·빌드만 옮기고 결과·사유·백업 경로는 호스트에 둔다.

글은 UTF-8이다. 자르기는 Lair의 `.length`와 같은 UTF-16 단위로 센다. 손 Rust는 바이트를 `u8`, 위치와 수량을 `usize`로 걷는다. `trim()` 표와 `resolve` 규칙은 phonetext, relocrows와 같은 표를 쓴다.

## Lair와 다른 점(범위 밖 또는 KD)

- KD-TV1: `supplementHistory`의 `item.at >= journal.startedAt`은 JS 문자열 비교(UTF-16 단위 순서)이고, Pruv는 UTF-8 바이트 순서다. 둘은 서로게이트 쌍과 U+E000-FFFF가 섞일 때만 다르다. 판정기는 바이트 순서 규칙의 값으로 명세를 만들고 다르면 KD 행으로 센다. 실제 `at`은 ISO 시각이라 영향이 없다.
- KD-TV2: 실패 이유를 200단위로 자를 때 절단점이 서로게이트 쌍 한가운데면 Lair에는 외톨이 상위 서로게이트가 남고, UTF-8 결과에는 U+FFFD를 쓴다. `toWellFormed()`로 명세 값을 만든다.
- KD-TV3: 4,000,000바이트를 넘는 절대 경로는 거절한다(argv 한도보다 훨씬 위). 입구 요구는 판정 범위(글 ≤ 1,000,000바이트, 행 ≤ 1,000,000)에 둔다.
- 새 기록 `id`가 빈 글이면 Lair의 `!entry.id`처럼 없는 것으로 본다(바꿀 줄 없음).
- 실패 줄(`new_failed`)은 0개 또는 1개짜리 `Vec`로 받는다(LMAPRS-G1: `Option<record>` 입구는 아직 거절된다).

## 실행

Pruv 전체 작업트리의 이 디렉터리에서 실행한다. 기본 컴파일러는 `pruvc-rs/target/release/pruvc`다. `PRUVC_RS`, `RUSTC`, `CLANG`, `LAIR_REPO`로 실행 환경을 지정할 수 있다. 판정기는 `stripTypeScriptTypes`와 `String.prototype.toWellFormed`를 지원하는 Node가 필요하다. LLVM 하네스의 링크는 `tests/llvm_lto.py`를 사용한다.

```sh
python3 run.py --only cases
python3 run.py --only mutants
python3 run.py --only structure
python3 run.py --only perf --rounds 5
```

Lair Git 저장소에 접근할 수 없는 환경에서는 `--lair-copy DIR`로 해당 커밋의 `src/server/update.ts`가 `DIR/src/server/update.ts`에 들어 있게 지정한다(Lair 소스는 이 저장소에 넣지 않는다). 판정기는 파일 해시를 확인하고 지정한 줄 범위를 Node로 실행한다. 변이 중 증명기가 거절하는 것은 "rejected by the proof checker"로 센다. `work/`에 생성 Rust·LLVM, 하네스 바이너리, 스모크 수치를 기록한다. 스모크는 교대 실행한 중앙값과 할당 수·피크 힙을 기록한다. `--seed`, `--random`, `--rounds`로 무작위 사례의 씨앗과 수, 스모크 반복을 정한다.
