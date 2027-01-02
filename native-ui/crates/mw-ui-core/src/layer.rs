//! 统一浮层/弹窗层级令牌（SPEC-908 / R2-02；不照抄现前端 CSS 写反的值）。

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Layer {
    Workspace = 5,
    Popup = 180,
    Popover = 190,
    Modal = 200,
    Ctx = 300,
    Toast = 400,
    Cmdk = 450,
    Dialog = 1000,
    NativeDialog = 1001,
}

impl Layer {
    pub fn z(self) -> i32 {
        self as i32
    }
    /// egui 只有粗粒度 Order；同层内以创建顺序决定前后。
    pub fn order(self) -> egui::Order {
        match self {
            Layer::Workspace => egui::Order::Background,
            Layer::Popup | Layer::Popover | Layer::Modal => egui::Order::Middle,
            Layer::Ctx | Layer::Toast | Layer::Cmdk | Layer::Dialog | Layer::NativeDialog => {
                egui::Order::Foreground
            }
        }
    }
    /// Tooltip 永远在最上层（用于悬浮说明）。
    pub fn tooltip_order() -> egui::Order {
        egui::Order::Tooltip
    }
}

/// 右键子菜单每级 +2（SPEC-908）。
pub const CTX_SUBMENU_STEP: i32 = 2;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layer_order_matches_spec() {
        assert_eq!(Layer::Workspace.z(), 5);
        assert_eq!(Layer::Popup.z(), 180);
        assert_eq!(Layer::Popover.z(), 190);
        assert_eq!(Layer::Modal.z(), 200);
        assert_eq!(Layer::Ctx.z(), 300);
        assert_eq!(Layer::Toast.z(), 400);
        assert_eq!(Layer::Cmdk.z(), 450);
        assert_eq!(Layer::Dialog.z(), 1000);
        assert_eq!(Layer::NativeDialog.z(), 1001);
        assert!(Layer::Ctx.z() + CTX_SUBMENU_STEP < Layer::Toast.z());
    }
}
