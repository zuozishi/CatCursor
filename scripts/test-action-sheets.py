"""Run the imagegen sheet packer against tiny deterministic format fixtures."""
import base64
import io
import json
from pathlib import Path
import runpy
import unittest

from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
skill = runpy.run_path(ROOT / ".agents/skills/catcursor-pet-pack/scripts/pack.py")


def sheet(omit=None, repeat=False):
    # Four 64px cells per row, separated by transparent space.
    png = Image.new("RGBA", (256, 128))
    for row in range(2):
        for phase in range(4):
            if (row, phase) == omit:
                continue
            x = 9 + phase * 64
            y = 10 + row * 64
            color = (100 + row, 100 if repeat else 100 + phase, 15, 255)
            png.paste(color, (x, y, x + 45, y + 41))
    data = io.BytesIO()
    png.save(data, format="PNG")
    data.seek(0)
    return data


class ActionSheets(unittest.TestCase):
    def pack(self, image, actions="idle,walk"):
        blob = skill["create"]("花卷", None, [], [(image, actions)])
        return skill["validate"](blob)

    def test_order_and_alpha(self):
        data = sheet()
        original = data.getvalue()
        pack = self.pack(data)
        self.assertEqual(data.getvalue(), original)
        self.assertEqual(pack["format"], 2)
        self.assertEqual(pack["actions"], [{"action": "idle", "count": 4}, {"action": "walk", "count": 4}])
        self.assertEqual(len(pack["frames"]), 8)
        for i, encoded in enumerate(pack["frames"]):
            with Image.open(io.BytesIO(base64.b64decode(encoded))) as frame:
                self.assertEqual(frame.getpixel((30, 30)), (100 + i // 4, 100 + i % 4, 15, 255))
                self.assertEqual(frame.getpixel((0, 0))[3], 0)

    def test_invalid_sheet(self):
        for image in (sheet((1, 2)), sheet(repeat=True)):
            with self.assertRaises(ValueError):
                self.pack(image)
        for mode in ["RGB", "RGBA"]:
            data = io.BytesIO()
            Image.new(mode, (256, 128), "white").save(data, format="PNG")
            with self.assertRaises(ValueError):
                self.pack(data)

    def test_invalid_actions(self):
        for keys in ("idle,walk,walk", "idle,blink", "run,walk", "idle", "idle,walk,run,sleep,stretch,sit,meow,wake,drag"):
            with self.assertRaises(ValueError):
                self.pack(sheet(), keys)
        for count in (0, 1, 3, True, 33):
            pack = self.pack(sheet())
            pack["actions"][0]["count"] = count
            with self.assertRaises(ValueError):
                skill["validate"](json.dumps(pack).encode())


if __name__ == "__main__":
    unittest.main()
