#[path = "lane.rs"]
mod lane;

fn main() {
    let mut rows = 0;
    while let Some(fixture) = qr_host::fixture() {
        lane::paint(
            qr_host::MATRIX,
            fixture.count,
            fixture.size,
            fixture.cell,
            fixture.scale,
            qr_host::CANVAS,
        );
        qr_host::finish();
        rows += 1;
    }
    assert_eq!(rows, 20_008);
    println!("{rows} complete ordered effect streams agree");
}
