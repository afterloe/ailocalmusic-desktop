pub mod decoder;
pub mod eq;
pub mod opus;

#[cfg(windows)]
pub mod wma;

pub fn init_platform_audio() {
    #[cfg(windows)]
    wma::init_thread();
}
