//! Draws the application icon: a mouse that fills up with the battery level.
//!
//! Also used by `build.rs`, so it depends on nothing else.

pub struct Image {
    pub size: u32,
    /// Rows from top to bottom, four bytes per pixel, not premultiplied.
    pub rgba: Vec<u8>,
}

const LIGHT: [f32; 3] = [235.0, 238.0, 245.0];
const GRAY: [f32; 3] = [130.0, 135.0, 145.0];
const AMBER: [f32; 3] = [255.0, 176.0, 32.0];
const RED: [f32; 3] = [255.0, 80.0, 70.0];
const GREEN: [f32; 3] = [90.0, 210.0, 120.0];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look {
    App,
    Disconnected,
    /// Connected, with no battery reading yet.
    Unknown,
    Battery {
        percent: u8,
        charging: bool,
        low: bool,
    },
}

pub fn draw(size: u32, look: Look) -> Image {
    let (outline, fill, level) = match look {
        Look::App => (LIGHT, AMBER, 0.55),
        Look::Disconnected => (GRAY, GRAY, 0.0),
        Look::Unknown => (LIGHT, LIGHT, 0.0),
        Look::Battery { percent, charging, low } => {
            let fill = match (charging, low) {
                (true, _) => GREEN,
                (_, true) => RED,
                _ => AMBER,
            };
            (LIGHT, fill, f32::from(percent.min(100)) / 100.0)
        }
    };
    let pixel = 1.0 / size as f32;
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let (x, y) = ((x as f32 + 0.5) * pixel, (y as f32 + 0.5) * pixel);
            // How much of the pixel is inside a shape, from its distance to the edge.
            let cover = |distance: f32| (0.5 - distance / pixel).clamp(0.0, 1.0);
            let body = cover(capsule(x, y, 0.32, 0.48));
            let inside = cover(capsule(x, y, 0.23, 0.39));
            let wheel = cover(capsule(x, y + 0.2, 0.035, 0.09));
            let filled = inside * cover(0.89 - 0.78 * level - y);
            let line = (body - inside).max(wheel);
            let alpha = line.max(filled);
            for channel in 0..3 {
                rgba.push((fill[channel] + (outline[channel] - fill[channel]) * line) as u8);
            }
            rgba.push((alpha * 255.0) as u8);
        }
    }
    Image { size, rgba }
}

/// Signed distance to an upright capsule in the middle of the unit square.
fn capsule(x: f32, y: f32, half_width: f32, half_height: f32) -> f32 {
    let (x, y) = ((x - 0.5).abs(), (y - 0.5).abs());
    let above = (y - (half_height - half_width)).max(0.0);
    x.hypot(above) - half_width
}

/// The image as an icon resource: a bitmap header, the pixels from bottom to top as BGRA,
/// and an empty transparency mask.
pub fn to_resource(image: &Image) -> Vec<u8> {
    let size = image.size;
    let mask = (size.div_ceil(32) * 4 * size) as usize;
    let mut bytes = Vec::with_capacity(40 + image.rgba.len() + mask);
    for field in [40, size, size * 2, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
        bytes.extend(field.to_le_bytes());
    }
    for row in image.rgba.chunks_exact(size as usize * 4).rev() {
        for pixel in row.as_chunks::<4>().0 {
            bytes.extend([pixel[2], pixel[1], pixel[0], pixel[3]]);
        }
    }
    bytes.resize(bytes.len() + mask, 0);
    bytes
}
