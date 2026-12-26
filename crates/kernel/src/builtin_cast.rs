//! The only two bundled protagonists. User-authored cast tables are independent.
pub struct Role {
    pub name: &'static str,
    pub key: &'static str,
    pub bubble: &'static str,
    pub variants: [(&'static str, &'static str, u16); 6],
}

pub const MAIN_CAST: [Role; 2] = [
    Role {
        name: "小白", key: "bai", bubble: "bubble_left",
        variants: [
            ("default", "bai-normal", 205), ("生气", "bai-angry", 195),
            ("释然", "bai-relieved", 215), ("思考", "bai-think", 210),
            ("开心", "bai-happy", 220), ("害怕", "bai-scared", 205),
        ],
    },
    Role {
        name: "小黑", key: "hei", bubble: "bubble_right",
        variants: [
            ("default", "hei-normal", 230), ("冷淡", "hei-cold", 225),
            ("思考", "hei-think", 210), ("开心", "hei-happy", 240),
            ("害怕", "hei-scared", 210), ("生气", "hei-angry", 215),
        ],
    },
];

pub fn is_portrait_file(file: &str) -> bool {
    file.strip_suffix(".png").is_some_and(|key| {
        MAIN_CAST.iter().any(|role| role.variants.iter().any(|v| v.1 == key))
    })
}
