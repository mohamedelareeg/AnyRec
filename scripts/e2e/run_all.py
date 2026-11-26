"""Run every in-app check against a throwaway copy of AnyRec.

    npx tauri build --debug --no-bundle
    python scripts/e2e/run_all.py [test names...]

Needs FFmpeg in src-tauri/bin (pwsh scripts/get-ffmpeg.ps1), Node and Python. Uses its own data and recordings
folders (debug builds only), local stand-in servers, and stops only what it started. No real model is called.
API keys live in the Windows Credential Manager, which is not isolated: the scripts store only test values and remove them.
"""
import json, os, shutil, subprocess, sys, tempfile, time, urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
E2E = os.path.join(ROOT, "scripts", "e2e")
EXE = os.path.join(ROOT, "src-tauri", "target", "debug", "anyrec.exe")
FFMPEG = os.path.join(ROOT, "src-tauri", "bin", "ffmpeg.exe")
TESTS = ["t_walk", "t_ai", "t_agent", "t_agent_stream", "t_agents", "t_autonomy", "t_autos", "t_caps", "t_editor", "t_films",
         "t_mcp", "t_mcp_config", "t_models", "t_notify", "t_ownfilm", "t_packs", "t_rulefiles", "t_rules", "t_skills",
         "t_social", "t_studio_ide", "t_tasks", "t_workspace", "t_capture"]


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)
    return path


def ff(*args):
    subprocess.run([FFMPEG, "-y", "-loglevel", "error", *args], check=True)


def fixtures(work):
    media, data = os.path.join(work, "media"), os.path.join(work, "data")
    os.makedirs(media), os.makedirs(os.path.join(data, "bin"))
    shutil.copy(FFMPEG, os.path.join(data, "bin"))
    write(os.path.join(data, "settings.json"), json.dumps({"setupDone": True, "tourDone": True, "lang": "en"}))
    img, vid, voice, music = (os.path.join(work, n) for n in ("p.png", "c.mp4", "v.wav", "m.wav"))
    ff("-f", "lavfi", "-i", "testsrc2=s=1280x720:d=1", "-frames:v", "1", img)
    ff("-f", "lavfi", "-i", "testsrc2=s=1280x720:r=30:d=5", "-f", "lavfi", "-i", "sine=f=440:d=5", "-pix_fmt", "yuv420p", "-c:a", "aac", "-shortest", vid)
    ff("-f", "lavfi", "-i", "sine=f=300:d=4", voice)
    ff("-f", "lavfi", "-i", "sine=f=180:d=20", music)
    shutil.copy(vid, os.path.join(media, "Sample clip.mp4"))
    skill = write(os.path.join(work, "anyrec-test-skill", "SKILL.md"),
                  "---\nname: anyrec-test-skill\ndescription: A test skill used only by the in-app check.\n---\n\nSay hello.\n")
    write(os.path.join(work, "anyrec-test-skill", "scripts", "run.sh"), "echo never run\n")
    write(os.path.join(work, "anyrec-test-skill", "references", "more.md"), "Some extra detail.\n")
    return dict(img=img, vid=vid, voice=voice, music=music, skill=skill)


def workspace(work, name, kind):
    d = os.path.join(work, f"ws-{name}")
    if kind == "hello":
        write(os.path.join(d, "hello.txt"), "one\ntwo\n")
    else:
        write(os.path.join(d, "notes.txt"), "first line\n")
        write(os.path.join(d, "src", "a.ts"), "let a = 1;\n")
        write(os.path.join(d, ".cursor", "rules", "style.mdc"), "---\ndescription: Style\nglobs: src/**\nalwaysApply: false\n---\nUse strict types.\n")
    return d


def page(port):
    try:
        return urllib.request.urlopen(f"http://127.0.0.1:{port}/json", timeout=2).read().decode()
    except Exception:
        return None


def main():
    names = sys.argv[1:] or TESTS
    work = tempfile.mkdtemp(prefix="anyrec-e2e-")
    files = fixtures(work)
    port = next(p for p in (9222, 9333, 9444, 9555) if page(p) is None)
    env = dict(os.environ, CDP_PORT=str(port), ANYREC_DATA_DIR=os.path.join(work, "data"), ANYREC_MEDIA_DIR=os.path.join(work, "media"),
               WEBVIEW2_USER_DATA_FOLDER=os.path.join(work, "webview"), WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=f"--remote-debugging-port={port}")
    hook_js = write(os.path.join(work, "hook.js"), 'require("http").createServer((q,s)=>{q.resume().on("end",()=>s.writeHead(200).end())}).listen(47811,"127.0.0.1")')
    reload_js = write(os.path.join(work, "reload.js"), "location.reload(); return 1")
    started = [subprocess.Popen(["node", os.path.join(E2E, "model_standin.cjs")], stdout=subprocess.DEVNULL),
               subprocess.Popen(["node", hook_js])]
    mock = subprocess.Popen(["node", os.path.join(E2E, "mcp_mock.mjs"), "--http"], stdout=subprocess.PIPE, text=True)
    started.append(mock)
    results = {}
    try:
        url = f"http://127.0.0.1:{mock.stdout.readline().strip()}/mcp"
        started.append(subprocess.Popen([EXE], env=env))
        for _ in range(90):
            if '"title": "AnyRec"' in (page(port) or ""):
                break
            time.sleep(1)
        time.sleep(6)
        cdp = os.path.join(ROOT, "scripts", "cdp.mjs")
        for t in names:
            src = open(os.path.join(E2E, t + ".js"), encoding="utf-8").read()
            args = dict(files, url=url, hook="http://127.0.0.1:47811/hook", dir=workspace(work, t, "code"))
            src = src.replace("const F = __FILES__;", "const F = " + json.dumps(args) + ";")
            src = src.replace("const DIR = __DIR__;", "const DIR = " + json.dumps(workspace(work, t + "-h", "hello")) + ";")
            run = write(os.path.join(work, t + ".run.js"), src)
            subprocess.run(["node", cdp, "AnyRec", reload_js], env=env, capture_output=True)
            time.sleep(4)
            try:
                o = subprocess.run(["node", cdp, "AnyRec", run], env=env, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=300)
                out = (o.stdout + o.stderr).strip()
            except subprocess.TimeoutExpired:
                out = "TIMEOUT"
            results[t] = out
            print("==", t, flush=True)
            print(out[:4000], flush=True)
    finally:
        for p in reversed(started):
            p.kill()
    write(os.path.join(work, "results.json"), json.dumps(results, indent=1))
    print("results:", os.path.join(work, "results.json"))


if __name__ == "__main__":
    main()
