//! 回声皮肤原始素材（canvas.png 坐标纸、图标蒙版 PNG）的运行时加载与纹理缓存。
//! 找不到素材目录时返回 None，由绘制代码退回矢量近似（不影响可用性）。

use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Default)]
pub struct Assets {
    resolved: bool,
    dir: Option<PathBuf>,
    canvas: Option<TextureHandle>,
    canvas_tried: bool,
    icons: HashMap<String, Option<TextureHandle>>,
    portraits: HashMap<String, Option<TextureHandle>>,
    brand: Option<TextureHandle>,
    brand_tried: bool,
}

fn candidates() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Ok(p) = std::env::var("MW_ASSETS_DIR") {
        v.push(PathBuf::from(p));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for rel in [
                "assets/echo",
                "../assets/echo",
                "../../frontend/assets/echo",
                "../../../frontend/assets/echo",
                "../../frontend/assets/echo",
            ] {
                v.push(dir.join(rel));
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        for rel in ["assets/echo", "frontend/assets/echo", "../frontend/assets/echo", "native-ui/dist/assets/echo"] {
            v.push(cwd.join(rel));
        }
    }
    v
}

impl Assets {
    pub fn dir(&mut self) -> Option<&PathBuf> {
        if !self.resolved {
            self.resolved = true;
            self.dir = candidates().into_iter().find(|p| p.join("canvas.png").is_file());
        }
        self.dir.as_ref()
    }

    fn load_png(path: &std::path::Path) -> Option<ColorImage> {
        let img = image::open(path).ok()?.to_rgba8();
        let (w, h) = img.dimensions();
        Some(ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw()))
    }

    /// 坐标纸（1920×1920，白/浅灰棋盘 + 刻度数字），按原色显示。
    pub fn canvas(&mut self, ctx: &Context) -> Option<&TextureHandle> {
        if !self.canvas_tried {
            self.canvas_tried = true;
            if let Some(dir) = self.dir().cloned() {
                if let Some(img) = Self::load_png(&dir.join("canvas.png")) {
                    self.canvas = Some(ctx.load_texture("echo-canvas", img, TextureOptions::LINEAR));
                }
            }
        }
        self.canvas.as_ref()
    }

    /// 立绘 PNG（frontend/assets/portraits/*.png，与 Web 战斗卡片/预览同源）。
    pub fn portrait(&mut self, ctx: &Context, src: &str) -> Option<&TextureHandle> {
        if !self.portraits.contains_key(src) {
            let mut tex = None;
            if let Some(dir) = self.dir().cloned() {
                if let Some(assets) = dir.parent() {
                    let p = assets.join("portraits").join(format!("{src}.png"));
                    if let Some(img) = Self::load_png(&p) {
                        tex = Some(ctx.load_texture(format!("echo-portrait-{src}"), img, TextureOptions::LINEAR));
                    }
                }
            }
            self.portraits.insert(src.to_string(), tex);
        }
        self.portraits.get(src).and_then(|o| o.as_ref())
    }

    /// 单色蒙版图标（assets/echo/icons/*.png）：转成白色 + 原 alpha，绘制时按 currentColor 着色。
    pub fn mask(&mut self, ctx: &Context, name: &str) -> Option<&TextureHandle> {
        if !self.icons.contains_key(name) {
            let mut tex = None;
            if let Some(dir) = self.dir().cloned() {
                let p = dir.join("icons").join(format!("{name}.png"));
                if let Some(img) = Self::load_png(&p) {
                    let mut px = img.pixels;
                    for c in px.iter_mut() {
                        // CSS mask 用 alpha 通道决定覆盖率；RGB 统一转白，绘制时按 currentColor 着色。
                        let a = c.a();
                        *c = egui::Color32::from_rgba_unmultiplied(255, 255, 255, a);
                    }
                    let white = ColorImage { size: [img.size[0], img.size[1]], pixels: px };
                    tex = Some(ctx.load_texture(format!("echo-ico-{name}"), white, TextureOptions::LINEAR));
                }
            }
            self.icons.insert(name.to_string(), tex);
        }
        self.icons.get(name).and_then(|o| o.as_ref())
    }

    /// 品牌场记板原图（frontend/assets/moworkshop-echo-m.png）。
    pub fn brand(&mut self, ctx: &Context) -> Option<&TextureHandle> {
        if !self.brand_tried {
            self.brand_tried = true;
            if let Some(dir) = self.dir().cloned() {
                if let Some(assets) = dir.parent() {
                    if let Some(img) = Self::load_png(&assets.join("moworkshop-echo-m.png")) {
                        self.brand = Some(ctx.load_texture("echo-brand-m", img, TextureOptions::LINEAR));
                    }
                }
            }
        }
        self.brand.as_ref()
    }
}
