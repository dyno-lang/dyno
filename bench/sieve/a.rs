fn main() {
    let n = 50000000usize;
    let mut gone = vec![false; n + 1];
    let mut i = 2;
    while i * i <= n {
        if !gone[i] {
            let mut j = i * i;
            while j <= n {
                gone[j] = true;
                j += i;
            }
        }
        i += 1;
    }
    println!("{}", gone[2..].iter().filter(|g| !**g).count());
}
