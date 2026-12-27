"""Package imagegen action sheets (v2) or explicitly ordered legacy frames (v1)."""
import argparse
import base64
import hashlib
import io
import json
from pathlib import Path
import re
import unicodedata
import warnings

from PIL import Image, ImageOps, ImageSequence

MAX_FILE = 8 * 1024 * 1024
PRESETS = {"erbao": "二宝", "sanbao": "三宝", "taozi": "桃子", "dahuang": "大黄"}


def check_name(name, key):
    if (not isinstance(name, str) or name.strip() != name or not 1 <= len(name) <= 16
            or any(unicodedata.category(c) == "Cc" or "\u202a" <= c <= "\u202e"
                   or "\u2066" <= c <= "\u2069" for c in name)):
        raise ValueError("名字应为 1–16 个字符，不能有控制符或首尾空格")
    if not isinstance(key, str) or not re.fullmatch("[a-z0-9][a-z0-9-]{0,47}", key):
        raise ValueError("标识应为 1–48 位小写字母、数字或短横线，不能以短横线开头")
    if name in PRESETS.values() or key in PRESETS:
        raise ValueError("该名字或标识已被预设占用")


ACTIONS = {
    "idle", "walk", "run", "sit", "loading", "lie_down", "sleep", "wake", "left_paw",
    "right_paw", "both_paws", "drag", "spin_fall", "purr", "stretch", "meow", "roll",
    "side_roll", "zoom_in", "zoom_out", "brush", "resize",
}


def check_actions(actions, total):
    if not isinstance(actions, list) or not 2 <= len(actions) <= 16:
        raise ValueError("需要 2–16 组动作")
    offset = 0
    seen = set()
    for clip in actions:
        if not isinstance(clip, dict) or set(clip) != {"action", "count"}:
            raise ValueError("动作表格式错误")
        key, count = clip["action"], clip["count"]
        if (not isinstance(key, str) or key not in ACTIONS or key in seen
                or (not offset and key != "idle") or type(count) is not int or not 2 <= count <= 32):
            raise ValueError("首组为 idle，每组 2–32 帧，动作名须有效且不重复")
        seen.add(key)
        offset += count
    if offset != total or total > 32:
        raise ValueError("动作总帧数应与图片一致且不超过 32 帧")


def separators(alpha, n):
    # Locate the actual transparent gutters near each expected cell boundary.
    width, height = alpha.size
    cuts = [0]
    for i in range(1, n):
        center, slack = round(width * i / n), max(1, round(width / n * .16))
        gaps = [x for x in range(max(1, center - slack), min(width, center + slack + 1))
                if not alpha.crop((x, 0, x + 1, height)).getbbox()]
        if not gaps:
            raise ValueError("动作格之间没有透明间隔，请重新生成图集或按行分开生成")
        cuts.append(min(gaps, key=lambda x: abs(x - center)))
    return cuts + [width]


def split_sheet(path, rows):
    with Image.open(path, formats=["PNG"]) as source:
        if (source.width * source.height > 32000000 or source.width < 128
                or source.height < rows * 32 or source.is_animated
                or max(source.size) > 8192 or not .5 <= source.width * rows / (4 * source.height) <= 2):
            raise ValueError("需要四列静态 PNG 图集，每格接近正方形且至少 32 像素，最长边 8192，整图最多 3200 万像素")
        atlas = source.convert("RGBA")
    alpha = atlas.getchannel("A").point(lambda v: 255 if v >= 100 else 0)
    if alpha.getextrema() != (0, 255):
        raise ValueError("图集须有透明背景和可见角色")
    ycuts = separators(alpha.transpose(Image.Transpose.TRANSPOSE), rows)
    # One common scale for each atlas. Preserve vertical motion within a row.
    unit = round(max(atlas.width / 4, atlas.height / rows))
    for top, bottom in zip(ycuts, ycuts[1:]):
        xcuts = separators(alpha.crop((0, top, atlas.width, bottom)), 4)
        frames = []
        for left, right in zip(xcuts, xcuts[1:]):
            cell = (left, top, right, bottom)
            box = alpha.crop(cell).getbbox()
            if not box:
                raise ValueError("图集缺少动作帧")
            x0, y0, x1, y1 = box
            if min(x1 - x0, y1 - y0) < unit * .12:
                raise ValueError("有一格缺少完整角色，请检查图集")
            box = (max(left, left + x0 - 2), max(top, top + y0 - 2),
                   min(right, left + x1 + 2), min(bottom, top + y1 + 2))
            frames.append(box)
        baseline = max(box[3] for box in frames)
        side = max(unit, baseline - min(box[1] for box in frames),
                   max(box[2] - box[0] for box in frames)) + 8
        for box in frames:
            frame = Image.new("RGBA", (side, side))
            y = side - max(4, round(side * .06)) - (baseline - box[1])
            frame.paste(atlas.crop(box), ((side - box[2] + box[0]) // 2, max(0, y)))
            yield frame


def encode(image):
    image.thumbnail((256, 256), Image.Resampling.LANCZOS)
    image.info.clear()
    png = io.BytesIO()
    image.save(png, format="PNG")
    return base64.b64encode(png.getvalue()).decode("ascii")


def validate(data):
    if len(data) > MAX_FILE:
        raise ValueError("资源包超过 8 MB")
    pack = json.loads(data.decode("utf-8"))
    if not isinstance(pack, dict) or type(pack.get("format")) is not int or pack["format"] not in (1, 2):
        raise ValueError("需要格式版本 1 或 2 的自制宠物包")
    keys = {"format", "name", "id", "frames"}
    if pack["format"] == 2:
        keys.add("actions")
    if set(pack) != keys:
        raise ValueError("资源包字段错误")
    check_name(pack["name"], pack["id"])
    frames = pack["frames"]
    if not isinstance(frames, list) or not 1 <= len(frames) <= 32:
        raise ValueError("请选择 1–32 帧")
    if pack["format"] == 2:
        check_actions(pack["actions"], len(frames))
    pixels = 0
    for encoded in frames:
        if not isinstance(encoded, str):
            raise ValueError("帧编码应为 Base64 文本")
        with Image.open(io.BytesIO(base64.b64decode(encoded, validate=True)), formats=["PNG"]) as frame:
            pixels += frame.width * frame.height
            if max(frame.size) > 512 or pixels > 2097152:
                raise ValueError("单帧最长边须在 512 像素内，总像素不能超过 2097152")
            if not frame.convert("RGBA").getchannel("A").getbbox():
                raise ValueError("存在完全透明的帧")
    return pack


def create(name, key, sources, sheets=None):
    key = key or "pet-" + hashlib.sha256(name.encode("utf-8")).hexdigest()[:16]
    check_name(name, key)
    frames = []
    actions = []
    if sheets:
        for _, names in sheets:
            actions.extend({"action": k.strip(), "count": 4} for k in names.split(","))
        check_actions(actions, len(actions) * 4)
        for path, names in sheets:
            frames.extend(encode(im) for im in split_sheet(path, len(names.split(","))))
        for i in range(0, len(frames), 4):
            if len(set(frames[i:i + 4])) < 2:
                raise ValueError("动作行只有重复图片，需要重新生成不同姿态")
    for source in sources:
        with Image.open(source, formats=["PNG", "JPEG", "GIF", "WEBP"]) as picture:
            if picture.width * picture.height > 32000000:
                raise ValueError("原图超过 3200 万像素，请先缩小")
            for frame in ImageSequence.Iterator(picture):
                if len(frames) == 32:
                    raise ValueError("超过 32 帧，请减少素材数量或抽帧")
                image = ImageOps.exif_transpose(frame).convert("RGBA")
                frames.append(encode(image))
    pack = {"format": 1, "id": key, "name": name, "frames": frames}
    if actions:
        pack.update(format=2, actions=actions)
    data = json.dumps(pack, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
    validate(data)
    return data


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--name")
    parser.add_argument("--id")
    parser.add_argument("--output", type=Path)
    parser.add_argument("--sheet", nargs=2, action="append", metavar=("PNG", "ACTIONS"),
                        help="四列透明图集，每行动作名用英文逗号分隔，可重复")
    parser.add_argument("--verify", type=Path, help="检查已有自制资源包")
    parser.add_argument("images", nargs="*", type=Path)
    args = parser.parse_args()
    try:
        warnings.simplefilter("error", Image.DecompressionBombWarning)
        if args.verify:
            path = args.verify
            if args.images or args.sheet or args.name or args.output or args.id:
                parser.error("--verify 只接受一个资源包路径")
        else:
            if bool(args.sheet) == bool(args.images) or not (args.output and args.name):
                parser.error("需要 --name、--output 和素材路径")
            path = args.output
            if path.suffix.lower() != ".catpet":
                parser.error("输出文件请使用 .catpet 扩展名")
            data = create(args.name, args.id, args.images, args.sheet)
            path.parent.mkdir(parents=True, exist_ok=True)
            with path.open("xb") as out:
                out.write(data)
        with path.open("rb") as src:
            pack = validate(src.read(MAX_FILE + 1))
        if "actions" in pack:
            print(" · ".join(f"{clip['action']} × {clip['count']}" for clip in pack["actions"]))
        print(f"{pack['name']} · {len(pack['frames'])} 帧 · {pack['id']} · {path.resolve()}")
    except (OSError, ValueError, Image.DecompressionBombError, Image.DecompressionBombWarning) as exc:
        parser.error(str(exc))


if __name__ == "__main__":
    main()
