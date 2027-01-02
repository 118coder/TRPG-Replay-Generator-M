//! 扩展弹窗：恢复点管理（`/api/project/backups`）、AI 助手与 MCP 控制台（`/api/mcp`、`/api/ai/chat`）、
//! 创意工坊预设模板包（复用演出台 60 模板与本地工坊预设目录）。全部通过 `Backend` 的 HTTP 接口与后端通信。

use crate::widgets;
use egui::{Align2, Color32, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use mw_ui_core::state::{AppState, Modal, ToastLevel};
use mw_ui_core::tokens::Tokens;
use serde_json::json;

#[derive(Clone, Default)]
pub struct BackupsState {
    pub project: String,
    pub query_name: String,
    pub loading: bool,
    pub error: String,
    pub list: Vec<(String, u64, String)>,
    pub sel: Option<usize>,
    pub as_name: String,
    pub confirm_id: Option<String>,
}

#[derive(Clone, Default)]
pub struct AiPanelState {
    pub tab: usize, // 0 = MCP 工具调用, 1 = AI 对话, 2 = 技能与提示
    pub tool_name: String,
    pub args_json: String,
    pub output: String,
    pub busy: bool,
    pub chat_input: String,
    pub chat_log: Vec<(bool, String)>,
    pub model: String,
}

fn modal_shell(ctx: &egui::Context, t: &Tokens, id: &str, title: &str, w: f32, h: f32, draw_fn: impl FnOnce(&mut Ui, Rect)) {
    let screen = ctx.screen_rect();
    let w = w.min(screen.width() - 40.0).max(300.0);
    let h = h.min(screen.height() - 40.0).max(220.0);
    let pos = Pos2::new(screen.center().x - w * 0.5, screen.center().y - h * 0.5);
    egui::Area::new(egui::Id::new((id, "win")))
        .order(mw_ui_core::layer::Layer::Dialog.order())
        .fixed_pos(pos)
        .interactable(true)
        .show(ctx, |ui| {
            let o = ui.max_rect().min;
            let win = Rect::from_min_size(o, Vec2::new(w, h));
            ui.painter().rect_filled(win, 3.0, t.bg_raised);
            ui.painter().rect_stroke(win.shrink(0.5), 3.0, Stroke::new(1.0, t.line1));
            let bar = Rect::from_min_size(o, Vec2::new(w, 38.0));
            ui.painter().rect_filled(bar, 3.0, t.bg_sunken);
            widgets::draw_bold(ui, win, Rect::from_min_size(o + Vec2::new(14.0, 0.0), Vec2::new(w - 50.0, 38.0)), title, 13.0, t.fg1, Align2::LEFT_CENTER);
            let cb = Rect::from_min_size(o + Vec2::new(w - 32.0, 8.0), Vec2::splat(22.0));
            if widgets::button(ui, format!("{id}-close"), cb, "×", crate::widgets::BtnStyle::Ghost, t, true).clicked() {
                ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("mw-extras-close"), true));
            }
            draw_fn(ui, Rect::from_min_max(Pos2::new(o.x + 12.0, bar.bottom() + 10.0), Pos2::new(win.right() - 12.0, win.bottom() - 12.0)));
        });
}

fn load_backups(st: &mut AppState, b: &mut BackupsState) {
    b.loading = true;
    b.error.clear();
    let chosen = if !b.query_name.trim().is_empty() { b.query_name.trim().to_string() } else { st.project_name.clone().unwrap_or_default() };
    if chosen.trim().is_empty() {
        b.error = "请先打开工程，或在上方输入工程名称查询恢复点".into();
        b.loading = false;
        b.project = String::new();
        return;
    }
    let name = chosen.as_str();
    b.project = name.to_string();
    match st.backend.post_json_raw("/api/project/backups", &json!({ "name": name, "action": "list" })) {
        Ok(v) => {
            b.list.clear();
            if let Some(arr) = v.get("backups").and_then(|x| x.as_array()) {
                for item in arr {
                    let id = item.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    let bytes = item.get("bytes").and_then(|x| x.as_u64()).unwrap_or(0);
                    let created = item.get("created").map(|c| c.as_str().map(str::to_string).unwrap_or_else(|| c.to_string())).unwrap_or_default();
                    if !id.is_empty() { b.list.push((id, bytes, created)); }
                }
            }
            if let Some(s) = b.sel { if s >= b.list.len() { b.sel = None; } }
        }
        Err(e) => { b.error = e.message(); }
    }
    b.loading = false;
}

pub fn draw_backups(ctx: &egui::Context, st: &mut AppState, t: &Tokens) {
    let id = egui::Id::new("extras-backups-state");
    let mut b: BackupsState = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
    let proj = st.project_name.clone().unwrap_or_default();
    if b.query_name.is_empty() { b.query_name = proj.clone(); }
    if b.list.is_empty() && b.error.is_empty() && !b.loading && b.query_name.trim() != b.project.trim() {
        load_backups(st, &mut b);
    }
    ctx.data_mut(|d| d.insert_temp(id, b.clone()));
    let mut reload = false;
    modal_shell(ctx, t, "backups", &format!("恢复点与磁盘备份 — {proj}"), 720.0, 520.0, |ui, r| {
        let mut y = r.top();
        widgets::draw_text(ui, r, Rect::from_min_size(Pos2::new(r.left(), y), Vec2::new(64.0, 24.0)), "工程名称：", 11.0, t.fg2, Align2::LEFT_CENTER);
        let mut b_edit: BackupsState = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
        widgets::text_input(ui, t, Rect::from_min_size(Pos2::new(r.left() + 64.0, y), Vec2::new(r.width() - 200.0, 24.0)), "bk-qname", &mut b_edit.query_name, "输入工程名查询备份…");
        let changed_name = b_edit.query_name.trim() != b.project.trim();
        let qname_non_empty = !b_edit.query_name.trim().is_empty();
        ctx.data_mut(|d| d.insert_temp(id, b_edit));
        if changed_name && qname_non_empty {
            let mut bb: BackupsState = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
            load_backups(st, &mut bb);
            ctx.data_mut(|d| d.insert_temp(id, bb));
            return;
        }
        y += 30.0;
        widgets::draw_text(ui, r, Rect::from_min_size(Pos2::new(r.left(), y), Vec2::new(r.width() - 90.0, 20.0)), "磁盘自动备份（每工程 ≤20 份）；恢复会另存为新工程副本，绝不覆盖当前工程。", 11.0, t.fg2, Align2::LEFT_CENTER);
        if widgets::button(ui, "backups-reload", Rect::from_min_size(Pos2::new(r.right() - 80.0, y - 2.0), Vec2::new(80.0, 24.0)), "刷新列表", crate::widgets::BtnStyle::Secondary, t, true).clicked() {
            let mut bb: BackupsState = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
            load_backups(st, &mut bb);
            ctx.data_mut(|d| d.insert_temp(id, bb));
            reload = true;
        }
        y += 28.0;
        if !b.error.is_empty() {
            widgets::draw_wrapped(ui, r, Pos2::new(r.left(), y), r.width(), &b.error, 12.0, t.danger_ink, 18.0);
            y += 38.0;
        }
        let list_h = (r.bottom() - y - 130.0).max(80.0);
        let list_r = Rect::from_min_size(Pos2::new(r.left(), y), Vec2::new(r.width(), list_h));
        ui.painter().rect_filled(list_r, 2.0, t.bg_sunken);
        ui.painter().rect_stroke(list_r, 2.0, Stroke::new(1.0, t.line1));
        if b.list.is_empty() {
            widgets::draw_text(ui, list_r, list_r, if b.loading { "正在读取…" } else { "当前工程还没有磁盘恢复点（保存工程时服务端会自动建立）" }, 12.0, t.fg3, Align2::CENTER_CENTER);
        } else {
            for (i, (bid, bytes, created)) in b.list.iter().enumerate() {
                let rr = Rect::from_min_size(Pos2::new(list_r.left() + 4.0, list_r.top() + 4.0 + i as f32 * 34.0), Vec2::new(list_r.width() - 8.0, 32.0));
                if rr.bottom() > list_r.bottom() { break; }
                let sel = b.sel == Some(i);
                ui.painter().rect_filled(rr, 2.0, if sel { t.accent_soft } else { t.bg_surface });
                if ui.interact(rr, ui.id().with(("bk-row", i)), Sense::click()).clicked() {
                    let mut bb: BackupsState = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
                    bb.sel = Some(i);
                    ctx.data_mut(|d| d.insert_temp(id, bb));
                }
                let size_kb = *bytes as f32 / 1024.0;
                widgets::draw_text(ui, rr, Rect::from_min_size(Pos2::new(rr.left() + 8.0, rr.top()), Vec2::new(180.0, rr.height())), &bid, 12.0, t.fg1, Align2::LEFT_CENTER);
                widgets::draw_text(ui, rr, Rect::from_min_size(Pos2::new(rr.left() + 195.0, rr.top()), Vec2::new(90.0, rr.height())), &format!("{:.1} KB", size_kb), 11.0, t.fg2, Align2::LEFT_CENTER);
                widgets::draw_text_fit(ui, rr, Rect::from_min_max(Pos2::new(rr.left() + 290.0, rr.top()), Pos2::new(rr.right() - 8.0, rr.bottom())), created, 11.0, t.fg3, Align2::LEFT_CENTER);
            }
        }
        y = list_r.bottom() + 10.0;
        let cur_sel_name = b.sel.and_then(|i| b.list.get(i)).map(|x| x.0.clone());
        widgets::draw_text(ui, r, Rect::from_min_size(Pos2::new(r.left(), y), Vec2::new(130.0, 24.0)), "恢复为副本名（可选）", 11.0, t.fg2, Align2::LEFT_CENTER);
        widgets::text_input(ui, t, Rect::from_min_size(Pos2::new(r.left() + 130.0, y), Vec2::new((r.width() - 140.0).max(100.0), 24.0)), "bk-asname", &mut b.as_name, "留空则自动命名为 原工程名-磁盘备份");
        y += 34.0;
        if widgets::button(ui, "bk-do-restore", Rect::from_min_size(Pos2::new(r.right() - 160.0, y), Vec2::new(160.0, 28.0)), if b.confirm_id.is_some() { "再次点击确认恢复" } else { "恢复所选恢复点" }, crate::widgets::BtnStyle::Primary, t, cur_sel_name.is_some()).clicked() {
            if let Some(bid) = cur_sel_name {
                if b.confirm_id.as_deref() != Some(bid.as_str()) {
                    b.confirm_id = Some(bid);
                    st.toast(ToastLevel::Info, "恢复会生成独立副本文件，请再点一次「再次点击确认恢复」执行");
                } else {
                    let res = st.backend.post_json_raw("/api/project/backups", &json!({ "name": proj, "action": "restore", "id": bid, "asName": b.as_name.trim() }));
                    match res {
                        Ok(v) => {
                            let new_name = v.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
                            st.toast(ToastLevel::Success, &format!("已恢复为新工程「{new_name}」"));
                            b.confirm_id = None;
                            reload = true;
                            st.refresh_projects();
                        }
                        Err(e) => { st.toast(ToastLevel::Error, &format!("恢复失败：{}", e.message())); }
                    }
                }
            }
        }
        ctx.data_mut(|d| d.insert_temp(id, b.clone()));
        if widgets::button(ui, "backups-close", Rect::from_min_size(Pos2::new(r.left(), y), Vec2::new(90.0, 28.0)), "关闭", crate::widgets::BtnStyle::Secondary, t, true).clicked() {
            st.modal = None;
        }
    });
    let close_flag = ctx.data(|d| d.get_temp::<bool>(egui::Id::new("mw-extras-close")).unwrap_or(false));
    if close_flag || reload {
        ctx.data_mut(|d| d.remove::<bool>(egui::Id::new("mw-extras-close")));
        if close_flag { st.modal = None; }
        let mut bb: BackupsState = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
        if reload { load_backups(st, &mut bb); ctx.data_mut(|d| d.insert_temp(id, bb)); }
    }
}

pub fn draw_ai(ctx: &egui::Context, st: &mut AppState, t: &Tokens) {
    let id = egui::Id::new("extras-ai-state");
    let mut a: AiPanelState = ctx.data(|d| d.get_temp(id)).unwrap_or_else(|| {
        AiPanelState { tab: 0, tool_name: "moworkshop_state".into(), args_json: "{}".into(), model: String::new(), ..Default::default() }
    });
    ctx.data_mut(|d| d.insert_temp(id, a.clone()));
    modal_shell(ctx, t, "ai-assistant", "AI 助手与 MCP 控制台（连接 moworkshop-server）", 860.0, 600.0, |ui, r| {
        let mut y = r.top();
        // 三个页签
        for (i, label) in ["MCP 工具调用", "AI 对话（/api/ai/chat）", "常用工具速查"].iter().enumerate() {
            let tr = Rect::from_min_size(Pos2::new(r.left() + i as f32 * 180.0, y), Vec2::new(172.0, 28.0));
            let act = a.tab == i;
            ui.painter().rect_filled(tr, 2.0, if act { t.solid } else { t.bg_sunken });
            widgets::draw_text(ui, tr, tr, label, 12.0, if act { t.fg_on_accent } else { t.fg1 }, Align2::CENTER_CENTER);
            if ui.interact(tr, ui.id().with(("ai-tab", i)), Sense::click()).clicked() {
                let mut aa: AiPanelState = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
                aa.tab = i;
                ctx.data_mut(|d| d.insert_temp(id, aa));
            }
        }
        y += 38.0;
        if a.tab == 0 {
            widgets::draw_text(ui, r, Rect::from_min_size(Pos2::new(r.left(), y), Vec2::new(r.width(), 20.0)), "工具名（对应服务端 MCP tools/list，如 moworkshop_compile / moworkshop_state / moworkshop_find）：", 11.0, t.fg2, Align2::LEFT_CENTER);
            y += 22.0;
            widgets::text_input(ui, t, Rect::from_min_size(Pos2::new(r.left(), y), Vec2::new(r.width() - 200.0, 25.0)), "ai-tool-name", &mut a.tool_name, "moworkshop_state");
            if widgets::button(ui, "ai-list-tools", Rect::from_min_size(Pos2::new(r.right() - 190.0, y), Vec2::new(90.0, 25.0)), "列出工具", crate::widgets::BtnStyle::Secondary, t, true).clicked() {
                let req = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {} });
                match st.backend.post_json_raw("/api/mcp", &req) {
                    Ok(v) => {
                        let mut aa: AiPanelState = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
                        aa.output = serde_json::to_string_pretty(&v.get("result").cloned().unwrap_or(v)).unwrap_or_default();
                        ctx.data_mut(|d| d.insert_temp(id, aa));
                    }
                    Err(e) => { st.toast(ToastLevel::Error, &e.message()); }
                }
            }
            if widgets::button(ui, "ai-run-tool", Rect::from_min_size(Pos2::new(r.right() - 95.0, y), Vec2::new(95.0, 25.0)), "执行工具", crate::widgets::BtnStyle::Primary, t, true).clicked() {
                let args: serde_json::Value = serde_json::from_str(&a.args_json).unwrap_or_else(|_| json!({}));
                let req = json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": { "name": a.tool_name, "arguments": args } });
                match st.backend.post_json_raw("/api/mcp", &req) {
                    Ok(v) => {
                        let mut aa: AiPanelState = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
                        aa.output = serde_json::to_string_pretty(&v).unwrap_or_default();
                        ctx.data_mut(|d| d.insert_temp(id, aa));
                    }
                    Err(e) => { st.toast(ToastLevel::Error, &e.message()); }
                }
            }
            y += 32.0;
            widgets::draw_text(ui, r, Rect::from_min_size(Pos2::new(r.left(), y), Vec2::new(r.width(), 18.0)), "参数 JSON（例如 {} 或 {\"project\":\"工程名\"}）：", 11.0, t.fg3, Align2::LEFT_CENTER);
            y += 20.0;
            widgets::text_area(ui, t, Rect::from_min_size(Pos2::new(r.left(), y), Vec2::new(r.width(), 72.0)), "ai-args-json", &mut a.args_json, 12.0);
            y += 80.0;
            widgets::draw_text(ui, r, Rect::from_min_size(Pos2::new(r.left(), y), Vec2::new(r.width(), 20.0)), "返回结果：", 11.0, t.fg2, Align2::LEFT_CENTER);
            y += 22.0;
            let mut out_clone = a.output.clone();
            widgets::text_area(ui, t, Rect::from_min_size(Pos2::new(r.left(), y), Vec2::new(r.width(), (r.bottom() - y - 36.0).max(60.0))), "ai-mcp-out", &mut out_clone, 11.0);
            if widgets::button(ui, "ai-copy-out", Rect::from_min_size(Pos2::new(r.left(), r.bottom() - 28.0), Vec2::new(120.0, 26.0)), "复制结果到剪贴板", crate::widgets::BtnStyle::Secondary, t, true).clicked() {
                ui.ctx().copy_text(a.output.clone());
                st.toast(ToastLevel::Success, "已复制到剪贴板");
            }
        } else if a.tab == 1 {
            widgets::draw_text(ui, r, Rect::from_min_size(Pos2::new(r.left(), y), Vec2::new(r.width(), 20.0)), "通过服务端 /api/ai/chat 发送消息（模型留空则由服务端默认配置决定；未配置 API Key 时会如实返回服务端错误说明）。", 11.0, t.fg2, Align2::LEFT_CENTER);
            y += 24.0;
            let log_h = (r.bottom() - y - 120.0).max(80.0);
            let lr = Rect::from_min_size(Pos2::new(r.left(), y), Vec2::new(r.width(), log_h));
            ui.painter().rect_filled(lr, 2.0, t.bg_sunken);
            let mut ly = lr.top() + 8.0;
            for (is_user, text) in a.chat_log.iter().rev().take(40).rev() {
                let prefix = if *is_user { "你：" } else { "助手：" };
                let h = widgets::draw_wrapped(ui, lr, Pos2::new(lr.left() + 8.0, ly), lr.width() - 16.0, &format!("{prefix}{text}"), 12.0, if *is_user { t.accent_ink } else { t.fg1 }, 18.0);
                ly += h + 6.0;
                if ly > lr.bottom() - 18.0 { break; }
            }
            if a.chat_log.is_empty() {
                widgets::draw_text(ui, lr, lr, "暂无对话记录。先在「设置」或服务端配置好模型 Key 后在此对话。", 12.0, t.fg3, Align2::CENTER_CENTER);
            }
            y = lr.bottom() + 8.0;
            widgets::text_input(ui, t, Rect::from_min_size(Pos2::new(r.left(), y), Vec2::new(r.width() - 190.0, 26.0)), "ai-chat-inp", &mut a.chat_input, "输入问题，例如：帮我检查当前剧本里有哪些角色…");
            if widgets::button(ui, "ai-send-chat", Rect::from_min_size(Pos2::new(r.right() - 90.0, y), Vec2::new(90.0, 26.0)), "发送", crate::widgets::BtnStyle::Primary, t, !a.chat_input.trim().is_empty()).clicked() {
                let msg = a.chat_input.trim().to_string();
                let body = if a.model.trim().is_empty() {
                    json!({ "messages": [{ "role": "user", "content": msg }], "projectContext": st.project_name })
                } else {
                    json!({ "model": a.model, "messages": [{ "role": "user", "content": msg }], "projectContext": st.project_name })
                };
                match st.backend.post_json_raw("/api/ai/chat", &body) {
                    Ok(v) => {
                        let reply = v.get("text").or_else(|| v.get("content")).or_else(|| v.get("message")).and_then(|x| x.as_str()).map(str::to_string)
                            .or_else(|| v.get("choices").and_then(|c| c.get(0)).and_then(|c| c.get("message")).and_then(|m| m.get("content")).and_then(|c| c.as_str()).map(str::to_string))
                            .unwrap_or_else(|| serde_json::to_string(&v).unwrap_or_default());
                        a.chat_log.push((true, msg.clone()));
                        a.chat_log.push((false, reply));
                        a.chat_input.clear();
                    }
                    Err(e) => {
                        a.chat_log.push((true, msg));
                        a.chat_log.push((false, format!("调用失败：{}", e.message())));
                    }
                }
            }
        } else {
            let tips = "常用 MCP 工具（可在第 1 页直接粘贴工具名运行）：";
            widgets::draw_wrapped(ui, r, Pos2::new(r.left(), y), r.width(), tips, 12.0, t.fg2, 20.0);
            y += 28.0;
            let items = [
                ("moworkshop_state", "读取当前工程状态、范围与诊断（参数 {}）"),
                ("moworkshop_compile", "编译当前或传入 doc 并返回时间轴摘要（参数 {}）"),
                ("moworkshop_get_script", "读取当前工程剧本原文（参数 {}）"),
                ("moworkshop_list_characters", "列出角色及差分信息（参数 {}）"),
                ("moworkshop_list_media", "列出媒体素材定义（参数 {}）"),
                ("moworkshop_find", "在剧本中搜索关键词（参数 {\"query\":\"门\"}）"),
            ];
            for (i, (tn, desc)) in items.iter().enumerate() {
                let rr = Rect::from_min_size(Pos2::new(r.left(), y + i as f32 * 46.0), Vec2::new(r.width(), 40.0));
                ui.painter().rect_filled(rr, 2.0, t.bg_surface);
                widgets::draw_text(ui, rr, Rect::from_min_size(rr.left_top() + Vec2::new(10.0, 0.0), Vec2::new(230.0, 40.0)), tn, 12.0, t.accent_ink, Align2::LEFT_CENTER);
                widgets::draw_text_fit(ui, rr, Rect::from_min_max(Pos2::new(rr.left() + 240.0, rr.top()), Pos2::new(rr.right() - 90.0, rr.bottom())), desc, 11.0, t.fg2, Align2::LEFT_CENTER);
                if widgets::button(ui, format!("ai-pick-{i}"), Rect::from_min_size(Pos2::new(rr.right() - 80.0, rr.top() + 8.0), Vec2::new(70.0, 24.0)), "填入", crate::widgets::BtnStyle::Secondary, t, true).clicked() {
                    let mut aa: AiPanelState = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
                    aa.tool_name = tn.to_string();
                    aa.tab = 0;
                    ctx.data_mut(|d| d.insert_temp(id, aa));
                }
            }
        }
    });
    let close_flag = ctx.data(|d| d.get_temp::<bool>(egui::Id::new("mw-extras-close")).unwrap_or(false));
    if close_flag {
        ctx.data_mut(|d| d.remove::<bool>(egui::Id::new("mw-extras-close")));
        st.modal = None;
    }
    let mut cur_a: AiPanelState = ctx.data(|d| d.get_temp(id)).unwrap_or_else(|| a.clone());
    cur_a.tool_name = a.tool_name;
    cur_a.args_json = a.args_json;
    cur_a.chat_input = a.chat_input;
    ctx.data_mut(|d| d.insert_temp(id, cur_a));
}

#[derive(Clone, Default)]
struct WorkshopState {
    tab: usize, // 0 服务端工坊模板库 / 1 单句演出预设包
    filter: String,
    pub_name: String,
    loaded: bool,
    templates: Vec<(String, String, String, String)>, // (id, name, author, describe)
    error: String,
}

/// 把服务端工坊返回的 doc 作为新会话工程在原生端直接打开（不覆盖磁盘已有工程，标脏后可由用户手动 Ctrl+S 另存）。
fn open_workshop_doc(st: &mut AppState, mut doc: serde_json::Value) {
    let name = doc.get("meta").and_then(|m| m.get("name")).and_then(|x| x.as_str()).unwrap_or("工坊模板").to_string();
    doc["meta"]["name"] = serde_json::Value::String(format!("{}-工坊副本", name.chars().take(20).collect::<String>()));
    let rgl = doc.get("rgl").and_then(|r| r.as_str()).unwrap_or("").to_string();
    st.project_name = Some(doc["meta"]["name"].as_str().unwrap_or("工坊模板").to_string());
    st.doc_raw = Some(doc);
    st.set_rgl_external(rgl);
    st.history.clear();
    st.mode_memory = [mw_ui_core::state::ModePos::default(); 5];
    st.view = mw_ui_core::state::View::Workspace;
    st.modal = None;
    st.mark_dirty();
    st.compile_now();
    st.toast(ToastLevel::Success, "已套用工坊模板到当前工作区（未写磁盘，满意后按 Ctrl+S 另存）");
}

pub fn draw_workshop(ctx: &egui::Context, st: &mut AppState, t: &Tokens) {
    let id = egui::Id::new("extras-workshop-state");
    let mut w: WorkshopState = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
    if !w.loaded {
        match st.backend.post_json_raw("/api/workshop/list", &json!({})) {
            Ok(v) => {
                if let Some(arr) = v.get("templates").and_then(|x| x.as_array()) {
                    for it in arr {
                        let tid = it.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
                        let m = &it["meta"];
                        let nm = m.get("name").and_then(|x| x.as_str()).unwrap_or("未命名模板").to_string();
                        let au = m.get("author").and_then(|x| x.as_str()).unwrap_or("").to_string();
                        let ds = m.get("describe").and_then(|x| x.as_str()).unwrap_or("").to_string();
                        if !tid.is_empty() { w.templates.push((tid, nm, au, ds)); }
                    }
                }
                w.loaded = true;
            }
            Err(e) => { w.error = e.message(); w.loaded = true; }
        }
    }
    ctx.data_mut(|d| d.insert_temp(id, w.clone()));
    modal_shell(ctx, t, "workshop", "创意工坊（服务端模板库 + 单句演出预设包）", 860.0, 580.0, |ui, r| {
        let mut y = r.top();
        for (i, lbl) in ["服务端模板库（可一键套用/发布）", "单句演出预设包（插入当前行）"].iter().enumerate() {
            let tr = Rect::from_min_size(Pos2::new(r.left() + i as f32 * 240.0, y), Vec2::new(232.0, 28.0));
            let act = w.tab == i;
            ui.painter().rect_filled(tr, 2.0, if act { t.solid } else { t.bg_sunken });
            widgets::draw_text(ui, tr, tr, lbl, 12.0, if act { t.fg_on_accent } else { t.fg1 }, Align2::CENTER_CENTER);
            if ui.interact(tr, ui.id().with(("ws-tab", i)), Sense::click()).clicked() {
                let mut ww: WorkshopState = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
                ww.tab = i;
                ctx.data_mut(|d| d.insert_temp(id, ww));
            }
        }
        y += 38.0;
        if w.tab == 0 {
            if !w.error.is_empty() {
                widgets::draw_wrapped(ui, r, Pos2::new(r.left(), y), r.width(), &format!("服务端工坊暂不可用：{}（可切到「单句演出预设包」使用内置预设）", w.error), 12.0, t.warn_ink, 20.0);
                y += 42.0;
            }
            widgets::draw_text(ui, r, Rect::from_min_size(Pos2::new(r.left(), y), Vec2::new(90.0, 24.0)), "发布当前工程：", 11.0, t.fg2, Align2::LEFT_CENTER);
            widgets::text_input(ui, t, Rect::from_min_size(Pos2::new(r.left() + 92.0, y), Vec2::new((r.width() - 230.0).max(120.0), 24.0)), "ws-pub-name", &mut w.pub_name, "输入模板名称…");
            if widgets::button(ui, "ws-publish", Rect::from_min_size(Pos2::new(r.right() - 130.0, y), Vec2::new(130.0, 24.0)), "发布到工坊", crate::widgets::BtnStyle::Primary, t, st.has_project() && !w.pub_name.trim().is_empty()).clicked() {
                if let Some(doc) = st.doc_raw.clone() {
                    match st.backend.post_json_raw("/api/workshop/publish", &json!({ "name": w.pub_name.trim(), "doc": doc, "meta": { "author": "我", "describe": "由原生界面发布" } })) {
                        Ok(v) => {
                            let nm = v.get("name").and_then(|x| x.as_str()).unwrap_or(w.pub_name.trim()).to_string();
                            st.toast(ToastLevel::Success, &format!("已发布模板「{nm}」到服务端工坊"));
                            let mut ww: WorkshopState = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
                            ww.templates.push((format!("user:{}", nm), nm.clone(), "我".into(), "由原生界面发布".into()));
                            ctx.data_mut(|d| d.insert_temp(id, ww));
                        }
                        Err(e) => { st.toast(ToastLevel::Error, &format!("发布失败：{}", e.message())); }
                    }
                }
            }
            y += 34.0;
            let list_r = Rect::from_min_size(Pos2::new(r.left(), y), Vec2::new(r.width(), (r.bottom() - y).max(60.0)));
            ui.painter().rect_filled(list_r, 2.0, t.bg_sunken);
            if w.templates.is_empty() && w.error.is_empty() {
                widgets::draw_text(ui, list_r, list_r, "正在加载工坊模板…（若无列表可确认服务端在线）", 12.0, t.fg3, Align2::CENTER_CENTER);
            }
            for (i, (tid, nm, au, ds)) in w.templates.iter().enumerate() {
                let rr = Rect::from_min_size(Pos2::new(list_r.left() + 6.0, list_r.top() + 6.0 + i as f32 * 60.0), Vec2::new(list_r.width() - 12.0, 54.0));
                if rr.bottom() > list_r.bottom() { break; }
                ui.painter().rect_filled(rr, 2.0, t.bg_surface);
                ui.painter().rect_stroke(rr.shrink(0.5), 2.0, Stroke::new(1.0, t.line1));
                widgets::draw_bold(ui, rr, Rect::from_min_size(rr.left_top() + Vec2::new(10.0, 5.0), Vec2::new(280.0, 22.0)), nm, 13.0, t.fg1, Align2::LEFT_CENTER);
                widgets::draw_text(ui, rr, Rect::from_min_size(Pos2::new(rr.left() + 12.0 + widgets::text_width(ui, nm, 13.0), rr.top() + 5.0), Vec2::new(220.0, 22.0)), &format!("作者：{au}"), 11.0, t.fg3, Align2::LEFT_CENTER);
                widgets::draw_text_fit(ui, rr, Rect::from_min_size(Pos2::new(rr.left() + 10.0, rr.top() + 28.0), Vec2::new(rr.width() - 130.0, 20.0)), ds, 11.0, t.fg2, Align2::LEFT_CENTER);
                if widgets::button(ui, format!("ws-apply-tpl-{i}"), Rect::from_min_size(Pos2::new(rr.right() - 100.0, rr.top() + 13.0), Vec2::new(90.0, 28.0)), "套用模板", crate::widgets::BtnStyle::Primary, t, true).clicked() {
                    match st.backend.post_json_raw("/api/workshop/apply", &json!({ "id": tid })) {
                        Ok(v) => {
                            if let Some(doc) = v.get("doc").cloned() { open_workshop_doc(st, doc); }
                            else { st.toast(ToastLevel::Warn, "工坊模板未返回 doc 内容"); }
                        }
                        Err(e) => { st.toast(ToastLevel::Error, &format!("套用失败：{}", e.message())); }
                    }
                }
            }
        } else {
            let presets: [(&str, &str, &str); 12] = [
                ("开场标题淡入", "文字", "<fx:text.title>:time=(0,90),text="),
                ("镜头推近强调", "镜头", "<fx:camera.push>:time=(0,45),amount=(1.18,1.18)"),
                ("镜头拉远揭示", "镜头", "<fx:camera.pull>:time=(0,45),amount=(0.85,0.85)"),
                ("雪夜飘雪氛围", "天气", "<fx:weather.snow>:amount=(0.35,0.35)"),
                ("雨夜压抑氛围", "天气", "<fx:weather.rain>:amount=(0.6,0.6)"),
                ("突然闪白惊吓", "瞬时", "<fx:fx.flash>:time=(0,15),amount=(0.8,0.2)"),
                ("暗角聚光聚焦", "画面滤镜", "<fx:fx.vignette>:amount=(0.45,0.45)"),
                ("老电影质感", "画面滤镜", "<fx:fx.film>:amount=(0.35,0.35)"),
                ("黑白回忆闪回", "画面滤镜", "<fx:fx.mono>:amount=(1,1)"),
                ("角色登场亮相", "立绘动作", "<fx:act.jump>:time=(0,24),amount=(0.4,0.4)"),
                ("场景叠化转场", "转场", "<fx:transition.cross>:time=(0,30)"),
                ("停顿强调半拍", "时间与流程", "<wait>:45"),
            ];
            for (i, (nm, cat, cmd)) in presets.iter().enumerate() {
                let col = i % 3; let row = i / 3;
                let card = Rect::from_min_size(Pos2::new(r.left() + col as f32 * (r.width() / 3.0), y + row as f32 * 108.0), Vec2::new(r.width() / 3.0 - 10.0, 100.0));
                ui.painter().rect_filled(card, 3.0, t.bg_surface);
                ui.painter().rect_stroke(card.shrink(0.5), 3.0, Stroke::new(1.0, t.line1));
                widgets::draw_bold(ui, card, Rect::from_min_size(card.left_top() + Vec2::new(10.0, 6.0), Vec2::new(card.width() - 20.0, 22.0)), nm, 13.0, t.fg1, Align2::LEFT_CENTER);
                widgets::draw_text(ui, card, Rect::from_min_size(card.left_top() + Vec2::new(10.0, 28.0), Vec2::new(card.width() - 20.0, 18.0)), cat, 11.0, t.accent_ink, Align2::LEFT_CENTER);
                if widgets::button(ui, format!("ws-apply-{i}"), Rect::from_min_size(Pos2::new(card.right() - 96.0, card.bottom() - 28.0), Vec2::new(88.0, 24.0)), "应用到剧本", crate::widgets::BtnStyle::Primary, t, st.has_project()).clicked() {
                    let mut line = cmd.to_string();
                    if line.ends_with("text=") { line.push_str(&st.project_name.clone().unwrap_or_else(|| "新章节".into())); }
                    crate::normal::insert_after_selection(st, &line);
                    st.toast(ToastLevel::Success, &format!("已插入预设「{nm}」"));
                }
            }
        }
    });
    ctx.data_mut(|d| d.insert_temp(id, w.clone()));
    let close_flag = ctx.data(|d| d.get_temp::<bool>(egui::Id::new("mw-extras-close")).unwrap_or(false));
    if close_flag {
        ctx.data_mut(|d| d.remove::<bool>(egui::Id::new("mw-extras-close")));
        st.modal = None;
    }
}

// ============================ 跟练分步引导教练层 ============================

#[derive(Clone, Default)]
pub struct CoachState {
    pub title: String,
    pub steps: Vec<String>,
    pub cur: usize,
}

/// 从 `guide_data` 的课程正文里提取「操作步骤」小节的编号/列表项（最多 12 步）。
pub fn extract_lesson_steps(lesson_id: &str) -> (String, Vec<String>) {
    let ent = crate::guide::guide_data::ENTRIES.iter().find(|e| e.kind == "lesson" && (e.id.contains(lesson_id) || e.title.contains(lesson_id)));
    let Some(e) = ent else { return (lesson_id.to_string(), Vec::new()) };
    let body = e.body;
    // 优先定位「操作步骤」或「步骤」小节，找不到则取全文里的列表项
    let start_idx = body.find("操作步骤").or_else(|| body.find("## 步骤")).unwrap_or(0);
    let slice = &body[start_idx..];
    let mut out = Vec::new();
    for raw_line in slice.lines().skip(1) {
        let line = raw_line.trim();
        if line.starts_with("## ") { break; }
        let clean = strip_md_inline(line);
        if line.starts_with("- ") || line.starts_with("* ") || (line.chars().take(3).any(|c| c.is_ascii_digit()) && line.contains('.')) || (line.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) && (line.contains(". ") || line.contains("、") || line.contains("）"))) {
            let item = clean.trim_start_matches('-').trim_start_matches('*').trim();
            if item.chars().count() >= 2 {
                out.push(item.chars().take(110).collect());
            }
        }
        if out.len() >= 12 { break; }
    }
    if out.is_empty() {
        // 兜底：取前 3 个非标题段落
        for raw_line in body.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with('!') { continue; }
            let clean = strip_md_inline(line);
            if clean.chars().count() >= 6 {
                out.push(clean.chars().take(100).collect());
            }
            if out.len() >= 4 { break; }
        }
    }
    (e.title.to_string(), out)
}

fn strip_md_inline(s: &str) -> String {
    let mut out = String::new();
    let mut skip_link = false;
    for ch in s.chars() {
        match ch {
            '*' | '`' | '`' => continue,
            '[' => { skip_link = false; continue; }
            ']' => { skip_link = true; continue; }
            '(' if skip_link => { skip_link = false; continue; }
            _ => out.push(ch),
        }
    }
    out
}

pub fn start_coach(st: &mut AppState, title: &str, steps: Vec<String>) {
    // 用全局静态 Mutex 保存教练状态（跨 Area 不依赖具体页面闭包，也不改 AppState 字段）
    coach_cell().lock().map(|mut g| *g = CoachState { title: title.to_string(), steps, cur: 0 }).ok();
    st.coach_active = true;
}

fn coach_cell() -> &'static std::sync::Mutex<CoachState> {
    static C: std::sync::OnceLock<std::sync::Mutex<CoachState>> = std::sync::OnceLock::new();
    C.get_or_init(|| std::sync::Mutex::new(CoachState::default()))
}

pub fn clear_coach() {
    if let Ok(mut g) = coach_cell().lock() {
        *g = CoachState::default();
    }
}

/// 在工作台右侧绘制跟练分步引导浮层：半透明高亮区域框 + 当前步骤卡片（上一步/下一步/查看原课/退出跟练）。
/// 本体卡片可交互，卡片外区域不遮挡底层工作台的正常鼠标操作，用户可以边练边点。

/// 根据步骤文案推断当前应高亮的界面区域（在 1480×880 基准布局上的逻辑矩形比例）。
pub fn coach_target_rect_for_step(step: &str, screen: Rect) -> Option<Rect> {
    let w = screen.width();
    let h = screen.height();
    // 顶部工具栏 / 导出 / AI
    if step.contains("导出") || step.contains("出片") || step.contains("XML") || step.contains("SRT") {
        return Some(Rect::from_min_max(Pos2::new(screen.right() - w * 0.09, screen.top()), Pos2::new(screen.right(), screen.top() + 42.0)));
    }
    if step.contains("AI") || step.contains("MCP") || step.contains("工具") {
        return Some(Rect::from_min_max(Pos2::new(screen.right() - w * 0.18, screen.top()), Pos2::new(screen.right() - w * 0.12, screen.top() + 42.0)));
    }
    if step.contains("时间轴") || step.contains("轨道") || step.contains("播放头") || step.contains("切开") || step.contains("修剪") || step.contains("关键帧") {
        return Some(Rect::from_min_max(Pos2::new(screen.left() + 48.0, screen.top() + h * 0.72), Pos2::new(screen.right() - 8.0, screen.bottom() - 28.0)));
    }
    if step.contains("监看") || step.contains("舞台") || step.contains("画布") || step.contains("预览") || step.contains("画面") {
        return Some(Rect::from_min_max(Pos2::new(screen.left() + w * 0.515, screen.top() + 90.0), Pos2::new(screen.right() - 8.0, screen.top() + h * 0.70)));
    }
    if step.contains("素材") || step.contains("立绘") || step.contains("角色库") || step.contains("资源") {
        return Some(Rect::from_min_max(Pos2::new(screen.left() + 48.0, screen.top() + 80.0), Pos2::new(screen.left() + w * 0.23, screen.top() + h * 0.70)));
    }
    if step.contains("剧本") || step.contains("台词") || step.contains("指令") || step.contains("卡片") || step.contains("RGL") {
        return Some(Rect::from_min_max(Pos2::new(screen.left() + w * 0.23, screen.top() + 80.0), Pos2::new(screen.left() + w * 0.51, screen.top() + h * 0.70)));
    }
    None
}

fn draw_spotlight_scrim(ui: &Ui, screen: Rect, hole: Option<Rect>, t: &Tokens) {
    let p = ui.painter().with_clip_rect(screen);
    let dim = egui::Color32::from_rgba_unmultiplied(8, 14, 22, 135);
    let Some(h) = hole else {
        // 无特定区域时整屏轻微压暗（不影响底部说明）
        p.rect_filled(screen, 0.0, dim);
        return;
    };
    let h = h.intersect(screen);
    // 四条矩形拼出不规则挖洞（洞保持透明可看清界面）
    if h.top() > screen.top() { p.rect_filled(Rect::from_min_max(screen.min, Pos2::new(screen.right(), h.top())), 0.0, dim); }
    if h.bottom() < screen.bottom() { p.rect_filled(Rect::from_min_max(Pos2::new(screen.left(), h.bottom()), screen.max), 0.0, dim); }
    if h.left() > screen.left() { p.rect_filled(Rect::from_min_max(Pos2::new(screen.left(), h.top()), Pos2::new(h.left(), h.bottom())), 0.0, dim); }
    if h.right() < screen.right() { p.rect_filled(Rect::from_min_max(Pos2::new(h.right(), h.top()), Pos2::new(screen.right(), h.bottom())), 0.0, dim); }
    p.rect_stroke(h, 4.0, Stroke::new(2.5, t.accent));
}

/// 左栏「?」/ 手册入口的返回快照：记录打开手册前的模式、选中行、播放头与来源视图。
/// 手册关闭（`guide.rs` 调 `st.go_home()`）后，`maybe_restore_guide_return` 在同一帧把用户送回原工作区。
#[derive(Clone, Copy)]
struct GuideReturn {
    mode: mw_ui_core::state::Mode,
    line: usize,
    frame: u32,
    was_workspace: bool,
}

/// 打开使用手册：工作区来源时暂停播放并记录原模式/选中/播放头/滚动状态；退出手册后恢复。
pub fn open_guide_preserving(ctx: &egui::Context, st: &mut AppState) {
    use mw_ui_core::state::View;
    let was_workspace = st.view == View::Workspace && st.has_project();
    ctx.data_mut(|d| {
        d.insert_temp(
            egui::Id::new("mw-guide-return"),
            GuideReturn { mode: st.mode, line: st.selection_line, frame: st.playhead_frame, was_workspace },
        )
    });
    st.playing = false;
    st.focus_preview = false;
    st.open_guide();
}

/// 手册退出后的恢复钩子（每帧由 `draw_coach_overlay` 调用，无需改 lib.rs / guide.rs）。
pub fn maybe_restore_guide_return(ctx: &egui::Context, st: &mut AppState) {
    use mw_ui_core::state::View;
    let ret = ctx.data(|d| d.get_temp::<GuideReturn>(egui::Id::new("mw-guide-return")));
    let Some(ret) = ret else { return; };
    if st.view == View::Guide {
        return;
    }
    ctx.data_mut(|d| d.remove::<GuideReturn>(egui::Id::new("mw-guide-return")));
    if ret.was_workspace && st.has_project() && st.view == View::Home {
        st.view = View::Workspace;
        st.mode = ret.mode;
        st.selection_line = ret.line.min(st.line_count().saturating_sub(1));
        st.playhead_frame = ret.frame;
        st.modal = None;
        st.playing = false;
        st.toast(ToastLevel::Info, "已返回工作台（原模式、选中行与滚动位置保持不变）");
    }
}

pub fn draw_coach_overlay(ctx: &egui::Context, st: &mut AppState, t: &Tokens) {
    maybe_restore_guide_return(ctx, st);
    if !st.coach_active || st.view != mw_ui_core::state::View::Workspace {
        if !st.coach_active { clear_coach(); }
        return;
    }
    let cur_state = coach_cell().lock().map(|g| g.clone()).unwrap_or_default();
    if cur_state.steps.is_empty() {
        st.coach_active = false;
        return;
    }
    let total = cur_state.steps.len();
    let cur = cur_state.cur.min(total - 1);
    let screen = ctx.screen_rect();
    let card_w = 340.0_f32.min(screen.width() * 0.34).max(240.0);
    let card_h = 256.0_f32;
    let pos = Pos2::new((screen.right() - card_w - 16.0).max(screen.left() + 8.0), screen.top() + t.top_h + 52.0);
    let spot_on = ctx.data(|d| d.get_temp::<bool>(egui::Id::new("mw-coach-spotlight")).unwrap_or(true));

    egui::Area::new(egui::Id::new("mw-coach-overlay"))
        .order(mw_ui_core::layer::Layer::Popover.order())
        .fixed_pos(pos)
        .interactable(true)
        .show(ctx, |ui| {
            let o = ui.max_rect().min;
            let win = Rect::from_min_size(o, Vec2::new(card_w, card_h));
            ui.allocate_rect(win, Sense::click_and_drag());
            if spot_on {
                draw_spotlight_scrim(ui, screen, coach_target_rect_for_step(&cur_state.steps[cur], screen), t);
            }
            let p = ui.painter().clone();
            p.rect_filled(win, 4.0, t.bg_raised);
            p.rect_stroke(win.shrink(0.5), 4.0, Stroke::new(1.5, t.accent));
            // 顶部标题条
            let bar = Rect::from_min_size(o, Vec2::new(card_w, 34.0));
            p.rect_filled(bar, 4.0, t.solid);
            widgets::draw_bold(ui, win, Rect::from_min_max(bar.left_top() + Vec2::new(10.0, 0.0), Pos2::new(bar.right() - 90.0, bar.bottom())), &format!("跟练 · {} ({}/{})", cur_state.title, cur + 1, total), 12.0, t.fg_on_accent, Align2::LEFT_CENTER);
            let close_r = Rect::from_min_size(Pos2::new(bar.right() - 66.0, bar.top() + 6.0), Vec2::new(58.0, 22.0));
            if widgets::button(ui, "coach-close-x", close_r, "退出 Esc", crate::widgets::BtnStyle::Ghost, t, true).clicked() {
                st.coach_active = false;
                clear_coach();
            }
            // 当前步骤内容
            widgets::draw_wrapped(ui, win, Pos2::new(o.x + 12.0, bar.bottom() + 10.0), card_w - 24.0, &cur_state.steps[cur], 12.0, t.fg1, 20.0);
            // 进度条
            let prog_r = Rect::from_min_size(Pos2::new(o.x + 12.0, win.bottom() - 46.0), Vec2::new(card_w - 24.0, 4.0));
            p.rect_filled(prog_r, 2.0, t.bg_sunken);
            p.rect_filled(Rect::from_min_size(prog_r.min, Vec2::new(prog_r.width() * ((cur + 1) as f32 / total as f32), prog_r.height())), 2.0, t.accent2);
            // 底部按钮
            let by = win.bottom() - 34.0;
            if widgets::button(ui, "coach-prev", Rect::from_min_size(Pos2::new(o.x + 12.0, by), Vec2::new(76.0, 26.0)), "上一步", crate::widgets::BtnStyle::Secondary, t, cur > 0).clicked() {
                if let Ok(mut g) = coach_cell().lock() { if g.cur > 0 { g.cur -= 1; } }
            }
            if widgets::button(ui, "coach-next", Rect::from_min_size(Pos2::new(o.x + 96.0, by), Vec2::new(96.0, 26.0)), if cur + 1 < total { "下一步 →" } else { "完成跟练 ✓" }, crate::widgets::BtnStyle::Primary, t, true).clicked() {
                if cur + 1 < total {
                    if let Ok(mut g) = coach_cell().lock() { g.cur += 1; }
                } else {
                    st.coach_active = false;
                    clear_coach();
                    st.toast(ToastLevel::Success, "本课跟练已完成！");
                }
            }
            let spot_r = Rect::from_min_size(Pos2::new(o.x + 12.0, by - 28.0), Vec2::new(card_w - 24.0, 24.0));
            if widgets::button(ui, "coach-spot-toggle", spot_r, if spot_on { "聚光高亮遮罩：已开启（点击区域可切纯卡片）" } else { "聚光高亮遮罩：已关闭（点击开启挖洞高亮）" }, crate::widgets::BtnStyle::Ghost, t, true).clicked() {
                ctx.data_mut(|d| d.insert_temp(egui::Id::new("mw-coach-spotlight"), !spot_on));
            }
            if widgets::button(ui, "coach-orig", Rect::from_min_size(Pos2::new(o.x + card_w - 104.0, by), Vec2::new(92.0, 26.0)), "查看原课", crate::widgets::BtnStyle::Ghost, t, true).clicked() {
                st.coach_active = false;
                clear_coach();
                open_guide_preserving(ctx, st);
            }
        });
}

#[cfg(test)]
mod extras_tests {
    #[test]
    fn all_nineteen_lessons_produce_coach_steps() {
        let lessons: Vec<&crate::guide::guide_data::GuideDocEntry> = crate::guide::guide_data::ENTRIES.iter().filter(|e| e.kind == "lesson").collect();
        assert_eq!(lessons.len(), 19, "应有 19 节跟练课");
        let mut non_empty = 0;
        for l in &lessons {
            let (title, steps) = super::extract_lesson_steps(l.id);
            assert!(!title.is_empty());
            if !steps.is_empty() { non_empty += 1; }
        }
        assert_eq!(non_empty, 19, "19 节课都应能提取出教练分步步骤");
    }

    #[test]
    fn coach_spotlight_targets_expected_panes() {
        let screen = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1480.0, 880.0));
        let r_tl = super::coach_target_rect_for_step("拖动时间轴片段修剪时长", screen).unwrap();
        assert!(r_tl.center().y > 700.0, "时间轴步骤应高亮底部时间轴区域");
        let r_ex = super::coach_target_rect_for_step("点击右上角导出视频", screen).unwrap();
        assert!(r_ex.right() > 1400.0 && r_ex.top() < 40.0, "导出步骤应高亮右上角导出区");
        let r_st = super::coach_target_rect_for_step("在监看舞台预览画面", screen).unwrap();
        assert!(r_st.left() > 700.0, "舞台步骤应高亮右侧监看区");
    }
}
