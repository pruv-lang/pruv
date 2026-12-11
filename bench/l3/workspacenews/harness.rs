use std::io::{self, BufRead};

include!(env!("WORKSPACENEWS_IMPL"));

fn main() -> io::Result<()> {
    for line in io::stdin().lock().lines() {
        let line = line?;
        let mut values = line.split_ascii_whitespace();
        let len: usize = values.next().unwrap().parse().unwrap();
        let rows: Vec<WorkspaceNews> = (0..len)
            .map(|_| WorkspaceNews {
                working: values.next().unwrap().parse().unwrap(),
                attention: values.next().unwrap().parse().unwrap(),
            })
            .collect();
        assert!(values.next().is_none());
        let total = sum_news(&rows);
        println!("{} {}", total.working, total.attention);
    }
    Ok(())
}
