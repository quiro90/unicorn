//! Capas de dibujo.

pub struct Layer {
    pub name: String,
    pub opacity: f32,
}

impl Layer {
    pub fn new(name: &str) -> Self {
        Layer { name: name.to_string(), opacity: 1.0 }
    }

    /// Cambia la opacidad de la capa (0.0 a 1.0).
    pub fn set_opacity(&mut self, opacity: f32) {
        self.opacity = opacity.clamp(0.0, 1.0);
    }

    pub fn is_visible(&self) -> bool {
        self.opacity > 0.0
    }
}

pub fn blend(a: &Layer, b: &Layer) -> f32 {
    a.opacity * b.opacity
}
