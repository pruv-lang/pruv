# 서버 갱신 흐름 판정

LMAP-TW. Lair `813f560de`의 `src/server/update.ts` 갱신 흐름 판정을 기준으로 한다. `hand/updflow.rs`와 `root.pruv`는 `tar -tvzf` 목록의 특수 줄(`listing specials`), 꾸러미 루트 폴더 이름(`lair-server-<판>-<플랫폼>`), `FOLDER_PART`, 단계 검사(`extractAndVerify`의 플랫폼·루트·build 이름·asset build·feed 갈래), `waitHealthy` 문제 목록, `pruneVersions`의 남길/지울 판정, `rollback`의 갈래, `cmdApply`의 대기 시간 범위와 검사 순서, `cmdRecover`의 갈래 트리를 판정한다.

호스트는 tar, 파일 시스템, `ps`, `systemctl`, 대화 입력, 타이머, 한국어 안내 글, `Number(waitFlag)` 숫자 변환, `systemdTarget` 평가를 맡는다. 호스트가 이미 얻은 답(`hostState`, `readStoreFormat`, `readCurrentTarget`, `systemdTarget`, `isFailedRelease`)은 판정 입력으로 들어온다.

글은 UTF-8이다. 손 Rust는 바이트를 `u8`, 위치와 수량을 `usize`로 걷는다. `includes` 검색은 손과 Pruv가 같은 바이트 창 탐색을 쓴다.

## Lair와 다른 점(범위 밖 또는 KD)

- KD-TW1: 꾸러미 루트 이름의 판 숫자가 15자리를 넘으면 `None`이다(Lair는 `Number`로 실수 변환). 판정기는 이런 사례를 KD로 센다(29건).
- KD-TW2: 1,000,000바이트를 넘는 버전 폴더 이름은 건너뛴다(어떤 파일 시스템도 주지 않는 길이, 증명 범위).
- LMAPRS-G1: `Option<record>` 입구가 아직 거절되어 `Expect`는 `has_feed` 플래그가 붙은 납작한 record다.
- LMAPPLAN99-G1: 상태 JSON의 칸은 `JVal` enum 하나(없음, null, 글, 정수, 정수 아님, 참, 거짓, 객체, 그 밖)로 받는다.
- 호스트가 `systemdTarget`을 필요할 때만 계산해 bool로 넘긴다. `Number(waitFlag)`는 호스트에 남는다.
- 판정기는 빈 이름과 `/`가 들어간 이름을 쓰지 않는다(`readdir`이 주지 않는다).
- 목록 줄 상한(10개)은 Lair처럼 해석 못한 줄(`continue`)에서는 검사하지 않는다(판정기가 찾은 차이를 손과 Pruv에 반영).

## 실행

Pruv 전체 작업트리에서 실행한다. 기본 컴파일러는 `pruvc-rs/target/release/pruvc`다. `PRUVC_RS`, `RUSTC`, `CLANG`, `LAIR_REPO`로 환경을 지정한다. LLVM 하네스의 링크는 `tests/llvm_lto.py`를 쓴다.

```sh
python3 run.py --only cases
python3 run.py --only mutants
python3 run.py --only structure
python3 run.py --only perf --rounds 9
```

Lair Git 저장소에 접근할 수 없으면 `--lair-copy DIR`로 해당 커밋의 `src/server/update.ts`가 `DIR/src/server/update.ts`에 있게 한다(Lair 소스는 이 저장소에 넣지 않는다). 판정기는 파일 해시를 확인하고 지정한 줄 범위를 Node로 실행한다. 변이 중 증명기가 거절하는 것은 "rejected by the proof checker"로 센다. `work/`에 생성 Rust·LLVM, 하네스 바이너리, 스모크 수치를 기록한다.
