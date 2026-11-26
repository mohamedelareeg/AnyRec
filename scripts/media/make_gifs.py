"""Make the documentation GIFs and tour video from a throwaway copy of AnyRec.

    npx tauri build --debug --no-bundle
    python scripts/media/make_gifs.py [scenario names...]

Writes to docs/media. Uses generated demo media, local stand-in servers and its own data folders; calls no real service.
"""
import json, os, shutil, subprocess, sys, tempfile, time, urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
EXE = os.path.join(ROOT, "src-tauri", "target", "debug", "anyrec.exe")
FFMPEG = os.path.join(ROOT, "src-tauri", "bin", "ffmpeg.exe")
OUT = os.path.join(ROOT, "docs", "media")
FONT = r"C\:/Windows/Fonts/segoeuib.ttf"
CLIPS = [("Product walkthrough", "0x1e3a8a", "0x06b6d4", 14), ("Release highlights", "0x7c2d12", "0xf59e0b", 9), ("Onboarding lesson 1", "0x14532d", "0x84cc16", 21)]


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    open(path, "w", encoding="utf-8", newline="\n").write(text)


def ff(*args):
    subprocess.run([FFMPEG, "-y", "-loglevel", "error", *args], check=True)


def page(port):
    try:
        return urllib.request.urlopen(f"http://127.0.0.1:{port}/json", timeout=2).read().decode()
    except Exception:
        return None


def main():
    work = tempfile.mkdtemp(prefix="anyrec-media-")
    # a neutral path, because the workspace folder is shown on screen
    workspace = os.path.join(os.environ.get("PUBLIC", work), "AnyRec-demo")
    if os.path.exists(workspace):
        raise SystemExit(f"{workspace} already exists; move it away first")
    media, data = os.path.join(work, "media"), os.path.join(work, "data")
    os.makedirs(media), os.makedirs(os.path.join(data, "bin")), os.makedirs(OUT, exist_ok=True)
    shutil.copy(FFMPEG, os.path.join(data, "bin"))
    write(os.path.join(data, "settings.json"), json.dumps({"setupDone": True, "tourDone": True, "lang": "en"}))
    for name, a, b, d in CLIPS:
        text = f"drawtext=fontfile='{FONT}':text='{name}':fontcolor=white:fontsize=96:x=(w-tw)/2:y=(h-th)/2"
        ff("-f", "lavfi", "-i", f"gradients=s=1920x1080:c0={a}:c1={b}:d={d}:speed=0.02:r=30", "-f", "lavfi", "-i", f"sine=f=330:d={d}",
           "-vf", text, "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac", "-shortest", os.path.join(media, f"{name}.mp4"))
    ff("-f", "lavfi", "-i", "gradients=s=1600x900:c0=0x312e81:c1=0xdb2777:d=1", "-vf",
       f"drawtext=fontfile='{FONT}':text='Quarterly dashboard':fontcolor=white:fontsize=84:x=(w-tw)/2:y=(h-th)/2", "-frames:v", "1", os.path.join(media, "Dashboard screenshot.png"))
    write(os.path.join(workspace, "README.md"), "# Demo project\n\nA small folder used to show the workspace editor.\n")
    write(os.path.join(workspace, "src", "timer.js"), "// Counts down before a recording starts.\nexport function countdown(seconds, onTick) {\n  let left = seconds;\n  const id = setInterval(() => {\n    onTick(left);\n    if (--left < 0) clearInterval(id);\n  }, 1000);\n  return () => clearInterval(id);\n}\n")
    port = next(p for p in (9222, 9333, 9444, 9555) if page(p) is None)
    env = dict(os.environ, ANYREC_DATA_DIR=data, ANYREC_MEDIA_DIR=media, WEBVIEW2_USER_DATA_FOLDER=os.path.join(work, "webview"),
               WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=f"--remote-debugging-port={port}")
    e2e = os.path.join(ROOT, "scripts", "e2e")
    mock = subprocess.Popen(["node", os.path.join(e2e, "mcp_mock.mjs"), "--http"], stdout=subprocess.PIPE, text=True)
    started = [mock, subprocess.Popen(["node", os.path.join(e2e, "model_standin.cjs")], stdout=subprocess.DEVNULL)]
    try:
        cfg = dict(port=port, work=work, out=OUT, ffmpeg=FFMPEG, workspace=workspace, mcp=f"http://127.0.0.1:{mock.stdout.readline().strip()}/mcp")
        write(os.path.join(work, "config.json"), json.dumps(cfg))
        started.append(subprocess.Popen([EXE], env=env))
        for _ in range(90):
            if '"title": "AnyRec"' in (page(port) or ""):
                break
            time.sleep(1)
        time.sleep(8)
        subprocess.run(["node", os.path.join(ROOT, "scripts", "media", "make_gifs.mjs"), os.path.join(work, "config.json"), *sys.argv[1:]])
    finally:
        for p in reversed(started):
            p.kill()
        shutil.rmtree(workspace, ignore_errors=True)  # created by this script
        print("work folder:", work)


if __name__ == "__main__":
    main()
