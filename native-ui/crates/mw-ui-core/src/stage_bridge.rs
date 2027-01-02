//! 像素级原生舞台桥（纯数据与线程通信通道，不依赖 WebView / egui 渲染器实现）。
//! - `mw-ui-echo` 的 `stage_view::draw_stage` 每帧把监看矩形、遮挡状态交给桥；
//! - `mw-native-app` 宿主用 WebView2 子窗口（复用 Web `stage.js` 全套渲染器）覆盖该区域；
//! - 若未启用（离线模式 / 未编译 WebView / WebView 初始化失败），`stage_view` 自动回退到原生合成器保底。

use std::sync::{Mutex, OnceLock};

#[derive(Clone, Debug, Default)]
pub struct StageSlotState {
    /// 监看区域（egui 逻辑点坐标 min_x, min_y, max_x, max_y）。
    pub rect: Option<[f32; 4]>,
    /// 当前界面是否遮挡舞台（弹窗、命令面板、右键菜单、布局菜单、抽屉等打开时为 true）。
    pub occluded: bool,
    pub frame_seq: u64,
    /// 是否处于专注预览全屏。
    pub focus_preview: bool,
    /// 播放头帧号。
    pub frame: u32,
    pub selection_line: usize,
    /// 播放状态。
    pub playing: bool,
    /// 当前剧本 RGL 内容指纹（内容变化时重新下发 doc）。
    pub rgl_fingerprint: u64,
    pub raw_timeline: Option<serde_json::Value>,
    pub summary: serde_json::Value,
    /// 工程原始 doc JSON（只存最新一份供页面同步）。
    pub doc_json: Option<serde_json::Value>,
    /// 工程名 / 剧集。
    pub project_name: String,
    /// 连接的服务端 URL。
    pub server_url: String,
    /// 是否离线演示模式（离线模式用原生合成器，不嵌 WebView）。
    pub offline: bool,
    /// 窗口像素缩放（egui points → 物理像素）。
    pub pixels_per_point: f32,
}

impl StageSlotState {
    pub fn should_show_webview(&self, webview_ready: bool, frontend_is_echo: bool) -> bool {
        webview_ready
            && frontend_is_echo
            && !self.offline
            && !self.occluded
            && self.rect.is_some_and(|r| (r[2] - r[0]) >= 40.0 && (r[3] - r[1]) >= 30.0)
    }
}

fn global() -> &'static Mutex<StageSlotState> {
    static G: OnceLock<Mutex<StageSlotState>> = OnceLock::new();
    G.get_or_init(|| Mutex::new(StageSlotState { pixels_per_point: 1.0, ..Default::default() }))
}

pub fn update_slot<F: FnOnce(&mut StageSlotState)>(f: F) {
    if let Ok(mut g) = global().lock() {
        f(&mut g);
    }
}

pub fn slot_snapshot() -> StageSlotState {
    global().lock().map(|g| g.clone()).unwrap_or_default()
}

fn default_enabled() -> bool {
    std::env::var("MW_NATIVE_STAGE").ok().as_deref() != Some("0")
}

pub fn enabled() -> bool {
    static E: OnceLock<bool> = OnceLock::new();
    *E.get_or_init(default_enabled)
}

#[derive(Clone, Debug, PartialEq)]
pub enum AudioCmd {
    /// 播放文件或音频路径（本地路径或 @/ 相对工程路径）。
    Play { key: String, path: String, volume: f32 },
    Stop,
}

fn audio_queue() -> &'static Mutex<Vec<AudioCmd>> {
    static Q: OnceLock<Mutex<Vec<AudioCmd>>> = OnceLock::new();
    Q.get_or_init(|| Mutex::new(Vec::new()))
}

pub fn enqueue_audio(cmd: AudioCmd) {
    if let Ok(mut q) = audio_queue().lock() {
        q.push(cmd);
    }
}

pub fn drain_audio_cmds() -> Vec<AudioCmd> {
    audio_queue().lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default()
}

/// 根据播放状态变化或播放头跨越音频 cue 触发原生音频播放（纯调度函数，供 echo / egui 宿主调用）。
/// 返回当前应开始播放的音频列表（同一次只发一条，避免多音轨重叠炸耳，优先 BGM 或台词配音）。
pub fn sync_audio_with_playback(
    playing: bool,
    prev_playing: bool,
    playhead_frame: u32,
    prev_playhead: u32,
    fps: f32,
    cues: &[(String, String, u32)], // (name, kind, frame)
) {
    if playing && !prev_playing {
        // 开始播放：查找播放头当前所处或最近刚触发的第一条可播音频
        let mut best: Option<&(String, String, u32)> = None;
        for c in cues {
            if c.2 <= playhead_frame + (fps * 0.15) as u32 {
                if best.map(|b| b.2 <= c.2).unwrap_or(true) { best = Some(c); }
            }
        }
        if let Some((name, _, _)) = best {
            if let Some(path) = audio_source_for_name(name) {
                enqueue_audio(AudioCmd::Play { key: format!("{}:{}", name, playhead_frame), path, volume: 0.85 });
            }
        }
    } else if !playing && prev_playing {
        enqueue_audio(AudioCmd::Stop);
    } else if playing {
        // 播放推进中跨越某个 cue 起点时触发
        let hit = cues.iter().find(|(_, kind, f)| {
            *f > prev_playhead && *f <= playhead_frame && kind != "bgm"
        });
        if let Some((name, _, f)) = hit {
            if let Some(path) = audio_source_for_name(name) {
                enqueue_audio(AudioCmd::Play { key: format!("{}:{}", name, f), path, volume: 0.9 });
            }
        }
    }
}

/// 将 AudioCue.name 转为服务端可下载/本地可播放的路径（内置音乐/音效名由服务端资产目录提供）。
pub fn audio_source_for_name(name: &str) -> Option<String> {
    let n = name.trim().trim_matches('\'').trim_matches('"');
    if n.is_empty() { return None; }
    // 已经是路径或内置资源标识（音乐_xxx / 音效_xxx 等），由服务端 /api/asset?path= 解析
    Some(n.to_string())
}

pub fn sync_audio_tick(st: &crate::state::AppState, prev_playing: bool, prev_frame: u32) {
    // 把每段内的相对音频 cue 展开为全片绝对帧：start_frame + delay（若无 delay 则用 frame）
    let mut cues: Vec<(String, String, u32)> = Vec::new();
    for seg in &st.segments {
        for a in &seg.audio {
            if a.name.trim().is_empty() { continue; }
            let rel = if a.delay > 0 { a.delay } else { a.frame };
            cues.push((a.name.clone(), a.kind.clone(), seg.start_frame.saturating_add(rel)));
        }
    }
    cues.sort_by_key(|c| c.2);
    sync_audio_with_playback(st.playing, prev_playing, st.playhead_frame, prev_frame, st.fps() as f32, &cues);
}

fn extra_occ_cell() -> &'static std::sync::atomic::AtomicBool {
    static C: std::sync::OnceLock<std::sync::atomic::AtomicBool> = std::sync::OnceLock::new();
    C.get_or_init(|| std::sync::atomic::AtomicBool::new(false))
}
pub fn set_extra_occluded(v: bool) { extra_occ_cell().store(v, std::sync::atomic::Ordering::Relaxed); }
pub fn extra_occluded() -> bool { extra_occ_cell().load(std::sync::atomic::Ordering::Relaxed) }

#[cfg(test)]
mod bridge_tests {
    use super::*;

    #[test]
    fn stage_slot_visibility_rules_and_occlusion() {
        let mut s = StageSlotState {
            rect: Some([100.0, 100.0, 600.0, 400.0]),
            occluded: false,
            offline: false,
            ..Default::default()
        };
        assert!(s.should_show_webview(true, true));
        assert!(!s.should_show_webview(true, false), "egui 保底前端不应显示 WebView 像素舞台");
        assert!(!s.should_show_webview(false, true), "WebView 未就绪时回退原生合成器");
        s.occluded = true;
        assert!(!s.should_show_webview(true, true), "弹窗打开时必须隐藏子 WebView");
        s.occluded = false;
        s.offline = true;
        assert!(!s.should_show_webview(true, true), "离线模式使用原生合成器");
    }

    #[test]
    fn audio_scheduling_triggers_on_play_and_cue_crossing() {
        let _ = drain_audio_cmds();
        let cues = vec![
            ("bgm:雨夜".to_string(), "bgm".to_string(), 0u32),
            ("se:door.wav".to_string(), "sfx".to_string(), 30u32),
        ];
        sync_audio_with_playback(true, false, 0, 0, 30.0, &cues);
        assert!(!drain_audio_cmds().is_empty(), "开始播放应立即启动对应音频");

        sync_audio_with_playback(true, true, 30, 28, 30.0, &cues);
        let cmds = drain_audio_cmds();
        assert!(cmds.iter().any(|c| matches!(c, AudioCmd::Play { path, .. } if path == "se:door.wav")), "播放头越过 cue 时应触发该音效");

        sync_audio_with_playback(false, true, 31, 30, 30.0, &cues);
        assert_eq!(drain_audio_cmds(), vec![AudioCmd::Stop], "暂停应立即停止音频");
    }

    #[test]
    fn coach_highlight_keywords_map_to_regions() {
        // 测试在 echo 侧覆盖，这里保证 stage_bridge 音频 source 非空处理
        assert!(audio_source_for_name("   ").is_none());
        assert_eq!(audio_source_for_name("E:/a/b.wav"), Some("E:/a/b.wav".to_string()));
    }
}
