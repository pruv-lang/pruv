# Approval card

Lair 커밋 `5f14b25b`의 브라우저 승인 카드에서 표시 결정을 추출한 벤치마크다. 직접 작성한 Rust와 Pruv 코어는 같은 enum과 값 구조체를 사용한다.

| 진입점 | 반환값 |
|---|---|
| `handoff_status` | 승인 상태 또는 Agent 표시 종류 |
| `action_scope_label` | Once, Project 또는 호스트에 위임하는 Other |
| `remember_of` | 정확히 불리언 true인지 여부 |
| `approval_file_size` | 정수 또는 10배 정수와 단위를 담은 Size |
| `clamp_rect` | 정규화한 f64 Rect |
| `fill_summary` | 종류 기본값과 구역·개수 포함 여부를 담은 enum |

크기 셀 이름은 `file_size`다. Pruv가 이 이름을 내장 함수에 예약하므로 코어 함수에는 `approval_file_size`를 사용한다. DOM, 이미지 로딩, IPC, i18n, `scopeLabel` 및 범위 밖 파일 크기 처리는 호스트가 맡는다.

## 실행

Pruv 작업 트리 루트에서 실행한다. Node에는 `node:module.stripTypeScriptTypes`가 필요하다. Python 3, rustc, clang과 Pruv rs 컴파일러를 사용한다. `PRUVC_RS`를 생략하면 작업 트리의 `pruvc-rs/target/release/pruvc`를 사용한다.

```sh
python3 bench/l3/approvalcard/run.py cases --lair-copy /path/to/pinned-lair
python3 bench/l3/approvalcard/run.py mutants --lair-copy /path/to/pinned-lair
python3 bench/l3/approvalcard/run.py perf --rounds 7
/usr/bin/time -v python3 bench/l3/approvalcard/run.py perf --backend rust --cell file_size --lane pruv
```

`--lair-copy`의 기본값은 이 폴더 아래의 `_lair`다. 복사본에는 `lair-lines.json`에 적힌 경로의 파일들이 원래 줄 위치에 있어야 한다. Node 판정기는 고정한 줄을 복사본과 한 줄씩 비교하고 고정 TS를 실행한다. 사각형은 원시 좌표의 비트를 비교하고 같은 값으로 계산한 백분율이 고정 TS의 CSS 출력과 일치하는지도 확인한다.

LLVM은 공용 `tests/llvm_lto.py`를 통해 링크한다. 브리프의 LG-26 조건에 따라 LLVM 비교용 빌드에는 스칼라 진입점만 넣고 사각형은 hand-only로 기록한다. 성능 모드는 셀별 호출 시간과 Rust 할당 횟수를 측정한다. 위의 GNU time 명령은 빌드를 포함한 선택 실행의 최대 RSS를 기록한다. 로컬 결과와 컴파일러 항목은 [NOTES-GAPS.md](NOTES-GAPS.md)에 있다.
