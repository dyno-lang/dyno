struct Particle {
    x: f64, y: f64, z: f64, vx: f64, vy: f64, vz: f64,
    mass: f64, radius: f64, charge: f64, heat: f64, age: f64, spin: f64,
}

fn main() {
    let n = 1000000usize;
    let mut ps = Vec::with_capacity(n);
    for i in 0..n {
        let k = i as f64;
        ps.push(Particle {
            x: k, y: k, z: k, vx: 1.0, vy: k * 0.5, vz: 2.0,
            mass: 1.0, radius: 1.0, charge: 0.0, heat: 20.0, age: 0.0, spin: 0.0,
        });
    }
    let dt = 0.01;
    for _ in 0..100 {
        for p in ps.iter_mut() {
            p.vy -= 9.81 * dt;
            p.y += p.vy * dt;
        }
    }
    let mut sum: f64 = ps.iter().map(|p| p.y).sum();
    // read one whole particle, so that no field can be optimised away
    let q = &ps[n / 2];
    sum += q.x + q.y + q.z + q.vx + q.vy + q.vz + q.mass + q.radius + q.charge + q.heat + q.age + q.spin;
    println!("{}", sum as i64);
}
