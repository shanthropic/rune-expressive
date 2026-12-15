//! The stock web host owns `Runtime`. Bridge the playground's single,
//! canvas-sized scroll viewport through the same events winit gets from touch.

use rune::{PointerButton, PointerInput, TouchPhase};
use rune_expressive::MousePan;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(module = "/src/mouse_pan.js")]
extern "C" {
    #[wasm_bindgen(js_name = installMousePan)]
    fn install_mouse_pan(canvas_id: &str, pan: CanvasPan);
    #[wasm_bindgen(js_name = forwardTouch)]
    fn forward_touch(pointer: &JsValue, kind: &str, x: f32, y: f32, timestamp: f64);
}

pub fn install(canvas_id: &str, pan: MousePan) {
    install_mouse_pan(canvas_id, CanvasPan(pan));
}

#[wasm_bindgen]
pub struct CanvasPan(MousePan);

#[wasm_bindgen]
impl CanvasPan {
    pub fn input(&self, pointer: &JsValue, kind: &str, x: f32, y: f32, timestamp: f64) -> bool {
        let event = match kind {
            "pointerdown" => PointerInput::down(x, y, PointerButton::Primary),
            "pointermove" => PointerInput::move_to(x, y),
            "pointerup" => PointerInput::up(x, y, PointerButton::Primary),
            _ => PointerInput::Cancel,
        };
        self.0
            .translate(event, timestamp / 1000.0, |phase, [x, y], time| {
                let kind = match phase {
                    TouchPhase::Started => "pointerdown",
                    TouchPhase::Moved => "pointermove",
                    TouchPhase::Ended => "pointerup",
                    TouchPhase::Cancelled => "pointercancel",
                };
                forward_touch(pointer, kind, x, y, time * 1000.0);
            })
    }
}
