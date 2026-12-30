//! Pointers into renderer-owned memory. The host copies into the texture
//! immediately and consumes each output layer before another draw or allocation.
use moworkshop_kernel::particles::{Layer, Renderer};

thread_local! {
    static PARTICLES: std::cell::RefCell<Renderer> = std::cell::RefCell::default();
}

#[no_mangle]
pub extern "C" fn rules_particles_has_texture(key: u32) -> bool {
    PARTICLES.with(|cell| cell.borrow().has_texture(key))
}

#[no_mangle]
pub extern "C" fn rules_particles_texture(key: u32, width: usize, height: usize) -> *mut u8 {
    PARTICLES.with(|cell| {
        cell.borrow_mut()
            .texture(key, width, height)
            .map_or(std::ptr::null_mut(), |p| p.as_mut_ptr())
    })
}

#[no_mangle]
pub extern "C" fn rules_particles_width() -> usize {
    PARTICLES.with(|cell| cell.borrow().width())
}

#[no_mangle]
pub extern "C" fn rules_particles_regions() -> u64 {
    PARTICLES.with(|cell| {
        let mut renderer = cell.borrow_mut();
        let regions = renderer.regions();
        if regions.is_empty() {
            0
        } else {
            ((regions.len() as u64) << 32) | regions.as_ptr() as u64
        }
    })
}

#[no_mangle]
pub extern "C" fn rules_particles_render(
    kind: usize,
    amount: usize,
    size: f32,
    wind: f32,
    time: f32,
    base: i32,
    area: u32,
    texture: u32,
    width: usize,
) -> *const u8 {
    let layer = Layer {
        kind,
        amount,
        size,
        wind,
        time,
        base,
        area,
        texture,
    };
    PARTICLES.with(|cell| {
        cell.borrow_mut()
            .render(layer, width)
            .map_or(std::ptr::null(), |p| p.as_ptr())
    })
}

#[no_mangle]
pub extern "C" fn rules_weather_render(
    time: f32,
    rain: f32,
    snow: f32,
    dust: f32,
    width: usize,
) -> *const u8 {
    PARTICLES.with(|cell| {
        cell.borrow_mut()
            .ambient(time, rain, snow, dust, width)
            .map_or(std::ptr::null(), |p| p.as_ptr())
    })
}
