<p align="center">
  <img src="docs/images/icon.png" width="84" alt="WaverDock">
</p>
<h1 align="center">WaverDock</h1>
<p align="center">一款轻巧的 Windows 悬浮程序坞。常用应用随手可及，工作时自动隐去。</p>
<p align="center">
  <a href="https://github.com/waverlose/waverdock/releases/download/v0.16.8/WaverDock-Setup-0.16.8-x64.exe"><strong>下载安装版</strong></a>
  &nbsp; · &nbsp;
  <a href="https://github.com/waverlose/waverdock/releases/download/v0.16.8/WaverDock-0.16.8-win-x64.zip">便携版</a>
  &nbsp; · &nbsp;
  <a href="docs/guide.md">使用指南</a>
  &nbsp; · &nbsp;
  <a href="https://github.com/waverlose/waverdock/releases">更新记录</a>
</p>
<p align="center">
  <img src="docs/images/dock.png" width="498" alt="底部程序坞，包含文件资源管理器、记事本、计算器、时钟与音量组件">
</p>
<p align="center"><sub>Windows 10 / 11 · x64 &nbsp; / &nbsp; 简体中文 · English</sub></p>

## 把桌面留给手头的事

**拖入即可固定。** 把应用、文件或文件夹拖到程序坞。将一个图标拖到另一个上方稍作停留，就能把它们收进同一组。

**只显示你需要的窗口。** 可选显示运行中的应用，挑出常用的几个，其余折叠收纳。程序坞能停靠在左侧、右侧或底部，支持自动隐藏与置顶。

**让工具就在手边。** 从程序坞开始一轮专注，把待办写进每篇笔记的清单，或直接切换音频设备。内置截图支持框选、标注、取色和贴图，历史记录默认关闭。

<p align="center">
  <img src="docs/images/appearance.png" width="49%" alt="调整程序坞的位置、大小与底座样式">
  <img src="docs/images/widgets.png" width="49%" alt="八款可选组件">
</p>

## 第一次使用

1. 运行安装包并选择安装目录，或将便携版解压到可写目录，双击 <code>WaverDock.exe</code>。
2. 选好停靠方向，拖入常用应用。在 **外观 → 组件** 中添加时钟、番茄钟或备忘录。
3. 按 <kbd>Esc</kbd> 收起管理窗口。单击系统托盘里的 WaverDock 可重新打开，右键可完全退出。

后续升级：在 **关于 → 检查更新** 中下载新版，保存工作后点击 **重启并更新**。

<details>
<summary>从源码运行</summary>

在 Windows 上安装 Rust（MSVC 工具链）、Visual Studio C++ 构建工具和 Windows SDK，然后在项目根目录执行：

```powershell
cargo test --release --locked
cargo run --release --locked
```

开发预览和配置文件位置见[使用指南](docs/guide.md)。

</details>

---

<p align="center"><sub>由 <a href="https://github.com/waverlose">waverlose</a> 使用 Rust 开发</sub></p>
