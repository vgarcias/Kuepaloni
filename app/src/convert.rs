//! Conversión de una imagen WebP a PNG.

use std::path::{Path, PathBuf};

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

/// Convierte `src` (WebP) a PNG en la misma carpeta. El original se conserva.
/// Devuelve la ruta del PNG creado o un mensaje de error en español.
pub fn convert_webp_to_png(src: &Path) -> Result<PathBuf, String> {
    if !src.is_file() {
        return Err("No se encontró el archivo.".to_string());
    }
    let reader = image::ImageReader::open(src)
        .map_err(|e| format!("No se pudo abrir el archivo: {e}"))?
        .with_guessed_format()
        .map_err(|e| format!("No se pudo leer el archivo: {e}"))?;
    match reader.format() {
        Some(image::ImageFormat::WebP) => {}
        _ => return Err("El archivo no es una imagen WebP.".to_string()),
    }
    let img = reader
        .decode()
        .map_err(|_| "La imagen WebP está dañada o no es compatible.".to_string())?;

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

    #[test]
    fn converts_webp_and_keeps_original() {
        let dir = std::env::temp_dir().join(format!("kuepaloni-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("prueba.webp");
        let img = image::RgbaImage::from_fn(8, 6, |x, y| image::Rgba([x as u8 * 30, y as u8 * 40, 200, 255]));
        img.save_with_format(&src, image::ImageFormat::WebP).unwrap();

        let out = convert_webp_to_png(&src).unwrap();
        assert_eq!(out, dir.join("prueba.png"));
        assert!(src.exists(), "el original debe conservarse");
        let back = image::open(&out).unwrap().to_rgba8();
        assert_eq!(back.dimensions(), (8, 6));
        assert_eq!(back.get_pixel(3, 2), img.get_pixel(3, 2));

        // Una segunda conversión no sobrescribe: crea "prueba (2).png".
        let out2 = convert_webp_to_png(&src).unwrap();
        assert_eq!(out2, dir.join("prueba (2).png"));

        // Un archivo que no es WebP se rechaza.
        let fake = dir.join("falso.webp");
        std::fs::write(&fake, b"hola").unwrap();
        assert!(convert_webp_to_png(&fake).is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
