# LX04 Frida Rust 绑定验证

使用上游 `frida-rust v0.16.0` 和官方 `Frida Core 16.6.6 android-arm` devkit。探针只操作自身创建的测试进程。

1. 取得上游 v0.16.0 源码并放到 `vendor/frida-rust`。在该目录应用 `frida-v0.16.0.patch`。
2. 解压官方 Android ARM Core devkit。为 bindgen 提供 devkit 头文件和 libclang，并配置 Android NDK r27c 的 API 27 ARMv7 linker。链接 `libfrida-core.a`、Android 系统库及 NDK 的 ARM compiler-rt builtins。Windows 下为 bindgen 提供正斜线分隔的路径。
3. 交叉构建 `armv7-linux-androideabi` 后仅在 Rust 测试机运行。探针应打印 Core 版本、本机设备可用、测试脚本就绪和消息往返成功，正常退出。

未修改的官方封装在同一设备的消息测试中触发 SIGSEGV。隔离补丁修正了回调上下文类型，并在有二进制数据时才释放其引用。复测覆盖 JS 加载、消息往返、脚本卸载、会话断开及测试进程清理。

[实机结论和后续测试范围](../../docs/RUST_FRIDA_FEASIBILITY.md)
