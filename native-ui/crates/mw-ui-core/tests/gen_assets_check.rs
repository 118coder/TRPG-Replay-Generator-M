//! 生成资产完整性校验（独立于 lib.rs 编译，直接通过 #[path] 引入纯自包含 gen_assets）。
#![allow(dead_code)]

#[path = "../src/gen_assets/mod.rs"]
mod gen_assets;

use gen_assets::{changelog, cmd_zh, effect_catalog, icons, sample_compile, sample_doc, shortcuts, tokens};

/// 严格按 SVG path 规范逐条命令校验参数个数与数值合法性（不允许吞掉解析错误）。
fn validate_svg_path(d_all: &str, icon_name: &str) {
    for d in d_all.split(';') {
        validate_single_path(d.trim(), icon_name);
    }
}

fn validate_single_path(d: &str, icon_name: &str) {
    if d.is_empty() {
        panic!("{icon_name}: 空路径不应进入校验");
    }
    let b = d.as_bytes();
    let mut i = 0usize;
    let mut cur_cmd = 0u8;
    while i < b.len() {
        while i < b.len() && (b[i].is_ascii_whitespace() || b[i] == b',') {
            i += 1;
        }
        if i >= b.len() {
            break;
        }
        if b[i].is_ascii_alphabetic() {
            cur_cmd = b[i];
            i += 1;
            if cur_cmd == b'Z' || cur_cmd == b'z' {
                continue;
            }
        } else if cur_cmd == 0 {
            panic!("{icon_name}: 路径以数字开头但缺少指令字符: {d}");
        } else {
            cur_cmd = match cur_cmd {
                b'M' => b'L',
                b'm' => b'l',
                c => c,
            };
        }
        let arity = match cur_cmd.to_ascii_uppercase() {
            b'M' | b'L' | b'T' => 2,
            b'H' | b'V' => 1,
            b'C' => 6,
            b'S' | b'Q' => 4,
            b'A' => 7,
            _ => panic!("{icon_name}: 未知 SVG 指令字符 {cur_cmd} 于 {d}"),
        };
        for k in 0..arity {
            while i < b.len() && (b[i].is_ascii_whitespace() || b[i] == b',') {
                i += 1;
            }
            let start = i;
            if i < b.len() && (b[i] == b'-' || b[i] == b'+') {
                i += 1;
            }
            let mut digits = 0;
            let mut seen_dot = false;
            while i < b.len() {
                if b[i].is_ascii_digit() {
                    digits += 1;
                    i += 1;
                } else if b[i] == b'.' && !seen_dot {
                    seen_dot = true;
                    i += 1;
                } else {
                    break;
                }
            }
            assert!(digits > 0, "{icon_name}: 第 {k}/{arity} 个参数不是数字（位置 {start}）：{d}");
            if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
                i += 1;
                if i < b.len() && (b[i] == b'-' || b[i] == b'+') {
                    i += 1;
                }
                let estart = i;
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
                assert!(i > estart, "{icon_name}: 科学计数法指数不完整：{d}");
            }
            let val: f32 = std::str::from_utf8(&b[start..i])
                .unwrap()
                .parse()
                .unwrap_or_else(|_| panic!("{icon_name}: 浮点解析失败：{}", &d[start..i]));
            assert!(val.is_finite(), "{icon_name}: 非有限坐标 {val}");
        }
    }
}

fn native_root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").components().collect()
}

fn repo_root() -> std::path::PathBuf {
    native_root().parent().unwrap().to_path_buf()
}

#[test]
fn icons_table_is_non_empty_and_all_paths_parse() {
    assert!(icons::ICONS.len() >= 100, "图标表应至少有 100 个同源图标");
    for ic in icons::ICONS {
        assert!(!ic.name.is_empty(), "图标名不能为空");
        assert!(ic.vb > 0.0 && ic.vb.is_finite(), "viewBox 尺寸非法: {}", ic.name);
        assert!(ic.stroke_w > 0.0 && ic.stroke_w.is_finite(), "线宽非法: {}", ic.name);
        assert!(!ic.stroke_d.is_empty() || !ic.fill_d.is_empty(), "{} 不能为空图标", ic.name);
        if !ic.stroke_d.is_empty() {
            validate_svg_path(ic.stroke_d, ic.name);
        }
        if !ic.fill_d.is_empty() {
            validate_svg_path(ic.fill_d, ic.name);
        }
    }
    assert_eq!(icons::find_icon("i-play").unwrap().name, "play");
    assert!(icons::find_icon("logo").is_some());
}

#[test]
fn token_table_contains_core_keys_for_all_skins() {
    assert!(tokens::TOKEN_TABLE.len() >= 300, "token 表条目应充足");
    for skin in ["echo", "macos", "studio"] {
        for scheme in ["light", "dark"] {
            // CSS 变量按层叠规则继承 :root，因此 --r-1 等未在 dark 重复声明的变量走 scheme_tokens 合并后必须存在
            let merged = tokens::scheme_tokens(skin, scheme);
            for key in ["--bg-app", "--bg-raised", "--fg-1", "--accent", "--r-1"] {
                let direct_or_inherited = tokens::lookup_token(skin, scheme, key).or_else(|| {
                    merged.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
                });
                assert!(direct_or_inherited.is_some(), "缺少 token ({skin}, {scheme}, {key})");
                assert!(!direct_or_inherited.unwrap().is_empty());
            }
        }
    }
    assert_eq!(tokens::lookup_token("echo", "light", "--bg-app"), Some("#f0f0f0"));
    let full = tokens::scheme_tokens("echo", "dark");
    assert!(full.iter().any(|(k, _)| *k == "--accent"));
}

#[test]
fn changelog_matches_frontend_source_count() {
    assert!(!changelog::LATEST_VERSION.is_empty());
    assert_eq!(changelog::CHANGELOG.len(), changelog::CHANGELOG_VERSION_COUNT);
    assert!(changelog::CHANGELOG.len() >= 1);
    assert_eq!(changelog::CHANGELOG[0].version, changelog::LATEST_VERSION);

    let cl_path = repo_root().join("frontend/guide/zh-CN/changelog.json");
    if cl_path.is_file() {
        let raw = std::fs::read_to_string(&cl_path).unwrap();
        // 只依赖标准库也能精确数 versions 里的顶层 version 字段：用 v" / "date" 顶层条目锚点计数
        let expected_top = raw.matches("\"current\":").count();
        assert_eq!(
            changelog::CHANGELOG.iter().filter(|v| v.current).count(),
            expected_top,
            "current=true 的版本数应与源文件一致"
        );
        assert_eq!(changelog::CHANGELOG_VERSION_COUNT, count_top_level_versions(&raw));
    }
}

fn count_top_level_versions(raw: &str) -> usize {
    // changelog.json 每个版本对象以 "version": "v...","date": 开头
    let mut n = 0;
    let mut rest = raw;
    while let Some(pos) = rest.find("\"version\":") {
        let tail = rest[pos + 10..].trim_start();
        if tail.starts_with("\"v") || tail.starts_with("\"V") || tail.chars().take(2).collect::<String>().contains(|c: char| c.is_ascii_digit()) {
            n += 1;
        }
        rest = &rest[pos + 10..];
    }
    n
}

#[test]
fn cmd_zh_and_effect_catalog_tables_are_valid() {
    assert!(cmd_zh::TAG_NAME.len() >= 20);
    assert_eq!(cmd_zh::tag_name("fx"), Some("特效"));
    assert_eq!(cmd_zh::tag_name("camera"), Some("镜头"));
    assert_eq!(cmd_zh::method_word("cross"), Some("交叉溶解"));
    assert_eq!(cmd_zh::common_param("dur"), Some("时长"));
    assert!(!cmd_zh::MUSIC_WORD.is_empty());
    assert!(cmd_zh::SYNTHETIC_EFFECTS.len() >= 6);
    assert!(cmd_zh::SYNTHETIC_EFFECTS.iter().any(|e| e.0 == "weather.snow"));
    assert!(!cmd_zh::SYNTHETIC_PARAMS.is_empty());

    assert!(effect_catalog::EFFECT_CATALOG.len() >= 100);
    assert!(effect_catalog::EFFECT_CATALOG.iter().any(|e| e.0 == "weather.rain"));
    assert!(effect_catalog::find_effect("weather.rain").is_some());
    let film_fields = effect_catalog::effect_fields("fx.film");
    assert!(film_fields.iter().any(|(k, _, _)| *k == "amount"));
}

#[test]
fn shortcuts_and_snapshot_metadata_are_consistent() {
    assert!(shortcuts::SHORTCUT_ITEMS.len() >= 20);
    assert!(shortcuts::SHORTCUT_ITEMS.iter().any(|s| s.keys == "Ctrl+S"));
    assert!(shortcuts::SHORTCUT_ITEMS.iter().all(|s| !s.source.is_empty()));
    assert!(sample_doc::SAMPLE_DOC_SNAPSHOT_PRESENT);
    assert!(sample_compile::SAMPLE_COMPILE_SNAPSHOT_PRESENT);
    assert_eq!(sample_doc::SAMPLE_DOC_SNAPSHOT_SHA256.len(), 64);
    let snap = native_root().join(sample_doc::SAMPLE_DOC_SNAPSHOT_REL_PATH.trim_start_matches("native-ui/"));
    assert!(snap.is_file(), "离线示例快照文件应存在: {}", snap.display());
    assert_eq!(sample_doc::SAMPLE_DOC_SNAPSHOT_REL_PATH, "native-ui/generated/snapshots/sample_doc.json");
}
