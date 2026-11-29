//! V-05 — pan / zoom / fit-to-view viewer state.
//!
//! Stateful class that JS callers instantiate alongside a
//! [`DwgFile`] to track the viewport: pan offset, zoom factor, and
//! fit-to-view sizing. State-only today — actual rendering with the
//! applied transform is the render.rs concern, to be wired once
//! entity geometry lands.

use wasm_bindgen::prelude::*;

/// Viewport state machine. Opaque handle for JS callers — all
/// state lives in Rust, JS holds a pointer.
#[wasm_bindgen]
pub struct Viewer {
    pan_x: f64,
    pan_y: f64,
    zoom: f64,
    viewport_w: f64,
    viewport_h: f64,
}

#[wasm_bindgen]
impl Viewer {
    /// Fresh viewer at origin, zoom 1.0, 1024×768 viewport.
    #[wasm_bindgen(constructor)]
    pub fn new() -> Viewer {
        Viewer {
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 1.0,
            viewport_w: 1024.0,
            viewport_h: 768.0,
        }
    }

    /// Translate the viewport by `(dx, dy)` in pixel units.
    #[wasm_bindgen(js_name = "panBy")]
    pub fn pan_by(&mut self, dx: f64, dy: f64) {
        self.pan_x += dx;
        self.pan_y += dy;
    }

    /// Zoom about a focal point `(px, py)` in pixel coordinates.
    /// Zoom-in scales > 1.0, zoom-out < 1.0. Focal point stays
    /// fixed relative to the viewport so scroll-wheel zoom feels
    /// natural.
    #[wasm_bindgen(js_name = "zoomAt")]
    pub fn zoom_at(&mut self, px: f64, py: f64, scale: f64) {
        if scale <= 0.0 {
            return;
        }
        let before_x = (px - self.pan_x) / self.zoom;
        let before_y = (py - self.pan_y) / self.zoom;
        self.zoom *= scale;
        self.pan_x = px - before_x * self.zoom;
        self.pan_y = py - before_y * self.zoom;
    }

    /// Reset to origin + unit zoom. Convenient for a "Reset view"
    /// button.
    #[wasm_bindgen(js_name = "reset")]
    pub fn reset(&mut self) {
        self.pan_x = 0.0;
        self.pan_y = 0.0;
        self.zoom = 1.0;
    }

    /// Update the viewport size (browser window resize / container
    /// resize). Does not re-fit — callers explicitly invoke
    /// fitToView if they want that.
    #[wasm_bindgen(js_name = "setViewportSize")]
    pub fn set_viewport_size(&mut self, w: f64, h: f64) {
        self.viewport_w = w.max(1.0);
        self.viewport_h = h.max(1.0);
    }

    /// Fit a drawing-bounds rectangle to the viewport with a margin.
    /// `margin` defaults to 0.05 (5%). Centers the drawing in the
    /// viewport and sets zoom to the largest value where the
    /// drawing still fits both axes.
    #[wasm_bindgen(js_name = "fitToView")]
    pub fn fit_to_view(
        &mut self,
        drawing_min_x: f64,
        drawing_min_y: f64,
        drawing_max_x: f64,
        drawing_max_y: f64,
        margin: f64,
    ) {
        let dw = (drawing_max_x - drawing_min_x).max(1e-9);
        let dh = (drawing_max_y - drawing_min_y).max(1e-9);
        let m = margin.clamp(0.0, 0.45);
        let avail_w = self.viewport_w * (1.0 - 2.0 * m);
        let avail_h = self.viewport_h * (1.0 - 2.0 * m);
        let zx = avail_w / dw;
        let zy = avail_h / dh;
        self.zoom = zx.min(zy);
        // Center the drawing in the viewport.
        let dcx = (drawing_min_x + drawing_max_x) * 0.5;
        let dcy = (drawing_min_y + drawing_max_y) * 0.5;
        self.pan_x = self.viewport_w * 0.5 - dcx * self.zoom;
        self.pan_y = self.viewport_h * 0.5 - dcy * self.zoom;
    }

    /// Map a drawing-space point to viewport-space pixels with the
    /// current pan/zoom applied. JS-side renderers use this to
    /// layout overlays (selection handles, measurement labels).
    #[wasm_bindgen(js_name = "drawingToViewport")]
    pub fn drawing_to_viewport(&self, dx: f64, dy: f64) -> Box<[f64]> {
        Box::new([dx * self.zoom + self.pan_x, dy * self.zoom + self.pan_y])
    }

    /// Inverse of [`drawing_to_viewport`] — convert a pixel-space
    /// point (e.g. mouse click) back into drawing coordinates.
    #[wasm_bindgen(js_name = "viewportToDrawing")]
    pub fn viewport_to_drawing(&self, px: f64, py: f64) -> Box<[f64]> {
        if self.zoom == 0.0 {
            return Box::new([0.0, 0.0]);
        }
        Box::new([(px - self.pan_x) / self.zoom, (py - self.pan_y) / self.zoom])
    }

    #[wasm_bindgen(js_name = "panX")]
    pub fn pan_x(&self) -> f64 {
        self.pan_x
    }

    #[wasm_bindgen(js_name = "panY")]
    pub fn pan_y(&self) -> f64 {
        self.pan_y
    }

    #[wasm_bindgen(js_name = "zoomFactor")]
    pub fn zoom_factor(&self) -> f64 {
        self.zoom
    }
}

impl Default for Viewer {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_at_rejects_non_positive_scale() {
        let mut v = Viewer::new();
        v.zoom_at(0.0, 0.0, 0.0);
        assert_eq!(v.zoom_factor(), 1.0);
        v.zoom_at(0.0, 0.0, -1.0);
        assert_eq!(v.zoom_factor(), 1.0);
    }
}
