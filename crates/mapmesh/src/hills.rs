//! Where the portolan chart draws its mountains: little hills in profile, as the charts drew ranges, on a jittered grid
//! wherever the land is mountainous (steep, or high and rough), larger where it's higher; listed north to south so nearer hills overlap
//! farther ones. One spacing per level of detail.

use crate::heights::HeightField;

/// A hill symbol: where (map pixels), how wide (map pixels), and which of the drawings (0 to 2).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hill {
    pub at: [f32; 2],
    pub size: f32,
    pub variant: u32,
}

/// Hills about `spacing` map pixels apart wherever the ground rises steeply enough, or stands high and rough.
pub fn hills(field: &HeightField, spacing: f32, seed: u32) -> Vec<Hill> {
    let columns = (field.width as f32 / spacing).floor() as u32;
    let rows = (field.height as f32 / spacing).floor() as u32;
    let mut out = Vec::new();
    for row in 0..rows {
        for column in 0..columns {
            let h = |k: u32| hash(column, row, seed.wrapping_add(k)) as f32 / u32::MAX as f32;
            let at = [(column as f32 + 0.2 + 0.6 * h(0)) * spacing, (row as f32 + 0.2 + 0.6 * h(1)) * spacing];
            let height = field.surface_at(at[0], at[1]);
            let around = [[0.5, 0.0], [-0.5, 0.0], [0.0, 0.5], [0.0, -0.5]]
                .map(|[dx, dy]| field.surface_at(at[0] + dx * spacing, at[1] + dy * spacing));
            let low = around.iter().copied().fold(height, f32::min);
            let high = around.iter().copied().fold(height, f32::max);
            let relief = high - low;
            if low <= 0.0 || !(relief > 600.0 || (height > 1500.0 && relief > 300.0)) {
                continue;
            }
            let rise = ((height - 500.0) / 3000.0).clamp(0.0, 1.0);
            out.push(Hill { at, size: spacing * (0.75 + 0.55 * rise), variant: hash(column, row, seed ^ 0x9e37) % 3 });
        }
    }
    out.sort_by(|a, b| a.at[1].total_cmp(&b.at[1]));
    out
}

fn hash(x: u32, y: u32, seed: u32) -> u32 {
    let mut h = x.wrapping_mul(0x8da6_b343) ^ y.wrapping_mul(0xd816_3841) ^ seed.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h ^ (h >> 15)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hills_stand_on_high_rough_ground_only() {
        // Plains of 100 m, with a ridge of 3,000 m peaks and valleys between x = 100 and 160.
        let (w, h) = (256, 128);
        let metres = (0..w * h)
            .map(|i| {
                let x = (i % w) as f32;
                if (100.0..160.0).contains(&x) { (1500.0 + 1500.0 * (x * 0.4).sin()) as i16 } else { 100 }
            })
            .collect();
        let field = HeightField { width: w, height: h, cell: 1.0, metres };
        let list = hills(&field, 8.0, 1);
        assert!(list.len() > 20, "{} hills", list.len());
        // On the ridge, or within half a spacing of it, where the ridge is in sight.
        assert!(list.iter().all(|hill| (96.0..=164.5).contains(&hill.at[0])), "{list:?}");
        assert!(list.windows(2).all(|w| w[0].at[1] <= w[1].at[1]), "north to south");
        assert!(list.iter().all(|hill| hill.variant < 3 && hill.size >= 6.0));
        assert_eq!(list, hills(&field, 8.0, 1));
    }
}
