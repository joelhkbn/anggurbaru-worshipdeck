use crate::media::MediaFrame;
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::sync::mpsc::{self, SyncSender};
use std::sync::Arc;
use std::time::SystemTime;

struct CachedImage {
    texture: TextureHandle,
    modified: Option<SystemTime>,
}

pub struct ImageStore {
    cache: HashMap<String, CachedImage>,
    pub logo: Option<TextureHandle>,
    pub custom_logo: Option<TextureHandle>,
    custom_logo_path: Option<String>,
    custom_logo_modified: Option<SystemTime>,
    video_thumbnails: Option<SyncSender<(String, std::path::PathBuf)>>,
    requested_thumbnails: std::collections::HashSet<std::path::PathBuf>,
}

impl ImageStore {
    pub fn new(ctx: &egui::Context) -> Self {
        let logo = load_embedded_texture(ctx, include_bytes!("../assets/logo.png"), "app-logo");
        Self {
            cache: HashMap::new(),
            logo,
            custom_logo: None,
            custom_logo_path: None,
            custom_logo_modified: None,
            video_thumbnails: None,
            requested_thumbnails: Default::default(),
        }
    }

    pub fn video_thumbnail(
        &mut self,
        ctx: &egui::Context,
        directory: &std::path::Path,
        asset: &worship_core::models::MediaAsset,
    ) -> Option<TextureHandle> {
        if let Some(path) = asset.thumbnail_path.as_deref() {
            if let Some(texture) = self.texture(ctx, path) {
                return Some(texture);
            }
        }
        if asset.kind != "video" || asset.missing {
            return None;
        }
        let key = asset
            .sha256
            .as_deref()
            .filter(|hash| hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
            .unwrap_or(&asset.id);
        if key.is_empty() || !key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
            return None;
        }
        let target = directory.join(format!("poster-{key}.png"));
        if self.requested_thumbnails.contains(&target) || target.is_file() {
            return target
                .to_str()
                .filter(|_| target.is_file())
                .and_then(|path| self.texture(ctx, path));
        }
        if self.video_thumbnails.is_none() {
            let (sender, receiver) = mpsc::sync_channel::<(String, std::path::PathBuf)>(12);
            let ctx = ctx.clone();
            std::thread::Builder::new()
                .name("video-thumbnail".into())
                .spawn(move || {
                    while let Ok((source, target)) = receiver.recv() {
                        if let Err(error) = crate::media::write_video_thumbnail(&source, &target) {
                            tracing::warn!("Thumbnail video gagal: {error}");
                        }
                        ctx.request_repaint();
                    }
                })
                .ok()?;
            self.video_thumbnails = Some(sender);
        }
        if self
            .video_thumbnails
            .as_ref()?
            .try_send((asset.path.clone(), target.clone()))
            .is_ok()
        {
            self.requested_thumbnails.insert(target);
        }
        None
    }

    pub fn texture(&mut self, ctx: &egui::Context, path: &str) -> Option<TextureHandle> {
        if path.trim().is_empty() {
            return None;
        }
        let modified = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        if let Some(cached) = self.cache.get(path) {
            if cached.modified == modified {
                return Some(cached.texture.clone());
            }
        }
        let Ok(image) = image::open(path) else {
            return None;
        };
        let texture = upload_image(ctx, image, &format!("img:{path}"));
        self.cache.insert(
            path.to_string(),
            CachedImage {
                texture: texture.clone(),
                modified,
            },
        );
        Some(texture)
    }

    pub fn custom_logo(
        &mut self,
        ctx: &egui::Context,
        path: Option<&str>,
    ) -> Option<TextureHandle> {
        let path = path.filter(|p| !p.trim().is_empty())?;
        let modified = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        if self.custom_logo_path.as_deref() == Some(path)
            && self.custom_logo_modified == modified
            && self.custom_logo.is_some()
        {
            return self.custom_logo.clone();
        }
        let image = image::open(path).ok()?;
        let texture = upload_image(ctx, image, &format!("logo:{path}"));
        self.custom_logo_path = Some(path.to_string());
        self.custom_logo_modified = modified;
        self.custom_logo = Some(texture.clone());
        Some(texture)
    }
}

fn load_embedded_texture(ctx: &egui::Context, bytes: &[u8], name: &str) -> Option<TextureHandle> {
    let image = image::load_from_memory(bytes).ok()?;
    Some(upload_image(ctx, image, name))
}

fn upload_image(ctx: &egui::Context, image: image::DynamicImage, name: &str) -> TextureHandle {
    let image = cap_dimensions(image, 4096);
    let rgba = image.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    let color = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
    ctx.load_texture(name, color, TextureOptions::LINEAR)
}

fn cap_dimensions(image: image::DynamicImage, max: u32) -> image::DynamicImage {
    let (w, h) = (image.width(), image.height());
    if w <= max && h <= max {
        return image;
    }
    let scale = max as f32 / w.max(h) as f32;
    image.resize(
        (w as f32 * scale).round().max(1.0) as u32,
        (h as f32 * scale).round().max(1.0) as u32,
        image::imageops::FilterType::Lanczos3,
    )
}

#[derive(Default)]
pub struct VideoTexture {
    pub handle: Option<TextureHandle>,
    pub seq: u64,
}

impl VideoTexture {
    pub fn sync(&mut self, ctx: &egui::Context, frame: Option<Arc<MediaFrame>>, seq: u64) {
        if seq == 0 || seq == self.seq || frame.is_none() {
            return;
        }
        let frame = frame.expect("checked above");
        let size = [frame.width, frame.height];
        let pixels = Arc::unwrap_or_clone(frame).pixels;
        let color = ColorImage::new(size, bytemuck::cast_vec(pixels));
        match &mut self.handle {
            Some(handle) => handle.set(color, TextureOptions::LINEAR),
            None => {
                self.handle = Some(ctx.load_texture(
                    format!("video-frame-{}", self as *const _ as usize),
                    color,
                    TextureOptions::LINEAR,
                ))
            }
        }
        self.seq = seq;
    }

    pub fn clear(&mut self) {
        self.handle = None;
        self.seq = 0;
    }
}

pub fn fit_rect(rect: egui::Rect, source: [f32; 2], fit: &str) -> egui::Rect {
    if source[0] <= 0.0 || source[1] <= 0.0 {
        return rect;
    }
    let target_ratio = rect.width() / rect.height().max(1.0);
    let source_ratio = source[0] / source[1];
    let mut w = rect.width();
    let mut h = rect.height();
    match fit {
        "cover" => {
            if source_ratio > target_ratio {
                h = rect.height();
                w = h * source_ratio;
            } else {
                w = rect.width();
                h = w / source_ratio;
            }
        }
        "contain" => {
            if source_ratio > target_ratio {
                w = rect.width();
                h = w / source_ratio;
            } else {
                h = rect.height();
                w = h * source_ratio;
            }
        }
        _ => {}
    }
    egui::Rect::from_center_size(rect.center(), egui::vec2(w, h))
}

pub fn texture_size(handle: &TextureHandle) -> [f32; 2] {
    let size = handle.size_vec2();
    [size.x.max(1.0), size.y.max(1.0)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_rect_handles_cover_contain_and_degenerate_inputs() {
        let target = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(160.0, 90.0));
        assert_eq!(fit_rect(target, [0.0, 100.0], "contain"), target);

        // 4:3 inside 16:9: contain fits height (90) -> width 120; cover fits width (160) -> height 120.
        let contain = fit_rect(target, [400.0, 300.0], "contain");
        assert!((contain.width() - 120.0).abs() < 0.01);
        assert!((contain.height() - 90.0).abs() < 0.01);

        let cover = fit_rect(target, [400.0, 300.0], "cover");
        assert!((cover.width() - 160.0).abs() < 0.01);
        assert!((cover.height() - 120.0).abs() < 0.01);
    }

    #[test]
    fn video_texture_sync_uploads_dedups_and_clears() {
        let ctx = egui::Context::default();
        let mut store = VideoTexture::default();

        let mut pass = ctx.run_pass(Default::default(), |ctx| {
            // seq 0 and None frame are ignored.
            store.sync(ctx, None, 0);
            assert!(store.handle.is_none());

            let frame = Arc::new(MediaFrame {
                width: 4,
                height: 2,
                pixels: vec![0xFF00_00FF; 8],
            });
            store.sync(ctx, Some(Arc::clone(&frame)), 1);
            assert_eq!(store.seq, 1);
            assert_eq!(store.handle.as_ref().unwrap().size(), [4, 2]);

            // Duplicate sequence number is skipped without panic or reset.
            store.sync(ctx, Some(frame), 1);
            assert_eq!(store.seq, 1);

            store.clear();
            assert_eq!(store.seq, 0);
            assert!(store.handle.is_none());
        });
        pass.textures_delta.clear();
    }
}
