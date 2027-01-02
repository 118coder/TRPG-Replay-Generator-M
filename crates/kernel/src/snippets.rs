//! TAE 文本联想引擎（迁自原版 `core/GUI_Snippets.py`）。
//!
//! 两块职责：
//! - [`context_of`]：按光标上下文（光标前 `upstream` / 光标后 `downstream`）判定该弹出哪类联想菜单，
//!   对应原版 `RGLSnippets.parse_up_down_stream`（GUI_Snippets.py:387-505，30 个分支）。
//! - 菜单数据：行命令 / 设置项 / 效果值域 / 富文本开关 / 字号 / 颜色，
//!   对应原版 `RGLSnippets.Snippets`（GUI_Snippets.py:24-360）与 `init_snippets_options`。
//!
//! ## 与 Python 的三处语义对齐注意事项
//! 1. 原版全部用 `re.fullmatch`（首尾锚定）。这里每个模式都写成 `^...\z`，
//!    绝不用 `is_match` 的「子串匹配」语义。
//! 2. Python 的 `\w` 默认 Unicode（含中日韩），Rust `regex` 的 `\w` 同样默认 Unicode，
//!    因此模式里的 `\w` 可原样照抄。唯一残余差异：Rust 的 `\w` 还含组合附加符（Mn）
//!    与 ZWNJ/ZWJ，Python 不含；正常剧本里的角色名/媒体名不会出现这类字符。
//! 3. 原版有几处对空 `downstream` 取 `[0]`（如 `'<background>'`、`'<animation>'` 后接空串）
//!    会抛 `IndexError`；这里返回 [`ContextKind::NoMenu`]（不 panic）。见各分支注释。
//!
//! 本文件为 TAE 联想引擎的唯一实现，请勿在其它文件重复同一逻辑。
//!
//! 模块拆分（公共路径仍为 `snippets::*`）：
//! - `kind`：`ContextKind` 与 `menu_key`；
//! - `patterns`：上下文判定用正则表；
//! - `context`：`context_of` 光标上下文判定；
//! - `menus`：`MenuItem` 与全部联想菜单数据。

#[path = "features/snippets/kind.rs"]
mod kind;
#[path = "features/snippets/patterns.rs"]
mod patterns;
#[path = "features/snippets/context.rs"]
mod context;
#[path = "features/snippets/menus.rs"]
mod menus;

pub use context::context_of;
pub use kind::ContextKind;
pub use menus::{
    color_menu, command_menu, dot_menu, fontsize_values, rich_menu, setting_menu, unrich_menu,
    value_menu, value_menu_items, MenuItem,
};

use serde_json::{json, Value};

/// 把 [`ContextKind`] 转成前端 `rgl-context.js` 使用的 JSON 对象。
pub fn context_json(kind: &ContextKind) -> Value {
    match kind {
        ContextKind::NoMenu => Value::Null,
        ContextKind::Charactor { dot } => json!({ "type": kind.menu_key(), "dot": dot }),
        ContextKind::Subtype { name, dot } => {
            json!({ "type": kind.menu_key(), "name": name, "dot": dot })
        }
        ContextKind::Dot { comma, dot } => {
            json!({ "type": kind.menu_key(), "comma": comma, "dot": dot })
        }
        ContextKind::Audio { asterisk } => json!({ "type": kind.menu_key(), "asterisk": asterisk }),
        _ => json!({ "type": kind.menu_key() }),
    }
}

/// `snippets.*` 规则 op（经 `rules::dispatch` 同时提供给浏览器 WASM 与原生 `/api/rules`）。
pub fn dispatch(op: &str, r: &Value) -> Result<Value, String> {
    match op {
        "snippets.context" => {
            let up = r.get("up").and_then(Value::as_str).unwrap_or("");
            let down = r.get("down").and_then(Value::as_str).unwrap_or("");
            Ok(context_json(&context_of(up, down)))
        }
        "snippets.menu" => {
            let key = r.get("key").and_then(Value::as_str).unwrap_or("");
            let items = match key {
                "command" => command_menu(),
                "set" => setting_menu(),
                "rich" => rich_menu(),
                "unrich" => unrich_menu(),
                "dot" => dot_menu(),
                "color" => color_menu(),
                "fontsize" => return Ok(json!(fontsize_values())),
                other => {
                    let v = value_menu_items(other);
                    if v.is_empty() {
                        return Err(format!("未知联想菜单: {other}"));
                    }
                    v
                }
            };
            Ok(json!(items))
        }
        _ => Err("不支持的内核规则操作".into()),
    }
}

#[cfg(test)]
mod dispatch_tests {
    use super::*;

    #[test]
    fn dispatch_context_and_menu_match_expected_shapes() {
        assert_eq!(
            dispatch("snippets.context", &json!({ "up": "", "down": "" })).unwrap(),
            json!({ "type": "command" })
        );
        assert_eq!(
            dispatch("snippets.context", &json!({ "up": "[小白.", "down": "" })).unwrap(),
            json!({ "type": "subtype", "name": "小白", "dot": false })
        );
        assert_eq!(
            dispatch("snippets.context", &json!({ "up": "[小白", "down": "]:hi" })).unwrap(),
            json!({ "type": "dot", "comma": true, "dot": true })
        );
        assert_eq!(
            dispatch("snippets.context", &json!({ "up": "nope", "down": "nope" })).unwrap(),
            Value::Null
        );
        let formula = dispatch("snippets.menu", &json!({ "key": "formula" })).unwrap();
        assert_eq!(formula.as_array().unwrap().len(), 7);
        assert_eq!(formula[0]["template"], "linear");
        let fs = dispatch("snippets.menu", &json!({ "key": "fontsize" })).unwrap();
        assert_eq!(fs.as_array().unwrap().len(), 10);
        assert!(dispatch("snippets.menu", &json!({ "key": "nope" })).is_err());
    }
}
