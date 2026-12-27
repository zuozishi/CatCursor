<h1 align="center">CatCursor</h1>

<p align="center">
  Windows 11 x64 动态猫咪光标 · 3 只猫 · 25 种动作
</p>

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/images/cats.png">
    <img src="docs/images/cats.gif" width="720" alt="灰白的二宝迈着小步，橘色虎斑三宝仰头喵叫，三花桃子推着毛线球">
  </picture>
</p>

<p align="center">
  <a href="#快速开始">快速开始</a> ·
  <a href="#互动动作">互动动作</a> ·
  <a href="#恢复系统光标">恢复系统光标</a> ·
  <a href="#从源码构建">从源码构建</a>
</p>

## 快速开始

在本仓库的 **Releases** 页面下载 `CatCursor.exe`，或解压 Windows x64 便携版 ZIP。如果下载的是源码，请先[构建可执行文件](#从源码构建)。

1. 双击 `CatCursor.exe`，把鼠标移出设置窗口，**二宝**就会跟着指针走。
2. 点击头像换成**三宝**或**桃子**。光标默认大小为 88 个逻辑像素，可在 48–144 之间调整。喵叫声和开机启动默认关闭。
3. 关闭窗口后，猫咪会留在桌面。单击托盘图标重新打开设置，右键可以换猫、暂停或退出。

想先看动作？从托盘退出已有实例，在程序所在目录打开 PowerShell，运行 `.\CatCursor.exe --preview`。预览模式使用临时设置，启动时保留系统光标。

<p align="center">
  <img src="docs/images/settings.png" width="660" alt="CatCursor 设置窗口，左侧可逐帧预览桃子走路，右侧可切换主题、大小、互动、声音和开机启动">
</p>

按 <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>P</kbd> 可以**暂停或恢复**猫咪光标。如果组合键被占用，程序会依次尝试用 <kbd>F9</kbd>、<kbd>F10</kbd>、<kbd>F11</kbd> 替代 <kbd>P</kbd>。实际组合显示在窗口右下角。

<details>
<summary>设置保存在哪里？开机启动后还能移动程序吗？</summary>

偏好保存在 `%LOCALAPPDATA%\CatCursor\settings.json`。启用「开机启动」后，登录 Windows 时会直接进入托盘。移动程序前请先关闭这个选项，再从新位置启动并重新开启。

</details>

## 互动动作

黑白小圆点或细 I 形线标出实际点击位置。猫咪画在透明窗口上，点击和拖拽仍由鼠标下方的应用处理。

| 你的操作 | 猫咪的反应 |
| --- | --- |
| 移动鼠标 | 朝八个方向走路，移得快就跑起来 |
| 按左键、右键或中键 | 分别伸左爪、右爪或双爪拍一下 |
| 按住并移动约 4 个逻辑像素 | 双爪托住目标，松开就放下 |
| 滚动滚轮 | 向下滚时蜷成一团迎面翻来，向上滚时往屏幕里翻回去 |
| 轻轻来回晃动 | 转身呼噜，冒出爱心。快速大幅晃动会转晕摔倒 |
| 按音量加减键或静音键 | 张嘴喵叫，弹出气泡。打开「喵叫声」才能听见声音 |
| 停下鼠标 | 约 3 秒后坐下，6 秒时喵呜，10 秒打滚，14 秒伸懒腰，18 秒趴下入睡 |

关闭「摇晃与闲置互动」后，猫咪仍会坐下、睡觉，也会在你移动鼠标时醒来。

### 指针工具

<p align="center">
  <img src="docs/images/tools.png" width="720" alt="二宝用毛笔选择文字，三宝举起放大镜，桃子沿对角线拉开伸缩尺">
</p>

- **选择文字**时，笔尖对准插入位置。拖选经过文本框边缘时，猫咪会握住毛笔直到松手。
- **放大或缩小**时，猫咪举起放大镜。程序通过指针图案识别加减号，不读取屏幕内容。
- **调整窗口大小**时，猫咪沿水平、垂直或两条对角线拉开尺子。拖得越快，两只爪子张得越开。
- **系统忙碌**时，猫咪坐下，额头出现转圈动画。

<details>
<summary>为什么有时看不到猫咪或工具？</summary>

进入设置窗口、应用隐藏指针或使用十字线、四向移动等精确指针时，猫咪会暂时隐藏。忙碌和放大镜动作取决于应用使用的指针。仅在页面内显示加载动画或缩放图标时不会触发，部分自定义光标也可能无法识别。

在设置窗口左侧可以直接预览全部动作，支持逐帧、调速和显示骨架。选中「团身滚动」后，用上下箭头切换滚动方向。毛线球和墨迹只在预览中出现。

</details>

## 恢复系统光标

在托盘中选择**暂停猫猫光标**或**退出 CatCursor**，程序会重新加载当前用户的 Windows 光标方案。主进程意外退出时，独立的保护进程会尝试恢复光标。

如果两个进程都被强制结束，光标仍未恢复，请确认 CatCursor 已完全退出，在程序所在目录运行以下命令。

```powershell
.\CatCursor.exe --restore-cursors
```

## 从源码构建

CatCursor 用 Rust 编写，设置窗口使用 GPUI Kit，猫咪由 tiny-skia 实时绘制。在 Windows 11 x64 上安装 Rustup、MSVC C++ 构建工具和 Windows SDK，然后在项目根目录运行以下命令。

```powershell
cargo build --release --locked
.\target\release\catcursor.exe --preview
```

去掉 `--preview` 即可正常启动。图标和喵叫声已嵌入可执行文件，日常使用只需这一个文件。

[开发指南](docs/development.md)涵盖代码结构、自动化测试、Windows 实机检查、演示素材导出和 [GitHub Release 发布流程](docs/development.md#发布-github-release)。

## 许可证

CatCursor 采用 [MIT 许可证](LICENSE)。
