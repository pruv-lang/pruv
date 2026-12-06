# wirereason

Lair 커밋 `8bd72631`의 `src/backend/wire-reason.ts`에서 문자열 처리 네 가지를 옮겼다. `wire_reason`은 두 언어로 사유를 렌더링하고, `held_notice`는 알림 유무와 두 사유를 반환한다. `git_reason_en`은 시간 초과 및 빈 출력의 대체 문구를 처리하고 마지막 세 줄을 최대 300 UTF-16 코드 단위로 정리한다. `held_body`는 한국어 접두사를 붙인다.

- `hand/wirereason.rs`와 `root.pruv`는 같은 분기, 루프, 문자열 할당 지점을 사용한다.
- `../wiretext`에서 `unit_width`, `find`, `lookup`, `render`, `wire_local`, `legacy_row`, `pair_count`, `new_name`, `old_name`을 계약과 함께 복사했다.
- `../resultfacts`의 `js_space` 술어와 `space_len`을 복사했다. 본문 분기는 같지만, 손 Rust처럼 `usize` 위치와 `u8` 바이트로 걷도록 타입을 바꿨고(원본 Pruv는 `i64`로 넓힌다) `result >= 2`일 때 마지막 바이트가 비ASCII라는 `ensures` 하나를 더했다. `space_before`는 `../textguards`의 뒤쪽 공백 폭 검사 방식을 따르며 ASCII 글자 뒤에서는 0이라는 `ensures`를 둔다.
- 값 `if`로는 빌린 `str` 매개변수 둘 중 하나를 고를 수 없어(LMAPIQ-G1) `pick_src` 도우미를 뒀고, 마지막 조각 붙이기는 증명을 루프 사실과 떼려고 `push_tail`로 나눴다. 두 도우미 모두 손 Rust에도 같이 둔다.
- 계약은 대체 문구, 공백뿐인 입력, 보이는 ASCII 입력의 300 상한과 앞부분 바이트, 접두사를 고정한다. 마지막 세 줄 선택, 공백 묶음 접기, 비ASCII의 UTF-16 단위 계산 전체는 계약이 아니라 Node 판정기와 변이로 확인한다.
- `judge.mjs`는 두 TypeScript 파일의 SHA-256을 확인하고, 고정 함수와 가짜 이중 언어 사전을 조합해 입력 및 기대 결과 JSON을 만든다. `harness.rs`는 Rust와 Pruv 결과를 같은 16진수 형식으로 출력한다.

호스트는 `wireOf(error)`로 유효성과 i18n 유무를 정하고 `message(error)`로 대체 문구를 구한다. 키와 언어별 문자열 템플릿을 조회한다. 영어 항목이 없으면 한국어 사전에서 찾는다. 두 템플릿의 사용 가능 여부를 하나의 `known` 플래그로 전달하고, 인자 객체의 자체 열거 항목을 이름과 문자열 값 배열로 전달한다. Git 시간 초과 및 빈 출력 문구도 영어 사전에서 조회한다. 보류 사유는 호스트에서 각각 `firstLine(text, 200)`을 적용한 뒤 `wire()`로 감싼다. 판정기에서 `firstLine`은 항등 함수다.

**KD-1.** JavaScript가 300번째 UTF-16 코드 단위에서 보조 평면 문자를 자르면 결과에 고립된 상위 서로게이트가 남는다. Rust와 Pruv는 해당 문자를 통째로 생략한다. 판정기는 이 경우에만 JavaScript 결과 끝의 상위 서로게이트를 제거하고 건수를 표준 오류로 출력한다.

이 디렉터리에서 실행한다. Node에는 `node:module.stripTypeScriptTypes`가 필요하다.

```sh
node judge.mjs .lair-copy 1 600
python3 run.py --lair-copy .lair-copy --hand-only
PRUVC_RS=/path/to/pruvc python3 run.py --lair-copy .lair-copy --bench 3
```

`--lair-copy`를 생략하면 `LAIR_REPO`에서 `git show`로 두 고정 파일을 가져온다. 기본 저장소 경로는 `~/Projects/lair`다. `.lair-copy`는 임시 입력으로만 사용한다. 전체 비교는 `PRUVC_RS`의 `pruvc`를 쓰고, 없으면 임시 폴더에 빌드하며 기본으로 Rust 및 LLVM 백엔드를 모두 실행한다. `--backend rust` 또는 `--backend llvm`으로 하나를 선택할 수 있다. LLVM 레인을 링크하려면 `clang`이 필요하다. 전체 비교에서 다섯 변이가 증명 거부 또는 판정기 차이로 검출되는지도 확인한다.

벤치마크 셀은 `git_reason_en-M`, `git_reason_en-L`, `wire_reason-M`, `held_body-tiny`다. 중간 Git 입력은 수백 바이트이고 큰 입력은 약 64 KiB다.

## Perf (PC Linux, REMEAS-7, K=5)

Measured 2026-12-06 on main 24a2956d, perf mode of run.py with 15 rounds; WSL 1-min load 2.1-2.5 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | git_reason_en-M | 0.741 (0.734-0.746) | at or under hand |
| rs/rust | git_reason_en-L | 0.720 (0.690-0.724) | at or under hand |
| rs/rust | wire_reason-M | 0.948 (0.944-0.960) | at or under hand |
| rs/rust | held_body-tiny | 0.677 (0.672-0.694) | at or under hand |
| rs/llvm | git_reason_en-M | 0.890 (0.887-0.895) | at or under hand |
| rs/llvm | git_reason_en-L | 0.893 (0.886-0.899) | at or under hand |
| rs/llvm | wire_reason-M | 1.033 (1.015-1.041) | over hand in every run |
| rs/llvm | held_body-tiny | 0.877 (0.867-0.910) | at or under hand |
