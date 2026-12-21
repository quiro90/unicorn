use crate::layer::Layer;

pub struct Renderer {
    pub layers: Vec<Layer>,
}

impl Renderer {
    pub fn flush(&mut self) {
        self.layers.retain(|l| l.is_visible());
    }

    pub fn draw_all(&self) -> usize {
        self.layers.len()
    }
}
