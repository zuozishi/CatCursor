"""Create or validate a self-contained CatCursor v1 photo pack."""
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


def validate(data):
    if len(data) > MAX_FILE:
        raise ValueError("资源包超过 8 MB")
    pack = json.loads(data.decode("utf-8"))
    if (not isinstance(pack, dict) or set(pack) != {"format", "name", "id", "frames"}
            or type(pack["format"]) is not int or pack["format"] != 1):
        raise ValueError("需要格式版本 1 的自制宠物包")
    check_name(pack["name"], pack["id"])
    frames = pack["frames"]
    if not isinstance(frames, list) or not 1 <= len(frames) <= 32:
        raise ValueError("请选择 1–32 帧")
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


def create(name, key, sources):
    key = key or "pet-" + hashlib.sha256(name.encode("utf-8")).hexdigest()[:16]
    check_name(name, key)
    frames = []
    for source in sources:
        with Image.open(source, formats=["PNG", "JPEG", "GIF", "WEBP"]) as picture:
            if picture.width * picture.height > 32000000:
                raise ValueError("原图超过 3200 万像素，请先缩小")
            for frame in ImageSequence.Iterator(picture):
                if len(frames) == 32:
                    raise ValueError("超过 32 帧，请减少素材数量或抽帧")
                image = ImageOps.exif_transpose(frame).convert("RGBA")
                image.thumbnail((256, 256), Image.Resampling.LANCZOS)
                image.info.clear()
                png = io.BytesIO()
                image.save(png, format="PNG")
                frames.append(base64.b64encode(png.getvalue()).decode("ascii"))
    pack = {"format": 1, "id": key, "name": name, "frames": frames}
    data = json.dumps(pack, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
    validate(data)
    return data


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--name")
    parser.add_argument("--id")
    parser.add_argument("--output", type=Path)
    parser.add_argument("--verify", type=Path, help="检查已有自制资源包")
    parser.add_argument("images", nargs="*", type=Path)
    args = parser.parse_args()
    try:
        warnings.simplefilter("error", Image.DecompressionBombWarning)
        if args.verify:
            path = args.verify
            if args.images or args.name or args.output or args.id:
                parser.error("--verify 只接受一个资源包路径")
        else:
            if not (args.images and args.output and args.name):
                parser.error("需要 --name、--output 和素材路径")
            path = args.output
            if path.suffix.lower() != ".catpet":
                parser.error("输出文件请使用 .catpet 扩展名")
            data = create(args.name, args.id, args.images)
            path.parent.mkdir(parents=True, exist_ok=True)
            with path.open("xb") as out:
                out.write(data)
        with path.open("rb") as src:
            pack = validate(src.read(MAX_FILE + 1))
        print(f"{pack['name']} · {len(pack['frames'])} 帧 · {pack['id']} · {path.resolve()}")
    except (OSError, ValueError, Image.DecompressionBombError, Image.DecompressionBombWarning) as exc:
        parser.error(str(exc))


if __name__ == "__main__":
    main()
