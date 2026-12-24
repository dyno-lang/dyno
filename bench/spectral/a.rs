fn a(i: usize, j: usize) -> f64 {
    1.0 / ((i + j) * (i + j + 1) / 2 + i + 1) as f64
}

fn times(v: &[f64], out: &mut [f64], flip: bool) {
    for i in 0..out.len() {
        let mut s = 0.0;
        for j in 0..v.len() {
            s += if flip { a(j, i) } else { a(i, j) } * v[j];
        }
        out[i] = s;
    }
}

fn main() {
    let n = 2500;
    let (mut u, mut v, mut t) = (vec![1.0; n], vec![0.0; n], vec![0.0; n]);
    for _ in 0..10 {
        times(&u, &mut t, false);
        times(&t, &mut v, true);
        times(&v, &mut t, false);
        times(&t, &mut u, true);
    }
    let (mut uv, mut vv) = (0.0, 0.0);
    for i in 0..n {
        uv += u[i] * v[i];
        vv += v[i] * v[i];
    }
    println!("{}", (f64::sqrt(uv / vv) * 1e9) as i64);
}
