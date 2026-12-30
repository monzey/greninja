use greninja_tokens::veil;
use iced::Size;

/// Trame halftone 6 px partagée par tous les panneaux (repli logiciel du shader `Veil`).
/// Mise en cache par dimensions logiques pour éviter toute régénération CPU.
pub fn halftone_dots(size: Size) -> iced::advanced::image::Handle {
    static CACHE: std::sync::Mutex<Vec<(u32, u32, iced::advanced::image::Handle)>> =
        std::sync::Mutex::new(Vec::new());
    let width = size.width.ceil().max(1.) as u32;
    let height = size.height.ceil().max(1.) as u32;
    if let Ok(guard) = CACHE.lock()
        && let Some((_, _, handle)) = guard.iter().find(|(w, h, _)| *w == width && *h == height)
    {
        return handle.clone();
    }
    let length = (size.width * veil::DOTS_SIN25 + size.height * veil::DOTS_COS25).max(1.);
    let w = width as usize;
    let h = height as usize;
    let mut pixels = vec![0; 4 * w * h];
    for y in (3..h).step_by(6) {
        for x in (3..w).step_by(6) {
            let t = (x as f32 * veil::DOTS_SIN25 + (size.height - y as f32) * veil::DOTS_COS25)
                / length;
            let mask = if t < veil::DOTS_SPLIT {
                1. - t / veil::DOTS_SPLIT
            } else {
                (t - veil::DOTS_SPLIT) / (1. - veil::DOTS_SPLIT)
            }
            .clamp(0., 1.);
            let a = (mask * veil::DOTS_ALPHA * 255.) as u8;
            for i in [y - 1, y] {
                for j in [x - 1, x] {
                    let offset = 4 * (i * w + j);
                    pixels[offset..offset + 3].copy_from_slice(&veil::DOTS_RGB);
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
        guard.push((width, height, handle.clone()));
    }
    handle
}
