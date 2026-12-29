//! 把工程写回 `.rgpj`：输出原版 JSON 结构，保留其它剧集与未知字段。
use super::config_struct;
use super::episodes::serialize_rgpj_value;
use super::merge_episode_settings;
use super::structs::{chars_struct, log_struct_with_overrides, media_struct};
use crate::model::ProjectDoc;
use serde_json::{Map, Value};

/// 把当前工程合并进原 `.rgpj`（`base`）并输出。
///
/// 只替换 `config / mediadef / chartab / logfile[episode]`，其它集与未知顶层字段原样保留，
/// 因此「只改本集」不会误删别的剧本。`base` 传 `None` 表示新建工程。
pub fn export_rgpj(
    doc: &ProjectDoc,
    base: Option<&Value>,
    episode: &str,
) -> Result<String, String> {
    let mut root: Map<String, Value> = match base {
        Some(Value::Object(m)) => m.clone(),
        _ => Map::new(),
    };
    root.insert("config".into(), config_struct(doc));
    root.insert("mediadef".into(), media_struct(&doc.media)?);
    root.insert("chartab".into(), chars_struct(&doc.chars)?);
    write_episode(&mut root, doc, episode)?;
    serialize_rgpj_value(&Value::Object(root))
}

/// 整本导出只解析一次共享表。与显式写回原文件共用分集扩展，单集错误不发布残缺工程。
pub fn export_rgpj_bundle(
    active: &str,
    order: &[String],
    docs: &std::collections::BTreeMap<String, ProjectDoc>,
) -> Result<String, String> {
    let doc = docs.get(active).ok_or("缺少当前剧本")?;
    let mut root = Map::new();
    root.insert("config".into(), config_struct(doc));
    root.insert("mediadef".into(), media_struct(&doc.media)?);
    root.insert("chartab".into(), chars_struct(&doc.chars)?);
    root.insert(
        "_moworkshop".into(),
        serde_json::json!({"episodeOrder":order,"activeEpisode":active}),
    );
    for ep in order {
        let part = docs.get(ep).ok_or_else(|| format!("缺少剧本「{ep}」"))?;
        write_episode(&mut root, part, ep).map_err(|e| format!("剧本「{ep}」：{e}"))?;
    }
    if root["logfile"]
        .as_object()
        .is_none_or(|log| log.len() != docs.len() || log.len() != order.len())
    {
        return Err("回声工程剧本目录不完整或重复".into());
    }
    serialize_rgpj_value(&Value::Object(root))
}

fn write_episode(
    root: &mut Map<String, Value>,
    doc: &ProjectDoc,
    episode: &str,
) -> Result<(), String> {
    let log = match root
        .entry("logfile")
        .or_insert_with(|| serde_json::json!({}))
    {
        Value::Object(m) => m,
        _ => return Err("回声工程剧本表损坏".into()),
    };
    log.insert(
        episode.to_string(),
        log_struct_with_overrides(&doc.rgl, Some(&doc.overrides))?,
    );
    if !doc.overrides.line_conflicts.is_empty()
        || root
            .get("_moworkshop")
            .and_then(|v| v.get("conflictsByEpisode"))
            .is_some()
    {
        let workshop = root
            .entry("_moworkshop")
            .or_insert_with(|| serde_json::json!({}))
            .as_object_mut()
            .ok_or("工程扩展无法解析，已停止保存")?;
        let episodes = workshop
            .entry("conflictsByEpisode")
            .or_insert_with(|| serde_json::json!({}))
            .as_object_mut()
            .ok_or("分集暂存格式不正确，已停止保存")?;
        if doc.overrides.line_conflicts.is_empty() {
            episodes.remove(episode);
        } else {
            episodes.insert(
                episode.into(),
                serde_json::to_value(&doc.overrides.line_conflicts).map_err(|e| e.to_string())?,
            );
        }
        if episodes.is_empty() {
            workshop.remove("conflictsByEpisode");
        }
        if workshop.is_empty() {
            root.remove("_moworkshop");
        }
    }

    merge_episode_settings(root, doc, episode)
}
