import os
D = os.path.dirname(os.path.abspath(__file__))
TABS = ["Capture", "Annotate", "Gallery", "Player", "Settings"]

def shell(active, body, chip="<b>1080p</b> · 60 FPS · Alt+S", dock=True):
    tabs = "".join(f'<div class="tab{" on" if t == active else ""}">{t}</div>' for t in TABS)
    dk = '''<div class="dock"><div class="it">&raquo;</div><div class="it"><span class="ic">&#128247;</span>Shot</div>
<div class="it"><span class="ic" style="color:#ff4d5e">&#9679;</span>Record</div><hr>
<div class="it"><span class="ic">&#127908;</span>Voice</div><div class="it"><span class="ic">&#9638;</span>Gallery</div>
<div class="it"><span class="ic">&#9881;</span>Settings</div></div>''' if dock else ""
    return f'''<!doctype html><meta charset=utf-8><link rel=stylesheet href=style.css>
<div class="app"><div class="top"><div class="logo"><i></i>AnyRec</div><div class="tabs">{tabs}</div>
<div class="chip">{chip}</div></div><div class="body"><div class="main">{body}</div>{dk}</div></div>'''

def fake(inner="", w=880, h=500):
    return f'''<div class="fake" style="width:{w}px;height:{h}px"><div class="chrome"><i></i><i></i><i></i><div class="url"></div></div>
<div style="position:absolute;left:28px;top:60px;width:230px;height:14px;border-radius:6px;background:#3a3e80"></div>
<div style="position:absolute;left:28px;top:86px;width:160px;height:14px;border-radius:6px;background:#2d3170"></div>
<div style="position:absolute;right:28px;top:60px;width:230px;height:300px;border-radius:12px;background:#2a2e66"></div>
<div class="login"><b>Welcome back</b><div>Continue with Google</div><div style="background:#000;color:#fff">Continue with Apple</div><div>Email</div><div>Password</div><div class="go">Sign in</div></div>{inner}</div>'''

pages = {}

# 1 capture
sel = '''<div class="sel" style="left:120px;top:70px;width:640px;height:380px"><u style="left:-7px;top:-7px"></u><u style="right:-7px;top:-7px"></u><u style="left:-7px;bottom:-7px"></u><u style="right:-7px;bottom:-7px"></u></div>
<div class="badge" style="left:134px;top:82px">1460 × 820 px · drag to adjust</div>'''
pages["01-capture"] = shell("Capture", f'''
<div class="bar"><h4>Capture area</h4><span class="btn sm">Full screen</span><span class="btn sm">16:9 center</span><span class="btn sm">Window</span><span class="btn sm">Refresh</span>
<span class="sp"></span><span class="tog on">Mic: On</span><span class="tog on">System audio: On</span><span class="tog">Cam: Off</span></div>
<div class="stage">{fake(sel)}</div>
<div class="bar"><span class="btn p">Screenshot (Alt+S)</span><span class="btn r">● Start recording</span><span class="btn">Reset region</span><span class="btn">Cancel</span>
<span class="sp muted" style="font-size:22px;color:#eceefe">1460×820</span></div>''')

# 2 annotate
tools = "".join(f'<span class="btn sm{" p" if i==0 else ""}">{t}</span>' for i, t in enumerate(["Arrow","Frame","Callout","Text","Blur","Step #"]))
cols = "".join(f'<i style="width:22px;height:22px;border-radius:6px;background:{c};display:inline-block;border:2px solid {"#fff" if c=="#ff4d5e" else "transparent"}"></i>' for c in ["#ff4d5e","#fbbf24","#34d399","#38bdf8","#7c5cff","#ec4899","#ffffff","#000000"])
ann = '''<div style="position:absolute;left:300px;top:130px;width:300px;height:80px;border:3px solid #ff4d5e;border-radius:6px"></div>
<div style="position:absolute;left:600px;top:210px;width:120px;height:4px;background:#ff4d5e;transform:rotate(-30deg);transform-origin:left"></div>
<div style="position:absolute;left:640px;top:100px;background:#fbbf24;color:#000;padding:8px 12px;border-radius:8px;font-weight:700;font-size:13px">Fix this error text</div>'''
pages["02-annotate"] = shell("Annotate", f'''
<div class="bar">{tools}<span style="width:14px"></span>{cols}<span class="muted" style="margin-left:10px">Opacity</span><div style="width:90px;height:6px;border-radius:9px;background:#7c5cff"></div>
<span class="sp"></span><span class="btn sm">Undo</span><span class="btn sm">Redo</span><span class="btn sm">Copy image</span><span class="btn p sm">Save PNG</span></div>
<div class="stage">{fake(ann)}</div>
<div class="bar"><span class="muted">Layers: 3 annotations · Ctrl+Z / Ctrl+Y</span><span class="sp"></span><span class="btn sm">Delete selected</span><span class="btn sm">Clear all</span></div>''')

# 3 gallery
items = [("Login flow demo","0:48","g1","Video"),("Dashboard review","2:14","g2","Video"),("Bug #4231","","g3","Image"),("Onboarding tour","5:02","g4","Video"),("Pricing page","","g5","Image"),("Sprint demo","12:30","g6","Video"),("API error","","g2","Image"),("Release notes","1:20","g1","Video")]
cards = "".join(f'<div class="card" style="padding:10px"><div class="thumb {g}">{f"<span class=d>{d}</span>" if d else ""}<span class="tog" style="position:absolute;left:8px;top:8px;background:#000a">{k}</span></div><div style="margin:10px 4px 4px;font-weight:600">{n}</div><div class="muted" style="margin:0 4px 6px;font-size:12px">Today · {"24 MB" if d else "820 KB"}</div><div style="display:flex;gap:6px;margin:0 4px"><span class="btn sm">Open</span><span class="btn sm">Edit</span><span class="btn sm">Rename</span></div></div>' for n,d,g,k in items)
pages["03-gallery"] = shell("Gallery", f'''
<div class="bar"><h4>Library</h4><div class="seg"><span class="on">All</span><span>Videos</span><span>Screenshots</span></div><span class="sp"></span>
<span class="muted">Sort</span><div class="seg"><span class="on">Date</span><span>Name</span><span>Size</span></div><span class="btn sm">Select all</span><span class="btn sm">Convert AVI → MP4</span><span class="btn sm">Open folder</span></div>
<div class="grid" style="grid-template-columns:repeat(4,1fr)">{cards}</div>''')

# 4 player
pages["04-player"] = shell("Player", '''
<div class="stage" style="background:#05060f"><div class="fake g5" style="width:960px;height:540px;background:linear-gradient(135deg,#1e1b4b,#6d28d9)"><div class="chrome"><i></i><i></i><i></i><div class="url"></div></div>
<div class="login" style="top:70px">Login flow demo</div></div></div>
<div class="card"><div style="height:8px;border-radius:9px;background:var(--line);position:relative"><div style="width:38%;height:8px;border-radius:9px;background:var(--acc)"></div></div>
<div class="row" style="margin-top:14px"><span class="muted">0:18 / 0:48</span><span class="sp"></span><span class="btn">⏮</span><span class="btn">−10s</span><span class="btn p" style="padding:9px 28px">▶ Play</span><span class="btn">+10s</span><span class="btn">⏭</span><span class="sp"></span>
<div class="seg"><span>0.5×</span><span class="on">1×</span><span>1.5×</span><span>2×</span></div><span class="btn">Sound</span><span class="btn">Show file</span><span class="btn p">Open editor</span></div></div>''')

# 5 settings
def sec(t, inner): return f'<div class="card"><div style="font-weight:700;margin-bottom:12px;color:var(--acc2)">{t}</div>{inner}</div>'
def tog(l, on=True): return f'<div class="row" style="padding:6px 0"><div class="sw{" on" if on else ""}"></div><span>{l}</span></div>'
pages["05-settings"] = shell("Settings", f'''<div class="grid" style="grid-template-columns:1fr 1fr 1fr">
{sec("Recording quality",'<div class="seg" style="margin-bottom:12px"><span>720p</span><span class="on">1080p</span><span>1440p</span><span>4K</span></div><div class="seg"><span>25</span><span>30</span><span class="on">60 FPS</span></div><div class="muted" style="margin-top:14px">Encoder</div><div class="seg" style="margin-top:6px"><span class="on">Auto (GPU)</span><span>H.264 CPU</span></div>')}
{sec("Cursor & visuals",tog("Highlight mouse cursor")+tog("Click ripples")+tog("Laser pointer",False)+'<div class="seg" style="margin-top:8px"><span class="on">Ring</span><span>Spotlight</span><span>Magnifier</span></div>')}
{sec("Audio",tog("Record microphone")+tog("Record system audio")+tog("Studio voice enhance (noise reduction)")+tog("Webcam bubble",False))}
{sec("Shortcuts",'<div class="row" style="justify-content:space-between;padding:5px 0"><span>Screenshot / Stop</span><span class="btn sm">Alt + S</span></div><div class="row" style="justify-content:space-between;padding:5px 0"><span>Pause / Resume</span><span class="btn sm">Alt + Q</span></div><div class="row" style="justify-content:space-between;padding:5px 0"><span>Toggle voice</span><span class="btn sm">Alt + D</span></div><span class="btn sm" style="margin-top:8px;display:inline-block">Reset defaults</span>')}
{sec("Floating dock",'<div class="seg"><span class="on">Always</span><span>Recording only</span><span>Hidden</span></div>'+tog("Exclude dock from capture")+tog("Open editor after screenshot"))}
{sec("Storage",'<div class="muted">Recordings folder</div><div class="btn" style="margin:8px 0;display:block">C:\\Users\\you\\Videos\\AnyRec</div><span class="btn sm">Open folder</span><div class="muted" style="margin-top:14px">Used: 4.2 GB · 38 items</div>')}
</div>''')

# 6 recording dock over desktop
pages["06-recording-dock"] = shell("Capture", f'''
<div class="stage">{fake(sel)}
<div style="position:absolute;right:22px;top:50%;transform:translateY(-50%);width:78px;background:#0b0c1e;border:1px solid var(--line);border-radius:22px;padding:14px 0;text-align:center;box-shadow:0 10px 40px #000a">
<div style="color:var(--rec);font-weight:700;font-size:13px">● REC</div><div style="font-size:18px;font-weight:700;margin:4px 0 10px">00:42</div>
<div class="it" style="padding:8px 0;color:#fff">⏸<br><small>Pause</small></div><div class="it" style="padding:8px 0;color:#fff;background:var(--rec);margin:4px 10px;border-radius:12px">■<br><small>Stop</small></div>
<div class="it" style="padding:8px 0;color:var(--mut)">🎤<br><small>Mic</small></div><div style="margin:6px 14px;height:6px;border-radius:9px;background:var(--line)"><div style="width:65%;height:6px;border-radius:9px;background:var(--ok)"></div></div>
<div class="it" style="padding:8px 0;color:var(--mut)">📷<br><small>Cam</small></div></div>
<div style="position:absolute;left:30px;bottom:30px;width:110px;height:110px;border-radius:50%;background:linear-gradient(135deg,#f59e0b,#ec4899);border:4px solid #fff"></div>
<div class="badge" style="left:50%;top:18px;transform:translateX(-50%);background:var(--rec)">Recording · 1080p · 60 FPS</div></div>
<div class="bar"><span class="muted">The dock is excluded from the recording. Alt+S stops and saves · Alt+Q pauses.</span></div>''', chip="<b style='color:#ff4d5e'>● Recording</b> · 00:42")

# 7 video editor
clips = "".join(f'<div style="flex:{w};height:56px;border-radius:8px;background:{c};padding:6px 10px;font-size:12px;border:2px solid {"#fff" if i==1 else "transparent"}">{n}</div>' for i,(w,c,n) in enumerate([(3,"#4c1d95","Intro"),(5,"#0e7490","Login demo"),(2,"#be185d","Outro")]))
pages["07-video-editor"] = shell("Player", f'''
<div style="display:flex;gap:16px;flex:1;min-height:0"><div class="stage" style="background:#05060f"><div class="fake" style="width:640px;height:360px;background:linear-gradient(135deg,#0e7490,#1d4ed8)"><div class="login" style="top:60px">Preview</div></div></div>
<div class="card" style="width:300px"><div style="font-weight:700;color:var(--acc2);margin-bottom:12px">Clip properties</div><div class="muted">Start</div><div class="btn" style="display:block;margin:6px 0 12px">0:04.2</div><div class="muted">End</div><div class="btn" style="display:block;margin:6px 0 12px">0:31.8</div>
<div class="muted">Volume</div><div style="height:6px;border-radius:9px;background:var(--acc);margin:10px 0 16px;width:70%"></div><span class="btn sm">Cut here</span> <span class="btn sm">Remove clip</span></div></div>
<div class="card"><div class="row" style="margin-bottom:12px"><b>Timeline</b><span class="sp"></span><span class="btn sm">+ Add clip</span><span class="btn sm">Undo</span><span class="btn p">Export MP4</span></div>
<div style="display:flex;gap:6px">{clips}</div><div style="height:28px;margin-top:8px;border-radius:8px;background:#34d39922;border:1px solid #34d39966"></div></div>''')

# 8 installer
pages["08-installer"] = f'''<!doctype html><meta charset=utf-8><link rel=stylesheet href=style.css><div class="app" style="place-items:center;display:grid">
<div class="card" style="width:640px;padding:36px;text-align:center;border-radius:24px"><div class="logo" style="justify-content:center;font-size:30px;margin-bottom:6px"><i style="width:48px;height:48px;border-radius:14px"></i>AnyRec</div>
<div class="muted" style="margin-bottom:26px">Screen recorder &amp; studio · v1.0.0</div>
<div class="card" style="text-align:left;background:var(--panel2)"><div class="muted">Install location</div><div style="margin:6px 0 14px">C:\\Users\\you\\AppData\\Local\\AnyRec</div>{tog("Desktop shortcut")}{tog("Start Menu shortcut")}{tog("Launch AnyRec when finished")}</div>
<div style="height:8px;border-radius:9px;background:var(--line);margin:24px 0 18px"><div style="width:72%;height:8px;border-radius:9px;background:var(--acc)"></div></div>
<span class="btn">Cancel</span> <span class="btn p" style="padding:9px 30px">Install</span></div></div>'''

for k, v in pages.items():
    open(os.path.join(D, k + ".html"), "w", encoding="utf-8").write(v)
print(len(pages), "pages")
