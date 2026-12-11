use std::io::{self, Read};

#[cfg(not(generated))]
#[path = "@HAND@"]
mod hand;

#[cfg(generated)]
#[path = "@GENERATED@"]
mod generated;

#[cfg(not(generated))]
use hand::find_eocd;

#[cfg(generated)]
use generated::find_eocd;

fn take<'a>(input: &mut &'a [u8], len: usize) -> &'a [u8] {
    let (head, tail) = input.split_at(len);
    *input = tail;
    head
}

fn byte(input: &mut &[u8]) -> u8 {
    take(input, 1)[0]
}

fn word(input: &mut &[u8]) -> usize {
    u32::from_le_bytes(take(input, 4).try_into().unwrap()) as usize
}

fn main() -> io::Result<()> {
    let mut bytes = Vec::new();
    io::stdin().read_to_end(&mut bytes)?;
    let mut input = bytes.as_slice();
    let mut cases = 0;
    let mut differences = 0;
    while !input.is_empty() {
        let label_len = byte(&mut input) as usize;
        let label = std::str::from_utf8(take(&mut input, label_len)).unwrap();
        let len = word(&mut input);
        let fill = byte(&mut input);
        let patches = byte(&mut input);
        let mut file = vec![fill; len];
        for _ in 0..patches {
            let offset = word(&mut input);
            file[offset..offset + 4].copy_from_slice(take(&mut input, 4));
        }
        let expected = match byte(&mut input) {
            0 => None,
            1 => Some(word(&mut input)),
            tag => panic!("invalid fixture option tag {tag}"),
        };
        let actual = find_eocd(&file);
        cases += 1;
        if actual != expected {
            differences += 1;
            if differences <= 12 {
                println!("{label}: expected {expected:?}, got {actual:?}");
            }
        }
    }
    println!("{cases} complete results, {differences} differences");
    if differences != 0 {
        std::process::exit(1);
    }
    Ok(())
}
