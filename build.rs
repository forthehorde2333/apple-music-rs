fn main() {
    #[cfg(windows)]
    {
        // 把 assets/app.ico 编进 exe，任务栏、Alt+Tab、资源管理器都会用它。
        // 路径相对于项目根（app.rc 所在目录）。
        // 资源编译失败必须让构建失败，不能产出没有图标的 exe。
        // release 版是 windows 子系统，静默失败用户完全感知不到。
        if let Err(e) = embed_resource::compile("app.rc", embed_resource::NONE)
            .manifest_optional()
        {
            panic!("图标资源编译失败: {e:?}");
        }
        println!("cargo:rerun-if-changed=app.rc");
        println!("cargo:rerun-if-changed=assets/app.ico");
    }
}