pub enum Countdown {
    Missing,
    Soon,
    Seconds(i64),
    MinSec(i64, i64),
}

pub fn remain(deadline: Option<i64>, now: i64) -> Countdown {
    match deadline {
        None => Countdown::Missing,
        Some(at) => {
            let difference = at - now;
            if difference <= 0 {
                return Countdown::Soon;
            }
            let total = 1 + (difference - 1) / 1000;
            let minutes = total / 60;
            let seconds = total % 60;
            if minutes == 0 {
                Countdown::Seconds(seconds)
            } else {
                Countdown::MinSec(minutes, seconds)
            }
        }
    }
}
