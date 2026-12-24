mod hw32;
use hw32::*;

fn main() {
    let start = now();
    let length = seam_length() * 10.0;
    let mut torch = false;
    let mut flowing: Option<f64> = None;
    let mut low: Option<f64> = None;
    let mut dark: Option<f64> = None; // torch on without an arc since
    set_torch(false);
    set_torch_speed(0.0);
    set_gas_valve(true);

    while now() - start < 60.0 {
        let t = now();
        if torch_position() >= length - 0.05 {
            break;
        }
        if gas_flow() >= 8.0 {
            flowing.get_or_insert(t);
            low = None;
        } else {
            flowing = None;
            low.get_or_insert(t);
        }
        let curtain = curtain_closed();
        let arc = arc_burning();

        if torch {
            if !curtain || low.map_or(false, |l| t - l > 0.2) {
                torch = false;
                dark = None;
                set_torch_speed(0.0);
                set_torch(false);
            } else if arc {
                dark = None;
            } else {
                let d = *dark.get_or_insert(t);
                if t - d > 0.99 {
                    break;
                }
            }
        } else if curtain && flowing.map_or(false, |f| t - f >= 1.05) {
            torch = true;
            dark = Some(t);
            set_torch(true);
        }
        set_torch_speed(if torch && arc { 5.0 } else { 0.0 });
        sleep(0.01);
    }
    set_torch_speed(0.0);
    set_torch(false);
    let off = now();
    while now() - off < 2.1 {
        sleep(0.01);
    }
    set_gas_valve(false);
}
