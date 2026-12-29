//! pkgs/jpeg, built with foreign checks off and on, over a manifest (check.py).
//! Both builds must give the same answer for every line.
mod checked;
mod generated;

macro_rules! build {
    ($module:ident) => {
        pub mod $module {
            pub fn decode(data: &[u8], max_pixels: i64) -> Vec<u8> {
                match crate::$module::decode(data, max_pixels) {
                    Ok(image) => {
                        let mut out = format!("ok {} {}\n", image.w, image.h).into_bytes();
                        assert_eq!(image.rgb.len() as i64, 3 * image.w * image.h);
                        assert!(image.w * image.h <= max_pixels);
                        out.extend_from_slice(&image.rgb);
                        out
                    }
                    Err(e) => format!("err {e:?}\n").into_bytes(),
                }
            }

            pub fn encode(pixels: &[u8], channels: i64, w: i64, h: i64, quality: i64) -> Vec<u8> {
                crate::$module::encode(pixels, channels, w, h, quality)
            }
        }
    };
}

mod run {
    build!(generated);
    build!(checked);
}

fn main() {
    let manifest = std::env::args().nth(1).expect("manifest");
    let manifest = std::fs::read_to_string(manifest).expect("read manifest");
    for line in manifest.lines().filter(|line| !line.is_empty()) {
        let field: Vec<&str> = line.split('\t').collect();
        let input = std::fs::read(field[1]).expect("read input");
        let out = field[field.len() - 1];
        let answer = match field[0] {
            "D" => {
                let max: i64 = field[2].parse().expect("max_pixels");
                let answer = run::generated::decode(&input, max);
                assert!(answer == run::checked::decode(&input, max), "builds differ: {}", field[1]);
                answer
            }
            "E" => {
                let number = |i: usize| field[i].parse::<i64>().expect("number");
                let (w, h, channels, quality) = (number(2), number(3), number(4), number(5));
                let answer = run::generated::encode(&input, channels, w, h, quality);
                assert!(answer == run::checked::encode(&input, channels, w, h, quality), "builds differ: {}", field[1]);
                answer
            }
            other => panic!("unknown command {other}"),
        };
        std::fs::write(out, answer).expect("write answer");
    }
}
