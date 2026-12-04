// cargo run -p ps-core --example render -- <file|--text "..."> <out.png>
use ps_api::{JobOptions, Kind};
fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let t = std::time::Instant::now();
    let (r, info) = if a[1] == "--text" {
        let o = JobOptions { kind: Kind::Text, text: a[2].replace("\\n", "\n"), ..Default::default() };
        (ps_core::render(None, &o, 0)?, String::from("text"))
    } else {
        let data = std::fs::read(&a[1])?;
        let l = ps_core::load::load(&a[1], &data, 1)?;
        let info = format!("{} {:?} {:?} content={:?}", l.format, l.size(), l.detected, l.content);
        let o = JobOptions { kind: Kind::File, ..Default::default() };
        (ps_core::render(Some(&l), &o, 0)?, info)
    };
    std::fs::write(a.last().unwrap(), r.bitmap.to_png()?)?;
    println!("{info} -> {}x{} payload={}B warn={:?} in {:?}", r.bitmap.width, r.bitmap.height, r.payload.len(), r.warnings, t.elapsed());
    Ok(())
}
