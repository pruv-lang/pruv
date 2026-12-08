# LMAP-RR 로컬 계정

Lair `c324aeda`의 `accounts-local.ts`에서 로컬 계정의 순수 계산을 포팅한다. 판정기는 `lair-lines.json`에 기록된 소스 줄을 줄 번호별로 확인하고, 해당 TypeScript 조각의 타입을 제거한 뒤 실행한다. URL 파싱, 번역, 폼과 스캔 상태 맵은 호스트가 맡고, HTML 렌더링과 스캔 IPC도 호스트에 남는다.

| Lair 소스 | 엔트리 | 호스트 입력 및 결과 |
| --- | --- | --- |
| `productOf` 34–37 | `product_kind` | `new URL`의 `hostname`, `port`를 보내고 제품을 받는다. 파싱 실패는 제품 없음이다. |
| `local-model-scan.ts` 39–43 | `product_of` | `hostname`, `pathname`, `port`를 직접 넘겨 제품 코드를 확인한다. 판정기는 LMAP-MX처럼 URL 객체에 이 세 값을 주입한다. |
| `serverNames` 40–49 | `name_suffixes` | 제품별 번호 여부와 번호를 돌려준다. 호스트가 번역한 제품 이름에 번호를 붙인다. |
| `parseNames` 51–55 | `parse_names` | 모델 입력 칸을 줄별로 정리해 처음 등장한 순서대로 반환한다. |
| `toggleModelText` 58–61 | `toggle_model_text` | 모델 이름을 제거한 뒤 켜짐이면 끝에 추가하고 줄바꿈으로 합친다. |
| `localChoice` 163–172 | `local_choice`, `picked_models` | 호스트가 폼 준비 여부, 서버 존재 여부, 직접 입력 여부, 주소 일치 여부를 만들고 모델 목록과 선택 목록을 넘긴다. |
| `localDefaultName` 175–181 | `default_name_index` | 번역한 기본 이름과 소문자로 바꾼 기존 이름을 보내고 첫 빈 번호를 받는다. 1이면 기본 이름을 그대로 쓴다. |
| `localAccountUrls` 232–236 | `account_urls` | 계정에서 로컬 여부와 주소를 뽑아 넘기고 중복 없는 로컬 주소를 받는다. |
| `startRows` 238–239 | `scan_batch`, `scan_max_urls` | 확인한 주소를 거르고 최대 개수만큼 반환한다. 기본 최대 개수는 공유 상수에서 대조한다. |
| `rowStatus` 285–290 | `row_status` | 호스트가 주소별 상태를 여섯 불리언으로 넘긴다. Lair의 `undefined`는 `Unknown`에 대응한다. |

`product_of`와 비공개 보조 함수는 LMAP-MX에서 그대로 복사했다. `product_kind`는 한 곳에서 `i64` 코드를 제품 열거형으로 바꾼다. 복사한 함수에 텍스트를 넘기기 위해 `loopback: bool`, `port: u32` 대신 `host`, `port` 문자열을 받는다. `serverNames`의 개수 세기와 번호 매기기는 O(n²)이고 서버 목록은 작다.

Hand Rust와 Pruv는 같은 순서로 계산한다. Hand Rust는 바이트를 `u8`, 위치를 `usize`로 다루며 바이트 순회에서 `i64`로 넓히지 않는다(LMAPHE-S1). rs/llvm의 레코드 벡터와 소유 문자열 변환은 하네스 경계에서 처리한다.

`Vec<enum>` 매개변수 제약(RESULTS.txt s13) 때문에 `Vec<Server { product }>`를 받는다. `Server.product`는 Hand Rust와 같은 `Option<LocalProduct>`이고 `None`이 Lair의 `product === undefined`다(LMAPRR-G1 닫힘, REPORT-2: rs/llvm에서도 벡터 레코드 안의 `Option<enum>` 필드가 `PruvOption`으로 건너간다). `Vec<u32>` 결과 제약(s10) 때문에 `Vec<NameSuffix>`를 반환한다. `Vec<String>` 페이로드가 있는 열거형도 거부되므로 `local_choice`는 `Option<ChoiceError>`를 반환하고 `picked_models`를 별도로 호출한다.

## KD

| 입력 | 차이 |
| --- | --- |
| KD-1. U+00A0 등의 비ASCII 공백이 줄 양쪽에 있는 모델 이름 | Lair의 `trim()`은 해당 공백을 제거한다. 포트는 ASCII 공백만 제거한다. |
| 비ASCII 대소문자 변환이 필요한 기본 이름(LMAPRB-P2) | Lair는 `toLowerCase()`를 호출한다. 포트는 기본 이름을 ASCII 범위에서만 접고, 기존 이름은 호스트가 미리 소문자로 변환한다. |
| 기본 이름의 모든 후보가 사용 중이라고 답하는 집합 | Lair의 루프에는 상한이 없다. 포트는 `taken.len()+1`을 상한으로 쓴다. 판정기는 유한한 집합만 넘기므로 연속 후보가 모두 사용 중인 케이스도 다음 번호에서 종료한다. |

## 실행

저장소 루트에서 실행한다. Node의 `stripTypeScriptTypes`가 필요하다. `--lair-copy`를 생략하면 이 디렉터리 아래의 `_lair`를 읽는다. 고정 복사본에는 핀에 나열된 세 경로가 필요하다.

```sh
python3 bench/l3/localacct/run.py cases --lair-copy /path/to/pinned-lair
python3 bench/l3/localacct/run.py mutants --lair-copy /path/to/pinned-lair
python3 bench/l3/localacct/run.py perf --rounds 3 --rss
python3 bench/l3/localacct/run.py perf --backend llvm --cell scan_batch --lane pruv
```

`cases`는 rs/rust와 rs/llvm 각각에서 Hand Rust 및 Pruv 출력을 Lair와 대조한다. `mutants`는 임시 복사본의 한 줄을 바꿔 rs/rust에서 증명 거부 또는 출력 차이를 센다. `perf`는 라운드 중앙값의 시간과 Rust 할당 횟수를 보고하며 `--rss`는 GNU `/usr/bin/time -v`의 최대 RSS를 출력한다. M 셀은 모델 입력 1–200줄, S 셀은 기존 이름 0–64개, 서버 0–64개(`name_suffixes`), 계정 0–200개 또는 스캔 주소 0–40개를 사용한다. `product_of`와 `row_status`는 작은 입력을 반복한다.

Hand 대비 1.0배를 넘는 셀의 비율은 소유자가 기록한다. 관련 GAPS 행은 LMAPKG-G1(`Vec<String>` 중복을 선형 검색), LMAPEK-P1, LMAPEN-P1(`Vec<String>` 매개변수 두 개), LMAPFA-G1(`Vec<String>` 요소는 직접 함수 인자로만 전달 가능해 `push_name` 및 `copy_of`를 사용하고 Hand에서도 같은 구조를 따름), LMAPBE-G1(URL 호스트), LMAPRB-P2다.

REPORT-2 `name_suffixes` smoke (PC Linux WSL, --release, 7 rounds, hand / Pruv alternating, K=5 median): rs/rust 1.004x,
rs/llvm 2.45x, allocations 1.0x, RSS equal or lower. The counters are `u32` as in hand Rust (with `i64` counters rs/rust
was 1.91x). rs/llvm lays out each `Server` as `{ i1, { i64 } }` (16 B against Rust's 1 B niche `Option<LocalProduct>`)
and compares tag and payload separately; GAPS REPORT2-P5.
