# Pruv

AI가 코드를 쓰고, 사람은 약속만 읽고, 컴파일러가 코드가 그 약속을 지키는지 증명하는 프로그래밍 언어.
증명 덕분에 필요 없어진 검사는 지워서 Rust만큼 빠르게 돌린다.

**상태: 시제품(v0.1).** 언어는 아직 바뀐다. AI 코딩 에이전트용 데스크톱 앱 **[Lair](https://github.com/elitekid/lair)**가
실제 제품에서 [Pruv 코드 약 64,000줄](https://github.com/elitekid/lair/tree/main/native)을 쓰고 있다.

[English](README.md) · [언어 명세](SPEC.md) · [무엇을 믿어야 하는지](docs/TRUST_MODEL.md) ·
[청사진](BLUEPRINT.md) · [토론](https://github.com/pruv-lang/pruv/discussions) (연결된 문서는 영어)

## 어떻게 생겼나

사람은 함수 이름과 `{` 사이의 약속만 쓰거나 검토한다. 본문은 AI가 써도 된다.

```rust
pub fn discount(price: i64, percent: i64) -> i64
  requires 0 <= price && price <= 1_000_000_000
  requires 0 <= percent && percent <= 100
  ensures 0 <= result && result <= price
{
  return price - price * percent / 10;
}
```

이 본문은 틀렸다. 100으로 나눠야 하는데 10으로 나눈다. 컴파일러는 프로그램을 만들지 않고, 깨진 약속과 그 약속을 깨는
입력을 JSON으로 알려 준다. 코딩 에이전트는 이걸 보고 고친다(일부 항목 생략):

```json
{"stage": "verify", "line": 6, "code": "ensures",
 "message": "cannot prove postcondition (line 4) in crate::discount",
 "counterexample": {"price": 1000000000, "percent": 100}}
```

`/ 100`으로 고치면 통과한다. 시험이 맞는 입력을 우연히 찾아낼 필요가 없다.

반복문에는 매번 참으로 남는 사실(`invariant`)이 더 필요하다. 이것도 AI가 쓴다.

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

컴파일러는 이것으로 `a[i]`가 배열 안이고 `s + a[i]`가 넘치지 않는다는 것을 증명한다. 그래서 반복문은 두 검사 없이 돈다.
`requires`는 밖에서 함수를 부를 때 한 번만 확인한다.

## 써 보기

[v0.1.0 배포판](https://github.com/pruv-lang/pruv/releases/tag/v0.1.0)에서 자기 컴퓨터에 맞는 파일을 받는다.
macOS(Apple 칩), Linux(x64, Ubuntu 24.04처럼 glibc 2.39 이상), Windows(x64,
[Visual C++ 재배포 패키지](https://aka.ms/vs/17/release/vc_redist.x64.exe) 필요)가 있다. 맥이라면:

```sh
curl -LO https://github.com/pruv-lang/pruv/releases/download/v0.1.0/pruvc-aarch64-apple-darwin.tar.gz
tar xzf pruvc-aarch64-apple-darwin.tar.gz
cd pruvc-aarch64-apple-darwin
./pruvc bad_index.pruv --emit rs -o bad.rs   # 거절, 반례를 보여 준다
./pruvc sum.pruv --emit rs -o sum.rs         # 증명되고 Rust 소스로 나온다
```

`sum.rs`는 평범한 Rust 모듈이다. [Rust](https://rustup.rs)가 있으면 바로 돌려 볼 수 있다.

```sh
echo 'mod sum; fn main() { println!("{}", sum::sum(&[1, 2, 3])); }' > main.rs
rustc -O main.rs && ./main                   # 6
```

내려받은 컴파일러는 Rust 소스, Node-API 모듈, LLVM IR 텍스트를 만든다. 오브젝트와 실행 파일을 바로 만들려면 LLVM 22를 넣어
직접 빌드한다: [docs/BUILDING.md](docs/BUILDING.md).

## 벤치마크

Pruv 프로그램의 실행 시간을, 같은 일을 같은 알고리즘으로 하는 손으로 쓴 Rust의 시간으로 나눈 값이다. 1.00보다 작으면
Pruv가 빠르다. 괄호 안은 95% 신뢰구간이고, 여기에 1.00이 들어 있으면 둘이 같다고 보면 된다.

| 프로그램 | 손으로 쓴 Rust | Pruv → Rust 소스 | Pruv → LLVM |
|---|---:|---:|---:|
| primes | 18 ms | 0.94 (0.90–0.99) | 0.88 (0.84–0.91) |
| revcomp | 170 ms | 0.90 (0.86–0.93) | 0.89 (0.85–0.93) |
| sudoku | 1,499 ms | 0.94 (0.89–0.99) | 0.91 (0.85–0.96) |
| nqueen | 2,617 ms | 0.92 (0.88–0.96) | 0.92 (0.85–0.98) |
| bedcov | 830 ms | 0.95 (0.91–0.99) | 0.94 (0.91–0.98) |
| binarytrees | 718 ms | 1.01 (0.99–1.02) | 0.95 (0.94–0.95) |
| fannkuch | 16,916 ms | 0.96 (0.94–0.98) | 0.96 (0.93–0.98) |
| brainfuck | 1,112 ms | 1.01 (0.98–1.03) | 0.92 (0.84–1.02) |
| base64 | 533 ms | 0.99 (0.95–1.02) | 1.01 (0.96–1.06) |
| **기하평균** | | **0.95** | **0.93** |

빨라지는 까닭 가운데 하나는 증명이다. 인덱스가 범위 안이라고 증명되면 Rust에는 남는 범위 검사를 컴파일러가 없앤다.
내려받은 컴파일러로 얻는 것은 첫 번째 열이고, 두 번째 열은 LLVM을 넣어 빌드해야 한다. 최대 메모리는 bedcov에서
Rust의 0.71배, primes에서 0.92배이고, 나머지는 Rust와 약 2% 안쪽으로 같다.

표에 안 보이는 것:

- **brainfuck**: 옮겨 올 때 본 공개된 Rust 프로그램은 두 열보다 빠르다(여기 손으로 쓴 Rust의 0.82배 시간). 그 프로그램은 enum 값의
  배열을 쓰는데 Pruv에는 아직 없어서, 그것을 쓰지 않는 판과 비교했다.
- **base64**를 LLVM으로 만든 것은 우리가 정한 기준(95% 신뢰도로 5%보다 더 느리지 않을 것)에 못 미친다.
- **컴파일 시간**이 대가다. 증명 확인에 대부분 0.1~3초, sudoku는 7초, bedcov는 13초가 걸린다. `rustc`는 모두 1초 안에
  끝난다.
- 기계 한 대에서 잰 작은 프로그램 아홉 개다. 큰 앱도 이렇다는 뜻은 아니다.

2026-12-24에 커밋 `1402dca0e`로 쟀다. Apple M4, 16 GB, macOS 26.5, rustc 1.99.1(`opt-level=3`, `codegen-units=1`,
`target-cpu=native`), 무작위 순서로 30회, 출력이 같은지 확인했다. 재는 동안 다른 데스크톱 프로그램도 켜져 있었다. 규칙은
[docs/PERF_SPEC.md](docs/PERF_SPEC.md), 프로그램은 [bench/perf](bench/perf)에 있다. 직접 재려면 LLVM을
넣어 컴파일러를 빌드한 뒤 `python3 bench/perf/run.py --pairs rs/rust,rs/llvm`.

## 지금 되는 것

| 영역 | 상태 |
|---|---|
| 계약, 반복문 불변식, 종료, 오버플로·범위 증명, 반례 | 됨 |
| 구조체, 열거형, 패턴 매칭, 제네릭, 트레이트, 클로저, 모듈, 빌림·제자리 매개변수 | 됨 |
| 문자열, 바이트, `f64`, `Vec`, `HashMap`, 정렬과 검색 | 됨 |
| 파일, 자식 프로세스, TCP, 비동기 루프, 병렬 호출(`par`) | 됨 |
| Rust 라이브러리 부르기, Rust와 Node/Electron에서 부르기 | 됨. Rust 함수에 붙인 계약은 증명하지 않고 믿는다 |
| 출력: Rust 소스, LLVM IR, 오브젝트, 실행 파일 | 됨. Windows 실행 파일은 Rust 소스를 거친다 |
| 반복문 불변식 자동 찾기(`--infer`) | 일부, 기본은 꺼짐 |
| 작업량 상한(`cost`) | 일부 |
| 증명이 안 될 때 자동 시험으로 대신하기 | 아직 |
| 편집기 지원, 패키지 저장소, 디버거 연동 | 아직 |
| 문법 고정 | 아직. 1.0 전에는 언어가 바뀔 수 있다 |

바뀔 때마다 Linux에서 전체 시험을 돌리고, PR은 macOS와 Windows에서도 돌린다. 남은 일의 계획은 [BLUEPRINT.md](BLUEPRINT.md)에 있다.

## 증명이 말해 주는 것과 아닌 것

- **약속에 적힌 것까지만 보장한다.** 빠졌거나 잘못 쓴 약속은 잡지 못한다. 그래서 사람이 약속을 읽는다.
- **컴파일러는 믿어야 한다.** Pruv의 검사기와 코드 생성, Z3 풀이기, rustc나 LLVM은 시험했을 뿐 증명하지 않았다. Rust
  라이브러리에 붙인 계약도 마찬가지다.
- **맞는 프로그램도 거절될 수 있다.** 풀이기가 증명을 못 찾은 경우다. 이때는 반례 없이 풀이기가 멈췄다고 알린다.
- 메모리나 스택이 모자라는 일은 막지 못한다.

믿어야 하는 부분과 알려진 빈틈은 모두 [docs/TRUST_MODEL.md](docs/TRUST_MODEL.md)에 있다.

## 비슷한 도구와 다른 점

| | 쓰는 것 | 증명하는 방법 | 결과물 |
|---|---|---|---|
| **Pruv** | 계약이 있는 작은 Rust 비슷한 언어 | Z3. 불변식과 assert로 돕는다 | Rust 소스나 LLVM, Node 모듈 |
| [Verus](https://github.com/verus-lang/verus) | Rust 일부 + 명세와 증명 | Z3. 증명 코드로 돕는다 | Rust |
| [Dafny](https://github.com/dafny-lang/dafny) | 계약이 있는 자체 언어 | SMT 풀이기. 보조 정리로 돕는다 | C#, Go, Python, Java, JavaScript |
| [SPARK](https://docs.adacore.com/spark2014-docs/html/ug/) | Ada 일부 + 계약 | SMT 풀이기, 필요하면 Coq | Ada, 네이티브 코드 |
| [Rattle](https://github.com/anthropics/rattle) | Rust 비슷한 언어. 계약과 증명은 증명 도우미 AnTT로 쓴다 | 직접 쓴 증명을 기계어까지 확인한다 | x86-64 Linux 프로그램 |

코드가 꼭 Rust여야 하면 Verus, 산업 현장에서 오래 쓴 도구가 필요하면 SPARK, 컴파일러의 출력까지 증명돼야 하면
Rattle(연구용 미리보기)이 맞다. Pruv는 평범한 응용 프로그램 코드를 겨냥한다. 증명은 대부분 풀이기가 하고, 오류는 코딩
에이전트가 읽기 좋게 나오고, 결과물은 macOS·Linux·Windows의 기존 Rust나 Node 프로젝트에 그대로 들어간다.

새 언어라 AI가 배운 자료가 없다. 그래서 문법을 Rust와 비슷하게 두고, 나머지는 [SPEC.md](SPEC.md)와 컴파일러 오류를 보고
배우게 했다. 초기의 작은 실험에서 Pruv를 처음 본 모델이 명세만 읽고 쉬운 문제 10개 중 9개를 첫 시도에 풀었고, 나머지 하나는
오류 메시지 한 번을 보고 풀었다. 같은 문제를 Rust로는 첫 시도에 10개 모두 풀었다.

## 더 보기

- [Node와 Electron에서 쓰기](bridge/node/README.md)
- [문서 읽기와 색인](pkgs/documents/README.md): 텍스트, CSV, 스프레드시트, Word, PDF, 그림
- [`pruv-order`로 배포용 라이브러리의 함수 순서 정하기](docs/PRUV_ORDER.md)
- [기여하는 법](CONTRIBUTING.md) · [보안 문제 신고](SECURITY.md)

## 라이선스

MIT와 Apache-2.0 중 골라 쓴다([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)). 다른 프로젝트에서 온 코드는
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)에 있다. 직접 빌드한 컴파일러에는 Z3(MIT)와, 기본 설정이면 LLVM(Apache-2.0 WITH
LLVM-exception)이 들어가므로 나눠 줄 때 고지문을 함께 둔다.
