thread_local! {
    static BATTLE_FX: std::cell::RefCell<moworkshop_kernel::battle_fx::Renderer> = std::cell::RefCell::default();
}
// A borrowed RGBA buffer. Consume synchronously and never pass it to rules_free.
// All particle animation, clipping, blending and rasterization stay in Rust.
#[no_mangle]
pub extern "C" fn rules_fx_render(
    index: usize,
    progress: f64,
    front: u32,
    size: usize,
) -> *const u8 {
    BATTLE_FX.with(|renderer| {
        renderer
            .borrow_mut()
            .render(index, progress, front != 0, size)
            .map_or(std::ptr::null(), |pixels| pixels.as_ptr())
    })
}
#[no_mangle]
pub extern "C" fn rules_fx_stage() -> u32 {
    BATTLE_FX.with(|renderer| renderer.borrow().stage)
}
#[no_mangle]
pub extern "C" fn rules_fx_phase() -> f32 {
    BATTLE_FX.with(|renderer| renderer.borrow().phase)
}
