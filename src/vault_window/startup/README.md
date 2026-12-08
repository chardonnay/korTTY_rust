# Startup login animation

The frames come from the standard login clip in [kortty Java v2.26.0](https://github.com/chardonnay/korTTY/blob/b235d91f20356f8a9b33ad5398550a043cc21ed2/src/main/resources/icon/kortty_logo_ai_pingpong.mp4).
The source MP4 and the [Java v2.27.0 login clip](https://github.com/chardonnay/korTTY/blob/v2.27.0/src/main/resources/icon/kortty_logo_ai_pingpong.mp4) have the same SHA-256, `f3bf9190ba215efd95ec4a4dfed260db6c023b81c7e3520ab1a6b92d8c992e01`.
The Rust executable embeds all 480 frames at 640 × 360 and plays them at
24 frames per second. It needs no system video codecs or network access.

To re-encode the asset, run this from a scratch directory with the source
clip saved as `kortty_logo_ai_pingpong.mp4`.

```sh
ffmpeg -i kortty_logo_ai_pingpong.mp4 -map 0:v:0 -an -fps_mode passthrough \
  -c:v mjpeg -q:v 4 -threads 1 '%04d.jpg'
python3 - <<'PY'
from pathlib import Path

frames = sorted(Path.cwd().glob("[0-9][0-9][0-9][0-9].jpg"))
assert len(frames) == 480
with Path("kortty-login.mjpg").open("wb") as clip:
    for frame in frames:
        jpeg = frame.read_bytes()
        clip.write(len(jpeg).to_bytes(4, "little"))
        clip.write(jpeg)
PY
```
