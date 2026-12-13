fn main() {
    #[cfg(windows)]
    {
        // 把 assets/app.ico 编进 exe，任务栏、Alt+Tab、资源管理器都会用它。
        // 路径相对于项目根（app.rc 所在目录）。
        // compile 返回的 CompilationResult 里是文件哈希，这里不需要，但必须消费掉。
        let _ = embed_resource::compile("app.rc", embed_resource::NONE);
    }
}
