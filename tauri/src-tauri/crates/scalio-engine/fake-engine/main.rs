//! Stands in for Real-ESRGAN in tests: same arguments, plain pixel doubling. `behaviour.txt` beside it picks a fault.

use std::fs;
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned().unwrap_or_default();
    let folder = PathBuf::from(std::env::current_exe().unwrap().parent().unwrap());
    let calls = fs::read_to_string(folder.join("calls.txt")).unwrap_or_default();
    let line = format!("{} s={} t={}\n", value("-n"), value("-s"), value("-t"));
    fs::write(folder.join("calls.txt"), format!("{calls}{line}")).unwrap();

    let behaviour = fs::read_to_string(folder.join("behaviour.txt")).unwrap_or_default();
    match behaviour.trim() {
        "no-gpu" => return eprintln!("vkCreateInstance failed -9"),
        "crash" => return eprintln!("decode image {} failed", value("-i")),
        "hang" => std::thread::sleep(std::time::Duration::from_secs(60)),
        "memory-once" if calls.is_empty() => eprintln!("vkAllocateMemory failed -2"),
        "memory" => eprintln!("vkAllocateMemory failed -2"),
        _ => {}
    }
    eprintln!("0.00%\n50.00%");
    let image = image::open(value("-i")).unwrap();
    if image.width().min(image.height()) < 10 {
        std::thread::sleep(std::time::Duration::from_secs(600)); // As the real one.
    }
    let factor = if behaviour.trim() == "wrong-size" { 2 } else { 4 };
    let big = image.resize_exact(image.width() * factor, image.height() * factor, image::imageops::FilterType::Nearest);
    big.save(value("-o")).unwrap();
    // Real-ESRGAN does this on some drivers: a good image and a failing exit code.
    std::process::exit(if behaviour.trim() == "bad-exit" { 255 } else { 0 });
}
