# Frida Rust 绑定可行性

日期：2026-11-29。目标为 LX04、Android 8.1、ARMv7。

Frida 官方 Rust 绑定可用于构建 Rust 宿主。Frida Core 保留 GumJS、会话和脚本消息能力，官方 16.6.6 已发布 Android ARM 的 Core devkit。当前项目的独立 frida-inject 同样可在本机运行，设备端没有 Python 或 Node.js 运行时。是否降低占用，要在相同 Hook 与同一设备上测量。依据：[官方 Rust 绑定](https://github.com/frida/frida-rust)、[Frida Core](https://github.com/frida/frida-core)、[16.6.6 发布](https://github.com/frida/frida/releases/tag/16.6.6)。

现有语音和 EFS 脚本依赖 Java/ART bridge。采用新版本 Frida 时，17 起的自定义 GumJS 宿主需要随产物打包 Java bridge，脚本能否按原有行为运行应单独回归。RustModule 属于 Frida 的脚本 API，官方实现说明需要可用的 Rust 工具链编译；LX04 的支持及实际收益尚未验收。依据：[Frida 17 的 Runtime Bridges 变更](https://frida.re/news/2025/05/17/frida-17-0-0-released/)、[RustModule API](https://frida.re/docs/javascript-api/#rustmodule)、[官方实现说明](https://frida.re/news/releases/)。

Windows NDK r27c 已将 Rust ABI 探针与官方 16.6.6 Android ARM Core devkit 链接为单个 ARMv7 可执行文件。探针在第二台 LX04 实际执行并返回 Frida Core 16.6.6。该验证只覆盖链接、加载及初始化，尚未通过官方 Rust 封装或加载 Hook。可执行文件约 36.1 MiB，仍链接 Android 系统库，文件体积不能代表运行内存。当前 frida-inject 约 26.0 MiB，双机本轮 Frida PSS 均约 24.9 MiB。

下一阶段先固定 Core 16.6.6 和兼容的绑定，验收构建及运行，再验证已有 Hook 的 Java bridge、消息协议、退出清理和原厂进程稳定性。通过后用同一台 LX04 测量原版 frida-inject 与 Rust 宿主的首帧、空闲 PSS、CPU 和启动耗时。生产切换需有实机收益与回退证据。
