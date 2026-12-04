// src/main.rs
pub mod api;
pub mod colors;
pub mod engine;
pub mod models;
pub mod storage;
pub mod ui;
// src/main.rs
fn main() {
    custard::ui::run_app();
}
