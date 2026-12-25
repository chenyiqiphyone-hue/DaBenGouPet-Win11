# Windows x64 构建

安装 Node.js、npm、Rust stable MSVC、Visual Studio C++ Build Tools、Windows SDK 和 WebView2。以下命令从仓库根目录开始，在同一个 PowerShell 窗口执行。

```powershell
Set-Location app
npm ci
npm run build
npm run test:controller
cargo test --lib --locked --manifest-path src-tauri/Cargo.toml
```

使用 `npm run tauri:dev` 启动开发模式。生成无需 Vite 的调试版可执行文件时运行

```powershell
$env:CARGO_PROFILE_DEV_DEBUG='0'
$env:CARGO_INCREMENTAL='0'
npm run tauri:build -- --debug --no-bundle
```

默认输出为 `app/src-tauri/target/debug/BigDumbDog.exe`。如设置了 CARGO_TARGET_DIR，输出位于该目录的 debug 子目录。把「我的表情」文件夹放到生成的 exe 旁边，再按[换图说明](换表情.md)验证。

## 安装包与便携包

使用 `npm run tauri:build -- --bundles nsis --target x86_64-pc-windows-msvc` 构建 NSIS 安装包。安装和卸载仍需在干净环境验收。

便携 ZIP 应包含 exe、换图说明、我的表情文件夹、微软 WebView2 在线安装器、代码许可和素材声明。用户配置保存在 %APPDATA%/BigDumbDog，打包前排除个人素材和运行配置。
