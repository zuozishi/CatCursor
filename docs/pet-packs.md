# 宠物资源包格式 v1 和 v2

`.catpet` 是一个 UTF-8 JSON 文件。可以用 [catcursor-pet-pack](../.agents/skills/catcursor-pet-pack/SKILL.md) 参考多张生活照调用 imagegen 生成动作图集后打包。每个包只装一只宠物，图片直接写在包里，不需要额外目录。

| 字段 | 约束 |
| --- | --- |
| `format` | 整数 1 表示单组帧，整数 2 表示按动作切换 |
| `id` | 1–48 位小写英文字母、数字或短横线。首位必须是字母或数字 |
| `name` | 1–16 个字符，无首尾空白和控制符。名字和标识均需唯一 |
| `frames` | 1–32 个字符串，分别是以标准 Base64 编码的完整 PNG，不带 data URL 前缀 |
| `actions` | 仅用于 v2。按顺序列出动作名和帧数，首组必须是 `idle` |

每个自制包上限为 8 MiB，每帧宽高不超过 512 像素，整包合计不超过 2,097,152 像素。不接受全透明帧。制作脚本将最长边限制为 256 像素，保持宽高比和透明度，按输入顺序保存帧。准备 JPEG 等不透明照片时，背景会保留。

## 动作组

v2 在原有帧数组上附加有序动作表。例如 `"actions":[{"action":"idle","count":4},{"action":"walk","count":4}]` 表示前四帧为待机、后四帧为走路。共 2–16 组，每组至少两帧，名称唯一，各组帧数之和必须等于总帧数。客户端对每个动作只播放自己的片段。v2 不允许指定 `preset`。

支持的名称见 [pack.py 的 ACTIONS](../.agents/skills/catcursor-pet-pack/scripts/pack.py)。缺少某组时，奔跑和拖拽尝试走路，右爪和双爪尝试左爪，趴下尝试睡觉，呼噜、喵叫和加载尝试坐下，横向打滚尝试团身滚动。仍然缺少时使用待机。四种拉尺共用 resize 帧，方向由应用绘制。

在具备 imagegen 和文件处理能力的会话中上传同一只宠物的多张生活照。按[技能说明](../.agents/skills/catcursor-pet-pack/SKILL.md)绘制每行四格的透明 PNG，逐行动作与命令里的名称顺序一致。脚本使用透明间隔切格，保持各行地面基线，检查空帧和重复动作。

```powershell
python -X utf8 .agents/skills/catcursor-pet-pack/scripts/pack.py --name 花卷 --sheet A.png idle,walk,left_paw,sleep --sheet B.png run,sit,stretch,meow --output 花卷.catpet
python -X utf8 .agents/skills/catcursor-pet-pack/scripts/pack.py --verify 花卷.catpet
```

旧版 v0.6.0 仅支持 v1，不能按操作切换帧组。v1 使用已有的单组素材，按每个动作的周期轮播同一组帧。两种格式都使用第一帧作为头像。桌面和预览共用图片，转向时水平镜像，按动作改变位移和特效。光标热点独立于图片。内置的二宝、三宝、桃子、大黄使用 [预设清单](../assets/pets) 中的 `preset` 字段选择程序自带的矢量模型，保留各自的动作骨架。四个标识 `erbao`、`sanbao`、`taozi`、`dahuang` 及其名称保留给预设。

## 管理

- 正常启动时，应用将资源包复制到 `%LOCALAPPDATA%\CatCursor\pets\pack-<id>.catpet`。最多安装 24 份自制包，总像素上限为 16,777,216。重名或重复标识不会覆盖现有文件。
- 在设置中删除自制宠物只会移除安装副本。请将制作时的原包保存在应用目录之外。删除预设会记录隐藏状态，回转箭头可一次恢复所有预设。
- 保留至少一只宠物。重启时跳过损坏的包，如果上次的选择不可用则选用可用列表中的第一只。所有资源均不可用时恢复预设。
- `--preview` 使用临时列表，不写入正式目录。导入只对本次进程有效。

## 手动核对

打开「我的宠物」旁的加号，选择技能生成的文件。确认自动切换到新头像，托盘显示同名条目。退出后重新启动，确认选择保留。再次导入同一文件，应显示冲突提示。分别试一次取消删除和确认删除，确认原始文件仍可再次导入。
