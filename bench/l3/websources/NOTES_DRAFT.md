# LMAP-TD
베이스 3fb2542c, 원문 6fc47362c.
- 정규식 → 바이트 순회.
- unknown → 호스트의 Option과 목록 여부.
- WireText → 판정 enum과 잘못된 항목 위치.
- trim/toLowerCase → ASCII 공백 및 소문자 변환.
- new URL → 호스트 파싱 (LMAPBE-G1).
- byteLength → 호스트 제공 길이.
- .find/.some → 최초 일치 인덱스 탐색.
- Set/includes → 순서 유지 중복 제거.
- 역순 순위 검색 → 안정 정렬.
- 레코드 조립 및 재직렬화 → 호스트.

## 검증

- Lair `git show 6fc47362c:src/shared/web-sources.ts`와 제공 사본이 일치. 한도 값은 같은 커밋의 `evidence-types.ts`에서 확인.
- 경계·무작위 1,162개 (사이트 161, 로컬 171, 목록 129, 키 172, 인용 123, 오름차순 순위 선택 128, 개수 148, 다음 축소 동작 130). KD-1 21개. rs/rust·rs/llvm 모두 hand와 Pruv의 설명되지 않은 차이 0개.
- 변이 10/10을 rs/rust 실행 결과로 검출. 함수 이름과 순서 24/24 일치.
- `td2_sites_enum_vec.pruv`의 `usize` enum payload는 LMAPSB-G2. `td2b_sites_i64.pruv`의 `Vec<String>` enum payload는 R-6f-3/D74-1. 목록 결과는 `SitesOut`으로 반환.
- `td5b_fit_opt.pruv`의 `Option<usize>`는 LMAPQN-G1/LMAPQO-G1. Pruv는 `FitPick`을 쓰고, ABI에서 `usize` 대신 `i64`를 써서 하네스에서 맞춤 (LMAPRP-G1).
- 정렬 계약은 R-6z2-5가 제공하는 순열·길이 사실과 인덱스 범위를 사용. 최소 순위와 동률 순서는 프로그램 비교자와 Node 케이스로 점검. URL 파싱·직렬화는 호스트 (LMAPBE-G1).
- 상태 기록 제안 (RUST_SHAPE_RESET §8) — LMAP-TD, 양쪽 백엔드 1,162 / 0 차이, 변이 10/10, 아래 스모크 값은 REMEAS 대기.

## 시간 / 최대 RSS 스모크

Mac arm64, 기존 release pruvc, lane 순서를 번갈아 실행한 9라운드 중앙값. 단위는 hand 대비 배율. RSS는 입력 준비와 프로세스 메모리를 포함. macOS `/usr/bin/time -l`이 `kern.clockrate` 접근을 거부해 하네스의 `getrusage`로 수집. Linux 게이트 스크립트는 복사본 외부 임시 파일과 PC 체크아웃을 갱신하므로 실행 범위에서 제외.

| 셀 | rs/rust 시간 / RSS | rs/llvm 시간 / RSS |
| --- | --- | --- |
| local-S | 0.777 / 1.000 | 0.601 / 1.000 |
| site-S | 1.161 / 1.000 | 0.949 / 1.000 |
| sites-M | 1.072 / 1.000 | 0.783 / 1.009 |
| tail-M | 0.843 / 1.009 | 1.129 / 0.991 |
| cite-M | 0.997 / 1.000 | 1.083 / 1.017 |
| cite-L | 0.629 / 1.000 | 1.393 / 1.048 |
| pick-M | 0.918 / 1.000 | 2.927 / 1.009 |

### GAPS 이관 후보 (스모크만, REMEAS-12)

| 행 | 셀 | 시간 / RSS |
| --- | --- | --- |
| LMAPTD-P1 | rs/rust site-S | 1.161 / 1.000 |
| LMAPTD-P2 | rs/rust sites-M | 1.072 / 1.000 |
| LMAPTD-P3 | rs/rust tail-M | 0.843 / 1.009 |
| LMAPTD-P4 | rs/llvm sites-M | 0.783 / 1.009 |
| LMAPTD-P5 | rs/llvm tail-M | 1.129 / 0.991 |
| LMAPTD-P6 | rs/llvm cite-M | 1.083 / 1.017 |
| LMAPTD-P7 | rs/llvm cite-L | 1.393 / 1.048 |
| LMAPTD-P8 | rs/llvm pick-M | 2.927 / 1.009 |

`pick-M`은 양쪽에서 순위 벡터의 용량을 미리 확보한 뒤 비교. rs/rust는 Rust 표준 안정 정렬을 호출한다. rs/llvm의 IR은 100행 입력에서 16행 단위 정렬 후 병합을 돌고, 벡터 생성 시 행마다 `pruv_vpush`를 호출한다. 해당 경로별 시간 기여도는 분리 측정하지 못했다. GAPS 이관 행은 위 표에 정리했다.

- 추가 시드 7, 무작위 4,000개로 4,162개를 다시 실행. 양쪽 백엔드 0 차이, KD-1 96개.
- `clang -O3`로 다시 낸 IR에서는 위 push 호출이 인라인되며, rank 레코드 쓰기 루프와 16행 단위 정렬·병합 루프는 유지된다.

- 격리된 오프라인 fast-release 빌드 및 Rust 코드 생성 통과. rust-objcopy의 libLLVM 로드 경고가 있었고, 최종 차등 검증과 스모크는 기존 release 컴파일러로 실행했다.
