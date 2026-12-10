//! La ventana del programa.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use eframe::egui::{self, Color32, CornerRadius, FontId, Margin, RichText, Stroke, Vec2};

use crate::{convert, Options};

const APP_NAME: &str = "Kuepaloni";

/// El logo (branding/Kuepaloni-logo.jpg ya recortado; ver branding/generar-iconos.py).
const LOGO_PNG: &[u8] = include_bytes!("../assets/icon.png");

// ---------------------------------------------------------------- colores

const BG: Color32 = Color32::from_rgb(0xF4, 0xF5, 0xF9);
const CARD: Color32 = Color32::WHITE;
const BORDER: Color32 = Color32::from_rgb(0xE2, 0xE5, 0xEE);
const TEXT: Color32 = Color32::from_rgb(0x1F, 0x23, 0x33);
const MUTED: Color32 = Color32::from_rgb(0x6B, 0x72, 0x86);
const ACCENT: Color32 = Color32::from_rgb(0x4F, 0x46, 0xE5);
const WEBP: Color32 = Color32::from_rgb(0xF9, 0x73, 0x16);
const OK: Color32 = Color32::from_rgb(0x16, 0xA3, 0x4A);
const ERR: Color32 = Color32::from_rgb(0xDC, 0x26, 0x26);
const WARN: Color32 = Color32::from_rgb(0xD9, 0x77, 0x06);

// ---------------------------------------------------------------- conversiones

#[derive(Clone)]
enum Status {
    Pending,
    Done(PathBuf),
    Failed(String),
}

#[derive(Clone)]
struct Item {
    src: PathBuf,
    status: Status,
}

#[derive(Clone, Default)]
struct Queue {
    items: Arc<Mutex<Vec<Item>>>,
    ctx: Arc<OnceLock<egui::Context>>,
}

impl Queue {
    fn repaint(&self) {
        if let Some(ctx) = self.ctx.get() {
            ctx.request_repaint();
        }
    }

    /// Agrega archivos y los convierte en segundo plano (sin repetir los que ya están).
    fn add(&self, files: Vec<PathBuf>) {
        let indices: Vec<usize> = {
            let mut items = self.items.lock().unwrap();
            let mut new = Vec::new();
            for f in files {
                let already = items.iter().any(|i| {
                    i.src == f && !matches!(i.status, Status::Failed(_))
                });
                if !already {
                    new.push(items.len());
                    items.push(Item { src: f, status: Status::Pending });
                }
            }
            new
        };
        if indices.is_empty() {
            return;
        }
        self.repaint();
        let q = self.clone();
        std::thread::spawn(move || {
            for i in indices {
                let src = q.items.lock().unwrap()[i].src.clone();
                let status = match convert::convert_to_png(&src) {
                    Ok(dst) => Status::Done(dst),
                    Err(e) => Status::Failed(e),
                };
                q.items.lock().unwrap()[i].status = status;
                q.repaint();
            }
        });
    }

    fn snapshot(&self) -> Vec<Item> {
        self.items.lock().unwrap().clone()
    }
}

// ---------------------------------------------------------------- arranque

#[derive(PartialEq)]
enum Mode {
    /// Abierto sin archivos: zona para arrastrar imágenes.
    Home,
    /// Abierto con archivos (arrastrados sobre el icono del programa): muestra
    /// el avance de la conversión.
    Convert,
}

struct Screenshot {
    path: PathBuf,
    frames: u32,
    requested: bool,
    saved: Arc<std::sync::atomic::AtomicBool>,
}

pub fn run(opts: Options) -> eframe::Result {
    let queue = Queue::default();
    let mode = if opts.files.is_empty() { Mode::Home } else { Mode::Convert };

    queue.add(opts.files.clone());

    let size = match mode {
        Mode::Home => [500.0, 520.0],
        Mode::Convert => [480.0, 400.0],
    };
    let logo = logo_image();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(APP_NAME)
        .with_inner_size(size)
        .with_min_inner_size([380.0, 280.0])
        .with_icon(Arc::new(egui::IconData {
            rgba: logo.as_raw().clone(),
            width: logo.width(),
            height: logo.height(),
        }));
    if opts.screenshot.is_some() {
        // Para la foto de comprobación: sin quitar el foco y detrás de las demás ventanas.
        viewport = viewport.with_active(false);
        #[cfg(windows)]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }

    #[allow(unused_mut)]
    let mut native = eframe::NativeOptions {
        viewport,
        centered: true,
        ..Default::default()
    };
    #[cfg(target_os = "macos")]
    if opts.screenshot.is_some() {
        use eframe::egui_winit::winit::platform::macos::EventLoopBuilderExtMacOS;
        native.event_loop_builder = Some(Box::new(|b| {
            b.with_activate_ignoring_other_apps(false);
        }));
    }

    let screenshot = opts.screenshot.map(|path| Screenshot { path, frames: 0, requested: false, saved: Default::default() });
    eframe::run_native(
        APP_NAME,
        native,
        Box::new(move |cc| {
            let _ = queue.ctx.set(cc.egui_ctx.clone());
            setup_style(&cc.egui_ctx);
            Ok(Box::new(App {
                mode,
                queue,
                screenshot,
                logo: Logo { source: logo, texture: None },
            }))
        }),
    )
}

fn logo_image() -> image::RgbaImage {
    image::load_from_memory_with_format(LOGO_PNG, image::ImageFormat::Png)
        .expect("el logo incluido en el programa es un PNG válido")
        .to_rgba8()
}

/// El logo dentro de la ventana, reducido con nitidez al tamaño exacto en que se dibuja.
struct Logo {
    source: image::RgbaImage,
    /// Textura ya reducida y su lado en píxeles de pantalla.
    texture: Option<(u32, egui::TextureHandle)>,
}

impl Logo {
    fn show(&mut self, ui: &mut egui::Ui, side: f32) {
        let px = (side * ui.ctx().pixels_per_point()).round().clamp(16.0, self.source.width() as f32) as u32;
        if self.texture.as_ref().map(|(cached, _)| *cached) != Some(px) {
            let small =
                image::imageops::resize(&self.source, px, px, image::imageops::FilterType::Lanczos3);
            let pixels = egui::ColorImage::from_rgba_unmultiplied([px as usize; 2], small.as_raw());
            let texture = ui.ctx().load_texture("logo", pixels, egui::TextureOptions::LINEAR);
            self.texture = Some((px, texture));
        }
        if let Some((_, texture)) = &self.texture {
            ui.add(egui::Image::from_texture(texture).fit_to_exact_size(Vec2::splat(side)));
        }
    }
}

fn setup_style(ctx: &egui::Context) {
    ctx.set_visuals(egui::Visuals::light());
    ctx.global_style_mut(|style| {
        use egui::TextStyle::*;
        style.text_styles.insert(Heading, FontId::proportional(23.0));
        style.text_styles.insert(Body, FontId::proportional(15.0));
        style.text_styles.insert(Button, FontId::proportional(15.0));
        style.text_styles.insert(Small, FontId::proportional(12.5));
        style.spacing.item_spacing = Vec2::new(8.0, 8.0);
        style.spacing.button_padding = Vec2::new(14.0, 7.0);
        style.visuals.panel_fill = BG;
        style.visuals.override_text_color = Some(TEXT);
        style.visuals.widgets.inactive.corner_radius = CornerRadius::same(8);
        style.visuals.widgets.hovered.corner_radius = CornerRadius::same(8);
        style.visuals.widgets.active.corner_radius = CornerRadius::same(8);
        style.visuals.selection.bg_fill = ACCENT;
    });
}

// ---------------------------------------------------------------- ventana

struct App {
    mode: Mode,
    queue: Queue,
    screenshot: Option<Screenshot>,
    logo: Logo,
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let ctx = &ctx;
        self.handle_screenshot(ctx);

        // Imágenes arrastradas a la ventana.
        let dropped: Vec<PathBuf> =
            ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        if !dropped.is_empty() {
            self.queue.add(dropped);
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(Margin::same(22)))
            .show(ui, |ui| match self.mode {
                Mode::Home => self.home(ui),
                Mode::Convert => self.converting(ui),
            });
    }
}

impl App {
    fn handle_screenshot(&mut self, ctx: &egui::Context) {
        let Some(shot) = &mut self.screenshot else { return };
        ctx.request_repaint();
        shot.frames += 1;
        if shot.frames >= 120 && !shot.requested {
            shot.requested = true;
            let path = shot.path.clone();
            let saved = shot.saved.clone();
            let ctx2 = ctx.clone();
            ctx.request_screenshot(move |image| {
                let [w, h] = image.resolution();
                let mut rgba = Vec::with_capacity(w * h * 4);
                for p in image.pixels() {
                    rgba.extend_from_slice(&p.to_srgba_unmultiplied());
                }
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if let Some(buf) = image::RgbaImage::from_raw(w as u32, h as u32, rgba) {
                    let _ = buf.save_with_format(&path, image::ImageFormat::Png);
                }
                saved.store(true, std::sync::atomic::Ordering::SeqCst);
                ctx2.request_repaint();
            });
        }
        if shot.saved.load(std::sync::atomic::Ordering::SeqCst) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    // ------------------------------------------------------------ inicio

    fn home(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            self.logo.show(ui, 64.0);
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.add_space(3.0);
                ui.heading(RichText::new(APP_NAME).strong());
                badges(ui, 0.7);
            });
        });
        ui.add_space(6.0);
        ui.label(
            RichText::new(
                "Arrastra una o varias imágenes .webp o .avif a esta ventana. \
                 El PNG se guarda en la misma carpeta y el original se conserva.",
            )
            .color(MUTED),
        );
        ui.add_space(8.0);

        // Sin imágenes todavía, la zona de arrastre ocupa todo el espacio libre.
        let items = self.queue.snapshot();
        let zone_height = if items.is_empty() { ui.available_height().max(120.0) } else { 96.0 };
        self.drop_zone(ui, zone_height);

        if !items.is_empty() {
            ui.add_space(6.0);
            summary_line(ui, &items);
            self.list(ui, &items);
        }
    }

    fn drop_zone(&self, ui: &mut egui::Ui, height: f32) {
        let hovering = ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
        let (fill, stroke) = if hovering {
            (Color32::from_rgb(0xEE, 0xEC, 0xFF), ACCENT)
        } else {
            (CARD, BORDER)
        };
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, 12.0, fill);
        dashed_rect(p, rect.shrink(1.0), stroke);
        p.text(
            rect.center() - Vec2::new(0.0, 11.0),
            egui::Align2::CENTER_CENTER,
            "⬇",
            FontId::proportional(20.0),
            if hovering { ACCENT } else { MUTED },
        );
        p.text(
            rect.center() + Vec2::new(0.0, 16.0),
            egui::Align2::CENTER_CENTER,
            "Arrastra aquí tus imágenes WebP o AVIF",
            FontId::proportional(14.0),
            if hovering { ACCENT } else { MUTED },
        );
    }

    // ------------------------------------------------------------ conversión

    fn converting(&mut self, ui: &mut egui::Ui) {
        let items = self.queue.snapshot();
        ui.horizontal(|ui| {
            self.logo.show(ui, 28.0);
            badges(ui, 0.8);
        });
        ui.add_space(6.0);
        summary_line(ui, &items);
        self.list(ui, &items);

        let pending = items.iter().any(|i| matches!(i.status, Status::Pending));
        let last_done = items.iter().rev().find_map(|i| match &i.status {
            Status::Done(p) => Some(p.clone()),
            _ => None,
        });
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Max), |ui| {
            ui.horizontal(|ui| {
                if ui.add_enabled(!pending, primary_button("Cerrar")).clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
                if let Some(p) = &last_done {
                    if ui.add(secondary_button("Abrir carpeta")).clicked() {
                        show_in_folder(p);
                    }
                }
            });
        });
    }

    fn list(&self, ui: &mut egui::Ui, items: &[Item]) {
        let max_h = (ui.available_height() - 56.0).max(80.0);
        card(ui, |ui| {
            egui::ScrollArea::vertical().max_height(max_h).auto_shrink([false, true]).show(
                ui,
                |ui| {
                    for (n, item) in items.iter().enumerate() {
                        if n > 0 {
                            ui.add(egui::Separator::default().spacing(4.0));
                        }
                        item_row(ui, item);
                    }
                },
            );
        });
    }
}

// ---------------------------------------------------------------- piezas

fn summary_line(ui: &mut egui::Ui, items: &[Item]) {
    let total = items.len();
    let done = items.iter().filter(|i| matches!(i.status, Status::Done(_))).count();
    let failed = items.iter().filter(|i| matches!(i.status, Status::Failed(_))).count();
    let finished = done + failed;
    let plural = |n: usize, one: &str, many: &str| if n == 1 { one.to_string() } else { many.to_string() };

    let (text, color) = if finished < total {
        (format!("Convirtiendo {} de {}…", finished + 1, total), TEXT)
    } else if failed == 0 {
        (
            format!("¡Listo! {done} {} a PNG", plural(done, "imagen convertida", "imágenes convertidas")),
            OK,
        )
    } else if done == 0 {
        (format!("No se pudo convertir {}", plural(failed, "la imagen", "ninguna imagen")), ERR)
    } else {
        (format!("{done} {}, {failed} con error", plural(done, "convertida", "convertidas")), WARN)
    };
    ui.label(RichText::new(text).size(19.0).strong().color(color));
    let fraction = if total == 0 { 0.0 } else { finished as f32 / total as f32 };
    ui.add(
        egui::ProgressBar::new(fraction)
            .desired_height(6.0)
            .fill(if finished < total {
                ACCENT
            } else if failed == 0 {
                OK
            } else if done == 0 {
                ERR
            } else {
                WARN
            }),
    );
    ui.add_space(2.0);
}

fn item_row(ui: &mut egui::Ui, item: &Item) {
    let name = file_name(&item.src);
    ui.horizontal(|ui| {
        status_icon(ui, &item.status);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            match &item.status {
                Status::Pending => {
                    ui.label(name);
                    ui.label(RichText::new("Convirtiendo…").small().color(MUTED));
                }
                Status::Done(dst) => {
                    ui.label(name);
                    ui.label(RichText::new(format!("→ {}", file_name(dst))).small().color(MUTED));
                }
                Status::Failed(e) => {
                    ui.label(name);
                    ui.label(RichText::new(e).small().color(ERR));
                }
            }
        });
    });
}

/// Icono de estado dibujado a mano (los emoji no toman color).
fn status_icon(ui: &mut egui::Ui, status: &Status) {
    if matches!(status, Status::Pending) {
        ui.add(egui::Spinner::new().size(18.0).color(ACCENT));
        return;
    }
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(20.0), egui::Sense::hover());
    let p = ui.painter();
    let c = rect.center() + Vec2::new(0.0, 4.0);
    match status {
        Status::Done(_) => {
            p.circle_filled(c, 10.0, Color32::from_rgb(0xDC, 0xFC, 0xE7));
            let s = Stroke::new(2.2, OK);
            p.line_segment([c + Vec2::new(-4.5, 0.0), c + Vec2::new(-1.2, 3.5)], s);
            p.line_segment([c + Vec2::new(-1.2, 3.5), c + Vec2::new(5.0, -4.0)], s);
        }
        _ => {
            p.circle_filled(c, 10.0, Color32::from_rgb(0xFE, 0xE2, 0xE2));
            let s = Stroke::new(2.2, ERR);
            p.line_segment([c + Vec2::new(-4.0, -4.0), c + Vec2::new(4.0, 4.0)], s);
            p.line_segment([c + Vec2::new(-4.0, 4.0), c + Vec2::new(4.0, -4.0)], s);
        }
    }
}

fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

fn primary_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.to_string()).color(Color32::WHITE).strong())
        .fill(ACCENT)
        .corner_radius(CornerRadius::same(8))
}

fn secondary_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text.to_string()).color(TEXT))
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(8))
}

/// Dos etiquetas «WEBP · AVIF → PNG» dibujadas a mano.
fn badges(ui: &mut egui::Ui, scale: f32) {
    let h = 34.0 * scale;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(250.0 * scale, h), egui::Sense::hover());
    let p = ui.painter();
    let font = FontId::proportional(15.0 * scale);
    let left = egui::Rect::from_min_size(rect.min, Vec2::new(122.0 * scale, h));
    let right = egui::Rect::from_min_size(rect.min + Vec2::new(172.0 * scale, 0.0), Vec2::new(64.0 * scale, h));
    p.rect_filled(left, 8.0 * scale, WEBP);
    p.rect_filled(right, 8.0 * scale, ACCENT);
    p.text(left.center(), egui::Align2::CENTER_CENTER, "WEBP · AVIF", font.clone(), Color32::WHITE);
    p.text(right.center(), egui::Align2::CENTER_CENTER, "PNG", font, Color32::WHITE);
    let y = rect.center().y;
    let a = egui::pos2(left.right() + 10.0 * scale, y);
    let b = egui::pos2(right.left() - 10.0 * scale, y);
    let stroke = Stroke::new(2.5 * scale, MUTED);
    p.line_segment([a, b], stroke);
    p.line_segment([b, b + Vec2::new(-7.0, -6.0) * scale], stroke);
    p.line_segment([b, b + Vec2::new(-7.0, 6.0) * scale], stroke);
}

fn dashed_rect(p: &egui::Painter, rect: egui::Rect, color: Color32) {
    let stroke = Stroke::new(1.5, color);
    let pts = [rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom(), rect.left_top()];
    for w in pts.windows(2) {
        p.add(egui::Shape::dashed_line(&[w[0], w[1]], stroke, 7.0, 5.0));
    }
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string())
}

fn show_in_folder(path: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{}\"", path.display()))
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = path;
    }
}
