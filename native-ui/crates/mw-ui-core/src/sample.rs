//! 内置示例工程（与 Web 端 `/api/sample` 同一份数据）：离线演示 / 未连接服务端时
//! 仍可让回声普通工作台呈现与真实前端一致的项目内容（媒体库、角色表、剧本）。

use serde_json::Value;

/// 返回示例工程文档（meta / config / rgl / media / chars / overrides / portraits）。
pub fn sample_doc() -> Value {
    let raw: Value = serde_json::from_str(include_str!("sample_doc.json"))
        .expect("sample_doc.json 必须是合法 JSON");
    raw.get("doc").cloned().unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_doc_has_echo_workbench_payload() {
        let d = sample_doc();
        assert_eq!(d["meta"]["name"], "雪夜旧宅");
        assert!(d["media"].as_str().unwrap().contains("左位 = FreePos(120,760)"));
        assert!(d["chars"].as_str().unwrap().starts_with("Name\tSubtype"));
        assert!(d["rgl"].as_str().unwrap().contains("第一幕"));
    }
}
