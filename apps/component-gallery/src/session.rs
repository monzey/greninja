use crate::catalogue::Kind;
#[derive(Debug, Clone)]
pub struct Example {
    pub text: String,
    pub count: u32,
    pub checked: bool,
    pub value: f32,
    pub enabled: bool,
    pub error: bool,
    pub surface: usize,
    pub contour: usize,
    pub spacing: usize,
    pub typography: usize,
}
impl Default for Example {
    fn default() -> Self {
        Self {
            text: String::new(),
            count: 0,
            checked: false,
            value: 50.,
            enabled: true,
            error: false,
            surface: 0,
            contour: 0,
            spacing: 1,
            typography: 0,
        }
    }
}
#[derive(Debug)]
pub struct Session {
    pub selected: Kind,
    pub examples: [[Example; 2]; 5],
    pub compare: bool,
}
impl Default for Session {
    fn default() -> Self {
        Self {
            selected: Kind::Button,
            examples: std::array::from_fn(|_| std::array::from_fn(|_| Example::default())),
            compare: false,
        }
    }
}
impl Session {
    pub fn reset(&mut self) {
        self.compare = false;
        self.examples = std::array::from_fn(|_| std::array::from_fn(|_| Example::default()));
    }
}
