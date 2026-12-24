/// RGBA color with normalized components in the range 0.0..=1.0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UiColor(pub [f32; 4]);

/// Axis-aligned rectangle in UI logical coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UiRect {
    pub min: [f32; 2],
    pub max: [f32; 2],
}

/// Small set of custom drawing operations needed for UI overlays.
pub trait UiPainter {
    fn line(&mut self, from: [f32; 2], to: [f32; 2], color: UiColor, thickness: f32);
    fn rect(&mut self, rect: UiRect, color: UiColor, thickness: f32);
    fn filled_rect(&mut self, rect: UiRect, color: UiColor);
    fn circle(&mut self, center: [f32; 2], radius: f32, color: UiColor, thickness: f32);
    fn text(&mut self, position: [f32; 2], text: &str, color: UiColor);
}
