# Pruv

English version: [README.md](README.md)

AI가 코드를 쓰고, 사람은 약속(계약)만 읽고, 컴파일러가 그 코드가 약속을 지킨다고 증명하는 언어.
증명된 안전장치(범위 검사, 오버플로 검사)는 지워서 빠르게 돌린다.

AI 코딩 에이전트용 데스크톱 앱 **[Lair](https://github.com/elitekid/lair)**가 실제 제품에서 쓴다. [Lair의 Pruv 코드](https://github.com/elitekid/lair/tree/main/native)를 볼 수 있다(약 64,000줄).

- 언어 명세: [SPEC.md](SPEC.md)
- 청사진(목표·단계 계획): [BLUEPRINT.md](BLUEPRINT.md)
- 신뢰 모델(무엇을 믿고 무엇을 보장하는지): [docs/TRUST_MODEL.md](docs/TRUST_MODEL.md)
- 기여하는 법: [CONTRIBUTING.md](CONTRIBUTING.md)
- 보안 문제 신고: [SECURITY.md](SECURITY.md)

## 예제

[examples/sum.pruv](examples/sum.pruv):

```rust
fn sum(a: [i64]) -> i64
  requires len(a) <= 1_000_000
  requires forall k in 0..len(a): a[k] >= -1_000_000_000 && a[k] <= 1_000_000_000
{
  let mut s: i64 = 0;
  let mut i: i64 = 0;
  while i < len(a)
    invariant 0 <= i && i <= len(a)
    invariant s >= -1_000_000_000 * i && s <= 1_000_000_000 * i
    decreases len(a) - i
  {
    s = s + a[i];
    i = i + 1;
  }
  return s;
}
```

`requires`는 부르는 쪽이 지켜야 하는 약속이고, 공개 함수는 들어올 때 이를 확인한다. 컴파일러는 z3로 반복문의 `invariant`를 증명하고, 그것으로 `a[i]`가 범위 안이며 `s + a[i]`가 넘치지 않음을 증명해서, 반복문에서 범위 검사와 오버플로 검사를 지운다.

## 지금 상태 (시제품 v0.1)
컴파일러 정본은 Rust 판 `pruvc`(`pruvc-rs/`)다. z3를 포함하며 Rust 소스, Node-API 래퍼가 붙은 Rust(`--emit napi`),
텍스트 LLVM IR을 낸다. 기본 빌드는 LLVM 22도 링크해 오브젝트와 실행 파일을 낸다(macOS 빌드는 Homebrew libzstd 가 필요하다).
Python 판 `pruvc/`는 동결했다. 저장소에는 두지만 새 기능은 넣지 않고, 새 언어 기능은 `pruvc-rs/`에만 넣는다.
시험은 기본으로 Rust 판만 돌리고 골든 파일(`tests/golden.py`, `tests/golden/`)과 비교한다. Python 판과의 비교는
`--vs-py`, `--compiler py` 로 직접 켤 때만 하고 CI에서는 돌리지 않는다.

### 빌드와 사용 (Rust 판)
```
cd pruvc-rs
LLVM_SYS_221_PREFIX=/opt/homebrew/opt/llvm@22 cargo build --release --locked
cd ..
pruvc-rs/target/release/pruvc examples/sum.pruv --emit exe -o sum     # 실행 파일
pruvc-rs/target/release/pruvc examples/sum.pruv --emit rs -o sum.rs   # Rust 소스
pruvc-rs/target/release/pruvc examples/sum.pruv --emit ll -o sum.ll --rust-bindings sum_bind.rs   # LLVM IR (+ Rust 바인딩 sum_bind.rs)
```
`--emit ll` 은 `--rust-bindings` 를 생략하면 `-o` 에서 확장자를 뗀 이름에 `.rs` 를 붙여(sum.ll → sum.rs) 바인딩을 쓰므로, 위 rs 예시의 sum.rs 를 덮어쓰지 않게 다른 이름을 준다.
`--emit exe` 는 `-o` 를 생략하면 입력 이름에서 확장자를 뗀 이름으로 쓰며(Windows 대상이면 `.exe` 가 붙는다), 시스템 링커로 링크한다(환경변수 `PRUVC_LINKER`가 있으면 그것, 없으면 macOS `xcrun --find cc`(없으면 `cc`), Linux `cc`). Windows 대상 exe 링크는 아직 지원하지 않는다(`.exe` 이름 규칙만 미리 있음). 그 밖의 옵션:
`--no-verify`, `--trust-callers`, `--contract-budget N`(시험용), `--target TRIPLE`, `-mcpu=CPU`, `--backend rust|llvm`, `--rust-bindings PATH`, `--also-llvm LL RS`(`--emit rs`와 함께, 시험용).
시험 도구(`tests/run_all.py` 등)는 기본으로 이 바이너리를 쓴다(`--compiler py` 로 Python 판, `--compiler-path` 로 다른 위치).

### 라이브러리와 호스트 기능

- **Node-API**: 동기·워커·대기열 진입점, 중단 신호와 공유 `PruvCancel` 깃발, 불투명 네이티브 상태,
  바뀌지 않는 `PruvBytes` 입력, 제자리 typed array 뷰([SPEC.md](SPEC.md) R-7-9 ~ R-7-10).
- **프로세스**: 상한이 있는 출력 받기, 대화형 자식, PTY·ConPTY, 신호, 프로세스 그룹, Windows Job(SPEC.md 6l절).
- **파일·암호**: 취소할 수 있는 목록·읽기, `check_each` 행 검사, 한 번에·나눠서 하는 SHA-256, SHA-1, Ed25519 검증(SPEC.md 6d절).
- **증명**: 풀이 예산이 바닥난 질의는 고정된 시드로 다시 시도한다. `verify_resource_limit`·`verify_timeout`·`verify_unknown` 은
  풀이기가 멈춘 것을 반례와 구분해 알린다(SPEC.md 8절).

### 문서 패키지 (`pkgs/documents`)

문서를 읽고 색인하는 Pruv 패키지다. 진입점은 [`root.pruv`](pkgs/documents/root.pruv)에 있다.

| 입력 | 진입점 |
|---|---|
| 일반 글(인코딩 판별 포함) | `read_text`, `decode_window` |
| CSV·TSV | `read_csv` |
| 스프레드시트 | `read_xlsx`, `start_book` / `feed_row` / `finish_sheet` |
| Word | `read_word`, `read_rich`(DOCX 변환기가 낸 HTML) |
| PDF | `read_pdf`, `start_pdf` / `pdf_step` |
| PNG·JPEG | `pixels`, `jpeg_orientation`, `jpeg_pixels` |
| OCR | `read_ocr`, `read_image`(인식은 [`bridge/ocr`](bridge/ocr)) |
| 검색 | `query_terms`, `recent_index`, `collect_hits`, `rank` |

Word·스프레드시트·PDF 직접 읽기는 흔한 단순 파일만 받고 나머지에는 `None` 을 돌려주므로, 호출하는 쪽이 전체 해독기로 넘길 수 있다.

### 동결한 Python 판
Python 3.9 + z3 시제품이다: 파서 → 타입·효과 검사 → z3 증명 → Rust 코드 생성 → rustc.

```
python3 -m venv .venv && .venv/bin/pip install z3-solver
.venv/bin/python pruvc/pruvc.py examples/sum.pruv -o sum.rs && rustc -O sum.rs
```

### 새 기능 정책
새 언어 기능은 Rust 판 `pruvc-rs/`에만 넣고(Python 판 `pruvc/`는 동결) 골든 파일 검사(`tests/m3_all.py`, `tests/golden.py`)로 확인한다.
기본 시험은 Rust 판이 대상이다.

## 라이선스
MIT 또는 Apache-2.0 중 하나를 골라 쓸 수 있다([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)).
특별히 밝히지 않으면 이 저장소에 보낸 기여도 같은 두 라이선스로 낸다.
Rust 판 실행 파일에는 z3(MIT)가, 기본 기능으로 빌드하면 LLVM(Apache-2.0 WITH LLVM-exception)도 정적으로 들어간다. 실행 파일을 나눠 줄 때는 z3 의 MIT 고지문을 함께 둔다.
