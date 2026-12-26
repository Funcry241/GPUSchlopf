//! Ohne Dienst feste JSON-Testantworten ausgeben. Mit Kennung den Dienst lesen.
use gpuschlopf::tentakel::{status_v1, Status};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    if let Some(client) = args.next() {
        let s = status_v1(client.parse()?, args.next().map(|n| n.parse()).transpose()?)?;
        println!("{}", s.json());
        return Ok(());
    }
    let rows = [
        [0, 1, 1, 5000, 0, 2, 2, 0],
        [0, 3, 2, 5000, 0, 2, 2, 0],
        [0, 4, 3, 5000, 0, 2, 2, 0],
        [0, 1, 1, 5000, 1, 1, 0, 0],
        [0, 3, 2, 5000, 1, 1, 0, 0],
        [0, 3, 4, 5000, 2, 0, 0, 0],
        [0, 2, 5, 5000, 3, 0, 0, 1],
        [0, 4, 6, 5000, 6, 2, 2, 0],
        [0, 4, 6, 5000, 6, 0, 2, 1],
        [0, 3, 7, 5000, 4, 0, 1, 1],
        [0, 1, 1, 5000, 4, 1, 1, 1],
        [0, 1, 1, 5000, 4, 1, 0, 1],
        [0, 1, 1, 5000, 5, 1, 0, 0],
    ];
    let mut data = Vec::new();
    for (i, r) in rows.into_iter().enumerate() {
        let v = Status::decode(7, (r[4] != 0).then_some(1000 + i as u64), r)?;
        data.push(v.json());
    }
    println!("[{}]", data.join(",\n"));
    Ok(())
}
