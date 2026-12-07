# LMAP-RT 폴더 제안

Lair `c324aeda`의 `src/renderer/start-suggest.ts`에서 폴더 제안 계산을 포팅한다. 판정기는 고정 복사본을 `lair-lines.json`과 줄 단위로 대조한 뒤 해당 TypeScript를 실행한다. 후보, 선택 상태, 오류 맵, 스냅샷과 UI 언어를 케이스에서 주입한다. 저장, IPC, 메뉴 및 DOM 처리는 호스트가 맡는다.

| Lair 소스 | 엔트리 | 입력과 반환값 |
| --- | --- | --- |
| `baseName` 55 | `base_name` | 경로의 마지막 비어 있지 않은 부분을 반환한다. |
| `norm` 62–69 | `norm_key` | Windows 드라이브·UNC 경로의 구분자와 ASCII 대소문자를 통일하고 끝 구분자를 처리한다. |
| `stampOf` 70–73, `setSuggestions` 76–84 | `merge_suggestions` | 작업 줄과 캐시 폴더의 중복을 제거하고 최근순으로 최대 개수만큼 골라, 입력을 연결한 목록의 인덱스를 반환한다. Pruv 엔트리는 `Vec<SuggestRow>` 하나와 `split`(작업 줄 개수)을 받는다. |
| `entries` 98–107 | `visible_rows` | 원본 후보 경로와 등록 경로를 모두 정규화해 비교하고 보이는 후보의 인덱스를 반환한다. 호스트가 작업 폴더 경로를 등록 경로 목록에 덧붙인다. |
| `suggestKey` 110–113 | `suggest_key` | 키와 선택·오류 상태로 서명을 만든다. 언어 접두사와 빈 목록 처리는 호스트가 맡는다. |

호스트가 `Date.parse`에 해당하는 밀리초 값을 `Option<i64>`로 넘긴다. 판정기는 케이스의 밀리초를 ISO 문자열로 만들고, 고정 소스의 `stampOf`에서 실제 `Date.parse`를 호출한다. `None`이면 `lastAt`을 생략한다. Lair가 돌려준 후보는 작업 줄의 객체 동일성 또는 캐시 폴더의 첫 원본 위치로 역매핑한다.

Hand Rust는 바이트를 `u8`, 위치를 `usize`로 순회하며 `i64`로 넓히지 않는다(LMAPHE-S1). Hand의 `sort_by_key(Reverse)`에 대응해 Pruv는 안정 삽입 정렬을 쓴다. Pruv의 `sort_by` 제약은 MAIN-RI1 / GAPFIX-5에 해당하며 GAPS 행을 기록해야 한다. 중복은 만들어 둔 키를 선형 검색한다(LMAPKG-G1). 목록 크기는 작다.

`Vec<u32>` 반환은 `small_int_unsupported`로 거부되므로 `Vec<Kept { index: u32 }>`를 쓴다. 레코드의 문자열 필드는 `str` 매개변수에 직접 빌려 준다(R-6d-3b). rs/llvm의 소유 문자열과 레코드 변환은 하네스 경계에서 처리한다.

## KD

| 비교 제외 입력 | 차이 |
| --- | --- |
| Windows 경로 안의 비ASCII 대문자(LMAPRB-P2) | Lair의 `toLowerCase()`는 유니코드 소문자로 변환한다. Hand Rust와 Pruv는 ASCII 대문자만 변환한다. |

## 실행

저장소 루트에서 실행한다. Node의 `stripTypeScriptTypes`가 필요하다. `--lair-copy`의 기본값은 이 폴더의 `_lair`이며, 고정 복사본에 `src/renderer/start-suggest.ts`가 있어야 한다. 별도 컴파일러 바이너리는 `PRUVC_RS`로 지정한다.

```sh
python3 bench/l3/foldersuggest/run.py cases --lair-copy /path/to/pinned-lair
python3 bench/l3/foldersuggest/run.py mutants --lair-copy /path/to/pinned-lair
python3 bench/l3/foldersuggest/run.py perf --rounds 3 --rss
python3 bench/l3/foldersuggest/run.py perf --backend llvm --cell merge_suggestions --lane pruv
```

`cases`는 두 백엔드에서 Hand Rust와 Pruv를 각각 Lair와 비교한다. `mutants`는 임시 Pruv 소스의 한 줄을 바꾸고 rs/rust에서 증명 거부 또는 출력 차이를 센다. `perf`는 라운드 중앙값의 시간과 Rust 할당 횟수를 보고한다. `--rss`는 GNU `/usr/bin/time -v`로 최대 RSS를 측정한다.

M 셀인 `norm_key`는 1–260바이트 경로를 사용한다. `merge_suggestions`는 작업 줄과 캐시 폴더를 각각 0–400개 사용하며 중복 키가 약 3분의 1이다. 스탬프에는 `None`과 동점이 섞여 있다. `visible_rows`와 `suggest_key`는 S 셀이며 `base_name`은 짧은 경로를 반복하는 tiny 셀이다.


## rs/llvm 우회 (LMAPRT-G2)

`Vec<record>` 매개변수 옆에 `Vec<String>` 매개변수를 두면 rs/llvm ABI 래퍼가 `%c0.<이름>.p`를 두 번 정의해 clang이 거부한다(순서·이름 변경도 동일). 그래서 Pruv 엔트리는 `merge_suggestions(all: Vec<SuggestRow>, split: u32, max: u32)`이고, 하네스가 Pruv 레인에만 작업 줄과 캐시 폴더(stamp 없음)를 이어 붙여 넘긴다. Hand 시그니처는 그대로다.
