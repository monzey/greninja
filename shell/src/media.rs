//! MPRIS data is scoped to the visible system panel.
use std::collections::HashMap;
use zbus::{Connection, Proxy, zvariant::OwnedValue};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Player {
    pub bus: String,
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub duration: Option<i64>,
    pub position: Option<i64>,
    pub track: Option<String>,
    pub previous: bool,
    pub next: bool,
    pub toggle: bool,
    pub seek: bool,
    pub art: Option<iced::advanced::image::Handle>,
    pub cover: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    Previous,
    Toggle,
    Next,
    Seek(u8),
}

impl Player {
    pub fn progress(&self) -> Option<u8> {
        let length = self.duration.filter(|n| *n > 0)?;
        Some((self.position?.clamp(0, length) as f64 * 100. / length as f64).round() as u8)
    }
    pub fn enabled(&self, action: Transport) -> bool {
        match action {
            Transport::Previous => self.previous,
            Transport::Next => self.next,
            Transport::Toggle => self.toggle,
            Transport::Seek(_) => {
                self.seek
                    && self
                        .track
                        .as_ref()
                        .is_some_and(|id| id != "/org/mpris/MediaPlayer2/TrackList/NoTrack")
                    && self.progress().is_some()
            }
        }
    }
    async fn read(conn: &Connection, bus: &str) -> zbus::Result<Self> {
        let proxy = proxy(conn, bus).await?;
        let playing = proxy.get_property::<String>("PlaybackStatus").await? == "Playing";
        let meta: HashMap<String, OwnedValue> = proxy.get_property("Metadata").await?;
        let field = |key: &str| {
            meta.get(key)
                .and_then(|v| <&str>::try_from(v).ok())
                .map(str::to_owned)
        };
        let control = proxy
            .get_property::<bool>("CanControl")
            .await
            .unwrap_or(false);
        Ok(Self {
            art: None,
            bus: bus.into(),
            playing,
            title: field("xesam:title").unwrap_or_else(|| "Titre inconnu".into()),
            artist: meta
                .get("xesam:artist")
                .and_then(|v| v.try_clone().ok())
                .and_then(|v| Vec::<String>::try_from(v).ok())
                .unwrap_or_default()
                .join(", "),
            cover: field("mpris:artUrl")
                .and_then(|url| url.strip_prefix("file://").and_then(decode_local_path)),
            track: meta
                .get("mpris:trackid")
                .and_then(|v| <&zbus::zvariant::ObjectPath>::try_from(v).ok())
                .map(ToString::to_string),
            duration: meta
                .get("mpris:length")
                .and_then(|v| i64::try_from(v).ok())
                .filter(|n| *n > 0),
            position: proxy
                .get_property::<i64>("Position")
                .await
                .ok()
                .filter(|n| *n >= 0),
            previous: control && proxy.get_property("CanGoPrevious").await.unwrap_or(false),
            next: control && proxy.get_property("CanGoNext").await.unwrap_or(false),
            toggle: control
                && proxy
                    .get_property(if playing { "CanPause" } else { "CanPlay" })
                    .await
                    .unwrap_or(false),
            seek: control && proxy.get_property("CanSeek").await.unwrap_or(false),
        })
    }
    pub async fn current(conn: &Connection) -> Option<Self> {
        let names = zbus::fdo::DBusProxy::new(conn)
            .await
            .ok()?
            .list_names()
            .await
            .ok()?;
        let mut fallback = None;
        for name in names
            .iter()
            .filter(|n| n.starts_with("org.mpris.MediaPlayer2."))
        {
            if let Ok(player) = Self::read(conn, name.as_str()).await {
                if player.playing {
                    return Some(player);
                }
                fallback.get_or_insert(player);
            }
        }
        fallback
    }
    pub async fn send(&self, action: Transport) -> zbus::Result<()> {
        if !self.enabled(action) {
            return Ok(());
        }
        let conn = Connection::session().await?;
        let player = proxy(&conn, &self.bus).await?;
        let method = match action {
            Transport::Previous => "Previous",
            Transport::Next => "Next",
            Transport::Toggle => "PlayPause",
            Transport::Seek(percent) => {
                if let (Some(track), Some(length)) = (&self.track, self.duration) {
                    let path = zbus::zvariant::ObjectPath::try_from(track.as_str())?;
                    let position = length.saturating_mul(percent.min(100) as i64) / 100;
                    player
                        .call::<_, _, ()>("SetPosition", &(path, position))
                        .await?;
                }
                return Ok(());
            }
        };
        player.call(method, &()).await
    }
}
async fn proxy<'a>(conn: &'a Connection, bus: &'a str) -> zbus::Result<Proxy<'a>> {
    Proxy::new(
        conn,
        bus,
        "/org/mpris/MediaPlayer2",
        "org.mpris.MediaPlayer2.Player",
    )
    .await
}

/// Local artwork only. Bound the decoded allocation independently of the file size.
pub fn load_cover(path: &str) -> Option<iced::advanced::image::Handle> {
    let path = std::path::Path::new(path);
    if !path.is_absolute() || !path.metadata().ok()?.is_file() {
        return None;
    }
    let mut decoder = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).ok()?));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let mut pixels = vec![
        0;
        reader
            .output_buffer_size()
            .filter(|n| *n <= 16 * 1024 * 1024)?
    ];
    let info = reader.next_frame(&mut pixels).ok()?;
    pixels.truncate(info.buffer_size());
    let mut rgba = match info.color_type {
        png::ColorType::Rgba => pixels,
        png::ColorType::Rgb => pixels
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|rgb| [rgb[0], rgb[1], rgb[2], 255])
            .collect(),
        _ => return None,
    };
    // Crop before handing the texture to Iced so wide covers cannot
    // extend over the player controls on the software backend.
    let side = info.width.min(info.height);
    let x = (info.width - side) / 2;
    let y = (info.height - side) / 2;
    let stride = info.width as usize * 4;
    let row_len = side as usize * 4;
    for row in 0..side as usize {
        let start = (y as usize + row) * stride + x as usize * 4;
        rgba.copy_within(start..start + row_len, row * row_len);
    }
    rgba.truncate(side as usize * row_len);
    Some(cover_texture(side, rgba))
}

/// Garde la pochette droite (ratio 1:1, zéro cisaillement) et découpe uniquement
/// ses bords en parallélogramme -7° avec anticrénelage SDF analytique.
pub fn cover_texture(side: u32, rgba: Vec<u8>) -> iced::advanced::image::Handle {
    assert!(side > 0 && rgba.len() == side as usize * side as usize * 4);
    const COS7: f32 = 0.992_546_14;
    let height = side;
    let width = side + (side as f32 * crate::panel::LEAN).ceil() as u32;
    let scale = side as f32 / width as f32;
    let y_off = (side as f32 - height as f32 * scale) * 0.5;
    let mut pixels = vec![0u8; width as usize * height as usize * 4];
    let side_i = side as isize;
    let side_u = side as usize;
    let sample = |fx: f32, fy: f32, ch: usize| -> f32 {
        let x0 = (fx.floor() as isize).clamp(0, side_i - 1) as usize;
        let y0 = (fy.floor() as isize).clamp(0, side_i - 1) as usize;
        let x1 = (x0 + 1).min(side_u - 1);
        let y1 = (y0 + 1).min(side_u - 1);
        let tx = (fx - x0 as f32).clamp(0.0, 1.0);
        let ty = (fy - y0 as f32).clamp(0.0, 1.0);
        let at = |xx: usize, yy: usize| rgba[(yy * side_u + xx) * 4 + ch] as f32;
        let top = at(x0, y0) * (1.0 - tx) + at(x1, y0) * tx;
        let bot = at(x0, y1) * (1.0 - tx) + at(x1, y1) * tx;
        top * (1.0 - ty) + bot * ty
    };

    for y in 0..height {
        let py = y as f32 + 0.5;
        let left = (height as f32 - py) * crate::panel::LEAN;
        let right = width as f32 - py * crate::panel::LEAN;
        let src_y = y_off + py * scale - 0.5;
        for x in 0..width {
            let px = x as f32 + 0.5;
            let d = (left - px).max(px - right) * COS7;
            let cov = (0.5 - d).clamp(0.0, 1.0);
            if cov <= 0.0 {
                continue;
            }
            let src_x = px * scale - 0.5;
            let dst = (y as usize * width as usize + x as usize) * 4;
            pixels[dst] = sample(src_x, src_y, 0).round() as u8;
            pixels[dst + 1] = sample(src_x, src_y, 1).round() as u8;
            pixels[dst + 2] = sample(src_x, src_y, 2).round() as u8;
            pixels[dst + 3] = (sample(src_x, src_y, 3) * cov).round() as u8;
        }
    }
    iced::advanced::image::Handle::from_rgba(width, height, pixels)
}

fn decode_local_path(uri: &str) -> Option<String> {
    let mut bytes = uri.bytes();
    let mut path = Vec::with_capacity(uri.len());
    while let Some(byte) = bytes.next() {
        path.push(if byte == b'%' {
            let high = char::from(bytes.next()?).to_digit(16)?;
            let low = char::from(bytes.next()?).to_digit(16)?;
            (high * 16 + low) as u8
        } else {
            byte
        });
    }
    let path = String::from_utf8(path).ok()?;
    path.starts_with('/').then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cover_keeps_artwork_upright_inside_skewed_mask() {
        // Une bande verticale rouge au centre de la source doit rester strictement verticale
        // (non diagonalisée) tandis que le masque extérieur suit la pente -7°.
        let side = 100usize;
        let mut src = vec![0u8; side * side * 4];
        for y in 0..side {
            for x in 0..side {
                let i = (y * side + x) * 4;
                src[i] = if (48..52).contains(&x) { 255 } else { 20 };
                src[i + 1] = 40;
                src[i + 2] = 60;
                src[i + 3] = 255;
            }
        }
        let iced::advanced::image::Handle::Rgba {
            width,
            height,
            pixels,
            ..
        } = cover_texture(side as u32, src)
        else {
            panic!()
        };
        assert_eq!((width, height), (113, 100));
        // Bords gauche/droite découpés à -7°
        for (y, line) in pixels.chunks_exact(width as usize * 4).enumerate() {
            let py = y as f32 + 0.5;
            let expected_left = ((height as f32 - py) * crate::panel::LEAN).round() as usize;
            let start = line
                .as_chunks::<4>()
                .0
                .iter()
                .position(|px| px[3] >= 128)
                .unwrap();
            assert!(
                start.abs_diff(expected_left) <= 1,
                "row {y}: start={start}, expected={expected_left}"
            );
        }
        // La bande verticale rouge reste au même x en haut et en bas (aucun cisaillement).
        let red_center = |row: usize| {
            let line = &pixels[row * width as usize * 4..(row + 1) * width as usize * 4];
            let xs: Vec<usize> = line
                .as_chunks::<4>()
                .0
                .iter()
                .enumerate()
                .filter(|(_, px)| px[0] > 200)
                .map(|(x, _)| x)
                .collect();
            assert!(!xs.is_empty(), "bande rouge absente ligne {row}");
            (xs.first().unwrap() + xs.last().unwrap()) / 2
        };
        assert_eq!(red_center(10), red_center(90));
    }

    #[test]
    fn artwork_uses_local_paths() {
        assert_eq!(
            decode_local_path("/tmp/%C3%89t%C3%A9%20A+B.png").as_deref(),
            Some("/tmp/Été A+B.png")
        );
        assert_eq!(decode_local_path("example.org/picture.png"), None);
        assert_eq!(decode_local_path("/path/%"), None);
    }
}
