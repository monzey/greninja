use iced::Size;
pub fn halftone_dots(size: Size) -> iced::advanced::image::Handle {
    dots_texture(false, size)
}

/// The prototype masks a six-pixel dot pattern with a CSS linear gradient.
/// Keep the resulting textures globally per `(edge, width, height)` so
/// alternating between Espaces and Système never stalls on CPU regeneration.
pub fn dots_texture(top: bool, size: Size) -> iced::advanced::image::Handle {
    static CACHE: std::sync::Mutex<Vec<(bool, u32, u32, iced::advanced::image::Handle)>> =
        std::sync::Mutex::new(Vec::new());
    let width = size.width.ceil().max(1.) as u32;
    let height = size.height.ceil().max(1.) as u32;
    if let Ok(guard) = CACHE.lock()
        && let Some((_, _, _, handle)) = guard
            .iter()
            .find(|(kind, w, h, _)| *kind == top && *w == width && *h == height)
    {
        return handle.clone();
    }
    let (angle, color, opacity) = match top {
        false => (25_f32, [0x7a, 0xce, 0xe8], 43.),
        true => (65_f32, [0x91, 0xda, 0xff], 47.),
    };
    let (dx, dy) = angle.to_radians().sin_cos();
    let length = size.width * dx + size.height * dy;
    let w = width as usize;
    let h = height as usize;
    let mut pixels = vec![0; 4 * w * h];
    for y in (3..h).step_by(6) {
        for x in (3..w).step_by(6) {
            let t = (x as f32 * dx + (size.height - y as f32) * dy) / length;
            let mask = match top {
                true => (1. - t / 0.56).max(0.),
                false if t < 0.55 => 1. - t / 0.55,
                false => (t - 0.55) / 0.45,
            };
            let a = (mask * opacity * 0.785) as u8;
            for i in [y - 1, y] {
                for j in [x - 1, x] {
                    let offset = 4 * (i * w + j);
                    pixels[offset..offset + 3].copy_from_slice(&color);
                    pixels[offset + 3] = a;
                }
            }
        }
    }
    let handle = iced::advanced::image::Handle::from_rgba(width, height, pixels);
    if let Ok(mut guard) = CACHE.lock() {
        if guard.len() >= 8 {
            guard.remove(0);
        }
        guard.push((top, width, height, handle.clone()));
    }
    handle
}
