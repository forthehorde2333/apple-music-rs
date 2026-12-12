#[derive(Debug, Clone, Copy)]
pub enum WindowCmd {
    Close,
    Minimize,
    ToggleMaximize,
    Drag,
}

#[derive(Debug)]
pub enum UserEvent {
    Window(WindowCmd),
}