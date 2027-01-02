//! 原生音频播放（Windows MCI：winmm.dll mciSendStringW）：
//! 支持直接播放本地 WAV / MP3，工程音频（`@/xxx` 或 `E:/...`）先从服务端 `/api/asset` 下载到本地缓存文件后播放；
//! MP3 / OGG 等非 PCM 格式若 MCI 无法解码，自动通过 `/api/audio/convert` 转为 WAV 再播。

use mw_ui_core::stage_bridge::AudioCmd;
use std::path::PathBuf;
use std::sync::Arc;

#[link(name = "winmm")]
extern "system" {
    fn mciSendStringW(command: *const u16, return_string: *mut u16, return_length: u32, hwnd_callback: isize) -> u32;
}

fn mci(cmd: &str) -> (u32, String) {
    let wide: Vec<u16> = cmd.encode_utf16().chain(std::iter::once(0)).collect();
    let mut buf = vec![0u16; 512];
    let code = unsafe { mciSendStringW(wide.as_ptr(), buf.as_mut_ptr(), buf.len() as u32, 0) };
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    (code, String::from_utf16_lossy(&buf[..end]))
}

pub struct NativeAudioPlayer {
    alias: String,
    current_key: String,
    volume_pct: u32,
    cache_dir: PathBuf,
    agent: ureq::Agent,
    pub last_status: String,
    local_audio_path: Option<Arc<MutexAlias>>,
}

struct MutexAlias(std::sync::Mutex<()>);

impl Default for NativeAudioPlayer {
    fn default() -> Self {
        Self::new()
    }
}

impl NativeAudioPlayer {
    pub fn new() -> Self {
        let cache_dir = std::env::var("MW_AUDIO_CACHE_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from(r"E:\mw-build\native-audio-cache"));
        let _ = std::fs::create_dir_all(&cache_dir);
        Self {
            alias: "mwNativeAudio".to_string(),
            current_key: String::new(),
            volume_pct: 100,
            cache_dir,
            agent: ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(8)).build(),
            last_status: "空闲".to_string(),
            local_audio_path: None,
        }
    }

    pub fn stop(&mut self) {
        let _ = mci(&format!("stop {}", self.alias));
        let _ = mci(&format!("close {}", self.alias));
        self.current_key.clear();
    }

    pub fn poll(&mut self, cmds: Vec<AudioCmd>, server_url: &str, project_root_hint: &str) {
        for cmd in cmds {
            match cmd {
                AudioCmd::Stop => self.stop(),
                AudioCmd::Play { key, path, volume } => {
                    if key == self.current_key {
                        let (code, _) = mci(&format!("status {} mode", self.alias));
                        if code == 0 {
                            let (_, mode) = mci(&format!("status {} mode", self.alias));
                            if mode.contains("playing") { continue; }
                        }
                    }
                    self.stop();
                    match self.ensure_local_file(&path, server_url, project_root_hint) {
                        Ok(file) => {
                            let pstr = file.to_string_lossy().replace('/', "\\");
                            let mtype = if pstr.to_ascii_lowercase().ends_with(".wav") { "waveaudio" } else { "mpegvideo" };
                            let (code, _) = mci(&format!("open \"{}\" type {} alias {}", pstr, mtype, self.alias));
                            let opened = if code != 0 {
                                mci(&format!("open \"{}\" alias {}", pstr, self.alias)).0 == 0
                            } else { true };
                            if !opened {
                                // 非原生支持编码（如 OGG/FLAC），先尝试服务端转 WAV
                                if let Some(wav) = self.convert_to_wav(&path, server_url) {
                                    let wp = wav.to_string_lossy().replace('/', "\\");
                                    mci(&format!("open \"{}\" alias {}", wp, self.alias));
                                }
                            }
                            self.volume_pct = ((volume.clamp(0.0, 1.0)) * 1000.0).round() as u32;
                            mci(&format!("setaudio {} volume to {}", self.alias, self.volume_pct.min(1000)));
                            let (play_code, _) = mci(&format!("play {}", self.alias));
                            if play_code == 0 {
                                self.current_key = key;
                                self.last_status = format!("正在播放 {}", path.chars().take(24).collect::<String>());
                            } else {
                                self.last_status = format!("音频播放失败（MCI 码 {play_code}）");
                            }
                        }
                        Err(e) => {
                            self.last_status = format!("音频获取失败：{e}");
                        }
                    }
                }
            }
        }
    }
}

impl NativeAudioPlayer {
    fn ensure_local_file(&self, path: &str, server_url: &str, _project_root: &str) -> Result<PathBuf, String> {
        let p = path.trim().trim_matches('"');
        // 1. 磁盘绝对路径直接可读
        let clean_win = p.strip_prefix(r"\?\").unwrap_or(p);
        let local = PathBuf::from(clean_win);
        if local.is_file() {
            return Ok(local);
        }
        let base = server_url.trim_end_matches('/');
        if base.is_empty() {
            return Err("离线模式无服务端且本地文件不存在".into());
        }
        // 2. 内置音效或 @/ 素材：从服务端 /api/asset?path= 拉取字节
        let asset_url = format!("{}/api/asset?path={}", base, urlencode(p));
        let resp = self.agent.get(&asset_url).call().map_err(|e| format!("请求 {asset_url} 失败: {e}"))?;
        let ct = resp.header("content-type").unwrap_or("").to_string();
        let mut bytes = Vec::new();
        resp.into_reader().read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        if bytes.is_empty() {
            return Err("音频文件内容为空".into());
        }
        let ext = if ct.contains("wav") { "wav" } else if ct.contains("mp3") { "mp3" } else if ct.contains("ogg") { "ogg" } else {
            match std::path::Path::new(p).extension().and_then(|s| s.to_str()) {
                Some("mp3") => "mp3", Some("ogg") => "ogg", Some("flac") => "flac", _ => "wav",
            }
        };
        let name_hash = format!("{:x}", md5_like(p.as_bytes()));
        let out = self.cache_dir.join(format!("{name_hash}.{ext}"));
        std::fs::write(&out, &bytes).map_err(|e| format!("写缓存失败: {e}"))?;
        Ok(out)
    }

    fn convert_to_wav(&self, path: &str, server_url: &str) -> Option<PathBuf> {
        let base = server_url.trim_end_matches('/');
        let body = serde_json::json!({ "path": path, "format": "wav" });
        let v: serde_json::Value = self.agent.post(&format!("{base}/api/audio/convert"))
            .set("Origin", base)
            .send_json(body).ok()?
            .into_json().ok()?;
        let abs = v.get("path").and_then(|x| x.as_str())?;
        let out = PathBuf::from(abs);
        if out.is_file() { Some(out) } else { None }
    }
}

fn urlencode(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'/' | b':' => out.push(*b as char),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn md5_like(b: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &x in b {
        h ^= x as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}
