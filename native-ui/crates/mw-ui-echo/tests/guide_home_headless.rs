//! 手册全量接入 + 首页补齐 + 普通模式剩余交互 的无头测试。

use egui::{Context, Event, Key, Modifiers, Pos2, RawInput, Rect, Vec2};
use mw_ui_core::config::NativeConfig;
use mw_ui_core::frontend::{Frontend, FrontendError, UiEnv};
use mw_ui_core::state::{AppState, Mode, View};
use mw_ui_core::theme::Theme;
use mw_ui_core::tokens::{Scheme, Skin};
use mw_ui_echo::{guide, home, normal, EchoFrontend};

fn setup() -> (Context, EchoFrontend, AppState, Theme) {
    let ctx = Context::default();
    let mut fdefs = egui::FontDefinitions::default();
    if let Ok(bytes) = std::fs::read("E:/网页小工具/摸工坊/frontend/skins/echo/fonts/SourceHanSansCN-Regular.otf") {
        fdefs.font_data.insert("test-cjk".into(), egui::FontData::from_owned(bytes));
        fdefs.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "test-cjk".into());
        fdefs.families.entry(egui::FontFamily::Monospace).or_default().push("test-cjk".into());
    }
    if let Ok(bytes) = std::fs::read("C:/Windows/Fonts/msyhbd.ttc") {
        fdefs.font_data.insert("test-bold".into(), egui::FontData::from_owned(bytes));
    }
    let mut bfam = vec!["test-bold".to_string(), "test-cjk".to_string()];
    for f in fdefs.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default() {
        if !bfam.contains(&f) {
            bfam.push(f);
        }
    }
    fdefs.families.insert(egui::FontFamily::Name("mw-bold".into()), bfam);
    ctx.set_fonts(fdefs);
    mw_ui_echo::widgets::BOLD_READY.store(true, std::sync::atomic::Ordering::Relaxed);
    let mut cfg = NativeConfig::default();
    cfg.scheme = "light".into();
    let theme = Theme::from_scheme(Skin::Echo, Scheme::Light);
    let mut st = AppState::bootstrap(&cfg, true);
    st.open_project("示例·雪夜旧宅");
    st.now = 10.0;
    (ctx, EchoFrontend::new(), st, theme)
}

fn frame(ctx: &Context, fe: &mut EchoFrontend, st: &mut AppState, theme: &Theme, screen: Rect, events: Vec<Event>, t: f64) -> Result<(), FrontendError> {
    let mut out: Result<(), FrontendError> = Ok(());
    let input = RawInput { screen_rect: Some(screen), time: Some(t), events, focused: true, ..Default::default() };
    let _ = ctx.run(input, |ctx| {
        let mut env = UiEnv::new(ctx, st, theme);
        out = fe.update(&mut env);
    });
    out
}

fn key(k: Key, modifiers: Modifiers) -> Event {
    Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers }
}

#[test]
fn full_manual_counts_match_web_catalog() {
    use guide::guide_data as gd;
    assert_eq!(gd::DOC_COUNT, 81, "应完整接入 81 篇文档");
    assert_eq!(gd::TERM_COUNT, 28, "应完整接入 28 个词条");
    assert_eq!(gd::LESSON_COUNT, 19, "应完整接入 19 节跟练课");
    assert_eq!(gd::CASE_COUNT, 57, "应完整接入 57 张 UI 案例");
    assert_eq!(gd::ENTRIES.len(), 185);
    assert!(gd::DOC_COUNT >= 80);
    let doc_actual = gd::ENTRIES.iter().filter(|e| e.kind == "doc").count();
    let term_actual = gd::ENTRIES.iter().filter(|e| e.kind == "term").count();
    let lesson_actual = gd::ENTRIES.iter().filter(|e| e.kind == "lesson").count();
    assert_eq!((doc_actual, term_actual, lesson_actual), (81, 28, 19));
}

#[test]
fn manual_search_ranks_title_first_and_brief_matches_pr73() {
    // 标题精确命中应排在只出现在正文的条目前面
    let hits = guide::search_entries("简介");
    assert!(!hits.is_empty());
    let first_title = guide::guide_data::ENTRIES[hits[0]].title;
    assert!(first_title.contains("简介"), "标题命中应排第一，实际为 {first_title}");

    let bg_hits = guide::search_entries("只删配音");
    assert!(!bg_hits.is_empty(), "全文搜索应能命中正文中含该词的课程/文档");

    // PR73 brief 规则
    let short = "摸工坊是一款离线视频制作软件，支持跑团 Replay、有声视觉小说和对话视频的离线渲染与成片导出。";
    let b = guide::guide_md::brief_text(short);
    assert!(b.chars().count() >= 14 && b.chars().count() <= 88);
    assert!(b.ends_with('。') || b.ends_with('…') || b == short);
    let long_no_period: String = "测试描述".repeat(24);
    let bl = guide::guide_md::brief_text(&long_no_period);
    assert_eq!(bl.chars().count(), 83, "超长无句号应截 82 字 + 省略号，实际 {} 字", bl.chars().count());
    assert!(bl.ends_with('…'));
}

#[test]
fn manual_blocks_parse_and_headless_render_various_views() {
    let (ctx, mut fe, mut st, theme) = setup();
    st.open_guide();
    assert_eq!(st.view, View::Guide);

    // 首页目录渲染
    assert!(frame(&ctx, &mut fe, &mut st, &theme, Rect::from_min_size(Pos2::ZERO, Vec2::new(1480.0, 880.0)), vec![], 11.0).is_ok());

    // 选中第一篇正文：块解析出多个块且正文非空
    st.guide.selected = Some(0);
    st.guide.left_open = true;
    st.guide.right_open = true;
    let blocks = guide::parse_doc_blocks(0);
    assert!(blocks.len() >= 5, "首篇正文应解析出多块内容，实际 {} 块", blocks.len());
    for t in [11.1, 11.2] {
        assert!(frame(&ctx, &mut fe, &mut st, &theme, Rect::from_min_size(Pos2::ZERO, Vec2::new(1480.0, 880.0)), vec![], t).is_ok());
    }

    // 切换条目正文（跳到指令速查长文）
    if let Some(ci) = guide::guide_data::find_by_id("reference/commands") {
        st.guide.selected = Some(ci);
        assert!(!guide::parse_doc_blocks(ci).is_empty());
        assert!(frame(&ctx, &mut fe, &mut st, &theme, Rect::from_min_size(Pos2::ZERO, Vec2::new(1480.0, 880.0)), vec![], 11.3).is_ok());
        // PageDown 翻页 + End 跳底 + Home 回顶
        for (k, tt) in [(Key::PageDown, 11.4), (Key::End, 11.5), (Key::Home, 11.6)] {
            assert!(frame(&ctx, &mut fe, &mut st, &theme, Rect::from_min_size(Pos2::ZERO, Vec2::new(1480.0, 880.0)), vec![key(k, Modifiers::NONE)], tt).is_ok());
        }
    }

    // 搜索视图渲染（有结果 / 无结果 / 词条详情 / 跟练课详情）
    st.guide.query = "BGM".into();
    for t in [11.7, 11.8] {
        assert!(frame(&ctx, &mut fe, &mut st, &theme, Rect::from_min_size(Pos2::ZERO, Vec2::new(1480.0, 880.0)), vec![], t).is_ok());
    }
    st.guide.query = "完全不存在的词条zzz999".into();
    assert!(frame(&ctx, &mut fe, &mut st, &theme, Rect::from_min_size(Pos2::ZERO, Vec2::new(1480.0, 880.0)), vec![], 11.9).is_ok());
    st.guide.query.clear();
    if let Some(ti) = guide::guide_data::find_by_id("term:rgl") {
        st.guide.selected = Some(ti);
        assert!(frame(&ctx, &mut fe, &mut st, &theme, Rect::from_min_size(Pos2::ZERO, Vec2::new(1180.0, 720.0)), vec![], 12.0).is_ok());
    }
    // 窄屏抽屉
    for w in [850.0, 800.0, 700.0] {
        assert!(frame(&ctx, &mut fe, &mut st, &theme, Rect::from_min_size(Pos2::ZERO, Vec2::new(w, 640.0)), vec![], 12.2).is_ok(), "窄屏 {w} 手册渲染失败");
    }
}

#[test]
fn dialogue_parser_handles_multiple_formats_and_builds_rgl() {
    use home::home_dialog::{create_project_from_rgl, parse_dialogue_script};
    let src = "【第一幕 · 夜访】\n小白：门怎么虚掩着？\n[小黑]:先进去看看。\n老管家(紧张)：少爷，门我没有锁。\n[小白.default]:门把上有血。\n门外的风忽然停了，雪落在石阶上。\n\n第二段旁白：这只是普通句子前 half。\n";
    let p = parse_dialogue_script(src);
    assert_eq!(p.lines.len(), 7, "共 7 行台词，实际 {:?}", p.lines);
    assert_eq!(p.explicit_lines, 5, "5 行显式说话人（含第7行冒号需判断）");
    assert!(p.speakers.contains(&"小白".to_string()));
    assert!(p.speakers.contains(&"小黑".to_string()));
    assert!(p.speakers.contains(&"老管家.紧张".to_string()));
    assert!(p.speakers.contains(&"旁白".to_string()));
    assert!(p.rgl.contains("[小白]:门怎么虚掩着？"), "RGL 格式错误：{}", p.rgl);
    assert!(p.rgl.contains("[小黑]:先进去看看。"), "方括号对白应转换：{}", p.rgl);
    assert!(p.rgl.contains("[老管家.紧张]:少爷，门我没有锁。"), "带差分角色应转 [角色.差分]：{}", p.rgl);
    assert!(p.rgl.contains("[旁白]:门外的风忽然停了，雪落在石阶上。"), "纯文本旁白应转 [旁白]：{}", p.rgl);
    assert!(p.paragraphs >= 2, "空行分段统计应 ≥2，实际 {}", p.paragraphs);

    // 创建工程进普通模式
    let (ctx, mut fe, mut st, theme) = setup();
    st.go_home();
    create_project_from_rgl(&mut st, "对话稿测试工程", &p.rgl);
    assert_eq!(st.project_name.as_deref(), Some("对话稿测试工程"));
    assert_eq!(st.view, View::Workspace);
    assert_eq!(st.mode, Mode::Normal);
    assert!(st.rgl.contains("[小白]:门怎么虚掩着？"));

    // 对话稿模态弹窗无头渲染
    st.go_home();
    // 通过 egui ctx 直接设置 open 标记
    let ctx2 = &ctx;
    let _ = ctx2.run(RawInput::default(), |ctx| { egui::CentralPanel::default().show(ctx, |ui| { ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("home_smart_open"), true)); }); });
    assert!(frame(&ctx2, &mut fe, &mut st, &theme, Rect::from_min_size(Pos2::ZERO, Vec2::new(1480.0, 880.0)), vec![], 13.0).is_ok());
}

#[test]
fn normal_media_creation_writes_into_doc_media() {
    use mw_ui_echo::widgets;
    let (ctx, mut fe, mut st, theme) = setup();
    st.switch_mode(Mode::Normal);
    let before = st.doc_raw.as_ref().and_then(|d| d["media"].as_str()).unwrap_or("").to_string();
    let before_cnt = mw_ui_core::sample::sample_doc()["media"].as_str().map(|s| s.lines().filter(|l| l.contains('=')).count()).unwrap_or(0);
    let _ = before_cnt;

    // 直接通过 UI 帧上下文调用需要 Ui；改用纯函数与公开写回验证
    let (next, name) = normal::append_media_line(&before, "FreePos");
    assert!(next.contains(&name), "追加的 media 文本应包含新名称：{next}");
    assert!(next.contains("= FreePos("), "FreePos 应使用位置参数写法：{name}");
    assert_ne!(name, "", "新名称非空");

    // 连续追加同类型名称不重复
    let (next2, name2) = normal::append_media_line(&next, "FreePos");
    assert_ne!(name, name2, "连续新建同名类型不得重名");
    assert!(next2.contains(&name2));

    // Bubble 模板包含官方默认字段
    let (next3, bub_name) = normal::append_media_line(&next2, "Bubble");
    let bpos = next3.find(&format!("{bub_name} = Bubble(")).expect("新 Bubble 定义行应存在");
    assert!(next3[bpos..].contains("line_num_est=4") && next3[bpos..].contains("label_color='Lavender'"));

    // 写入 doc_raw 后解析缓存能看到新卡片
    if let Some(doc) = st.doc_raw.as_mut() {
        doc["media"] = serde_json::Value::String(next3.clone());
    }
    st.mark_dirty();
    assert!(st.dirty);
    assert!(st.rgl.contains("[小白"), "标脏不应破坏剧本");

    // 渲染媒体页（底栏 4 按钮）与刷新后的中栏网格
    for _ in 0..4 {
        assert!(frame(&ctx, &mut fe, &mut st, &theme, Rect::from_min_size(Pos2::ZERO, Vec2::new(1480.0, 880.0)), vec![], 14.0).is_ok());
    }
    let _ = widgets::BtnStyle::Primary;

    // 直接调用 normal::create_new_media 写回 st.doc_raw["media"] 并立即选中
    let m_before = st.doc_raw.as_ref().and_then(|d| d["media"].as_str()).unwrap_or("").to_string();
    let n_before = mw_ui_echo::normal::scan_missing_assets("", &m_before).len();
    let _ = n_before;
    let new_name = normal::create_new_media(&mut st, &mut fe.ui, "FreePos").expect("FreePos 应直接新建成功");
    let m_after = st.doc_raw.as_ref().and_then(|d| d["media"].as_str()).unwrap_or("").to_string();
    assert_ne!(m_after, m_before, "create_new_media 必须修改 doc.media");
    assert!(m_after.lines().any(|l| l.starts_with(&format!("{new_name} = FreePos("))), "doc.media 中应出现 {new_name} = FreePos(...)");
    assert_eq!(fe.ui.wb_sel, new_name, "新建后应立即选中新素材");
    assert!(st.dirty, "新建后应标脏");

    // 各底栏类型都能真实生成并写回
    for kind in ["Pos", "PosGrid", "BezierCurve", "Bubble", "Text", "Background", "Audio", "BGM", "Animation", "Sprite"] {
        let nm = normal::create_new_media(&mut st, &mut fe.ui, kind);
        assert!(nm.is_some(), "{kind} 新建应成功");
    }
    // Spine / Live2D 走导入提示不污染媒体白名单
    assert!(normal::create_new_media(&mut st, &mut fe.ui, "Spine").is_none());
}

#[test]
fn normal_char_script_recover_and_star_helpers_work() {
    let (ctx, mut fe, mut st, theme) = setup();
    st.switch_mode(Mode::Normal);

    // 角色新增
    let tsv0 = st.doc_raw.as_ref().and_then(|d| d["chars"].as_str()).unwrap_or("").to_string();
    let (tsv1, cn) = normal::append_char_row(&tsv0, None);
    assert!(!cn.is_empty() && tsv1.contains(&cn));
    let (_tsv2, cn2) = normal::append_char_row(&tsv1, None);
    assert_ne!(cn, cn2, "连续新增角色名不能重名");

    // 新建剧本
    let ep0_lines = st.rgl.lines().count();
    let (rgl1, ep_name) = normal::append_episode_to_rgl(&st.rgl, None);
    assert!(rgl1.contains(&format!("#s {ep_name}\n")), "应追加 #s 新剧本段");
    assert!(rgl1.lines().count() >= ep0_lines + 2);

    // 找回素材：未定义的立绘与 BGM 被识别，补入后不再缺失
    let test_rgl = "<background>:missing_bg_99\n<animation>:missing_sprite_88\n<BGM>:missing_bgm_77\n[旁白]:{missing_sfx_66;5}\n<background>:bg_street\n";
    let empty_media = "bg_street = Background(filepath='bg:street')\n";
    let missing = normal::scan_missing_assets(test_rgl, empty_media);
    let names: Vec<&str> = missing.iter().map(|m| m.name.as_str()).collect();
    for want in ["missing_bg_99", "missing_sprite_88", "missing_bgm_77", "missing_sfx_66"] {
        assert!(names.contains(&want), "找回扫描应发现 {want}，实际 {names:?}");
    }
    assert!(!names.contains(&"bg_street"), "已定义的 bg_street 不应被误报缺失");
    let (restored_media, added_cnt) = normal::restore_missing_assets(test_rgl, empty_media, None);
    assert_eq!(added_cnt, missing.len());
    assert!(normal::scan_missing_assets(test_rgl, &restored_media).is_empty(), "补入定义后再次扫描应无缺失");

    // 星标添加与移除（纯函数）
    let (with_star, n_add) = normal::normal_edit::add_asterisk_to_rgl("[小白]:你好\n[小黑]:世界\n<wait>:10\n[小白]:已有星标{*}\n");
    assert_eq!(n_add, 2, "两条纯对白行应加星标，已有星标和指令行不加");
    let (no_star, n_del) = normal::normal_edit::remove_asterisk_from_rgl(&with_star);
    assert_eq!(n_del, 3);
    assert!(!no_star.contains("{*}"));
    assert_eq!(normal::normal_edit::RAIL_ITEMS.len(), 13, "右侧工具条应为 13 项");

    // 普通模式渲染：剧本页（含 13 项工具条）+ 角色总表 + 找回素材浮层
    st.set_script("欢迎使用摸工坊\n".to_string(), "测试", false);
    if let Some(d) = st.doc_raw.as_mut() {
        d["rgl"] = serde_json::Value::String("测试\n".into());
    }
    st.rgl = "#s 开场\n[小白.default]:门是虚掩的。\n<background>:bg_street\n".into();
    st.set_script(st.rgl.clone(), "测试", false);
    assert!(frame(&ctx, &mut fe, &mut st, &theme, Rect::from_min_size(Pos2::ZERO, Vec2::new(1480.0, 880.0)), vec![], 15.0).is_ok());
    // 切到剧本页（点击左栏「当前剧本」坐标：x≈90, y≈592）模拟点击
    fe.ui.wb_fold = [false, false, false];
    let click_pos = Pos2::new(85.0, 586.0);
    let click_ev = vec![
        Event::PointerMoved(click_pos),
        Event::PointerButton { pos: click_pos, button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE },
        Event::PointerButton { pos: click_pos, button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE },
    ];
    let press_ev = vec![
        Event::PointerMoved(click_pos),
        Event::PointerButton { pos: click_pos, button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE },
    ];
    let rel_ev = vec![
        Event::PointerButton { pos: click_pos, button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE },
    ];
    assert!(frame(&ctx, &mut fe, &mut st, &theme, Rect::from_min_size(Pos2::ZERO, Vec2::new(1480.0, 880.0)), press_ev, 15.1).is_ok());
    assert!(frame(&ctx, &mut fe, &mut st, &theme, Rect::from_min_size(Pos2::ZERO, Vec2::new(1480.0, 880.0)), rel_ev, 15.15).is_ok());
    assert!(frame(&ctx, &mut fe, &mut st, &theme, Rect::from_min_size(Pos2::ZERO, Vec2::new(1480.0, 880.0)), click_ev, 15.16).is_ok());
    assert!(fe.ui.wb_active.starts_with("script-"), "点击当前剧本后应切到剧本页，实际 {}", fe.ui.wb_active);
    for t in [15.2, 15.3] {
        assert!(frame(&ctx, &mut fe, &mut st, &theme, Rect::from_min_size(Pos2::ZERO, Vec2::new(1480.0, 880.0)), vec![], t).is_ok());
    }
}

#[test]
fn home_cl_view_changelog_filter_and_fullscreen_render() {
    use home::home_changelog::{filter_entries, ClViewState};
    let all = filter_entries("all", "all", "");
    assert_eq!(all.len(), mw_ui_echo::changelog_data::TOTAL_ENTRIES);
    let fixes = filter_entries("fix", "all", "");
    assert!(!fixes.is_empty() && fixes.len() < all.len());
    for (vi, ei) in &fixes {
        assert_eq!(mw_ui_echo::changelog_data::VERSIONS[*vi].entries[*ei].category, "fix");
    }
    let q = filter_entries("all", "all", "更新记录");
    assert!(!q.is_empty());
    assert!(filter_entries("all", "all", "zzzz_not_exist_999").is_empty());

    // 打开 cl-view 整窗视图渲染两帧，再点击右上「返回首页」退出（坐标约 x=1395, y=58）
    let (ctx, mut fe, mut st, theme) = setup();
    st.go_home();
    let _ = ctx.run(RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let mut cs: ClViewState = home::home_changelog::ClViewState::default();
            cs.open = true;
            cs.query = "修复".to_string();
            mw_ui_echo::widgets::save_state(ui, "home_cl_view", cs);
        });
    });
    assert!(frame(&ctx, &mut fe, &mut st, &theme, Rect::from_min_size(Pos2::ZERO, Vec2::new(1480.0, 880.0)), vec![], 16.0).is_ok());
    assert!(frame(&ctx, &mut fe, &mut st, &theme, Rect::from_min_size(Pos2::ZERO, Vec2::new(1480.0, 880.0)), vec![key(Key::PageDown, Modifiers::NONE)], 16.1).is_ok());
    // Esc 退出整窗视图（注意 lib.rs handle_keys 会消费 Escape 事件，这里直接点「返回首页 Esc」按钮）
    let btn = Pos2::new(1480.0 - 20.0 - 54.0, 26.0);
    let click_ev = vec![
        Event::PointerMoved(btn),
        Event::PointerButton { pos: btn, button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE },
        Event::PointerButton { pos: btn, button: egui::PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE },
    ];
    assert!(frame(&ctx, &mut fe, &mut st, &theme, Rect::from_min_size(Pos2::ZERO, Vec2::new(1480.0, 880.0)), click_ev, 16.2).is_ok());
    assert!(frame(&ctx, &mut fe, &mut st, &theme, Rect::from_min_size(Pos2::ZERO, Vec2::new(1480.0, 880.0)), vec![], 16.3).is_ok());
}
