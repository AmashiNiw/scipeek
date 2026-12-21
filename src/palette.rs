#[derive(clap::ValueEnum, Clone, Copy, Debug, PartialEq)]
pub enum Palette {
    Ember,
    Viridis,
    Inferno,
    Gray,
}
impl Palette {
    pub fn next(self) -> Self {
        match self {
            Self::Ember => Self::Viridis,
            Self::Viridis => Self::Inferno,
            Self::Inferno => Self::Gray,
            Self::Gray => Self::Ember,
        }
    }
    pub fn rgb(self, t: f64) -> [u8; 3] {
        if !t.is_finite() {
            return [50, 220, 210];
        }
        let stops: &[[u8; 3]] = match self {
            Self::Gray => &[[0; 3], [255; 3]],
            Self::Ember => &[
                [20, 17, 31],
                [65, 45, 114],
                [150, 61, 129],
                [241, 105, 83],
                [255, 232, 159],
            ],
            Self::Viridis => &VIRIDIS,
            Self::Inferno => &INFERNO,
        };
        let u = t.clamp(0., 1.) * (stops.len() - 1) as f64;
        let i = (u as usize).min(stops.len() - 2);
        std::array::from_fn(|k| {
            let a = stops[i][k] as f64;
            (a + (u - i as f64) * (stops[i + 1][k] as f64 - a)).round() as u8
        })
    }
}

// Viridis and Inferno by Nathaniel J. Smith and Stefan van der Walt (CC0).
const VIRIDIS: [[u8; 3]; 33] = [
    [68, 1, 84],
    [71, 13, 96],
    [72, 24, 106],
    [72, 35, 116],
    [71, 45, 123],
    [69, 55, 129],
    [66, 64, 134],
    [62, 73, 137],
    [59, 82, 139],
    [55, 91, 141],
    [51, 99, 141],
    [47, 107, 142],
    [44, 114, 142],
    [41, 122, 142],
    [38, 130, 142],
    [35, 137, 142],
    [33, 145, 140],
    [31, 152, 139],
    [31, 160, 136],
    [34, 167, 133],
    [40, 174, 128],
    [50, 182, 122],
    [63, 188, 115],
    [78, 195, 107],
    [94, 201, 98],
    [112, 207, 87],
    [132, 212, 75],
    [152, 216, 62],
    [173, 220, 48],
    [194, 223, 35],
    [216, 226, 25],
    [236, 229, 27],
    [253, 231, 37],
];
const INFERNO: [[u8; 3]; 33] = [
    [0, 0, 4],
    [4, 3, 18],
    [11, 7, 36],
    [21, 11, 55],
    [33, 12, 74],
    [47, 10, 91],
    [61, 9, 101],
    [74, 12, 107],
    [87, 16, 110],
    [100, 21, 110],
    [113, 25, 110],
    [125, 30, 109],
    [138, 34, 106],
    [151, 39, 102],
    [163, 44, 97],
    [176, 49, 91],
    [188, 55, 84],
    [199, 62, 76],
    [210, 70, 68],
    [219, 80, 59],
    [228, 90, 49],
    [235, 102, 40],
    [241, 115, 29],
    [246, 128, 19],
    [249, 142, 9],
    [251, 157, 7],
    [252, 172, 17],
    [251, 188, 33],
    [249, 203, 53],
    [245, 219, 76],
    [242, 234, 105],
    [243, 246, 138],
    [252, 255, 164],
];

// Compare the closest xterm colour cube entry with the closest grey.
// Entries 0..16 depend on the user's terminal theme.
pub fn indexed(rgb: [u8; 3]) -> u8 {
    const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
    let cube = rgb.map(|v| (0..6).min_by_key(|&i| LEVELS[i].abs_diff(v)).unwrap());
    let mean = rgb.map(i32::from).iter().sum::<i32>() / 3;
    let grey = ((mean - 8 + 5) / 10).clamp(0, 23) as u8;
    let distance = |other: [u8; 3]| {
        rgb.iter()
            .zip(other)
            .map(|(&a, b)| i32::from(a.abs_diff(b)).pow(2))
            .sum::<i32>()
    };
    if distance([8 + 10 * grey; 3]) < distance(cube.map(|i| LEVELS[i])) {
        232 + grey
    } else {
        (16 + 36 * cube[0] + 6 * cube[1] + cube[2]) as u8
    }
}
