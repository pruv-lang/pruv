const FRAME: usize = 480;

pub fn speech_in(flags: &[bool], start: usize, end: usize) -> usize {
    let mut count = 0;
    let mut frame = (start + FRAME - 1) / FRAME;
    while (frame + 1) * FRAME <= end && frame < flags.len() {
        if flags[frame] {
            count += 1;
        }
        frame += 1;
    }
    count
}
