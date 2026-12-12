#[derive(Debug, Clone, Copy)]
pub enum WindowCmd {
    Close,
    Minimize,
    ToggleMaximize,
    Drag,
}

#[derive(Debug, Clone, Copy)]
pub enum TrayCmd {
    Show,
    Hide,
    Quit,
}

#[derive(Debug)]
pub enum UserEvent {
    Window(WindowCmd),
    Tray(TrayCmd),
}