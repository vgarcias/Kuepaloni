//! Conversión de una imagen WebP o AVIF a PNG.

use std::path::{Path, PathBuf};

use image::DynamicImage;

/// Formatos de entrada que sabemos convertir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Input {
    WebP,
    Avif,
}

/// Reconoce el formato por el contenido del archivo, no por su extensión.
fn detect(data: &[u8]) -> Option<Input> {
    if data.len() >= 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        return Some(Input::WebP);
    }
    if is_avif(data) {
        return Some(Input::Avif);
    }
    None
}

/// Un AVIF empieza con una caja `ftyp` cuya marca principal o alguna compatible
/// es `avif` (imagen fija) o `avis` (secuencia).
fn is_avif(data: &[u8]) -> bool {
    if data.len() < 16 || &data[4..8] != b"ftyp" {
        return false;
    }
    let size = u32::from_be_bytes([data[0], data[1], data[2], data[3]]) as usize;
    let end = size.clamp(16, data.len());
    // Marca principal en 8..12; versión menor en 12..16; marcas compatibles después.
    std::iter::once(&data[8..12])
        .chain(data[16..end].as_chunks::<4>().0.iter().map(|c| &c[..]))
        .any(|brand| brand == b"avif" || brand == b"avis")
}

/// Elige un nombre libre para el PNG: `foto.png`, o `foto (2).png`, `foto (3).png`...
/// si ya existe un archivo con ese nombre, para no sobrescribir nada.
pub fn png_path_for(src: &Path) -> PathBuf {
    let dir = src.parent().map(Path::to_path_buf).unwrap_or_default();
    let stem = src
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "imagen".to_string());
    let first = dir.join(format!("{stem}.png"));
    if !first.exists() {
        return first;
    }
    let mut n = 2;
    loop {
        let candidate = dir.join(format!("{stem} ({n}).png"));
        if !candidate.exists() {
            return candidate;
        }
        n += 1;
    }
}

fn decode_webp(data: &[u8]) -> Result<DynamicImage, String> {
    image::load_from_memory_with_format(data, image::ImageFormat::WebP)
        .map_err(|_| "La imagen WebP está dañada o no es compatible.".to_string())
}

fn decode_avif(data: &[u8]) -> Result<DynamicImage, String> {
    const DAMAGED: &str = "La imagen AVIF está dañada o no es compatible.";
    let decoded = avif_decode::Decoder::from_avif(data)
        .and_then(|d| d.to_image())
        .map_err(|_| DAMAGED.to_string())?;

    // Copia los píxeles (sin relleno entre filas) a un búfer de `image`.
    macro_rules! to_dynamic {
        ($img:expr, $buf:ty, $variant:ident) => {{
            let (pixels, w, h) = $img.into_contiguous_buf();
            let flat = bytemuck::cast_slice(&pixels).to_vec();
            <$buf>::from_raw(w as u32, h as u32, flat).map(DynamicImage::$variant)
        }};
    }
    use avif_decode::Image as A;
    let img = match decoded {
        A::Rgb8(i) => to_dynamic!(i, image::RgbImage, ImageRgb8),
        A::Rgba8(i) => to_dynamic!(i, image::RgbaImage, ImageRgba8),
        A::Gray8(i) => to_dynamic!(i, image::GrayImage, ImageLuma8),
        A::Rgb16(i) => to_dynamic!(i, image::ImageBuffer<image::Rgb<u16>, Vec<u16>>, ImageRgb16),
        A::Rgba16(i) => to_dynamic!(i, image::ImageBuffer<image::Rgba<u16>, Vec<u16>>, ImageRgba16),
        A::Gray16(i) => to_dynamic!(i, image::ImageBuffer<image::Luma<u16>, Vec<u16>>, ImageLuma16),
    };
    img.ok_or_else(|| DAMAGED.to_string())
}

/// Convierte `src` (WebP o AVIF) a PNG en la misma carpeta. El original se conserva.
/// Devuelve la ruta del PNG creado o un mensaje de error en español.
pub fn convert_to_png(src: &Path) -> Result<PathBuf, String> {
    if !src.is_file() {
        return Err("No se encontró el archivo.".to_string());
    }
    let data = std::fs::read(src).map_err(|e| format!("No se pudo abrir el archivo: {e}"))?;
    let img = match detect(&data) {
        Some(Input::WebP) => decode_webp(&data)?,
        Some(Input::Avif) => decode_avif(&data)?,
        None => return Err("El archivo no es una imagen WebP ni AVIF.".to_string()),
    };

    let dst = png_path_for(src);
    // Se escribe primero a un archivo temporal y luego se renombra, para no dejar
    // un PNG a medias si algo falla.
    let tmp = dst.with_extension("png.partial");
    let result = img
        .save_with_format(&tmp, image::ImageFormat::Png)
        .map_err(|e| format!("No se pudo guardar el PNG: {e}"))
        .and_then(|_| {
            std::fs::rename(&tmp, &dst).map_err(|e| format!("No se pudo guardar el PNG: {e}"))
        });
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result.map(|_| dst)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("kuepaloni-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
    }

    #[test]
    fn converts_webp_and_keeps_original() {
        let dir = temp_dir("webp");
        let src = dir.join("prueba.webp");
        let img = image::RgbaImage::from_fn(8, 6, |x, y| image::Rgba([x as u8 * 30, y as u8 * 40, 200, 255]));
        img.save_with_format(&src, image::ImageFormat::WebP).unwrap();

        let out = convert_to_png(&src).unwrap();
        assert_eq!(out, dir.join("prueba.png"));
        assert!(src.exists(), "el original debe conservarse");
        let back = image::open(&out).unwrap().to_rgba8();
        assert_eq!(back.dimensions(), (8, 6));
        assert_eq!(back.get_pixel(3, 2), img.get_pixel(3, 2));

        // Una segunda conversión no sobrescribe: crea "prueba (2).png".
        let out2 = convert_to_png(&src).unwrap();
        assert_eq!(out2, dir.join("prueba (2).png"));

        // Un archivo que no es WebP ni AVIF se rechaza.
        let fake = dir.join("falso.webp");
        std::fs::write(&fake, b"hola").unwrap();
        assert!(convert_to_png(&fake).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn converts_avif_and_keeps_original() {
        let dir = temp_dir("avif");
        let src = dir.join("foto.avif");
        std::fs::copy(fixture("opaca.avif"), &src).unwrap();

        let out = convert_to_png(&src).unwrap();
        assert_eq!(out, dir.join("foto.png"));
        assert!(src.exists(), "el original debe conservarse");
        let back = image::open(&out).unwrap();
        assert_eq!((back.width(), back.height()), (64, 48));

        // Un archivo con extensión .avif que no es AVIF se rechaza.
        let fake = dir.join("falso.avif");
        std::fs::write(&fake, b"hola, no soy una imagen").unwrap();
        assert!(convert_to_png(&fake).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn avif_keeps_transparency() {
        let dir = temp_dir("avif-alpha");
        let src = dir.join("transparente.avif");
        std::fs::copy(fixture("transparente.avif"), &src).unwrap();

        let out = convert_to_png(&src).unwrap();
        let back = image::open(&out).unwrap();
        assert!(back.color().has_alpha(), "el PNG debe conservar el canal alfa");
        let alpha = back.to_rgba8().get_pixel(16, 16)[3];
        assert!((100..=160).contains(&alpha), "alfa esperado ~128, obtenido {alpha}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn avif_10_bits_becomes_16_bit_png() {
        let dir = temp_dir("avif-10b");
        let src = dir.join("hdr.avif");
        std::fs::copy(fixture("10bits.avif"), &src).unwrap();

        let out = convert_to_png(&src).unwrap();
        let back = image::open(&out).unwrap();
        assert_eq!((back.width(), back.height()), (32, 24));
        assert_eq!(back.color().bytes_per_pixel() / back.color().channel_count(), 2, "PNG de 16 bits");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn detects_format_by_content() {
        assert_eq!(detect(b"RIFF\0\0\0\0WEBPVP8 "), Some(Input::WebP));
        assert_eq!(detect(&std::fs::read(fixture("opaca.avif")).unwrap()), Some(Input::Avif));
        assert_eq!(detect(b"\x89PNG\r\n\x1a\n\0\0\0\0"), None);
        assert_eq!(detect(b""), None);
    }
}
