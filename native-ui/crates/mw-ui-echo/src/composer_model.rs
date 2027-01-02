//! 演出台模块私有状态与草稿模型（存于 `composer_local`，不改 uistate.rs）。

#[path = "compose_persist.rs"]
pub mod compose_persist;


#[derive(Clone, Debug, PartialEq)]
pub struct MyTemplate {
    pub name: String,
    pub desc: String,
    pub dur: f32,
    pub line: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LayerFx {
    pub name: String,
    pub fx_id: String,
    pub anim: bool,
    pub keys: Vec<f32>,
    pub params: Vec<(String, f32)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StageLayer {
    pub id: u64,
    pub name: String,
    pub kind: String,
    pub src: String,
    pub fx: String,
    pub visible: bool,
    pub lock: bool,
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub rot: f32,
    pub opacity: f32,
    pub start: f32,
    pub end: f32,
    pub props_anim: [bool; 4],
    pub prop_keys: [Vec<f32>; 4],
    pub effects: Vec<LayerFx>,
    pub curve_json: serde_json::Value,
}

impl StageLayer {
    pub fn scene_container() -> Self {
        Self {
            id: 1,
            name: "场景容器 1".into(),
            kind: "场景".into(),
            src: "雪夜街道".into(),
            fx: String::new(),
            visible: true,
            lock: false,
            x: 0.0,
            y: 0.0,
            scale: 1.0,
            rot: 0.0,
            opacity: 100.0,
            start: 0.0,
            end: 5.0,
            props_anim: [false; 4],
            prop_keys: Default::default(),
            effects: Vec::new(),
            curve_json: serde_json::json!({"p": {"x": 0.0, "y": 0.0, "s": 100.0, "r": 0.0, "o": 100.0}}),
        }
    }
}

/// 录制关键帧会话：跟踪被写入过关键帧的图层与去重后的 `图层|属性@帧` 集合（对齐 Web `st.rec`）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RecState {
    pub touched: Vec<u64>,
    pub uniq: std::collections::BTreeSet<String>,
}

impl RecState {
    pub fn touch(&mut self, layer_id: u64, prop: &str, frame: i64) {
        if !self.touched.contains(&layer_id) {
            self.touched.push(layer_id);
        }
        self.uniq.insert(format!("{}|{}@{}", layer_id, prop, frame));
    }
}

/// 分屏对比状态（对齐 Web `st.splitCompare = { layerId, pos }`；仅界面状态，不参与导出）。
#[derive(Clone, Debug, PartialEq)]
pub struct SplitCompare {
    pub on: bool,
    pub layer_id: u64,
    pub pos: f32,
}

impl Default for SplitCompare {
    fn default() -> Self {
        Self { on: false, layer_id: 0, pos: 0.5 }
    }
}

/// DaVinci 式三向色轮 + 对比/饱和/色温/色调（对齐 Web `color-lab.js` 的 `defaultState()`）。
#[derive(Clone, Debug, PartialEq)]
pub struct ColorGrade {
    pub lift: [f32; 2],
    pub gamma: [f32; 2],
    pub gain: [f32; 2],
    pub contrast: f32,
    pub saturation: f32,
    pub warmth: f32,
    pub tint: f32,
}

impl Default for ColorGrade {
    fn default() -> Self {
        Self {
            lift: [0.0, 0.0],
            gamma: [0.0, 0.0],
            gain: [0.0, 0.0],
            contrast: 1.0,
            saturation: 1.0,
            warmth: 0.0,
            tint: 0.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ColorLabPreset {
    pub name: String,
    pub grade: ColorGrade,
}

/// 专业调色盘（Color Lab）会话状态：三向色轮 + 分屏位置 + 预设 + 色表图库筛选。
#[derive(Clone, Debug, PartialEq)]
pub struct ColorLabState {
    pub grade: ColorGrade,
    pub split_on: bool,
    pub split_pos: f32,
    pub open: bool,
    pub lut_query: String,
    pub lut_cat: usize,
    pub favorites: Vec<String>,
    pub preset_name: String,
    pub presets: Vec<ColorLabPreset>,
    pub presets_loaded: bool,
    /// 本次会话是否正在实时拖动/修改 CDL（true 时预览按会话 grade 算；false 时按图层烘焙 lutdata 采样）。
    pub live_grade: bool,
    pub last_layer_id: u64,
}

impl Default for ColorLabState {
    fn default() -> Self {
        Self {
            grade: ColorGrade::default(),
            split_on: false,
            split_pos: 0.5,
            open: true,
            lut_query: String::new(),
            lut_cat: 0,
            favorites: Vec::new(),
            preset_name: String::new(),
            presets: Vec::new(),
            presets_loaded: false,
            live_grade: false,
            last_layer_id: 0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct CompLocal {
    pub mine: Vec<MyTemplate>,
    pub layers: Vec<StageLayer>,
    pub sel_layer: usize,
    pub tool: usize,
    pub head_sec: f32,
    pub insp_tab: usize,
    pub lib_tab: usize,
    pub lib_search: String,
    pub fold: [bool; 23],
    pub tpl_tab: usize,
    pub tpl_sub: usize,
    pub tpl_query: String,
    pub tpl_scroll: f32,
    pub tl_filter: String,
    pub safe: bool,
    pub checker: bool,
    pub path_on: bool,
    pub more_open: bool,
    pub new_comp_open: bool,
    pub comp_settings_open: bool,
    pub comp_w: String,
    pub comp_h: String,
    pub comp_fps: String,
    pub comp_dur: String,
    pub link_line: usize,
    pub dirty: bool,
    pub saved_snapshot: String,
    pub on_stage: Vec<bool>,
    pub rack_filter: String,
    pub rack_query: String,
    pub rack_sel: usize,
    pub rack_cat: usize,
    pub rack_scroll: f32,
    pub next_layer_id: u64,
    pub last_sec: f64,
    pub pan: [f32; 2],
    pub tl_scroll: f32,
    pub graph_open: bool,
    pub graph_state: crate::ae_graph_editor::GraphEditorState,
    // ---- v0.2.1 录制关键帧 / 播放控制 ----
    pub rec: Option<RecState>,
    pub loop_play: bool,
    pub play_speed: f32,
    pub time_fmt: usize,
    // ---- v0.2.1 调色分屏对比（仅界面状态，不影响导出整幅应用） ----
    pub split: SplitCompare,
    pub bypass_layer_id: u64,
    pub color_lab: ColorLabState,
}

impl Default for CompLocal {
    fn default() -> Self {
        let mut fold = [true; 23];
        fold[1] = false; // 常用与变换预设默认展开，与 Web 一致
        Self {
            mine: Vec::new(),
            layers: vec![StageLayer::scene_container()],
            sel_layer: 0,
            tool: 0,
            head_sec: 0.0,
            insp_tab: 0,
            lib_tab: 0,
            lib_search: String::new(),
            fold,
            tpl_tab: 0,
            tpl_sub: usize::MAX,
            tpl_query: String::new(),
            tpl_scroll: 0.0,
            tl_filter: String::new(),
            safe: true,
            checker: false,
            path_on: true,
            more_open: false,
            new_comp_open: false,
            comp_settings_open: false,
            comp_w: "1920".into(),
            comp_h: "1080".into(),
            comp_fps: "30".into(),
            comp_dur: "5.00".into(),
            link_line: 0,
            dirty: false,
            saved_snapshot: "未命名演出|5.00".into(),
            on_stage: vec![true],
            rack_filter: "全部".into(),
            rack_query: String::new(),
            rack_sel: 0,
            rack_cat: 0,
            rack_scroll: 0.0,
            next_layer_id: 2,
            last_sec: -1.0,
            pan: [0.0, 0.0],
            tl_scroll: 0.0,
            graph_open: false,
            graph_state: crate::ae_graph_editor::GraphEditorState::default(),
            rec: None,
            loop_play: false,
            play_speed: 1.0,
            time_fmt: 0,
            split: SplitCompare::default(),
            bypass_layer_id: 0,
            color_lab: ColorLabState::default(),
        }
    }
}

pub fn duration_sec(buf: &str) -> f32 {
    buf.trim().parse::<f32>().ok().filter(|v| v.is_finite() && *v > 0.05).unwrap_or(5.0).clamp(0.1, 600.0)
}

pub fn sync_duration(local: &mut CompLocal, st_dur: &mut String, st_name: &str) {
    let dur = duration_sec(st_dur);
    for l in &mut local.layers {
        if (l.end - l.start - 5.0).abs() < 0.02 {
            l.end = (l.start + dur).min(dur).max(l.start + 0.1);
        }
    }
    let snap = format!("{}|{:.2}", st_name, dur);
    local.dirty = snap != local.saved_snapshot;
}

/// 把剧本行中已有的 `<compose>:` 提取成关联信息。
pub fn linked_line_of(st: &mw_ui_core::state::AppState) -> usize {
    if st.selection_line > 0 && st.selection_line <= st.rgl.lines().count() {
        st.selection_line + 1
    } else {
        0
    }
}

pub fn insert_rgl_lines(st: &mut mw_ui_core::state::AppState, line_to_insert: &str, after_1based: usize, label: &str) -> bool {
    let clean = line_to_insert.trim();
    if clean.is_empty() || st.doc_raw.is_none() {
        return false;
    }
    let mut lines: Vec<String> = st.rgl.lines().map(str::to_string).collect();
    let pos = if after_1based == 0 { 0 } else { after_1based.min(lines.len()) };
    lines.insert(pos, clean.to_string());
    let mut out = lines.join("\n");
    if st.rgl.ends_with('\n') || out.is_empty() {
        out.push('\n');
    }
    st.set_script(out, label, true);
    true
}

/// 绘制无字幕的「雪夜街道」舞台底景（与 Web bg_street 配色同源：深蓝夜空 + 月亮 + 楼群亮窗 + 雪地）。
pub fn draw_snow_backdrop(p: &egui::Painter, rect: egui::Rect) {
    let sky = egui::Color32::from_rgb(0x0c, 0x15, 0x22);
    p.rect_filled(rect, 0.0, sky);
    // 月亮
    p.circle_filled(egui::pos2(rect.left() + rect.width() * 0.74, rect.top() + rect.height() * 0.18), rect.height() * 0.055, egui::Color32::from_rgb(0xc8, 0xce, 0xd2));
    // 楼群与亮窗
    let buildings = [(0.0, 0.28, 0.10), (0.09, 0.33, 0.08), (0.16, 0.25, 0.09), (0.24, 0.31, 0.11), (0.58, 0.29, 0.08), (0.68, 0.20, 0.22)];
    for (bx, by, bw) in buildings {
        let r = egui::Rect::from_min_max(
            egui::pos2(rect.left() + rect.width() * bx, rect.top() + rect.height() * by),
            egui::pos2(rect.left() + rect.width() * (bx + bw), rect.top() + rect.height() * 0.80),
        );
        p.rect_filled(r, 0.0, egui::Color32::from_rgb(0x0a, 0x10, 0x17));
        let cols = (bw * 28.0).round().max(3.0) as usize;
        for c in 0..cols {
            for row in 0..5 {
                if (c * 7 + row * 11 + (bx * 100.0) as usize) % 4 == 0 {
                    let wx = r.left() + (c as f32 + 0.4) * (r.width() / cols as f32);
                    let wy = r.top() + 8.0 + row as f32 * (r.height() * 0.13);
                    let wrect = egui::Rect::from_min_size(egui::pos2(wx, wy), egui::vec2((r.width() / cols as f32 * 0.36).max(1.5), 4.0).max(egui::vec2(1.5, 2.0)));
                    p.rect_filled(wrect, 0.0, egui::Color32::from_rgb(0xd8, 0xb6, 0x5a));
                }
            }
        }
    }
    // 右侧宅邸屋顶轮廓线
    p.line_segment([egui::pos2(rect.left() + rect.width() * 0.63, rect.top() + rect.height() * 0.36), egui::pos2(rect.left() + rect.width() * 0.74, rect.top() + rect.height() * 0.25)], egui::Stroke::new(1.5, egui::Color32::from_rgb(0x4a, 0x5c, 0x6e)));
    p.line_segment([egui::pos2(rect.left() + rect.width() * 0.74, rect.top() + rect.height() * 0.25), egui::pos2(rect.left() + rect.width() * 0.85, rect.top() + rect.height() * 0.36)], egui::Stroke::new(1.5, egui::Color32::from_rgb(0x4a, 0x5c, 0x6e)));
    // 雪地
    p.rect_filled(egui::Rect::from_min_max(egui::pos2(rect.left(), rect.top() + rect.height() * 0.81), rect.right_bottom()), 0.0, egui::Color32::from_rgb(0x5c, 0x64, 0x6e));
    // 飘雪点
    for i in 0..48 {
        let sx = ((i * 73 % 101) as f32 / 101.0) * rect.width();
        let sy = (((i * 37 % 97) as f32 / 97.0) * 0.78) * rect.height();
        p.circle_filled(egui::pos2(rect.left() + sx, rect.top() + sy), (rect.height() / 300.0).max(0.9), egui::Color32::from_rgb(0xda, 0xe4, 0xee));
    }
}
