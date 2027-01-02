//! 自动生成：来自 frontend/guide/zh-CN/changelog.json（sync_from_web.py），请勿手改。

pub const PRODUCT_NAME: &str = "回声工坊：M";
pub const LATEST_VERSION: &str = "v0.2.2";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChangelogEntry {
    pub version: &'static str,
    pub date: &'static str,
    pub title: &'static str,
    pub summary: &'static str,
    pub current: bool,
    pub entry_count: usize,
    pub feature_count: usize,
    pub fix_count: usize,
    pub optimize_count: usize,
    pub bullet_count: usize,
}

pub const CHANGELOG_VERSION_COUNT: usize = 22;
pub const CHANGELOG: &[ChangelogEntry] = &[
    ChangelogEntry { version: "v0.2.2", date: "2027.01.03", title: "媒体虚拟文件夹、智能整理、分类打包、皮肤重做与架构治理", summary: "新增媒体立绘虚拟文件夹、智能文件夹一键整理与便携 ZIP 按文件夹分类打包，角色差分选立绘同步支持分组与折叠缩略图选择器；同时收录 macOS 与剪辑台皮肤原生质感重做、更新记录分类栏等宽网格优化、热更新地址与重试修复、一～九期 Rust 内核下沉与 16 个前端控制器全面拆分，以及《AI编码与架构规范》维护文档。", current: true, entry_count: 11, feature_count: 3, fix_count: 2, optimize_count: 4, bullet_count: 45 },
    ChangelogEntry { version: "v0.2.1", date: "2027.01.01", title: "更名回声工坊：M、独立热补丁分发、录制关键帧与云端语音", summary: "全模式切换大幅提速接近秒切，并修复角色列表点击跳滚动条问题；语音接口改为大白话分块说明，未连上云端语音时红底白字明确提醒；同时包含软件更名「回声工坊：M」、独立热补丁分发、演出台录制关键帧与阿里云云端语音。", current: false, entry_count: 17, feature_count: 6, fix_count: 2, optimize_count: 7, bullet_count: 94 },
    ChangelogEntry { version: "v0.2.0", date: "2026.12.29", title: "引导手册图文升级、全模式快捷键统一与响应式阅读", summary: "使用手册扩充至 81 篇并上线 WebP 动图灯箱、词条百科与划选右键复制，同时统一五大模式快捷键并完成窄屏抽屉自适应。", current: false, entry_count: 6, feature_count: 2, fix_count: 0, optimize_count: 2, bullet_count: 32 },
    ChangelogEntry { version: "v0.1.9", date: "2026.12.28", title: "便携工程 ZIP 搬运方案与引导模式整窗改版", summary: "推出解压即用的便携工程 ZIP 搬运方案，引导模式从浮窗改为占满整窗的官方两栏目录结构。", current: false, entry_count: 5, feature_count: 1, fix_count: 0, optimize_count: 2, bullet_count: 16 },
    ChangelogEntry { version: "v0.1.8", date: "2026.12.28", title: "五层数据恢复体系与服务端滚动磁盘备份", summary: "补齐保存前快照、草稿自动留存、删除覆盖守护、跨机恢复包与滚动磁盘备份五层数据保护。", current: false, entry_count: 4, feature_count: 3, fix_count: 0, optimize_count: 0, bullet_count: 16 },
    ChangelogEntry { version: "v0.1.7", date: "2026.12.28", title: "战斗剧本数据库、12 档多机位运镜、韩语互译与技能音效", summary: "战斗模式支持先备卡与手动布阵，新增 12 档运镜与多机位、韩语脚本互译及技能释放音效。", current: false, entry_count: 5, feature_count: 3, fix_count: 0, optimize_count: 1, bullet_count: 17 },
    ChangelogEntry { version: "v0.1.6", date: "2026.12.27", title: "战斗剧本独立第五模式、自定义地图与手操回合", summary: "「战斗剧本」正式升级为主窗口第五模式，补齐可扩展地图、四语脚本、手操走位与外观编辑。", current: false, entry_count: 5, feature_count: 4, fix_count: 0, optimize_count: 0, bullet_count: 19 },
    ChangelogEntry { version: "v0.1.5", date: "2026.12.27", title: "离线引导文档中心上线与专业/演出台百项交互精修", summary: "专业模式与演出台 100 项交互优化全部落地，同时上线离线使用手册、12 节实战跟练与战斗原型。", current: false, entry_count: 5, feature_count: 0, fix_count: 0, optimize_count: 3, bullet_count: 16 },
    ChangelogEntry { version: "v0.1.4", date: "2026.12.27", title: "单文件内置 FFmpeg、时间轴大小节独立编辑与人声剪辑", summary: "发布内嵌前端与 FFmpeg 的纯单文件可执行版，专业时间轴实现大小节两级编辑与人声静音整理。", current: false, entry_count: 5, feature_count: 2, fix_count: 0, optimize_count: 2, bullet_count: 17 },
    ChangelogEntry { version: "v0.1.3", date: "2026.12.26", title: "显卡 NVENC 兼容提速、演出台启动台与原创示范立绘", summary: "兼容老显卡 NVENC 并完成导出直封装提速，上线演出台启动台、双栏模板画廊与全新品牌图标。", current: false, entry_count: 5, feature_count: 1, fix_count: 1, optimize_count: 2, bullet_count: 15 },
    ChangelogEntry { version: "v0.1.2", date: "2026.12.25", title: "演出台 AE 化全面落地、版本基线统一与站位基准", summary: "演出台完成 AE 风格菜单/时间尺/图形编辑器改造，统一产品版本至 0.2.0 并以媒体库立绘为 AVG 站位基准。", current: false, entry_count: 4, feature_count: 0, fix_count: 0, optimize_count: 3, bullet_count: 16 },
    ChangelogEntry { version: "v0.1.1", date: "2026.12.24", title: "AE 逐属性关键帧、调整图层、FX Console 与骨骼内核化", summary: "容器时间轴支持逐属性打点与调整图层，新增 FX Console 首字母快搜，并将 Spine/Live2D 校验下沉内核。", current: false, entry_count: 5, feature_count: 2, fix_count: 0, optimize_count: 2, bullet_count: 16 },
    ChangelogEntry { version: "v0.1.0", date: "2026.12.24", title: "字体度量统一对齐、GIF 跨句连播与前后端模块化拆分", summary: "彻底解决气泡文字偏移问题，GIF 立绘按全局时间跨句连播，并完成前后端大规模模块化拆分。", current: false, entry_count: 4, feature_count: 0, fix_count: 2, optimize_count: 1, bullet_count: 13 },
    ChangelogEntry { version: "v0.0.9", date: "2026.12.23", title: "Spine 多版本立绘接入、文字混合选项与超级键 v2", summary: "支持 Spine 3.7–4.3 多版本立绘与皮肤图层叠加，升级文字混合选项、超级键 v2 与固定预览。", current: false, entry_count: 4, feature_count: 2, fix_count: 1, optimize_count: 0, bullet_count: 12 },
    ChangelogEntry { version: "v0.0.8", date: "2026.12.22", title: "EMPROJ3 便携工程容器、GPU 硬编预设与全站交互加固", summary: "升级带双层校验的 EMPROJ3 工程格式，接入 GPU 硬编与 Voukoder 预设并完成 46 项全站交互优化。", current: false, entry_count: 5, feature_count: 1, fix_count: 0, optimize_count: 3, bullet_count: 15 },
    ChangelogEntry { version: "v0.0.7", date: "2026.12.22", title: "统一工程内容识别、拖入打开、运行诊断与回声配色还原", summary: "工程打开改为按文件内容识别并支持拖拽，加入预览防卡死与诊断日志，还原回声工坊原版视觉。", current: false, entry_count: 5, feature_count: 2, fix_count: 1, optimize_count: 1, bullet_count: 16 },
    ChangelogEntry { version: "v0.0.6", date: "2026.12.21", title: "内置零延迟资源管理器、自定义轨道与全局交叉淡化", summary: "新增零延迟素材资源管理器与内置 FFmpeg，上线自定义轨道、背景音乐余弦交叉淡化与 PR 式切口。", current: false, entry_count: 5, feature_count: 2, fix_count: 1, optimize_count: 1, bullet_count: 17 },
    ChangelogEntry { version: "v0.0.5", date: "2026.12.20", title: "单文件工程格式、统一命名元组语法与卡片精确交互", summary: "工程保存切换为单文件 .emprojects，新增指令统一为命名元组语法，并完善卡片跟随与精确插入。", current: false, entry_count: 5, feature_count: 0, fix_count: 2, optimize_count: 2, bullet_count: 17 },
    ChangelogEntry { version: "v0.0.4", date: "2026.12.19", title: "内核增量编译加速、五语言指令互译与音效魔术", summary: "实现增量编译与同帧预览链路，上线五语言指令显示映射、短指令音效魔术与互动席位制。", current: false, entry_count: 5, feature_count: 2, fix_count: 0, optimize_count: 2, bullet_count: 17 },
    ChangelogEntry { version: "v0.0.3", date: "2026.12.18", title: "共享规则 WASM 同源、10 角色容量与黑白蒙版双导出", summary: "跨端规则收敛至同源 WASM，同屏上限扩至 10 角色，上线专业画布编辑、层级时间轴与黑白蒙版导出。", current: false, entry_count: 5, feature_count: 3, fix_count: 0, optimize_count: 1, bullet_count: 17 },
    ChangelogEntry { version: "v0.0.2", date: "2026.12.16", title: "离线逐帧出片管线、回声能力全量移植与互动对话模式", summary: "打通整集离线出片、素材找回、本地配音与回声工坊全量能力移植，新增互动对话模式与自动更新。", current: false, entry_count: 5, feature_count: 3, fix_count: 0, optimize_count: 1, bullet_count: 18 },
    ChangelogEntry { version: "v0.0.1", date: "2026.12.12", title: "项目立项、Rust 内核数据互通与多模式工作台起步", summary: "确立跑团 Replay 视频工具定位，落地 Rust 内核与 Tauri 2 桌面壳，实现回声工程数据层零差异互通。", current: false, entry_count: 5, feature_count: 3, fix_count: 0, optimize_count: 1, bullet_count: 17 },
];
