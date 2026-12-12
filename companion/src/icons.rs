use bandtotp_core::icons::{PIXELS, SIDE};
use base64::Engine;

#[path = "../../watch/bandtotp/src/brand.rs"]
pub(crate) mod brand;

pub(crate) fn icon(issuer: &str) -> Option<&'static [u8]> {
    let alias = brand::lookup(issuer)
        .logo_path
        .and_then(|path| std::str::from_utf8(path).ok())
        .and_then(|path| path.strip_suffix(".bin\0"));
    if alias == Some("rainyun") {
        return Some(include_bytes!("../rainyun.png"));
    }
    let direct = brand::issuer_host(issuer.trim())
        .and_then(|host| {
            let mut labels = host.split('.');
            let first = labels.next()?;
            if first.eq_ignore_ascii_case("www") {
                labels.next()
            } else {
                Some(first)
            }
        })
        .unwrap_or(issuer);
    let normalized: String = direct
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|letter| letter.to_ascii_lowercase())
        .collect();
    let alias = match alias {
        Some("firefox-browser") => Some("firefox"),
        Some("digital-ocean") => Some("digitalocean"),
        Some("stack-overflow") => Some("stackoverflow"),
        Some("wikipedia-w") => Some("wikipedia"),
        Some("x-twitter") => Some("twitter"),
        other => other,
    };
    let mut data = &include_bytes!("../stratum-icons.bin")[4..];
    let mut direct_match = None;
    while let [name_len, low, high, rest @ ..] = data {
        let (name, rest) = rest.split_at(usize::from(*name_len));
        let (png, rest) = rest.split_at(usize::from(u16::from_le_bytes([*low, *high])));
        if alias.is_some_and(|alias| alias.as_bytes() == name) {
            return Some(png);
        }
        if name
            .iter()
            .copied()
            .filter(u8::is_ascii_alphanumeric)
            .eq(normalized.bytes())
        {
            direct_match = Some(png);
        }
        data = rest;
    }
    direct_match
}

pub(crate) fn data_url(png: &[u8]) -> String {
    format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(png)
    )
}

pub(crate) fn pixels(png: &[u8]) -> Option<Vec<u8>> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(png))
        .read_info()
        .ok()?;
    let mut pixels = vec![0; PIXELS];
    let info = reader.next_frame(&mut pixels).ok()?;
    if (info.width, info.height, info.color_type, info.bit_depth)
        != (
            SIDE as u32,
            SIDE as u32,
            png::ColorType::Rgba,
            png::BitDepth::Eight,
        )
    {
        return None;
    }
    for pixel in pixels.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    Some(pixels)
}
