//! 内嵌 PNG（由 frontend/guide/zh-CN 中 webp 图转成首帧 PNG，保证无 webp feature 也可查看）。
#![allow(dead_code)]

pub static EMBEDDED_PNGS: &[(&str, &[u8])] = &[
    ("assets/normal/export-flow-demo.webp", include_bytes!("guide_assets/a126437590.png")),
    ("assets/normal/home-create-flow.webp", include_bytes!("guide_assets/d927b336a0.png")),
    ("assets/normal/home-smart-flow.webp", include_bytes!("guide_assets/30dee3a651.png")),
    ("assets/normal/live2d-hiyori-demo.webp", include_bytes!("guide_assets/037638cfc5.png")),
    ("assets/normal/normal-workflow-demo.webp", include_bytes!("guide_assets/9445d83218.png")),
    ("assets/normal/spine-warrior-attack.webp", include_bytes!("guide_assets/f055122834.png")),
    ("assets/normal/spine-warrior-skins.webp", include_bytes!("guide_assets/4a03b24fee.png")),
    ("assets/normal/zorder-preview-demo.webp", include_bytes!("guide_assets/158add62ea.png")),
    ("assets/pro/pro-mode-demo.webp", include_bytes!("guide_assets/bfea579865.png")),
    ("assets/stage/fx-console-demo.webp", include_bytes!("guide_assets/7d8b47baf4.png")),
    ("assets/start/guide-features-demo.webp", include_bytes!("guide_assets/bd337b8427.png")),
    ("assets/start/modes-switch-demo.webp", include_bytes!("guide_assets/59004574d6.png")),
    ("assets/stage/stage-mode-demo.webp", include_bytes!("guide_assets/f6dc857e27.png")),
];
