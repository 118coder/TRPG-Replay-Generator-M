#[allow(dead_code)]
#[path = "../src/fx_console.rs"]
mod fx_console;

use std::cell::RefCell;
use std::rc::Rc;

use egui::{Context, Event, Key, Modifiers, Pos2, RawInput, Rect, Vec2};
use mw_ui_core::config::NativeConfig;
use mw_ui_core::state::{AppState, Mode, View};
use mw_ui_core::theme::Theme;
use mw_ui_core::tokens::{Scheme, Skin, Tokens};

fn init_fonts(ctx: &Context) {
    let mut fdefs = egui::FontDefinitions::default();
    if let Ok(bytes) = std::fs::read("E:/网页小工具/摸工坊/frontend/skins/echo/fonts/SourceHanSansCN-Regular.otf") {
        fdefs.font_data.insert("test-cjk".into(), egui::FontData::from_owned(bytes));
        fdefs.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "test-cjk".into());
        fdefs.families.entry(egui::FontFamily::Monospace).or_default().push("test-cjk".into());
    }
    let mut bfam = Vec::new();
    if let Ok(bytes) = std::fs::read("C:/Windows/Fonts/msyhbd.ttc") {
        fdefs.font_data.insert("test-bold".into(), egui::FontData::from_owned(bytes));
        bfam.push("test-bold".to_string());
    }
    for f in fdefs.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default() {
        bfam.push(f);
    }
    fdefs.families.insert(egui::FontFamily::Name("mw-bold".into()), bfam);
    ctx.set_fonts(fdefs);
    mw_ui_echo::widgets::BOLD_READY.store(true, std::sync::atomic::Ordering::Relaxed);
}

fn setup() -> (Context, AppState, Tokens, Theme) {
    let ctx = Context::default();
    init_fonts(&ctx);
    let cfg = NativeConfig::default();
    let theme = Theme::from_scheme(Skin::Echo, Scheme::Light);
    let mut st = AppState::bootstrap(&cfg, true);
    st.open_project("示例·雪夜旧宅");
    st.view = View::Workspace;
    st.mode = Mode::Composer;
    st.now = 10.0;
    let tokens = theme.tokens.clone();
    (ctx, st, tokens, theme)
}

fn run_frame(
    ctx: &Context,
    st: &mut AppState,
    t: &Tokens,
    fx: &mut fx_console::FxConsoleState,
    cb: &mut dyn FnMut(&fx_console::FxEntry, &mut AppState) -> String,
    events: Vec<Event>,
    time: f64,
) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1440.0, 900.0))),
        time: Some(time),
        events,
        focused: true,
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            fx_console::draw_fx_console_with(ui, st, t, fx, cb);
        });
    });
}

fn key_ev(key: Key, mods: Modifiers) -> Event {
    Event::Key { key, physical_key: Some(key), pressed: true, repeat: false, modifiers: mods }
}

#[test]
fn catalog_constants_and_entry_category_match_web() {
    assert_eq!(fx_console::MAX_RECENT, 8);
    assert_eq!(fx_console::MAX_SHOW, 24);
    assert_eq!(fx_console::MAX_CAT_SHOW, 64);
    assert_eq!(fx_console::CATS.len(), 8);
    assert_eq!(fx_console::CATS[1], ("shader", "着色器/调色"));

    let cat = fx_console::default_catalog();
    assert!(cat.effects.len() >= 280, "应从同源数据组装出完整效果目录，got {}", cat.effects.len());
    let entries = fx_console::build_entries(&cat, &fx_console::default_motion_presets(), &[]);
    assert!(entries.len() >= 340, "含固定项/效果/动作/内置预设，got {}", entries.len());

    let by_key = |k: &str| entries.iter().find(|e| e.key == k).unwrap_or_else(|| panic!("缺少条目 {}", k));
    assert_eq!(fx_console::entry_category(by_key("adjust:layer")), "shader");
    assert_eq!(fx_console::entry_category(by_key("preset:memoryStack")), "shader");
    assert_eq!(fx_console::entry_category(by_key("flip:flipX")), "act");
    assert_eq!(fx_console::entry_category(by_key("fx:cine.gblur")), "shader");
    assert_eq!(fx_console::entry_category(by_key("color:color.hue")), "shader");
    assert_eq!(fx_console::entry_category(by_key("fx:trans.dissolve")), "trans");
    assert_eq!(fx_console::entry_category(by_key("fx:curtain.close")), "curtain");
    assert!(entries.iter().any(|e| fx_console::entry_category(e) == "particle"));
    assert!(entries.iter().any(|e| fx_console::entry_category(e) == "preset"));
    assert!(entries.iter().any(|e| fx_console::entry_category(e) == "fx"));
    // 动作预设与翻转属于 act
    assert_eq!(fx_console::entry_category(by_key("motion:jump")), "act");
}

#[test]
fn initials_pinyin_covers_common_cn_and_non_han() {
    assert_eq!(fx_console::initials("色相"), "sx");
    assert_eq!(fx_console::initials("饱和度"), "bhd");
    assert_eq!(fx_console::initials("调整图层"), "dztc");
    assert_eq!(fx_console::initials("震屏"), "zp");
    assert_eq!(fx_console::initials("高斯模糊"), "gsmh");
    assert_eq!(fx_console::initials("故障"), "gz");
    assert_eq!(fx_console::initials("水平翻转"), "spfz");
    assert_eq!(fx_console::initials("回忆色调"), "hysd");
    assert_eq!(fx_console::initials("Cine Glow 发光"), "cine glow fg");
    assert_eq!(fx_console::initials(""), "");
}

#[test]
fn display_ini_extra_aliases_and_score_priorities_match_web() {
    let cat = fx_console::default_catalog();
    let entries = fx_console::build_entries(&cat, &fx_console::default_motion_presets(), &[]);
    let get = |k: &str| entries.iter().find(|e| e.key == k).unwrap();
    assert_eq!(get("adjust:layer").ini, "tztc");
    assert_eq!(get("preset:memoryStack").ini, "tztchysd");
    assert_eq!(get("color:color.exposure").ini, "bg"); // 汉字 initials 为 pg，但 DISPLAY_INI 覆盖为 bg
    assert_eq!(get("flip:flipX").ini, "spfz");
    assert_eq!(get("flip:flipY").ini, "czfz");
    assert_eq!(get("color:color.hue").ini, "sx");
    assert_eq!(get("color:color.saturation").ini, "bhd");
    assert_eq!(get("fx:fx.shake").ini, "zp");
    assert_eq!(get("fx:cine.gblur").ini, "gsmh");
    assert!(get("fx:fx.glitch").aliases.contains(&"gz".to_string()));

    // 打分优先级：1000 精确 > 900 首字母前缀 > 860 别名前缀 > 820 中文名前缀 > 700 包含 > 640 ini 包含 > 600 别名包含 > 520 id 包含 > 360 分组 > 300 子序列 > 180 doc
    let hue = get("color:color.hue");
    assert_eq!(fx_console::score_entry(hue, "sx"), 1000);
    assert_eq!(fx_console::score_entry(hue, "色相"), 1000);
    assert_eq!(fx_console::score_entry(hue, "hue"), 1000);
    assert_eq!(fx_console::score_entry(hue, ""), 1);
    assert_eq!(fx_console::score_entry(hue, "完全不存在zzz"), 0);

    let gblur = get("fx:cine.gblur");
    assert_eq!(fx_console::score_entry(gblur, "gsmh"), 1000);
    assert_eq!(fx_console::score_entry(gblur, "gsm"), 900 - (gblur.ini.chars().count() - 3) as i32);
    assert_eq!(fx_console::score_entry(gblur, "gauss"), 860);
}

#[test]
fn filter_entries_matches_web_reference_orders_and_limits() {
    let cat = fx_console::default_catalog();
    let entries = fx_console::build_entries(&cat, &fx_console::default_motion_presets(), &[]);
    let keys = |r: &fx_console::FilterResult| r.rows.iter().map(|x| x.entry.key.clone()).collect::<Vec<_>>();

    let res = fx_console::filter_entries("sx", "all", &entries, &[]);
    assert_eq!(keys(&res), vec![
        "color:color.hue", "fx:cine.slit", "fx:cine.caustics", "fx:fx.rune_circle", "fx:fx.speed",
        "fx:fx.scan", "fx:cine.streaks", "fx:cine.inkwash", "fx:cine.hexmosaic",
    ]);
    assert_eq!(keys(&fx_console::filter_entries("bhd", "all", &entries, &[])), vec!["color:color.saturation", "fx:cine.frosted"]);
    assert_eq!(keys(&fx_console::filter_entries("tztc", "all", &entries, &[])), vec!["adjust:layer", "preset:memoryStack"]);
    assert_eq!(keys(&fx_console::filter_entries("gsmh", "all", &entries, &[])), vec!["fx:cine.gblur", "fx:cine.crosshatch"]);
    assert_eq!(keys(&fx_console::filter_entries("bg", "all", &entries, &[])).first().map(String::as_str), Some("color:color.exposure"));
    assert_eq!(keys(&fx_console::filter_entries("zp", "all", &entries, &[])).first().map(String::as_str), Some("fx:fx.shake"));
    assert_eq!(keys(&fx_console::filter_entries("gz", "all", &entries, &[])).first().map(String::as_str), Some("fx:trans.glitch"));

    // MAX_SHOW=24 vs MAX_CAT_SHOW=64，且分类命中 total 与 rows 上限正确
    let trans_all = fx_console::filter_entries("", "trans", &entries, &[]);
    assert_eq!(trans_all.total, 36);
    assert_eq!(trans_all.rows.len(), 36);
    let trans_q = fx_console::filter_entries("trans", "all", &entries, &[]);
    assert_eq!(trans_q.rows.len(), fx_console::MAX_SHOW);
    let shader = fx_console::filter_entries("", "shader", &entries, &[]);
    assert!(shader.total > fx_console::MAX_CAT_SHOW && shader.rows.len() == fx_console::MAX_CAT_SHOW);
}

#[test]
fn recent_stack_max_8_dedup_and_default_order() {
    let cat = fx_console::default_catalog();
    let entries = fx_console::build_entries(&cat, &fx_console::default_motion_presets(), &[]);
    let mut rec = fx_console::RecentStack::new();
    for i in 0..12 {
        rec.push(&format!("key:{}", i));
    }
    assert_eq!(rec.len(), fx_console::MAX_RECENT);
    assert_eq!(rec.keys[0], "key:11");
    assert_eq!(rec.keys[7], "key:4");
    // 重复推入去重并置顶，不增加长度
    rec.push("key:7");
    assert_eq!(rec.len(), 8);
    assert_eq!(rec.keys[0], "key:7");

    // 空查询时：最近使用排最前（标记 recent=true），随后是 Web 默认 14 个常用推荐
    let recent = vec!["fx:fx.shake".to_string(), "color:color.hue".to_string()];
    let f = fx_console::filter_entries("", "all", &entries, &recent);
    assert_eq!(f.rows[0].entry.key, "fx:fx.shake");
    assert!(f.rows[0].recent);
    assert_eq!(f.rows[1].entry.key, "color:color.hue");
    assert!(f.rows[1].recent);
    assert_eq!(f.rows[2].entry.key, "adjust:layer");
    assert!(!f.rows[2].recent);
    assert_eq!(f.rows.len(), fx_console::MAX_SHOW);
    assert_eq!(f.total, entries.len());
}

#[test]
fn state_open_close_toggle_and_match_fx_filter() {
    let mut st = fx_console::FxConsoleState::new();
    assert!(!st.open);
    st.open();
    assert!(st.open && st.query.is_empty() && st.category == "all" && st.selected_idx == 0);
    assert!(!st.visible.is_empty());
    st.set_query("sx");
    assert_eq!(st.selected_idx, 0);
    assert_eq!(st.visible[0].entry.key, "color:color.hue");
    st.set_category("trans");
    assert!(st.visible.iter().all(|r| fx_console::entry_category(&r.entry) == "trans") || st.visible.is_empty());
    st.toggle();
    assert!(!st.open);
    st.toggle();
    assert!(st.open);

    let hits = fx_console::match_fx("gsmh", &st.entries);
    assert_eq!(hits[0].id, "cine.gblur");
    // match_fx 与 Web match 一样按 scoreEntry>0 过滤（返回全部命中项，不受 MAX_SHOW 截断）
    let many = fx_console::match_fx("fx", &st.entries);
    assert!(many.len() > fx_console::MAX_SHOW);
}

#[test]
fn headless_ctrl_space_autofocus_navigation_and_enter_variants() {
    let (ctx, mut st, t, _theme) = setup();
    let mut fx = fx_console::FxConsoleState::new();
    fx.persisted_recent = true; // 不污染本机用户最近记录
    let applied = Rc::new(RefCell::new(Vec::<(String, String)>::new()));
    let sink = applied.clone();
    let mut cb = move |e: &fx_console::FxEntry, _st: &mut AppState| -> String {
        sink.borrow_mut().push((e.key.clone(), e.name.clone()));
        format!("ok:{}", e.name)
    };

    // 未打开时 Enter/字母不响应；Ctrl+Space 呼出
    run_frame(&ctx, &mut st, &t, &mut fx, &mut cb, vec![key_ev(Key::Space, Modifiers::CTRL)], 10.01);
    assert!(fx.open, "Ctrl+Space 应呼出面板");
    assert!(ctx.memory(|m| m.has_focus(egui::Id::new("mw-fx-console-input"))), "呼出后搜索框自动聚焦");
    let first_key = fx.visible[0].entry.key.clone();

    // ArrowDown / ArrowUp 循环移动
    run_frame(&ctx, &mut st, &t, &mut fx, &mut cb, vec![key_ev(Key::ArrowDown, Modifiers::NONE)], 10.05);
    assert_eq!(fx.selected_idx, 1);
    run_frame(&ctx, &mut st, &t, &mut fx, &mut cb, vec![key_ev(Key::ArrowUp, Modifiers::NONE)], 10.10);
    assert_eq!(fx.selected_idx, 0);
    assert_eq!(fx.visible[fx.selected_idx].entry.key, first_key);

    // Shift+Enter 连续叠加：触发应用但不关闭
    run_frame(&ctx, &mut st, &t, &mut fx, &mut cb, vec![key_ev(Key::Enter, Modifiers::SHIFT)], 10.15);
    assert!(fx.open, "Shift+Enter 不应关闭面板");
    assert_eq!(applied.borrow().len(), 1);
    assert_eq!(applied.borrow()[0].0, first_key);

    // 连续两次 Shift+Enter：最近记录去重且最多 MAX_RECENT
    for i in 0..10 {
        run_frame(&ctx, &mut st, &t, &mut fx, &mut cb, vec![key_ev(Key::ArrowDown, Modifiers::NONE)], 11.0 + i as f64);
        run_frame(&ctx, &mut st, &t, &mut fx, &mut cb, vec![key_ev(Key::Enter, Modifiers::SHIFT)], 12.0 + i as f64);
    }
    assert!(fx.open);
    assert!(fx.recent.len() <= fx_console::MAX_RECENT);

    // Enter 添加并关闭，最近记录更新
    let before_close_len = fx.recent.len();
    run_frame(&ctx, &mut st, &t, &mut fx, &mut cb, vec![key_ev(Key::Enter, Modifiers::NONE)], 30.0);
    assert!(!fx.open, "Enter 添加后应关闭面板");
    assert!(fx.recent.len() >= before_close_len);
    assert!(!fx.status_msg.is_empty());

    // 再次 Ctrl+Space 呼出，Esc 关闭
    run_frame(&ctx, &mut st, &t, &mut fx, &mut cb, vec![key_ev(Key::Space, Modifiers::CTRL)], 31.0);
    assert!(fx.open);
    run_frame(&ctx, &mut st, &t, &mut fx, &mut cb, vec![key_ev(Key::Escape, Modifiers::NONE)], 31.1);
    assert!(!fx.open, "Esc 应关闭面板");
    run_frame(&ctx, &mut st, &t, &mut fx, &mut cb, vec![key_ev(Key::Space, Modifiers::CTRL)], 32.0);
    assert!(fx.open);
    run_frame(&ctx, &mut st, &t, &mut fx, &mut cb, vec![key_ev(Key::Space, Modifiers::CTRL)], 32.1);
    assert!(!fx.open, "再次 Ctrl+Space 应关闭面板");
}

#[test]
fn headless_text_input_category_click_and_row_click() {
    let (ctx, mut st, t, _theme) = setup();
    let mut fx = fx_console::FxConsoleState::new();
    fx.persisted_recent = true;
    fx.open();
    let applied = Rc::new(RefCell::new(Vec::<String>::new()));
    let sink = applied.clone();
    let mut cb = move |e: &fx_console::FxEntry, _st: &mut AppState| -> String {
        sink.borrow_mut().push(e.key.clone());
        "applied".to_string()
    };

    // 直接输入 Event::Text 到已聚焦输入框（先跑两帧让焦点稳定落入输入框）
    run_frame(&ctx, &mut st, &t, &mut fx, &mut cb, vec![], 19.9);
    assert_eq!(ctx.memory(|m| m.focused()), Some(egui::Id::new("mw-fx-console-input")));
    run_frame(&ctx, &mut st, &t, &mut fx, &mut cb, vec![Event::Text("gsmh".to_string())], 20.0);
    run_frame(&ctx, &mut st, &t, &mut fx, &mut cb, vec![], 20.05);
    assert_eq!(fx.query, "gsmh");
    assert_eq!(fx.visible[0].entry.id, "cine.gblur");

    // Enter 精确命中高斯模糊并关闭
    run_frame(&ctx, &mut st, &t, &mut fx, &mut cb, vec![key_ev(Key::Enter, Modifiers::NONE)], 20.1);
    assert!(!fx.open);
    assert_eq!(applied.borrow().as_slice(), &["fx:cine.gblur".to_string()]);
    assert_eq!(fx.recent.first().map(String::as_str), Some("fx:cine.gblur"));

    // 打开后点击分类标签（转场）精确切到 trans 分类
    fx.open();
    run_frame(&ctx, &mut st, &t, &mut fx, &mut cb, vec![], 21.0);
    run_frame(&ctx, &mut st, &t, &mut fx, &mut cb, vec![], 21.02);
    let box_w = (1440.0_f32 * 0.94).min(640.0);
    let box_x = (1440.0 - box_w) * 0.5;
    let box_y = (900.0_f32 * 0.14).min(120.0);
    // 第三个分类按钮为「转场」（前两个按钮：全部 + 着色器/调色）
    let click_pos = ctx.read_response(egui::Id::new(("fxc-cat", "trans"))).map(|r| r.rect.center()).expect("转场分类按钮 response 已注册");
    run_frame(&ctx, &mut st, &t, &mut fx, &mut cb, vec![Event::PointerMoved(click_pos)], 21.05);
    run_frame(&ctx, &mut st, &t, &mut fx, &mut cb, vec![Event::PointerButton { pos: click_pos, button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }], 21.1);
    run_frame(&ctx, &mut st, &t, &mut fx, &mut cb, vec![Event::PointerButton { pos: click_pos, button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE }], 21.12);
    run_frame(&ctx, &mut st, &t, &mut fx, &mut cb, vec![], 21.15);
    assert_eq!(fx.category, "trans", "点击分类按钮「转场」应切换 category 为 trans");

    // 点击第一行条目 -> 应用并关闭，且回调收到 trans 分类条目
    let prev_applied = applied.borrow().len();
    let row_pos = Pos2::new(box_x + box_w * 0.5, box_y + 84.0 + 26.0 + 4.0 + 22.0);
    run_frame(&ctx, &mut st, &t, &mut fx, &mut cb, vec![Event::PointerMoved(row_pos)], 21.2);
    run_frame(&ctx, &mut st, &t, &mut fx, &mut cb, vec![
        Event::PointerButton { pos: row_pos, button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE },
        Event::PointerButton { pos: row_pos, button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE },
    ], 21.25);
    run_frame(&ctx, &mut st, &t, &mut fx, &mut cb, vec![], 21.3);
    assert!(!fx.open, "点击条目后应添加并关闭面板");
    assert_eq!(applied.borrow().len(), prev_applied + 1, "点击条目应触发一次 apply_cb");

    // 点击遮罩外部关闭
    if !fx.open { fx.open(); }
    run_frame(&ctx, &mut st, &t, &mut fx, &mut cb, vec![], 22.0);
    let outside = Pos2::new(20.0, 20.0);
    run_frame(&ctx, &mut st, &t, &mut fx, &mut cb, vec![Event::PointerMoved(outside)], 22.05);
    run_frame(&ctx, &mut st, &t, &mut fx, &mut cb, vec![
        Event::PointerButton { pos: outside, button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE },
        Event::PointerButton { pos: outside, button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE },
    ], 22.1);
    run_frame(&ctx, &mut st, &t, &mut fx, &mut cb, vec![], 22.15);
    assert!(!fx.open, "点击遮罩外部应关闭面板");
}


#[test]
fn shift_click_keeps_open_and_default_apply_writes_rgl_and_persists_recent() {
    let (ctx, mut st, t, _theme) = setup();
    let mut fx = fx_console::FxConsoleState::new();
    fx.persisted_recent = true;
    fx.open();

    let before_rgl = st.rgl.clone();
    let msg = fx_console::default_apply_fx(&fx.entries[0].clone(), &mut st);
    assert!(msg.contains("已添加"), "默认应用应返回状态提示：{}", msg);
    assert_ne!(st.rgl, before_rgl, "打开工程时默认应用应写回 RGL");
    assert!(st.rgl.contains("<compose>:"), "默认应用生成 compose 行");

    // 最近记录落盘/读回：使用系统临时目录下的测试专用文件，测完即删
    let dir = std::env::temp_dir().join(format!("mw-fxc-test-{:?}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("recent.json");
    let _ = std::fs::remove_file(&path);
    {
        let mut r = fx_console::RecentStack::with_path(path.clone());
        r.push("fx:fx.shake");
        r.push("color:color.hue");
    }
    let loaded = fx_console::RecentStack::with_path(path.clone());
    assert_eq!(loaded.keys, vec!["color:color.hue", "fx:fx.shake"]); // 与 Web saveRecent 一致：最近使用排最前
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_dir(&dir);

    // Shift+点击列表行：应用但保持打开
    let applied = Rc::new(RefCell::new(0usize));
    let sink = applied.clone();
    let mut cb = move |_e: &fx_console::FxEntry, _st: &mut AppState| -> String {
        *sink.borrow_mut() += 1;
        "ok".to_string()
    };
    run_frame(&ctx, &mut st, &t, &mut fx, &mut cb, vec![], 40.0);
    let row_pos = {
        let r0 = ctx.read_response(egui::Id::new(("fxc-item", &fx.visible[0].entry.key))).expect("第一行条目已注册");
        r0.rect.center()
    };
    run_frame(&ctx, &mut st, &t, &mut fx, &mut cb, vec![Event::PointerMoved(row_pos)], 40.1);
    run_frame(&ctx, &mut st, &t, &mut fx, &mut cb, vec![
        Event::PointerButton { pos: row_pos, button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::SHIFT },
        Event::PointerButton { pos: row_pos, button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::SHIFT },
    ], 40.15);
    run_frame(&ctx, &mut st, &t, &mut fx, &mut cb, vec![], 40.2);
    assert!(fx.open, "Shift+点击条目应保持面板打开连续叠加");
    assert_eq!(*applied.borrow(), 1);

    // 无输入状态下 Home/End 边界
    run_frame(&ctx, &mut st, &t, &mut fx, &mut cb, vec![key_ev(Key::End, Modifiers::NONE)], 40.3);
    assert_eq!(fx.selected_idx, fx.visible.len() - 1);
    run_frame(&ctx, &mut st, &t, &mut fx, &mut cb, vec![key_ev(Key::Home, Modifiers::NONE)], 40.35);
    assert_eq!(fx.selected_idx, 0);
}
