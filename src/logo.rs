//! Periodic-table cell for Zinc, on the same 32-unit grid as Radon and Iridium.
pub fn rasterize(size: u32) -> Vec<u8> {
    let mut pixels = Vec::new();
    for y in 0..size {
        for x in 0..size {
            let mut sum = [0u32; 3];
            let mut alpha = 0;
            for dy in 0..4 {
                for dx in 0..4 {
                    let u = (x as f32 + (dx as f32 + 0.5) / 4.) * 32. / size as f32;
                    let v = (y as f32 + (dy as f32 + 0.5) / 4.) * 32. / size as f32;
                    if ((u - 16.).abs() - 12.).max(0.).powi(2)
                        + ((v - 16.).abs() - 12.).max(0.).powi(2)
                        > 9.
                    {
                        continue;
                    }
                    let digit = if size >= 24 && (4.0..9.).contains(&v) && (5.0..12.).contains(&u) {
                        let row =
                            [0b1110111, 0b0010101, 0b1110101, 0b0010101, 0b1110111][v as usize - 4];
                        row & (1 << (11 - u as usize)) != 0
                    } else {
                        false
                    };
                    let v = if size < 24 { v + 3. } else { v };
                    let z = (5.0..16.).contains(&u)
                        && (12.0..26.).contains(&v)
                        && (v < 14.5 || v > 23.5 || (u + 0.79 * (v - 19.) - 10.5).abs() < 1.75);
                    let n = (18.0..27.5).contains(&u)
                        && (16.0..26.).contains(&v)
                        && (u < 20.6 || u > 24.9 || v < 18.5)
                        && !(u > 25.4 && v < 18. && u - v > 9.2);
                    let c = if z || n {
                        [255, 255, 255]
                    } else if digit {
                        [169, 200, 255]
                    } else {
                        [32, 78, 173]
                    };
                    for i in 0..3 {
                        sum[i] += c[i]
                    }
                    alpha += 1;
                }
            }
            pixels.extend(sum.map(|a| (a / alpha.max(1)) as u8));
            pixels.push((alpha * 255 / 16) as u8);
        }
    }
    pixels
}
