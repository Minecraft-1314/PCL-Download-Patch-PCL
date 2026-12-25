use pcl_download_patch::{meta, patcher};
fn main() {
    let path = std::env::args().nth(1).expect("path");
    let img = meta::CliImage::load(&path).expect("load");
    let scan = patcher::scan(&img);
    for p in &scan.points {
        println!("{:24} {:?} code_off=0x{:X} code_len={} positions={:?}", p.name, p.state, p.code_off, p.code_len, p.positions);
    }
    println!("v1_set={} state={:?}", scan.v1_set, patcher::state_of(&scan));
}
