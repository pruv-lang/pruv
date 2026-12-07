# LMAP-SA 작업 메모

Pruv 기준은 `2c2849ce`, Lair 기준은 `13c1c163`이야.

## Step 0 재설계

- 행과 시각의 두 Map은 도착 순서의 Vec<ScanRow>와 Option<i64> 밀리초로 합쳐. 날짜 파싱은 호스트가 맡아.
- 키 배열 정렬은 u32 위치 기반 안정 삽입 정렬로 바꿔. 동률은 최초 도착 순서를 유지해.
- 확정 Set은 엔진 enum 컬렉션과 선형 포함 검사로 표현해.
- 객체 펼침은 레코드 이동으로, 행 교체는 위치를 유지하는 선형 검색으로 바꿔.
- 상태와 지연, 실행 항목과 판정은 enum으로 표현해.
- 사유 문자열의 truthiness는 호스트가 전달하는 텍스트 유무로 표현해. 포트는 원래 항목의 위치와 사유 종류를 반환해.
- 서명 템플릿과 중간 배열은 UTF-8 문자열 빌더 하나로 바꿔. UI 언어와 runKey는 호스트에서 전달해.
- 타이머, IPC, 렌더링, 페이지 상태는 호스트에 둬. 계약은 배치 크기 범위를 다뤄.

## 범위와 알려진 차이

- Lair HEAD는 확인 당시 `a265a278`이었고, 대상 파일의 내용은 `13c1c163`과 같았어. 오라클은 지정 커밋을 기준으로 줄을 고정했어.
- 타이머와 IPC, 렌더링, 페이지 오프셋 갱신은 호스트에 있어. `absorb`의 재정렬 조건은 수신 행의 유무와 `fill_confirmed.changed`로 호스트에서 계산해. `runKey`도 호스트가 만들며 오라클은 고정한 원본 함수로 키를 만들어 넘겨.
- 없는 날짜와 파싱 불가 날짜는 둘 다 `None`이야. 파싱된 0과 음수는 정상 값이야. 없는 lastAt·branch는 서명에서 빈 텍스트와 같아. 업서트 결과는 받은 텍스트와 호스트 밀리초를 각각 보존해.
- 이전 확정 엔진 입력은 중복 없는 집합이야. 집합이 같으면 이전 순서를 유지해. 선택 ID는 호스트의 빈 문자열을 입구에서 Option으로 바꿔. 결과 판정의 성공·사유 위치는 전체 입력에서의 위치야. 성공이 모든 사유보다 우선이고, 사유는 대화의 첫 유효 사유가 프로젝트의 첫 유효 사유보다 우선이야. 사유를 번역한 텍스트가 빈 경우도 오라클의 호스트 대역으로 판정해.
- KD-1은 서명에서 선택된 한 행의 필드가 1,000,000 UTF-8 바이트를 넘거나, 한 행의 엔진 항목이 1,000개를 넘는 입력이야. 손 Rust와 Pruv는 빈 서명을 돌려줘. Lair는 서명을 계속 만들고, Node 사양 판정이 1,001개 엔진 항목으로 이 차이를 확인해. 실제 엔진 종류는 다섯 가지야.
- Pruv 계약은 입력 배치 크기와 선택 상태, 결과 길이 일부, 지연 선택과 판정 위치 범위를 증명해. 정렬 순열과 안정성, 화면 서명의 정확한 텍스트, 판정 우선순위는 Node 케이스로 확인해.

## GAPS에 추가할 행

| 행 | 근거와 영향 |
|---|---|
| LMAPSA-G1 | MAIN-RI1 / LMAPRQ-G1 / GAPFIX-5. 레코드 Vec의 sort_by와 swap 대신 양쪽에서 u32 위치의 안정 삽입 정렬을 써. 누적 배치에서 최악 O(n²)이고 M/L 스모크로 재. |
| LMAPSA-G2 | GAPFIX-7 / LMAPRZ-G1. gapplan4 재현 s13의 enum 벡터 진입점은 두 백엔드에서 type/entry_signature로 거부돼. R-6p-21의 레코드 벡터로 `Position { index: u32 }`와 `EngineValue { engine: Engine }`를 써. `Option<u32>` 결과와 레코드의 usize 필드는 쓰지 않아. |
| LMAPSA-G3 | GAPFIX-7 / P11. LLVM 호스트 판정 enum의 u32, u64 및 u32 레코드 페이로드가 좁은 정수 진단으로 거부됐어. Pruv 진입점의 판정 위치는 i64 페이로드로 내보내고 계약이 0부터 입력 길이 미만임을 보장해. 손 Rust는 u32 위치를 반환해. |
| LMAPSA-G4 | R-6g9-12 / LMAPRQ-G1 계열. 레코드 Vec 요소를 통째로 `replace`하려 하면 가변 요소 바인딩에서 `type/immutable`이 나와. Pruv는 `vec_at_mut`의 필드 이동·교환으로 갱신하고 손 Rust는 요소를 대입해. LMAPKG-G1에 해당하는 ID 검색은 양쪽 모두 선형이야. |
| LMAPSA-G5 | GAPFIX-3C. rs/llvm 레코드 벡터 셀은 호스트 호출마다 태그와 버퍼 표현을 검사해. 중첩 소유 버퍼의 겹침 검사도 생성돼. 레코드 벡터 셀의 rs/llvm 성능은 게이트에서 제외해. |

## 생성 코드에서 확인한 비용

- LLVM `order_rows__typed`, `visible_rows__typed`, `upsert_rows__typed`, `signature__typed`의 중첩 루프가 활성 버퍼마다 같은 행과 다른 행의 소유 영역을 `pruv_overlap`으로 대조해. 정렬 M/L은 순서·필터 진입점을 연달아 호출하므로 ScanRow 검사 경로를 두 번 지나. 배치가 커지면 행 사이의 버퍼 대조가 이차로 늘어. 이 비용은 GAPFIX-3C에 남겨.
- LLVM `judge__typed`는 모든 항목의 kind·outcome·bool 표현을 검사한 뒤 본체가 다시 항목을 순회해. `fill_confirmed__typed`도 입력 두 벡터의 표현과 버퍼 범위를 검사한 뒤 집합을 만들어.
- rs/rust는 행마다 문자열 및 중첩 벡터 길이를 확인해. 삽입 정렬 본체에도 이전 위치 범위 검사와 `vec_at_mut`에서 나온 `get_mut` 분기가 있어. 업서트는 양쪽이 같은 선형 ID 검색을 쓰지만 Pruv는 이동한 필드를 빈 값으로 교체하고 목적지 필드를 교환해. 각 비용의 시간 기여량은 따로 분리하지 않았어.

## Mac 스모크

Mac arm64에서 최종 소스를 각각 5라운드씩 두 번 교대 실행했어. 첫 실행은 기존 기준 컴파일러, 두 번째는 복사본에서 빌드한 컴파일러를 썼어. 절대값은 두 번째 실행이고 비율은 두 실행에서 관측한 범위야. 시간은 호출당 중앙값이고 RSS는 `getrusage`의 라운드 최대값을 손 Rust와 비교했어. RSS에는 런타임과 입력 준비가 포함돼. 할당 수는 계측하지 않았어.

| 셀 | 레인 | ns/호출 | 최대 RSS KiB | 시간 비율 | RSS 비율 |
|---|---|---:|---:|---:|---:|
| order+visible M | rs/rust | 15610.417 | 1936 | 0.996×–2.003× | 1.000×–1.008× |
| order+visible M | rs/llvm | 3834468.750 | 2000 | 244.569×–1240.804× | 1.025×–1.033× |
| order+visible L | rs/rust | 579175.000 | 2592 | 0.970×–0.995× | 0.994×–1.000× |
| order+visible L | rs/llvm | 204622216.600 | 2720 | 351.605×–515.005× | 1.024×–1.049× |
| upsert_rows M | rs/rust | 46144.467 | 3920 | 1.051×–1.252× | 0.988×–0.997× |
| upsert_rows M | rs/llvm | 3181370.133 | 4208 | 72.481×–108.003× | 1.054×–1.060× |
| signature S | rs/rust | 582.285 | 1776 | 0.841×–0.926× | 0.982×–1.000× |
| signature S | rs/llvm | 4160.585 | 1840 | 6.006×–7.309× | 1.000×–1.036× |
| judge M | rs/rust | 735.474 | 1648 | 1.137×–1.150× | 0.981×–0.990× |
| judge M | rs/llvm | 1767.166 | 1712 | 2.733×–5.551× | 1.029× |
| scan_delay tiny | rs/rust | 3.595 | 1648 | 1.114×–1.186× | 0.981×–1.000× |
| scan_delay tiny | rs/llvm | 2.972 | 1696 | 0.921×–0.946× | 1.010×–1.029× |
| fill_confirmed tiny | rs/rust | 38.105 | 1712 | 0.988×–1.201× | 0.991× |
| fill_confirmed tiny | rs/llvm | 67.528 | 1856 | 1.752×–1.986× | 1.074× |

아래는 1.0×를 넘긴 지표별 GAPS 추가 행이야. 모두 스모크이며 REMEAS-12에서 다시 재야 해.

| 행 | 셀 | 지표 | 관측 범위 | 근거 |
|---|---|---|---:|---|
| LMAPSA-P1 | order+visible M rs/rust | 시간 | 0.996×–2.003× | 레코드 경계 검사와 위치 쓰기 |
| LMAPSA-M1 | order+visible M rs/rust | RSS | 1.000×–1.008× | 프로세스 최대 RSS |
| LMAPSA-P2 | order+visible M rs/llvm | 시간 | 244.569×–1240.804× | GAPFIX-3C |
| LMAPSA-M2 | order+visible M rs/llvm | RSS | 1.025×–1.033× | 프로세스 최대 RSS |
| LMAPSA-P3 | order+visible L rs/llvm | 시간 | 351.605×–515.005× | GAPFIX-3C |
| LMAPSA-M3 | order+visible L rs/llvm | RSS | 1.024×–1.049× | 프로세스 최대 RSS |
| LMAPSA-P4 | upsert_rows M rs/rust | 시간 | 1.051×–1.252× | 레코드 경계 검사와 필드 이동 |
| LMAPSA-P5 | upsert_rows M rs/llvm | 시간 | 72.481×–108.003× | GAPFIX-3C |
| LMAPSA-M4 | upsert_rows M rs/llvm | RSS | 1.054×–1.060× | 프로세스 최대 RSS |
| LMAPSA-P6 | signature S rs/llvm | 시간 | 6.006×–7.309× | GAPFIX-3C |
| LMAPSA-M5 | signature S rs/llvm | RSS | 1.000×–1.036× | 프로세스 최대 RSS |
| LMAPSA-P7 | judge M rs/rust | 시간 | 1.137×–1.150× | 레코드 벡터 순회 |
| LMAPSA-P8 | judge M rs/llvm | 시간 | 2.733×–5.551× | GAPFIX-3C |
| LMAPSA-M6 | judge M rs/llvm | RSS | 1.029× | 프로세스 최대 RSS |
| LMAPSA-P9 | scan_delay tiny rs/rust | 시간 | 1.114×–1.186× | REMEAS-12 |
| LMAPSA-M7 | scan_delay tiny rs/llvm | RSS | 1.010×–1.029× | 프로세스 최대 RSS |
| LMAPSA-P10 | fill_confirmed tiny rs/rust | 시간 | 0.988×–1.201× | REMEAS-12 |
| LMAPSA-P11 | fill_confirmed tiny rs/llvm | 시간 | 1.752×–1.986× | GAPFIX-3C |
| LMAPSA-M8 | fill_confirmed tiny rs/llvm | RSS | 1.074× | 프로세스 최대 RSS |

선택 ID를 Option으로 바꾸기 전 탐색 스모크에서만 1.0×를 넘긴 항목도 기록해. `order+visible L rs/rust` 시간 1.342× (LMAPSA-P12), `scan_delay tiny rs/llvm` 시간 1.134× (LMAPSA-P13), `upsert_rows M rs/rust` RSS 1.035× (LMAPSA-M9)였어.

## 실행 결과

- 복사본 안으로 `CARGO_TARGET_DIR`과 `TMPDIR`을 지정해 `cargo build --offline --release`를 완료했어.
- `cases --lair-copy`는 seed 1과 2에서 손 Rust·rs/rust·rs/llvm 각각 2,577건을 판정했어. 각 레인의 KD는 1건, 미설명 차이는 0건이야. seed 2는 복사본에서 빌드한 컴파일러로 확인했어.
- `mutants --lair-copy`는 rs/rust 변형 28개를 모두 잡았어. 증명이 6개, 출력 비교가 22개를 잡았어. 기존 컴파일러와 복사본에서 빌드한 컴파일러 모두 같은 결과였어.
- `perf --rounds 5 --lair-copy`는 일곱 셀의 세 레인에서 시간과 최대 RSS를 기록했어. Linux PC와 정식 성능 게이트는 부모 레인에 남겼어. 빌드·오라클 복사·측정용 `.scratch`는 복사본 안에서 사용하고 정리했어.
- §8 추가 후보 — LMAP-SA `startwork`의 진입점 일곱 개. Mac 양 백엔드에서 시드별 2,577건 중 미설명 차이 0건, 변형 28/28, 시간과 RSS 스모크 완료, REMEAS-12 대기.
