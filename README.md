<h1 align="center">宠物光标 · CatCursor</h1>

<p align="center">
  Windows 11 x64 动态宠物光标 · 4 个预设 · 25 种动作 · 支持自制资源包
</p>

<p align="center">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="docs/images/cats.png">
    <img src="docs/images/cats.gif" width="880" alt="二宝走路、三宝喵叫、桃子推毛线球、柴犬大黄奔跑">
  </picture>
</p>

<p align="center">
  <a href="#快速开始">快速开始</a> ·
  <a href="#互动官网">互动官网</a> ·
  <a href="#宠物资源包">宠物资源包</a> ·
  <a href="#检查更新">检查更新</a> ·
  <a href="#互动动作">互动动作</a> ·
  <a href="#恢复系统光标">恢复系统光标</a> ·
  <a href="#从源码构建">从源码构建</a>
</p>

## 快速开始

在 [GitHub Releases](https://github.com/zuozishi/CatCursor/releases/latest) 页面下载 `CatCursor.exe`，或解压 Windows x64 便携版 ZIP。如果下载的是源码，请先[构建可执行文件](#从源码构建)。

1. 双击 `CatCursor.exe`，把鼠标移出设置窗口，**二宝**就会跟着指针走。
2. 点击头像换成**三宝**、**桃子**或柴犬**大黄**。光标默认大小为 88 个逻辑像素，可在 48–144 之间调整。互动音效和开机启动默认关闭。
3. 关闭窗口后，宠物会留在桌面。单击托盘图标重新打开设置，右键可以换宠物、暂停或退出。

想先看动作？从托盘退出已有实例，在程序所在目录打开 PowerShell，运行 `.\CatCursor.exe --preview`。预览模式使用临时设置，启动时保留系统光标。

<p align="center">
  <img src="docs/images/settings.png" width="660" alt="宠物光标设置窗口，左侧可以逐帧预览大黄走路，右侧可以管理宠物和检查更新">
</p>

按 <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>P</kbd> 可以**暂停或恢复**宠物光标。如果组合键被占用，程序会依次尝试用 <kbd>F9</kbd>、<kbd>F10</kbd>、<kbd>F11</kbd> 替代 <kbd>P</kbd>。实际组合显示在窗口右下角。

<details>
<summary>设置保存在哪里？开机启动后还能移动程序吗？</summary>

偏好保存在 `%LOCALAPPDATA%\CatCursor\settings.json`。启用「开机启动」后，登录 Windows 时会直接进入托盘。移动程序前请先关闭这个选项，再从新位置启动并重新开启。

</details>

## 互动官网

用浏览器打开 [website/index.html](website/index.html) 即可换宠物、点击大图试用光标，或观看 24 秒宣传片。网页模拟预设的 14 种动作，不更改系统光标。下载按钮指向 Windows 11 x64 正式版便携包。

在「ChatGPT 自制」区选择照片或文字提示词，复制到 ChatGPT 生成透明图片。保存图片后，回到网页选择图片、取名、试用并导出 `.catpet`。网页在本机处理图片，不会自动发送给 ChatGPT。也可以直接下载小兔「奶芙」的 24 帧示例包。

[官网打包、测试和部署说明](docs/website.md)

## 宠物资源包

- **导入**　点击「我的宠物」右侧的加号，选择一个 `.catpet` 文件。导入后会自动选中它。超过四只时用左右箭头翻页，也可以在托盘切换。
- **删除**　选中宠物，点击垃圾桶并确认。删除自制宠物只移除应用保存的副本，原文件保留。预设可以用回转箭头恢复，也可以单独导入便携版 `pets` 目录里的文件。至少保留一只宠物。
- **自己制作**　便携版 ZIP 和源码均附带 [catcursor-pet-pack 技能](.agents/skills/catcursor-pet-pack/SKILL.md)。将整个技能目录放进助手的技能目录，提供图片并告诉它「请把这几张图按顺序做成名叫奶糖的宠物光标包」。也可以在技能目录直接运行下面的命令。

```powershell
python -m pip install "Pillow>=10"
python -X utf8 scripts/pack.py --name 奶糖 --output 奶糖.catpet 01.png 02.png
python -X utf8 scripts/pack.py --verify 奶糖.catpet
```

支持单张 PNG、JPEG、GIF、WebP 和多张顺序帧。建议使用透明背景、朝右的素材。单张图片会随动作移动并显示特效，多帧按动作周期循环播放。预设使用矢量骨架，自制图片不会自动生成四肢动作。详见[资源包格式和限制](docs/pet-packs.md)。

## 检查更新

在设置窗口右下角点「检查更新」。有较新的 GitHub 正式版时，点击「下载」查看百分比和进度条。下载校验通过后点「重启更新」，程序会保留旧版副本并在原位置重启。关闭设置窗口后仍可从托盘查看进度。预览模式只检查版本。

0.5.0 没有检查更新入口，首次升级请从托盘退出旧版，下载新版并放回原位置。之后的更新需要程序目录可写。手动回退时先退出程序，从同目录的 `CatCursor-backup-*` 文件夹取回旧版。偏好和已导入的资源包独立保存在 `%LOCALAPPDATA%\CatCursor`。

## 互动动作

深蓝紫色圆点带有白色描边，圆心就是点击位置。按下左键、右键或中键时，暖白色圆环从按下处扩散、淡出。长按只触发一次，拖动时圆环留在原处。选择文字时保留细 I 形指针。点击和拖拽仍由鼠标下方的应用处理。

| 你的操作 | 宠物的反应 |
| --- | --- |
| 移动鼠标 | 朝八个方向走路，移得快就跑起来 |
| 按左键、右键或中键 | 分别伸左爪、右爪或双爪拍一下 |
| 按住并移动约 4 个逻辑像素 | 双爪托住目标，松开就放下 |
| 滚动滚轮 | 向下滚时蜷成一团迎面翻来，向上滚时往屏幕里翻回去 |
| 轻轻来回晃动 | 转身呼噜，冒出爱心。快速大幅晃动会转晕摔倒 |
| 按音量加减键或静音键 | 触发叫声动作。打开「互动音效」可听到猫叫、柴犬声或自制包提示音 |
| 停下鼠标 | 约 3 秒后坐下，6 秒时发出叫声，10 秒打滚，14 秒伸懒腰，18 秒趴下入睡 |

关闭「摇晃与闲置互动」后，宠物仍会坐下、睡觉，也会在你移动鼠标时醒来。

### 指针工具

<p align="center">
  <img src="docs/images/tools.png" width="720" alt="二宝用毛笔选择文字，三宝举起放大镜，桃子沿对角线拉开伸缩尺">
</p>

- **选择文字**时，笔尖对准插入位置。拖选经过文本框边缘时，宠物会握住毛笔直到松手。
- **放大或缩小**时，宠物举起放大镜。程序通过指针图案识别加减号，不读取屏幕内容。
- **调整窗口大小**时，宠物沿水平、垂直或两条对角线拉开尺子。拖得越快，两只爪子张得越开。
- **系统忙碌**时，宠物坐下，额头出现转圈动画。

<details>
<summary>为什么有时看不到宠物或工具？</summary>

进入设置窗口、应用隐藏指针或使用十字线、四向移动等精确指针时，宠物会暂时隐藏。忙碌和放大镜动作取决于应用使用的指针。仅在页面内显示加载动画或缩放图标时不会触发，部分自定义光标也可能无法识别。

在设置窗口左侧可以直接预览全部动作，支持逐帧、调速和显示骨架。选中「团身滚动」后，用上下箭头切换滚动方向。毛线球和墨迹只在预览中出现。

</details>

## 恢复系统光标

在托盘中选择**暂停宠物光标**或**退出宠物光标**，程序会重新加载当前用户的 Windows 光标方案。主进程意外退出时，独立的保护进程会尝试恢复光标。

如果两个进程都被强制结束，光标仍未恢复，请确认 CatCursor 已完全退出，在程序所在目录运行以下命令。

```powershell
.\CatCursor.exe --restore-cursors
```

## 从源码构建

CatCursor 用 Rust 编写，设置窗口使用 GPUI Kit，预设由 tiny-skia 实时绘制。在 Windows 11 x64 上安装 Rustup、MSVC C++ 构建工具和 Windows SDK，然后在项目根目录运行以下命令。

```powershell
cargo build --release --locked
.\target\release\catcursor.exe --preview
```

去掉 `--preview` 即可正常启动。图标、预设和音效已嵌入可执行文件，日常使用只需这一个文件。

[开发指南](docs/development.md)涵盖代码结构、自动化测试、Windows 实机检查、演示素材导出和 [GitHub Release 发布流程](docs/development.md#发布-github-release)。

## 许可证

CatCursor 采用 [MIT 许可证](LICENSE)。
