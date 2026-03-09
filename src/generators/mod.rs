pub mod fireworks;
pub mod galaxy;
pub mod gl_kitty;
pub mod hello_splat;
pub mod julia;
pub mod room;
pub mod wave;

use crate::generator::SplatGenerator;

/// Returns all built-in generators in display order.
pub fn all_generators() -> Vec<Box<dyn SplatGenerator>> {
    vec![
        Box::new(hello_splat::HelloSplat),
        Box::new(wave::Wave),
        Box::new(galaxy::Galaxy),
        Box::new(fireworks::Fireworks),
        Box::new(gl_kitty::GlKitty),
        Box::new(julia::Julia),
        Box::new(room::Room),
    ]
}
