<div align="center">

# 今天笨了吗？｜大笨狗可自定义互动桌宠

<img src="docs/character.gif" width="160" alt="蹦蹦跳跳的大笨狗">

BigDumbDog · 你敲键盘，它陪你赶工。鼠标凑过去，它也会凑过来。

**[下载 Windows 便携版 · 预览 14 R2](https://github.com/Killuadwl/BigDumbDog-DesktopPet/releases/download/v1.0.0-preview.14/BigDumbDog-1.0.0-preview.14-portable-r2.zip)**　·　[换表情教程](docs/换表情.md)　·　[历史版本](https://github.com/Killuadwl/BigDumbDog-DesktopPet/releases)

</div>

## 把大笨狗放到桌面上

1. 下载上面的 ZIP，右键选择「全部解压」。更新前先从托盘退出旧版。
2. 双击解压后的 **今天笨了吗.exe**。电脑缺少 WebView2 时，用「运行组件」里的微软安装器联网安装一次。
3. 拖动小笨到喜欢的位置。右键打开设置，试试「亲亲一下」和「跳一跳」。

适用于 Windows 10 / 11 x64。开机启动默认关闭。开启鼠标穿透后，可以从系统托盘恢复互动或退出。

## 给它换个表情

把图片放进和程序同级的 **我的表情** 文件夹，退出桌宠再重新打开。只换其中一个也可以。

| 想换的动作 | 动图 | 静态照片 |
| --- | --- | --- |
| 亲亲一下 | kiss.gif | kiss.jpg 或 kiss.png |
| 跳一跳 | jump.gif | jump.jpg 或 jump.png |

每个动作只放一份。移走对应的图片再重启，就能恢复内置表情。静置、打字和靠近不受影响。想请自己的 Agent 处理图片，可以复制[这段提示词](docs/换表情.md)。

亲亲和跳跃可以分别设置为每 1 至 1440 分钟触发一次，每次连播 1 至 10 遍。喜欢安静的话，关闭自动互动，随时用右键菜单手动播放。

## 设计与致谢

**桌宠产品与交互设计：[@Killuadwl](https://github.com/Killuadwl)**

大笨狗角色版权归「大笨狗之家」所有。感谢大笨狗之家创造了大笨狗，给大家带来开心～

## 开发与隐私

桌宠使用 Tauri v2、Rust、TypeScript 和 Canvas 2D。键鼠事件在本机驱动互动，可以随时暂停监听。换图无需账号，也无需上传素材。

源码在 [app](app/)，测试在 [tests](tests/)。Windows 10、跨电脑兼容性及两小时稳定性仍待验证。

[构建说明](docs/BUILD.md) · [测试记录](docs/VALIDATION.md) · [代码与素材说明](NOTICE.md) · [MIT 许可](LICENSE)

## 本仓库的定制内容

本仓库基于 [Killuadwl/BigDumbDog-DesktopPet](https://github.com/Killuadwl/BigDumbDog-DesktopPet) 的 MIT 开源代码，加入了用户提供的大笨狗素材。

- `我的表情/kiss.gif` 使用用户提供的 `亲亲.gif`
- `我的表情/jump.gif` 使用用户提供的 `蹦.gif`
- `我的表情/素材库/` 保存完整 95 个 GIF 素材

程序运行时会从 exe 同级的 `我的表情` 文件夹读取 `kiss.gif` 和 `jump.gif`。更新动作时退出程序，替换文件，再重新启动即可。
