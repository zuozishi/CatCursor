# 开发指南

[返回 CatCursor](../README.md)

## 构建与测试

使用 Windows x64、MSVC 和 Windows SDK。项目的 [rust-toolchain.toml](../rust-toolchain.toml) 固定了 Rust 版本，[Cargo.lock](../Cargo.lock) 固定了依赖版本。以下 PowerShell 命令都在仓库根目录运行。

```powershell
rustup component add rustfmt clippy
cargo fmt --all -- --check
cargo clippy --release --locked --all-targets -- -D warnings
cargo test --release --locked --all-targets
cargo build --release --locked
```

[Windows 工作流](../.github/workflows/ci.yml)在推送到 `main` 或发起拉取请求时运行这些检查，也可手动触发。交互式桌面检查需在本地单独运行。

正式版静态链接 MSVC 运行库，确保单独下载的 EXE 和应用内更新都能在未安装 Visual C++ 运行库的电脑上启动。要复现 CI，请在单独的 PowerShell 会话中先设置以下变量，再运行上面的命令。可执行文件位于 `target/x86_64-pc-windows-msvc/release/catcursor.exe`。CI 使用 `dumpbin /dependents` 检查运行库依赖。

```powershell
$env:CARGO_BUILD_TARGET = 'x86_64-pc-windows-msvc'
$env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = '-C target-feature=+crt-static'
```

## 发布 GitHub Release

[发布工作流](../.github/workflows/release.yml)由版本标签触发。先将版本号写入 `Cargo.toml`，同步 `Cargo.lock`，再将改动和工作流一起提交并推送到 GitHub。普通分支推送不会发布版本。

确认当前提交可以发布后，在仓库根目录创建并推送对应标签。以下示例适用于 `0.7.0`，假设 GitHub 远程名为 `origin`。

```powershell
git tag -a v0.7.0 -m "CatCursor v0.7.0"
git push origin refs/tags/v0.7.0
```

- 标签必须是小写 `v` 加完整的 Cargo 版本。发布候选版如 `v0.7.0-rc.1` 对应 `0.7.0-rc.1`，会标记为预发布版，保留现有的 Latest 版本。
- 流水线复用 Windows CI。检查、测试和构建全部通过后，发布任务会再次核对远程标签指向的提交，再通过 [GitHub CLI](https://cli.github.com/manual/gh_release_create) 创建 Release 并自动生成更新说明。流水线使用内置的 `GITHUB_TOKEN`，仅发布任务需要 `contents: write` 权限。
- 以 `v0.7.0` 为例，附件包括 `CatCursor.exe`、包含程序、四个预设包、打包技能与 `LICENSE` 的 `CatCursor-v0.7.0-windows-x64.zip` 和校验清单 `SHA256SUMS.txt`。可用 `Get-FileHash .\CatCursor.exe -Algorithm SHA256` 与清单核对。

在 **Actions → GitHub Release** 查看运行结果。临时错误可重跑失败的任务。如果修复了发布流程，选择 **Run workflow**，从 `main` 运行并填写已有标签。流水线会检出该标签对应的代码，重新测试和构建。已发布的版本不会被覆盖，修改应用代码后请使用新版本号和新标签。

## 应用内升级

[src/update.rs](../src/update.rs) 请求 `zuozishi/CatCursor` 的最新正式发布，使用 SemVer 比较版本，忽略草稿、预发布和构建元信息差异。需要名为 `CatCursor.exe` 的附件、有效字节数和 GitHub API 提供的 `sha256:` 摘要。仅通过 HTTPS 下载，程序大小上限 128 MiB。进度和暂存文件由托盘进程持有，关闭设置窗口不打断下载。

下载后和替换前检查长度、SHA-256。点击重启后，旧版移至同级的独立备份目录，新版在原路径启动并等待旧进程和光标保护进程退出。替换或启动失败时尝试恢复备份。若新进程已经启动后才发现异常，退出应用，从备份目录复制旧程序回原路径。校验依赖 GitHub 仓库和发布账号的可信度。

以下两项按需分别测试真实 GitHub 下载和 Python 制作的资源包。前者下载到临时目录，不启动附件。后者需要 Python 3.10+ 和 Pillow 10+。

```powershell
cargo test --release --locked --bin catcursor live_release_download -- --ignored --nocapture
cargo test --release --locked --lib skill_roundtrip -- --ignored --nocapture
```

## 代码结构

| 入口 | 职责 |
| --- | --- |
| [src/main.rs](../src/main.rs) · [src/settings.rs](../src/settings.rs) | 启动界面与光标线程，共享并保存偏好 |
| [src/pets.rs](../src/pets.rs) · [photo.rs](../src/art/photo.rs) | [资源包格式](pet-packs.md)、校验、安装和素材渲染 |
| [src/motion.rs](../src/motion.rs) · [pose.rs](../src/motion/pose.rs) | 根据移动、按键和闲置时间选择动作，计算朝向、播放进度和拉伸幅度 |
| [src/lib.rs](../src/lib.rs) · [src/art](../src/art) | 缓存帧、平滑转身偏移，用 tiny-skia 绘制宠物和工具 |
| [src/ui.rs](../src/ui.rs) · [src/ui](../src/ui) | GPUI Kit 设置窗口、播放控件和异步预览 |
| [src/windows.rs](../src/windows.rs) · [src/windows](../src/windows) | 输入采样、指针识别、透明窗口、托盘、登录启动和光标恢复 |
| [tests/motion.rs](../tests/motion.rs) · [tests/animation.rs](../tests/animation.rs) | 验证手势、动作切换、帧缓存、绘制边界和点击位置 |

修改动作时，先看 `Motion::step` 怎样产生 `Pose`。预览和桌面光标共用绘制逻辑，预览额外绘制毛线球和墨迹。桌面渲染只平滑宠物相对指针的偏移，鼠标位置不参与插值。

[圆点与点击圆环](../src/art/pointer.rs)共用一套绘制参数。Windows 把圆点装入原生光标。[点击反馈](../src/windows/click.rs)使用独立的透明窗口，以按下时的屏幕坐标为圆心，390 毫秒后隐藏。运行 `cargo test --release --locked --bin catcursor windows::` 可在不切换系统光标的情况下验证原生圆点和离屏窗口。

## Windows 行为

| 参数 | 用途 |
| --- | --- |
| 无参数 | 读取上次的设置并打开窗口。已有实例时唤起它的设置窗口 |
| `--preview` | 使用临时配置，初始暂停，禁用开机启动开关。仍可在窗口中手动启用光标 |
| `--startup` | 登录时静默启动，收到打开请求后再创建设置窗口 |
| `--restore-cursors` | 两个进程都已退出后，手动重新加载当前用户的系统光标方案 |

程序只允许一个实例。测试其他启动方式前，先从托盘退出正在使用的实例。

- **登录启动**由当前用户的 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 管理。用户开启选项后，程序写入名为 `CatCursor` 的值，内容为带引号的程序路径和 `--startup`。同名值指向其他命令时，程序会保留原值并报告冲突。
- **光标恢复**由 [guard.rs](../src/windows/guard.rs) 负责。保护进程就绪后才会替换箭头、链接手型、忙碌、后台启动、文本选择和四个调整大小指针，共九种。拖动文件时，系统的复制或移动提示仍然可见。
- **放大镜识别**由 [shape.rs](../src/windows/shape.rs) 处理。它检查当前光标的位图和点击位置，保留应用提供的镜片。

## 实机检查

在交互式 Windows 桌面上使用 PowerShell 7.4 或更高版本，先构建发布版并从托盘退出已有实例。按需分别运行 [verify-windows.ps1](../scripts/verify-windows.ps1)。

```powershell
.\scripts\verify-windows.ps1 -ExerciseUI
.\scripts\verify-windows.ps1 -TestTray
.\scripts\verify-windows.ps1 -TestPointer
.\scripts\verify-windows.ps1 -CheckWatchdog
```

| 选项 | 检查内容 |
| --- | --- |
| `-ExerciseUI` | 切换主题、动作、方向、骨架和滚动预览 |
| `-TestTray` | 用临时用户配置检查静默启动、托盘菜单、重新打开、重复启动和主题持久化 |
| `-TestPointer` | 短暂切换当前会话的系统光标，检查暂停、恢复和退出。可与 `-TestTray` 合用 |
| `-CheckWatchdog` | 包含光标切换，强制结束脚本启动的测试主进程，检查保护进程能否恢复光标 |

截图和临时配置写入 `target\review`。启动项单元测试使用独立的注册表事务并回滚，实机脚本不更改用户的登录启动项。

## 图标与演示素材

二宝、三宝、桃子和大黄的花纹由 [coat.rs](../src/art/coat.rs) 绘制。二宝的白毛偏向画面左侧，三宝有棕橘虎斑、白胸和白爪，桃子有单侧黑眼斑、橘色嘴角和三花背纹。大黄有独立的眉斑、犬鼻、卷尾和叫声。猫叫、柴犬声、自制宠物提示音分别嵌入 `meow.wav`、`bark.wav` 和 `pop.wav`。

| 命令 | 输出 |
| --- | --- |
| `cargo run --release --locked --example gallery` | 在 `target\review` 生成四套动作图、方向图和工具对照图 |
| `cargo run --release --locked --example icon` | 用二宝头像重新生成 `assets\catcursor.ico` |
| `cargo run --release --locked --example showcase -- --readme` | 更新 `docs\images` 下的 `cats.gif`、`cats.png` 和 `tools.png` |
| `cargo run --release --locked --example showcase` | 在 `dist` 导出 `CatCursor.mp4`、`调整大小.gif` 和半速的 `迎面翻滚.gif` |

只有 `showcase` 需要 PATH 中的 FFmpeg。完整视频导出还需要 libass、libx264 和 AAC 编码器。加上 `-- --roll` 或 `-- --resize` 可以只导出其中一张动图。README 的设置截图可从 `-ExerciseUI` 生成的 `target\review\dahuang.png` 更新。

`target` 和 `dist` 用于本地构建与导出，`.local` 存放私人参考素材。三者均由 Git 忽略。运行 `cargo clean` 会清空 `target`，需要保留的素材请放到其他目录。
