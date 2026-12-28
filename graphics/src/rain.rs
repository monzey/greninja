pub const UNIFORM_BYTES: usize = 64;
pub fn shown(reduced: bool) -> bool {
    !reduced
}

pub fn pack(
    size: [f32; 2],
    time: f32,
    pulse: f32,
    base: [f32; 4],
    hot: [f32; 4],
    cool: [f32; 4],
) -> [u8; UNIFORM_BYTES] {
    let mut bytes = [0; UNIFORM_BYTES];
    let values = [
        size[0], size[1], time, pulse, base[0], base[1], base[2], base[3], hot[0], hot[1], hot[2],
        hot[3], cool[0], cool[1], cool[2], cool[3],
    ];
    for (index, value) in values.into_iter().enumerate() {
        bytes[index * 4..index * 4 + 4].copy_from_slice(&value.to_ne_bytes());
    }
    bytes
}
