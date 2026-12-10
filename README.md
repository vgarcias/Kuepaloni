<p align="center">
  <img src="branding/Kuepaloni-logo.jpg" width="180" alt="Logo de Kuepaloni">
</p>

# Kuepaloni

Convierte imágenes **WebP y AVIF a PNG** en Windows. Arrastras los archivos a la ventana y el PNG aparece junto al original.

<p align="center">
  <img src="docs/captura.png" width="420" alt="Ventana de Kuepaloni">
</p>

- El PNG se guarda en la misma carpeta que la imagen original.
- El archivo original (WebP o AVIF) se conserva.
- Nunca reemplaza un PNG que ya exista: el nuevo se llama, por ejemplo, `foto (2).png`.
- Conserva la transparencia. Los AVIF de 10 o 12 bits se guardan como PNG de 16 bits, sin perder profundidad de color.

## Uso

1. Abre `Kuepaloni.exe`.
2. Arrastra una o varias imágenes `.webp` o `.avif` a la ventana. También puedes soltarlas sobre el `.exe`.

## Versión portable

Kuepaloni es un solo `.exe`: no se instala y no necesita el runtime de Visual C++. Funciona en Windows 10 y 11 de 64 bits con solo copiarlo.

Para generar el paquete portable:

```powershell
powershell -ExecutionPolicy Bypass -File empaquetar.ps1
```

El resultado queda en `dist\Kuepaloni-<versión>-portable-win-x64.zip`, con el programa, las instrucciones y la licencia.

## Compilar

Requiere [Rust](https://rustup.rs) con el toolchain MSVC.

```powershell
cd app
cargo run --release
cargo test
```

El código está en `app/` y usa [egui/eframe](https://github.com/emilk/egui) para la ventana y [image](https://github.com/image-rs/image) para la conversión.

## Iconos

El icono del programa sale de `branding/Kuepaloni-logo.jpg`. Si cambias el logo, vuelve a generar los iconos (requiere Python con Pillow):

```powershell
python branding/generar-iconos.py
```

## Licencia

[MIT](LICENSE)
