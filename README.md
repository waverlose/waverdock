<h1 align="center">
  <img src="docs/images/signature.svg" width="320" alt="WaverDock">
</h1>

<p align="center">一款轻巧的 Windows 悬浮程序坞。需要时出现，专注时隐去。</p>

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
  <img src="docs/images/dock.svg" width="498" alt="透明程序坞上的文件资源管理器、照片、计算器、截图工具和画图依次轻轻放大">
</p>
<p align="center"><sub>Windows 10 / 11 · x64 &nbsp; / &nbsp; 简体中文 · English</sub></p>

## 整理您的桌面

**拖入固定**<br>
把常用的应用、文件和文件夹拖进程序坞。两个图标叠放片刻，自动成组。

**显示运行应用**<br>
一眼找到正在使用的应用，轻点切换。常用的留在眼前，其余的折叠收起。

**让工具就在手边**<br>
截一张图，记下一个想法，或开始一轮专注。只把常用的工具放进程序坞。

<p align="center">
  <img src="docs/images/appearance.png" width="49%" alt="调整程序坞的位置、大小与底座样式">
  <img src="docs/images/widgets.png" width="49%" alt="八款可选组件">
</p>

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
