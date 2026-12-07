# LMAP-RS 로컬 모델 선택

Lair `c324aeda`의 `model-picker-local.ts`에서 순수 계산 일곱 개를 포팅한다. 판정기는 `lair-lines.json`의 소스 줄과 `ENGINE_IDS`를 줄 번호별로 확인한 뒤 해당 TypeScript 함수의 타입을 제거해 실행한다. 계정 스냅샷, 스캔 상태, 사용자가 고른 줄과 URL 파싱 결과는 케이스에서 구성한다.

| Lair 함수 | 엔트리 | 호스트 입력 및 결과 |
| --- | --- | --- |
| `localRows` | `local_rows` | 계정마다 엔진, 로컬 여부, 주소 유무를 보내고 엔진 순서로 정렬된 원본 인덱스를 받는다. |
| `isLocalAccount` | `is_local_account` | ID 유무, 계정 발견 여부, 로컬 여부, 주소 유무를 보내고 불리언을 받는다. |
| `statusOf` | `row_status` | 엔진과 주소의 스캔 상태를 여섯 불리언으로 보내고 확인 중, 실패, 켜짐, 꺼짐 중 하나를 받는다. |
| `serverName` | `server_name` | URL 파싱 성공, 루프백 여부, 제품 정보를 보내고 제품, 이름 모를 서버, 외부 호스트 중 하나를 받는다. |
| `selectedRow` | `selected_row` | 줄 목록 및 선택과 현재 대화의 계정 키를 보내고 줄 인덱스 또는 줄 없음을 받는다. |
| `idResolver` | `resolve_id` | 모델 라벨·ID 목록과 검색 이름을 보내고 일치하는 ID 또는 없음을 받는다. |
| `modelNames` | `model_names` | 줄 상태와 서버가 알린 모델을 보내고 켜짐인 경우 서버 순서의 모델 목록을 받는다. |

호스트는 URL을 파싱해 루프백과 포트·제품 정보를 만들고 이름을 번역한다. HTML 렌더링, 스캔 IPC와 비동기 응답 처리도 호스트에서 수행한다.

Hand Rust와 Pruv는 같은 순서로 계산한다. Hand Rust는 바이트와 위치를 다룰 때 `usize`로 순회한다(LMAPHE-S1). `selected_row`의 결과 페이로드는 Hand Rust에서 `usize`, Pruv에서 `i64`다. rs/llvm이 열거형의 `u32`·`u64` 페이로드를 거부하므로 하네스 경계에서 변환한다. `picked`와 `own`은 각각 엔진과 `Option<String>`으로 전달한다. `Option<RowKey>` 엔트리 매개변수는 거부된다(GAPS 행, R-6p-21).

`resolve_id`는 작은 목록에서 라벨을 한 번 훑은 뒤 ID를 훑는다. 첫 일치 라벨이 우선하며 엔트리에 `HashMap<String, String>`을 전달하는 형태는 없다. 레코드의 문자열 필드는 복사 없이 `str` 매개변수에 직접 빌려준다(R-6d-3b).

## KD

예상되는 차이는 없다.

## 실행

저장소 루트에서 실행한다. Node의 `stripTypeScriptTypes`가 필요하다. `--lair-copy` 기본값은 이 디렉터리의 `_lair`이며, 고정 복사본에는 핀에 기록된 두 파일이 필요하다.

```sh
python3 bench/l3/localpick/run.py cases --lair-copy /path/to/pinned-lair
python3 bench/l3/localpick/run.py mutants --lair-copy /path/to/pinned-lair
python3 bench/l3/localpick/run.py perf --rounds 3 --rss
python3 bench/l3/localpick/run.py perf --backend llvm --cell selected_row --lane pruv
```

`cases`는 rs/rust와 rs/llvm에서 각각 Hand Rust 및 Pruv의 출력을 Lair와 대조한다. `mutants`는 임시 Pruv 소스의 한 줄을 바꿔 rs/rust에서 증명 거부 또는 출력 차이를 확인한다. `resolve_copy_matching_id`는 동등 변이다. ID 비교가 참인 분기에서 반환하는 두 문자열의 바이트가 같다.

`perf`는 라운드의 시간 중앙값과 해당 라운드의 Rust 할당 횟수를 출력한다. S 셀은 계정 또는 줄 0–64개를 사용하고 선택의 네 단계를 모두 순회한다. M 셀은 항목 또는 모델 0–500개를 사용하며 ID 확인은 라벨 일치, ID 일치, 불일치를 순회한다. `row_status`와 `server_name`은 작은 입력을 반복한다. `--rss`는 GNU `/usr/bin/time -v`로 최대 RSS를 측정한다.
