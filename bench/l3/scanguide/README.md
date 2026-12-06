# scanguide (LMAP-OY)

손작성 Rust는 바이트를 `u8`과 `usize`로 순회하며 바이트를 `i64`로 확장하지 않는다 (LMAPHE-S1).

Lair `src/backend/migrate/work-scan-guides.ts`의 **ebf521df** 사본에서 다음 구간을 가져온다. `run.py`가 각 구간의 SHA-1을 확인한 뒤 Node에서 실행한다.

| 원본 줄 | Rust/Pruv 엔트리 |
|---|---|
| 10, 13–21 | `files_max`, `record_candidates`, `record_found` |
| 24–26, 33–54 | `cache_bytes_max`, `suggest_keys_max`, `cache_ok`, `key_candidates`, `dir_keep` |
| 57–60, 63–75 | `kiro_home_choice` (0은 trim한 환경값, 1은 홈 아래 `.kiro`) |

`record_candidates`는 접미사가 맞는 첫 max개의 인덱스를 반환한다. `key_candidates`는 원래 키의 처음 max개를 살펴보고 절대 경로이면서 broad 판정이 거짓인 인덱스를 반환한다. 플랫폼 코드는 0 win32, 1 darwin, 2 linux, 그 외는 기타 POSIX다. max는 0 이상이며, 복사한 callee의 경로 길이 상한은 2³⁰바이트다.

`broad/scan_broad.pruv`, `broad/{form,winroot}.pruv`와 `hand/{scan_broad,form,winroot}.rs`는 [LMAP-EQ broadscope](../broadscope/README.md)의 바이트 동일 복사본이다. Pruv는 로컬 패키지로 연결한다. `compute_broad`에는 호출자의 home과 platform, 빈 folders, `secret=false`를 전달한다. Node에서는 각 사례에 기록한 broad 응답을 사용한다. 운영 환경의 정규화, 시스템 폴더, 민감 경로, 캐시는 이번 비교 범위 밖이다.

Node의 가짜 호스트가 readdir/lstat/readFile과 경로 연산을 제공한다. `harness.rs`는 Node가 기록한 호스트 관측값으로 엔진과 폴더 결과를 재구성하고 한 줄에 hand/Pruv 두 열을 출력한다. 폴더는 UTF-8 hex 접두사 `x`로 인코딩한다. 취소 시 실제 원본은 AbortError를 전파한다. 이 결과 비교에서는 취소되지 않는 signal을 사용한다.

- KD-1. 원본 JS는 Unicode 공백을 trim한다. spec 열은 ASCII 공백만 trim하고, Rust 호스트에는 이 길이가 들어간다.
- KD-2. 원본 `endsWith`는 UTF-16, 포트는 UTF-8 바이트 접미사를 비교한다. 실제 ASCII 확장자 `.jsonl`과 `.db`에서 같은 결과를 내므로 spec 열에도 원본을 사용한다.

Node 22.18+와 컴파일러가 있는 환경에서 실행한다. `--lair-copy`에는 핀의 `src/backend/migrate/work-scan-guides.ts`를 포함하는 디렉터리를 전달한다. 생략 시 로컬 Lair 저장소에서 `git show`로 읽는다.

```sh
python3 bench/l3/scanguide/run.py --only cases --lair-copy /path/to/lair-copy
python3 bench/l3/scanguide/run.py --only mutants --lair-copy /path/to/lair-copy
python3 bench/l3/scanguide/run.py --only perf --rounds 5
```

성능 셀은 smoke, loaded다. `record_m`/ `record_l`은 1,000/50,000개 이름, `key_l`은 10,000개 키 중 앞 50개, `tiny`는 100,000번의 `record_found` 호출로 구성한다. win32에서는 경로 변환과 문자열 할당을 수행하는 `compute_broad`가 키별 절대 경로 검사보다 무거울 것으로 예상한다. L 셀 전체에서 callee가 지배적인지는 측정하지 않았다.
