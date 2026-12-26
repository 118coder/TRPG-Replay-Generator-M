//! Bounded, non-destructive dialogue takes. Input may be an authorized asset or browser recording.
use super::*;
use base64::{engine::general_purpose::STANDARD, Engine};
use std::process::Stdio;

const MS: usize = 48;
const MAX: usize = 180_000 * MS;
const MAX_BYTES: usize = 32 * 1024 * 1024;
fn wav(samples: &[i16]) -> Vec<u8> {
    audio_ops::encode_wav_pcm16(48000, 1, samples)
}

fn decode(data: Vec<u8>) -> Result<Vec<i16>, String> {
    if data.is_empty() || data.len() > MAX_BYTES {
        return Err("每份录音需在 32 MB 以内".into());
    }
    let pcm = if let Ok(wave) = audio_ops::parse_wav(&data) {
        if !(8000..=384000).contains(&wave.sample_rate)
            || wave.mono.len() > wave.sample_rate as usize * 180
        {
            return Err("录音采样率异常或超过三分钟".into());
        }
        audio_ops::resample_mono_48k(&wave)
    } else {
        // Only stdin: the decoder must not fetch network URLs or open playlists on disk.
        let ffmpeg = krender::find_ffmpeg().ok_or("此录音格式需要 FFmpeg")?;
        let mut child = krender::media_command(&ffmpeg)
            .args([
                "-nostdin",
                "-v",
                "error",
                "-protocol_whitelist",
                "pipe",
                "-i",
                "pipe:0",
                "-map",
                "0:a:0",
                "-t",
                "181",
                "-ac",
                "1",
                "-ar",
                "48000",
                "-f",
                "s16le",
                "pipe:1",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("无法启动音频解码：{e}"))?;
        let mut input = child.stdin.take().ok_or("音频输入不可用")?;
        let writer = std::thread::spawn(move || input.write_all(&data));
        let output = child.wait_with_output().map_err(|e| e.to_string())?;
        let _ = writer.join();
        if !output.status.success() {
            return Err("录音无法解码，请改用 WAV 或其他音频文件".into());
        }
        output
            .stdout
            .as_chunks::<2>()
            .0
            .iter()
            .copied()
            .map(i16::from_le_bytes)
            .collect()
    };
    if !(10 * MS..=MAX).contains(&pcm.len()) {
        return Err("单个片段需为 10 毫秒到 3 分钟的有效录音".into());
    }
    Ok(pcm)
}
fn source(app: &App, src: &Value) -> Result<Vec<i16>, String> {
    let bytes = if let Some(path) = src["path"].as_str() {
        if path.starts_with(['\\']) || path.starts_with("//") {
            return Err("请选择本机录音".into());
        }
        let file = asset_target(app, path).map_err(|e| e.2)?;
        let ext = file
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        if !matches!(
            ext.as_str(),
            "wav"
                | "ogg"
                | "opus"
                | "mp3"
                | "m4a"
                | "flac"
                | "aac"
                | "aif"
                | "aiff"
                | "wma"
                | "webm"
                | "m4b"
        ) || !file.is_file()
        {
            return Err("只支持音频素材".into());
        }
        if file.metadata().map_err(|e| e.to_string())?.len() > MAX_BYTES as u64 {
            return Err("原录音超过 32 MB".into());
        }
        fs::read(file).map_err(|e| e.to_string())?
    } else {
        let data = src["data"]
            .as_str()
            .filter(|s| s.len() <= MAX_BYTES.div_ceil(3) * 4)
            .ok_or("请选择 32 MB 以内的录音")?;
        STANDARD.decode(data).map_err(|_| "录音数据不完整")?
    };
    decode(bytes)
}
/// A 10 ms RMS gate. Require two consecutive active windows, preserve consonants and breaths.
fn islands(samples: &[i16], db: i32) -> Vec<(usize, usize)> {
    let power = (32768.0 * 10f64.powf(db as f64 / 20.)).powi(2);
    let block = 10 * MS;
    let mut groups: Vec<(usize, usize)> = vec![];
    let mut last = false;
    for (i, s) in samples.chunks(block).enumerate() {
        let active = s.iter().map(|&x| (x as f64).powi(2)).sum::<f64>() >= power * s.len() as f64;
        if active && last {
            let begin = (i - 1) * block;
            let end = ((i + 1) * block).min(samples.len());
            if let Some(prev) = groups
                .last_mut()
                .filter(|p| begin.saturating_sub(p.1) < 450 * MS)
            {
                prev.1 = end;
            } else {
                groups.push((begin, end));
            }
        }
        last = active;
    }
    groups
}
fn shorten(samples: &[i16], db: i32) -> Result<Vec<i16>, String> {
    let groups = islands(samples, db);
    if groups.is_empty() {
        return Err("这一段没有检测到明显人声，已保留原声。请调低门限或取消去静音".into());
    }
    let mut out = Vec::new();
    for (a, b) in groups {
        let begin = a.saturating_sub(70 * MS);
        let end = (b + 130 * MS).min(samples.len());
        out.extend_from_slice(&samples[begin..end]);
    }
    Ok(out)
}
fn peaks(pcm: &[i16]) -> Vec<u16> {
    pcm.chunks(pcm.len().div_ceil(200).max(1))
        .map(|s| s.iter().map(|v| v.unsigned_abs()).max().unwrap_or_default())
        .collect()
}
fn ms(samples: usize) -> usize {
    samples.div_ceil(MS)
}
fn time_frames(samples: usize, fps: u64) -> u64 {
    (samples as u64 * fps).div_ceil(48000)
}

fn process_take(pcm: &mut Vec<i16>, r: &Value, fps: u64) -> Result<(), String> {
    if let Some(frames) = r.get("fitFrames") {
        let n = frames
            .as_u64()
            .filter(|v| *v >= 1 && *v <= fps * 180)
            .ok_or("目标片长过长")?;
        let len = (n * 48000 / fps) as usize;
        let rate = pcm.len() as f64 / len as f64;
        if !(0.24..=4.1).contains(&rate) {
            return Err("录音时长不足或变速超出范围".into());
        }
        if r["pitch"] == "follow" {
            let old = std::mem::take(pcm);
            *pcm = (0..len)
                .map(|i| {
                    let p = i as f64 * rate;
                    let a = p.floor() as usize;
                    let b = (a + 1).min(old.len() - 1);
                    (old[a] as f64 + (old[b] as f64 - old[a] as f64) * p.fract()).round() as i16
                })
                .collect();
        } else if (rate - 1.).abs() > 0.0001 {
            let ffmpeg = krender::find_ffmpeg().ok_or("保持音高变速需要 FFmpeg，或选择音高跟随")?;
            let step = rate.cbrt();
            let filter = format!("atempo={step:.9},atempo={step:.9},atempo={step:.9}");
            let mut child = krender::media_command(&ffmpeg)
                .args([
                    "-nostdin",
                    "-v",
                    "error",
                    "-protocol_whitelist",
                    "pipe",
                    "-f",
                    "wav",
                    "-i",
                    "pipe:0",
                    "-af",
                    &filter,
                    "-ac",
                    "1",
                    "-ar",
                    "48000",
                    "-f",
                    "s16le",
                    "pipe:1",
                ])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| e.to_string())?;
            let mut stdin = child.stdin.take().ok_or("没有音频输入")?;
            let bytes = wav(pcm);
            let writer = std::thread::spawn(move || stdin.write_all(&bytes));
            let out = child.wait_with_output().map_err(|e| e.to_string())?;
            let _ = writer.join();
            if !out.status.success() || out.stdout.is_empty() {
                return Err("保持音高变速失败，请检查录音长度".into());
            }
            *pcm = out
                .stdout
                .as_chunks::<2>()
                .0
                .iter()
                .copied()
                .map(i16::from_le_bytes)
                .collect();
        }
        pcm.resize(len, 0);
    }
    let fade = |k: &str| -> Result<usize, String> {
        let v = r
            .get(k)
            .map_or(Some(0), Value::as_u64)
            .filter(|v| *v <= 180_000)
            .ok_or("淡入淡出时间无效")?;
        Ok((v as usize * MS).min(pcm.len()))
    };
    let (a, b) = (fade("fadeInMs")?, fade("fadeOutMs")?);
    let n = pcm.len();
    if a + b > n + MS {
        return Err("淡入与淡出合计超过片长".into());
    }
    if a + b > 0 {
        for (i, sample) in pcm.iter_mut().enumerate() {
            let mut gain = 1.;
            if i < a {
                gain = i as f64 / a as f64;
            }
            if n - i <= b {
                gain *= (n - i - 1) as f64 / b as f64;
            }
            *sample = (*sample as f64 * gain).round() as i16;
        }
    }
    Ok(())
}
#[test]
fn independent_audio_handles() {
    let mut p = vec![1000; 48000];
    process_take(
        &mut p,
        &json!({"fitFrames":15,"pitch":"follow","fadeInMs":10,"fadeOutMs":20}),
        30,
    )
    .unwrap();
    assert_eq!(p.len(), 24000);
    assert_eq!((p[0], p[500], p[23999]), (0, 1000, 0));
    assert!(process_take(&mut p, &json!({"fadeOutMs":500,"fadeInMs":200}), 30).is_err());
}

pub(super) fn run(app: &App, r: &Value) -> Result<Value, String> {
    let db = r["threshold"].as_i64().unwrap_or(-42).clamp(-65, -20) as i32;
    let fps = r["fps"].as_u64().unwrap_or(30).clamp(1, 240);
    if r["action"] == "inspect" {
        let pcm = source(app, &r["source"])?;
        let duration = ms(pcm.len()) as u64;
        let clip = &r["clip"];
        let a = clip["sourceIn"]
            .as_u64()
            .unwrap_or_default()
            .saturating_mul(1000)
            / fps;
        let len = clip["frames"]
            .as_u64()
            .unwrap_or_default()
            .saturating_mul(1000)
            .div_ceil(fps);
        let b = if len == 0 {
            duration
        } else {
            duration.min(a.saturating_add(len))
        };
        if a >= b {
            return Err("原剪辑的入点超出了录音范围".into());
        }
        return Ok(
            json!({"ok":true,"duration":duration,"fromMs":a,"toMs":b,"peaks":peaks(&pcm),
            "onsetMs":islands(&pcm,db).first().map(|v|ms(v.0)),"clipOnsetMs":islands(&pcm[a as usize*MS..(b as usize*MS).min(pcm.len())],db).first().map(|v|ms(v.0))}),
        );
    }
    if !matches!(r["action"].as_str(), Some("preview" | "apply")) {
        return Err("未知人声操作".into());
    }
    let sources = r["sources"]
        .as_array()
        .filter(|a| !a.is_empty() && a.len() <= 32)
        .ok_or("每句可使用 1–32 份录音")?;
    let parts = r["parts"]
        .as_array()
        .filter(|a| !a.is_empty() && a.len() <= 96)
        .ok_or("请保留 1–96 段人声")?;
    let mut inputs = std::collections::BTreeMap::new();
    let mut total = 0;
    let mut before = 0;
    let mut pcm = vec![];
    let mut spans = vec![];
    for part in parts {
        let i = part["index"]
            .as_u64()
            .and_then(|x| usize::try_from(x).ok())
            .filter(|x| *x < sources.len())
            .ok_or("片段来源已变更")?;
        if let std::collections::btree_map::Entry::Vacant(slot) = inputs.entry(i) {
            let samples = source(app, &sources[i])?;
            total += samples.len();
            if total > 2 * MAX {
                return Err("原始录音合计过长，请分句处理".into());
            }
            slot.insert(samples);
        }
        let input = &inputs[&i];
        let sample = |k: &str| {
            part[k]
                .as_u64()
                .filter(|v| *v <= ms(input.len()) as u64)
                .map(|v| (v as usize * MS).min(input.len()))
                .ok_or("裁剪时间超出录音范围")
        };
        let (a, b) = (sample("fromMs")?, sample("toMs")?);
        if b <= a || b - a < 10 * MS {
            return Err("每段至少保留 10 毫秒，入点须早于出点".into());
        }
        before += b - a;
        if before > MAX {
            return Err("单句拼接请控制在 3 分钟内".into());
        }
        spans.push((i, a, b));
        if r["trim"] == true {
            pcm.extend(shorten(&input[a..b], db)?);
        } else {
            pcm.extend_from_slice(&input[a..b]);
        }
    }
    process_take(&mut pcm, r, fps)?;
    let line_start = r["lineStart"].as_u64().unwrap_or_default().min(2_160_000);
    let mut start = r["start"].as_u64().unwrap_or(line_start);
    let first = islands(&pcm, db).first().map(|x| x.0);
    if r["align"] == true {
        let onset = first.ok_or("没有检测到人声起点，请调低门限或关闭自动对齐")?;
        let lead = (onset as u64 * fps + 24000) / 48000;
        start = line_start.saturating_sub(lead);
        // At frame zero there may not be enough pre-roll: omit only silent samples from the copy.
        let cut = onset.saturating_sub((line_start * 48000 / fps) as usize);
        if cut > 0 {
            pcm.drain(..cut);
        }
    }
    let clip = VoiceClip {
        start,
        source_in: 0,
        frames: time_frames(pcm.len(), fps),
    };
    if !clip.valid() {
        return Err("语音起止时间超过时间轴范围".into());
    }
    let wave = wav(&pcm);
    let receipt = format!(
        "{}:{start}:{}",
        audio_ops::hex_lower(&audio_ops::sha256(&wave)),
        clip.frames
    );
    let mut result = json!({"ok":true,"clip":clip,"ms":ms(pcm.len()),"removedMs":ms(before.saturating_sub(pcm.len())),"peaks":peaks(&pcm),"receipt":receipt,"onsetMs":first.map(ms)});
    if r["action"] == "preview" {
        result["audio"] = json!(STANDARD.encode(wave));
        return Ok(result);
    }
    if r["receipt"] != receipt {
        return Err("录音或对齐位置已变化，请重新试听".into());
    }
    let mut saved = std::collections::BTreeMap::new();
    for (i, samples) in inputs {
        let path = match sources[i]["path"].as_str() {
            Some(p) => p.to_owned(),
            None => dubbing::save(app, &wav(&samples))?,
        };
        saved.insert(i, path);
    }
    let output = dubbing::save(app, &wave)?;
    let recipe = VoiceMontage {
        output: output.clone(),
        align: r["align"] == true,
        trim: r["trim"] == true,
        threshold: db,
        handles: r.get("fitFrames").map(|_| VoiceHandles {
            fit_frames: clip.frames,
            fade_in_ms: r["fadeInMs"].as_u64().unwrap_or(0),
            fade_out_ms: r["fadeOutMs"].as_u64().unwrap_or(0),
            follow_pitch: r["pitch"] == "follow",
        }),
        parts: spans
            .into_iter()
            .map(|(i, a, b)| VoicePart {
                path: saved[&i].clone(),
                from_ms: ms(a) as u64,
                to_ms: ms(b) as u64,
            })
            .collect(),
    };
    result["montage"] = json!(recipe);
    result["tag"] = json!(format!("{{'{output}';*{:.6}}}", pcm.len() as f64 / 48000.));
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn speech_gate_keeps_handles_and_short_pauses() {
        let mut pcm = vec![0; 2000 * MS];
        pcm[200 * MS..400 * MS].fill(5000);
        pcm[1250 * MS..1450 * MS].fill(5000);
        assert_eq!(islands(&pcm, -42).len(), 2);
        assert_eq!(shorten(&pcm, -42).unwrap().len(), 800 * MS);
        pcm[500 * MS..910 * MS].fill(5000);
        assert_eq!(islands(&pcm, -42).len(), 1);
        assert!(shorten(&vec![0; MS * 100], -42).is_err());
        assert_eq!(time_frames(48001, 30), 31);
    }
}
