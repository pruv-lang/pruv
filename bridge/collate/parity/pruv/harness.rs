mod implementation;

use std::io::{self, Read};

fn main() {
    let count: usize = std::env::args().nth(1).unwrap().parse().unwrap();
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).unwrap();
    let all: Vec<String> = input.lines().map(String::from).collect();
    let (fixed, generated) = all.split_at(count);
    assert_eq!(generated.len(), 20_000);
    let expected_units = std::fs::read(std::env::args().nth(2).unwrap()).unwrap();
    let mut signs = expected_units.into_iter();
    let mut check_units = |a: &str, b: &str| {
        assert_eq!(
            implementation::units(a, b),
            i64::from(signs.next().unwrap()) - 1,
            "UTF-16 {a:?} vs {b:?}"
        );
    };
    for a in fixed {
        for b in fixed {
            check_units(a, b);
        }
    }
    for pair in generated.windows(2) {
        check_units(&pair[0], &pair[1]);
        check_units(&pair[1], &pair[0]);
    }
    assert_eq!(signs.next(), None);
    for (numeric, base, direct) in [
        (false, false, pruv_collate::root as fn(&str, &str) -> i64),
        (true, false, pruv_collate::root_numeric),
        (false, true, pruv_collate::root_base),
        (true, true, pruv_collate::root_numeric_base),
    ] {
        let check = |a: &str, b: &str| {
            assert_eq!(
                implementation::pair(a, b, numeric, base),
                direct(a, b).signum(),
                "numeric={numeric} base={base} {a:?} vs {b:?}"
            );
        };
        for a in fixed {
            for b in fixed {
                check(a, b);
            }
        }
        for corpus in [fixed, generated] {
            let mut expected = corpus.to_vec();
            expected.sort_by(|a, b| direct(a, b).cmp(&0));
            for pair in expected.windows(2) {
                check(&pair[0], &pair[1]);
                check(&pair[1], &pair[0]);
            }
            let actual = implementation::ordered(corpus.to_vec(), numeric, base);
            assert_eq!(actual.len(), expected.len());
            for (i, (got, want)) in actual.iter().zip(&expected).enumerate() {
                assert_eq!(got, want, "numeric={numeric} base={base} index={i}");
            }
        }
    }
}
