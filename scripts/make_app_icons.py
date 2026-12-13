#!/usr/bin/env python3
"""Nerdy Prince Aegis — icon generator (desktop app).

Aegis is a native desktop app, so it needs the full platform icon set, not
just browser-toolbar PNGs: app PNGs at several sizes, a real multi-size Windows
.ico, a macOS .icns, the Windows Store square logos, plus the Tauri icon
directory. One design (the Aegis shield + check, indigo) drawn natively at every
size from the shared make_icons design.

Run:  python3 scripts/make_app_icons.py
      python3 scripts/make_app_icons.py --preview   # just a 512 PNG to /tmp
"""
import os, sys
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, ".."))
sys.path.insert(0, HERE)
# Reuse the single-source design from the shared generator living beside us.
import importlib.util
spec = importlib.util.spec_from_file_location("asgicons", os.path.join(HERE, "make_icons.py"))
mod = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mod)
render = mod.render  # render("aegis", size)

KEY = "aegis"


def main():
    if "--preview" in sys.argv:
        out = "/tmp/aegis-icon-preview.png"
        render(KEY, 512).save(out)
        print("preview ->", out)
        return

    # 1) app/assets PNGs (Linux .desktop + macOS + Windows packaging all read
    #    these names).
    assets = os.path.join(ROOT, "app", "assets")
    os.makedirs(assets, exist_ok=True)
    for name, size in [("icon.png", 512), ("icon-256.png", 256),
                       ("icon-128.png", 128), ("icon-64.png", 64),
                       ("icon-32.png", 32), ("icon-16.png", 16)]:
        render(KEY, size).save(os.path.join(assets, name))
    print(f"wrote app/assets PNGs")

    # Raw RGBA used by the egui viewport icon (IconData wants exactly
    # width*height*4 unmultiplied bytes; main.rs embeds this file).
    render(KEY, 64).convert("RGBA").tobytes()  # ensure mode
    with open(os.path.join(assets, "window_icon_64.rgba"), "wb") as fh:
        fh.write(render(KEY, 64).convert("RGBA").tobytes())
    print("wrote app/assets/window_icon_64.rgba")

    # 2) Tauri icon directory.
    t = os.path.join(ROOT, "src-tauri", "icons")
    os.makedirs(t, exist_ok=True)
    render(KEY, 512).save(os.path.join(t, "icon.png"))
    render(KEY, 128).save(os.path.join(t, "128x128.png"))
    render(KEY, 256).save(os.path.join(t, "128x128@2x.png"))
    render(KEY, 32).save(os.path.join(t, "32x32.png"))
    render(KEY, 64).save(os.path.join(t, "64x64.png"))
    for n in [30, 44, 71, 89, 107, 142, 150, 284, 310]:
        render(KEY, n).save(os.path.join(t, f"Square{n}x{n}Logo.png"))
    render(KEY, 50).save(os.path.join(t, "StoreLogo.png"))

    # 3) Real multi-size .ico (Pillow downsamples the 256 master per size).
    render(KEY, 256).save(os.path.join(t, "icon.ico"), format="ICO",
                          sizes=[(16, 16), (24, 24), (32, 32), (48, 48),
                                 (64, 64), (128, 128), (256, 256)])
    # 4) .icns from a 1024 master.
    render(KEY, 1024).save(os.path.join(t, "icon.icns"), format="ICNS")
    print("wrote src-tauri/icons (png + ico + icns + store logos)")


if __name__ == "__main__":
    main()
