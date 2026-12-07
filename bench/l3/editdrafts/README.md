# 편집 초안 벤치

Lair `13c1c163`의 `src/renderer/edit-drafts.ts`에서 순수 연산 다섯 개를 옮겼다. `lair.ts`는 4~9, 29~39, 41~46, 48~68행 발췌다. Node 판정기는 원문의 함수에 실제 JavaScript `Map`과 `Set`, 플랫폼 값을 주입한다. 초안·편집기 저장소 관리, `draftRev`, `editorFind`, `addLiveEditor`는 호스트에 둔다.

| 엔트리 | 입력과 결과 | 성능 셀 |
| --- | --- | --- |
| `path_within` | 경로 2개, 디렉터리/리눅스 여부 → bool | S, 혼합 구분자 경로 0~260바이트 |
| `move_drafts` | 순서 있는 `Vec<Draft>`, 출발·도착 경로, 디렉터리/리눅스 여부 → `Vec<Draft>` | M, 0~400행, 약 3분의 1 이동 |
| `unsaved_paths` | 초안 키와 `Vec<LiveEd>` → `Vec<String>` | M, 각 목록 0~400행 |
| `unsaved_files` | `Vec<Draft>`와 `Vec<LiveEd>` → `Vec<String>` | 차등 케이스 |
| `live_editor_on` | 호출마다 현재 편집기의 작은 경로 목록, 대상 경로, 리눅스 여부 → bool | S, 0~16개 경로 |

손 구현은 `u8`과 `usize`로 바이트와 위치를 순회한다. 초안 목록은 고유한 Map 키와 삽입 순서를 담는다. 이동은 입력 스냅샷을 순회하면서 현재 목록에서 원래 키를 지운다. 목적 키가 남아 있으면 그 자리에 값을 교체하고, 없으면 끝에 붙인다. 자신으로의 이동도 삭제 후 재삽입한다. 기존 위치에 쓴 값과 스냅샷에 보존된 값은 다음 이동에서 서로 다른 역할을 한다. Rust와 Pruv 모두 `drafts.clone()` 스냅샷을 순회하며 이동한 초안마다 원래 항목을 제자리에서 지우고(`vec_drain`), 목적 키가 있으면 `vec_at_mut`으로 제자리 교체, 없으면 끝에 붙인다. 이동마다 전체 `Vec`을 다시 만들지 않는다(SRCRP-1). Pruv 위치 찾기는 `Option<i64>`다(`Option<usize>`는 LMAPRO-G1). 이름과 경로 목록은 입력 초안 순서를 따르고, dirty 편집기는 초안 키와 정확히 일치할 때만 제외한다.

비리눅스에서는 ASCII 대문자만 접는다. Lair의 Unicode 소문자 변환과 다른 사례(LMAPRB-P2)는 `work/known-differences.json`에 원문과 `spec.ts`의 판정을 함께 저장한다. ASCII 접기에서는 일치하는 경로 접두부의 바이트 수가 보존된다. 정규화된 접두부 뒤 원본 구분자를 유지하며, 이름은 마지막 슬래시 또는 역슬래시 다음부터 가져온다. Pruv 사후조건은 문자열 벡터의 길이 경계를 확인하고, 판정기는 두 목록의 모든 원소와 순서를 비교한다.

## 실행

Node의 `module.stripTypeScriptTypes`와 Rust가 필요하다. Pruv 비교에는 빌드된 `pruvc-rs`와 Clang이 필요하다.

```sh
python3 run.py --only oracle
python3 run.py --only cases --lair-copy /path/to/lair-copy
python3 run.py --only mutants
python3 run.py --only perf
```

`--lair-copy`는 `src/renderer/edit-drafts.ts`가 있는 복제본 루트다. 이 인수가 없으면 `LAIR_REPO`에서 고정 커밋을 읽을 수 있으며, 둘 다 생략하면 동봉된 원문으로 행별 대조한다. 변이는 정상 rs/rust 기준선 이후 증명 거부 또는 판정 불일치를 기록한다. 성능 셀은 hand, rs/rust, rs/llvm을 별도 프로세스로 실행한다. 각 반복은 해당 셀의 전체 입력을 한 번 평가한다. 할당 호출 수, 추가 피크 힙 바이트, 반복 중앙 시간, OS 최대 RSS 원시값(macOS 바이트, Linux KiB)을 `work/perf.json`에 기록한다. 측정에 입력 복제와 바인딩 변환 비용이 포함된다.
