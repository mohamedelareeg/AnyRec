import { api } from "../api.js";
import { go } from "../main.js";
import { videoEditor } from "./editor-video.js";
import { imageEditor } from "./editor-image.js";

export async function renderEditor(el, id) {
  const m = await api.get(id);
  if (!m) return go("/library");
  el.classList.add("view-edit");
  return m.kind === "video" ? videoEditor(el, m) : imageEditor(el, m);
}
