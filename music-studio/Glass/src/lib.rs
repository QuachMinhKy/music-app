pub mod app;
pub mod audio;
pub mod catalog;
pub mod kaggle;
pub mod library;
pub mod store;
pub mod view;
#[cfg(test)]
fn root() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}
