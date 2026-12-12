use crate::error::AppError;
use tao::{
    dpi::LogicalSize,
    event_loop::EventLoop,
    window::{Window, WindowBuilder},
};

pub const DEFAULT_WIDTH: f64 = 1280.0;
pub const DEFAULT_HEIGHT: f64 = 800.0;
pub const MIN_WIDTH: f64 = 400.0;
pub const MIN_HEIGHT: f64 = 300.0;

pub fn create(event_loop: &EventLoop<crate::app::UserEvent>) -> Result<Window, AppError> {
    WindowBuilder::new()
        .with_title("Apple Music")
        .with_decorations(false)
        .with_inner_size(LogicalSize::new(DEFAULT_WIDTH, DEFAULT_HEIGHT))
        .with_min_inner_size(LogicalSize::new(MIN_WIDTH, MIN_HEIGHT))
        .with_resizable(true)
        .build(event_loop)
        .map_err(AppError::Window)
}