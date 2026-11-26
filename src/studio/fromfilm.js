// Turns a finished film run into an editable Studio project: one clip per shot, the voice and music on audio tracks,
// and each narration line as an editable caption.
import { newProject, makeClip } from "./engine.js";

export function projectFromFilm(r) {
  if (!r?.plan?.shots?.length) throw new Error("This film has no shots to open");
  const p = newProject(r.plan.title || "Film");
  Object.assign(p, { width: r.input?.width || 1280, height: r.input?.height || 720, fps: r.input?.fps || 30, media: [], markers: [], normalize: true });
  p.tracks.unshift({ id: "cc", kind: "video", name: "CC" });
  p.tracks.push({ id: "a3", kind: "audio", name: "A3" });
  const addMedia = (path, kind, duration, hasAudio = false) => {
    if (!p.media.some((m) => m.path === path)) p.media.push({ path, name: path.split(/[\\/]/).pop(), kind, duration, width: 0, height: 0, hasAudio });
  };
  let t = 0;
  r.plan.shots.forEach((shot, i) => {
    const secs = r.shot_seconds?.[i] ?? shot.seconds ?? 6;
    const video = r.clips?.[i]?.path;
    const path = video || r.stills?.[i]?.path;
    const name = `Shot ${i + 1}`;
    if (path) {
      const srcDur = video ? r.clips[i].seconds || secs : secs;
      addMedia(path, video ? "video" : "image", srcDur);
      // the clip's sound, when kept, is a separate audio clip - so the picture itself is silent
      p.clips.push(makeClip(video ? "video" : "image", { name, path, track: "v1", start: t, dur: Math.min(secs, srcDur), srcDur, muted: true, animLoop: video ? "none" : "ken-in" }));
    }
    const n = r.narration?.[i];
    if (n?.path) {
      const start = r.starts?.[i] ?? t, dur = Math.max(0.1, Math.min(n.seconds || secs, t + secs - start));
      addMedia(n.path, "audio", n.seconds || dur, true);
      p.clips.push(makeClip("audio", { name: `${name} voice`, path: n.path, track: "a1", start, dur, srcDur: n.seconds || dur, hasAudio: true }));
    }
    if (shot.narration) p.clips.push(makeClip("text", { name: "Caption", track: "cc", start: t + 0.1, dur: Math.max(0.2, secs - 0.2), text: shot.narration, size: Math.round(p.height / 24), bg: "#000000", y: 0.38 }));
    t += secs;
  });
  const m = r.music;
  if (m?.path) {
    const len = m.seconds > 0.5 ? m.seconds : t;
    addMedia(m.path, "audio", len, true);
    // a short track is repeated to cover the whole film, as in the rendered file
    for (let at = 0; at < t - 0.05; at += len) p.clips.push(makeClip("audio", { name: "Music", path: m.path, track: "a2", start: at, dur: Math.min(len, t - at), srcDur: len, hasAudio: true, volume: 0.25 }));
  }
  return p;
}
