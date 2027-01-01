mod dns;
mod echo;
mod wait;

pub use dns::{name_of, path_to, resolve};
pub use echo::Echo;
pub use wait::Wake;
