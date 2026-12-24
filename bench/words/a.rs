fn main() {
    let part = "the quick brown fox\njumps over  the lazy dog\n";
    let mut text = Vec::new();
    for _ in 0..2000000 {
        for c in part.bytes() {
            text.push(c);
        }
    }
    let (mut words, mut lines) = (0, 0);
    for _ in 0..5 {
        let mut inside = false;
        for &c in &text {
            if c == b'\n' {
                lines += 1;
            }
            if c == b' ' || c == b'\n' {
                inside = false;
            } else if !inside {
                inside = true;
                words += 1;
            }
        }
    }
    println!("{words} {lines}");
}
