const N: usize = 10;

fn main() {
    let mut perm1 = [0usize; N];
    let mut perm = [0usize; N];
    let mut count = [0usize; N];
    let (mut best, mut sum, mut sign, mut r) = (0, 0i64, 1i64, N);
    for i in 0..N {
        perm1[i] = i;
    }
    loop {
        while r != 1 {
            count[r - 1] = r;
            r -= 1;
        }
        perm = perm1;
        let mut flips = 0;
        while perm[0] != 0 {
            let (mut i, mut j) = (0, perm[0]);
            while i < j {
                perm.swap(i, j);
                i += 1;
                j -= 1;
            }
            flips += 1;
        }
        best = best.max(flips);
        sum += sign * flips;
        sign = -sign;
        loop {
            if r == N {
                println!("{sum} {best}");
                return;
            }
            let first = perm1[0];
            for i in 0..r {
                perm1[i] = perm1[i + 1];
            }
            perm1[r] = first;
            count[r] -= 1;
            if count[r] > 0 {
                break;
            }
            r += 1;
        }
    }
}
