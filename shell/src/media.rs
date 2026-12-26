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

/// Apply the player's -7° skew once per decoded cover, on both renderers.
pub fn cover_texture(side: u32, rgba: Vec<u8>) -> iced::advanced::image::Handle {
    assert!(side > 0 && rgba.len() == side as usize * side as usize * 4);
    let lean = side as f32 * crate::panel::LEAN;
    let width = side + lean.ceil() as u32;
    let mut pixels = vec![0; width as usize * side as usize * 4];
    let row = side as usize * 4;
    for (y, line) in rgba.chunks_exact(row).enumerate() {
        let shift = (side as f32 - y as f32 - 0.5) * crate::panel::LEAN;
        let start = (y * width as usize + shift.round() as usize) * 4;
        pixels[start..start + row].copy_from_slice(line);
    }
    iced::advanced::image::Handle::from_rgba(width, side, pixels)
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
    fn cover_edges_follow_the_card_without_losing_columns() {
        let iced::advanced::image::Handle::Rgba {
            width,
            height,
            pixels,
            ..
        } = cover_texture(100, vec![255; 100 * 100 * 4])
        else {
            panic!()
        };
        assert_eq!((width, height), (113, 100));
        for (y, line) in pixels.chunks_exact(width as usize * 4).enumerate() {
            let start = line.iter().position(|v| *v != 0).unwrap() / 4;
            assert_eq!(
                start,
                ((99.5 - y as f32) * crate::panel::LEAN).round() as usize
            );
            assert_eq!(line.iter().filter(|v| **v > 0).count(), 400);
        }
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
