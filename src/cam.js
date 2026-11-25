// Camera card shown on top of the screen while recording. It is part of the desktop, so it is captured in the video.
const T = window.__TAURI__;
const card = document.getElementById("card"), vid = document.getElementById("v"), msg = document.getElementById("msg");
let deviceId, stream, resNow = 720;

async function openStream(id, res = 720) {
  stream?.getTracks().forEach((t) => t.stop());
  try {
    stream = await navigator.mediaDevices.getUserMedia({ video: { width: { ideal: res * 16 / 9 }, height: { ideal: res }, ...(id ? { deviceId: { exact: id } } : {}) } });
    vid.srcObject = stream; msg.style.display = "none";
  } catch { msg.style.display = "grid"; }
}

function apply(s) {
  if (!s) return;
  const radius = { circle: "50%", rounded: "28px", square: "4px", wide: "20px" }[s.shape] ?? "50%";
  Object.assign(card.style, {
    borderRadius: radius, border: `${s.borderWidth ?? 5}px solid ${s.borderColor ?? "#fff"}`,
    boxShadow: s.shadow ? "0 8px 28px rgba(0,0,0,.55)" : "none",
  });
  card.style.borderStyle = (s.borderWidth ?? 5) > 0 ? "solid" : "none";
  vid.style.transform = s.mirror ? "scaleX(-1)" : "none";
  vid.style.filter = `brightness(${s.brightness ?? 100}%) contrast(${s.contrast ?? 100}%)`;
  if ((s.deviceId ?? null) !== deviceId || (s.res ?? 720) !== resNow || !stream) { deviceId = s.deviceId ?? null; resNow = s.res ?? 720; openStream(deviceId, resNow); }
}

T.event.listen("cam-style", (e) => apply(e.payload));
T.core.invoke("cam_get_style").then((s) => (s && s.shape ? apply(s) : openStream()));
