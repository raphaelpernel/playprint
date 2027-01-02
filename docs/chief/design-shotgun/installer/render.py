"""Makes the draft bitmaps and the PNG of every page, in a browser without a window.

From the repository root: python docs/chief/design-shotgun/installer/render.py
Needs Pillow and Microsoft Edge. Nothing opens on the desktop.
"""

import os
import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent
SHOTS = HERE.parents[3] / ".orca-shots"
EDGE = Path(os.environ.get("ProgramFiles(x86)", "")) / "Microsoft/Edge/Application/msedge.exe"

# Pixels of the two image controls of NSIS with Segoe UI 9: side 109 x 193
# dialog units, header 100 x 35.
ART = {
    "side": {100: (191, 362), 150: (273, 603)},
    "header": {100: (175, 66), 150: (250, 109)},
}
PAGES = {
    "a": ["01-bienvenue", "02-deja-installe", "03-dossier", "04-installation", "05-fin",
          "06-ouvert", "07-mise-a-jour", "08-desinstaller", "09-desinstallation"],
    "b": ["01-bienvenue", "02-installation", "03-fin", "04-ouvert", "05-version-plus-recente",
          "06-mise-a-jour", "07-desinstaller", "08-desinstallation"],
}
# Outer size of the window: 331 x 222 dialog units, 31 px of title bar, 1 px of border.
SIZES = {96: (581, 449), 144: (830, 742)}


def shot(profile, url, size, target):
    # A window of at least 1000 px, then cut: Edge refuses very narrow ones.
    width, height = max(size[0], 1000), max(size[1], 800)
    subprocess.run(
        [str(EDGE), "--headless=new", "--disable-gpu", "--hide-scrollbars",
         "--force-device-scale-factor=1", "--allow-file-access-from-files",
         f"--user-data-dir={profile}", f"--window-size={width},{height}",
         "--virtual-time-budget=3000", f"--screenshot={target}", url],
        check=True, capture_output=True, timeout=90,
    )
    with Image.open(target) as image:
        image.crop((0, 0, *size)).convert("RGB").save(target)


def main():
    SHOTS.mkdir(exist_ok=True)
    (HERE / "images").mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as profile:
        work = Path(profile) / "art.png"
        for name, sizes in ART.items():
            for scale, size in sizes.items():
                url = f"{(HERE / 'art.html').as_uri()}?img={name}&w={size[0]}&h={size[1]}"
                shot(profile, url, size, work)
                with Image.open(work) as image:
                    image.save(HERE / "images" / f"{name}-{scale}.bmp")
        page = (HERE / "index.html").as_uri()
        for direction, pages in PAGES.items():
            for name in pages:
                for dpi, size in SIZES.items():
                    target = SHOTS / f"4e-{direction}-{name}-{dpi * 100 // 96}.png"
                    shot(profile, f"{page}?dir={direction}&page={name}&dpi={dpi}", size, target)
            height = {"a": 2070, "b": 2070}[direction]
            shot(profile, f"{page}?dir={direction}&sheet=1", (1900, height), SHOTS / f"4e-{direction}-comparison.png")
            print(direction, "done")


if __name__ == "__main__":
    sys.exit(main())
