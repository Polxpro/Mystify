// @name Beautiful Lyrics+
// @description Fondo dinámico desde la portada y letras sincronizadas tipo karaoke para Mystify.
// @about Inspirada en Beautiful Lyrics: tiñe toda la interfaz con el color de la portada con una transición suave y abre una vista de letra sincronizada (Ctrl+Shift+L) con línea anterior, actual y siguientes, palabra actual estimada o real si la letra trae tiempos por palabra, detección de intros e interludios y controles de reproducción.
// @about Las letras se buscan en LRCLIB (lrclib.net) solo con el título, artista, álbum y duración de la canción, y se guardan en caché local. Mystify ya trae letras nativas palabra a palabra y pantalla completa; esta extensión añade el fondo dinámico completo y una fuente de letras alternativa cuando Spotify no tiene letra.
// @icon Sparkles
// @category Lyrics, Appearance, Theme
// @example Fondo dinámico: reproduce canciones de álbumes distintos y mira cómo fondo, paneles, brillo y acento cambian con la portada.
// @example Letra karaoke: pulsa Ctrl+Shift+L o usa «Beautiful Lyrics+» en el menú del reproductor.
// @permission network
// @version 1.0.1
// @author Pol

(function BeautifulLyricsPlus() {
  "use strict";

  const { Player, Playbar, Keyboard, LocalStorage, settings, ui, theme, showNotification } = Mystify;

  settings.define([
    { id: "dynamicBackground", type: "toggle", label: "Fondo dinámico desde la portada", default: true },
    { id: "intensity", type: "number", label: "Intensidad del color (0–100)", min: 0, max: 100, step: 5, default: 70 },
    { id: "prefetchLyrics", type: "toggle", label: "Buscar la letra al cambiar de canción (LRCLIB)", default: true },
    { id: "karaokeWords", type: "toggle", label: "Resaltar la palabra actual (karaoke)", default: true },
    { id: "contextLines", type: "number", label: "Líneas de contexto antes/después", min: 0, max: 4, step: 1, default: 2 },
    { id: "lyricsOffsetMs", type: "number", label: "Ajuste de sincronía de la letra (ms)", min: -3000, max: 3000, step: 100, default: 0 },
    { id: "autoOpen", type: "toggle", label: "Abrir la letra automáticamente al cambiar de canción", default: false },
  ]);

  const get = (id, fallback) => {
    try {
      const value = settings.get(id);
      return value === undefined || value === null ? fallback : value;
    } catch (e) {
      return fallback;
    }
  };

  // ---------- Color: paleta completa desde la portada ----------

  const clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v));

  function parseColor(input) {
    if (!input || typeof input !== "string") return null;
    const hex = input.trim().match(/^#([0-9a-f]{3}|[0-9a-f]{6})$/i);
    if (hex) {
      let h = hex[1];
      if (h.length === 3) h = h.split("").map((c) => c + c).join("");
      return [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16));
    }
    const rgb = input.match(/rgba?\((\d+)[,\s]+(\d+)[,\s]+(\d+)/i);
    if (rgb) return [Number(rgb[1]), Number(rgb[2]), Number(rgb[3])];
    return null;
  }

  function rgbToHsl([r, g, b]) {
    r /= 255; g /= 255; b /= 255;
    const max = Math.max(r, g, b), min = Math.min(r, g, b);
    const l = (max + min) / 2;
    if (max === min) return [0, 0, l];
    const d = max - min;
    const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
    let h;
    if (max === r) h = ((g - b) / d + (g < b ? 6 : 0)) / 6;
    else if (max === g) h = ((b - r) / d + 2) / 6;
    else h = ((r - g) / d + 4) / 6;
    return [h, s, l];
  }

  function hslToRgb([h, s, l]) {
    h = ((h % 1) + 1) % 1;
    const c = (1 - Math.abs(2 * l - 1)) * s;
    const x = c * (1 - Math.abs(((h * 6) % 2) - 1));
    const m = l - c / 2;
    const seg = Math.floor(h * 6) % 6;
    const base = [[c, x, 0], [x, c, 0], [0, c, x], [0, x, c], [x, 0, c], [c, 0, x]][seg];
    return base.map((v) => Math.round((v + m) * 255));
  }

  const toHex = (rgb, alpha) =>
    "#" + rgb.map((v) => clamp(Math.round(v), 0, 255).toString(16).padStart(2, "0")).join("") +
    (alpha === undefined ? "" : clamp(Math.round(alpha), 0, 255).toString(16).padStart(2, "0"));

  // Paleta oscura y legible derivada del tono de la portada. La intensidad
  // controla cuánto color entra en fondo y paneles, no solo en el acento.
  function buildPalette(coverRgb) {
    const t = clamp(Number(get("intensity", 70)) / 100, 0, 1);
    const [h, sRaw] = rgbToHsl(coverRgb);
    const s = clamp(sRaw, 0.25, 0.95);
    const at = (sat, light) => hslToRgb([h, clamp(sat, 0, 1), clamp(light, 0, 1)]);

    const accent = at(Math.max(s, 0.55), 0.62);
    const accentLum = 0.2126 * accent[0] + 0.7152 * accent[1] + 0.0722 * accent[2];
    const ink = accentLum > 150 ? [18, 18, 22] : [255, 255, 255];

    return {
      bgTop: at(s * (0.35 + 0.5 * t), 0.07 + 0.11 * t),
      bgBottom: at(s * (0.3 + 0.4 * t), 0.03 + 0.04 * t),
      bgGlow: [...at(Math.max(s, 0.6), 0.45), 90 + 90 * t],
      panel: at(s * (0.25 + 0.4 * t), 0.06 + 0.05 * t),
      raised: at(s * (0.25 + 0.45 * t), 0.1 + 0.06 * t),
      hover: at(s * (0.3 + 0.5 * t), 0.14 + 0.07 * t),
      popup: at(s * (0.25 + 0.4 * t), 0.08 + 0.05 * t),
      surfaceBg: at(s * (0.25 + 0.4 * t), 0.09 + 0.05 * t),
      surfaceBorder: [...accent, 70],
      accent,
      playBg: accent,
      playColor: ink,
      ink,
      buttonActiveBg: accent,
      buttonActiveColor: ink,
      iconHoverBg: [...accent, 60],
      text: at(s * 0.18, 0.96),
      muted: at(s * 0.22, 0.78),
      faint: at(s * 0.2, 0.58),
    };
  }

  let currentPalette = null;
  let paletteTimer = null;
  let lastPaintKey = "";

  function applyPalette(palette) {
    const out = {};
    for (const key of Object.keys(palette)) {
      const v = palette[key];
      out[key] = v.length === 4 ? toHex(v.slice(0, 3), v[3]) : toHex(v);
    }
    theme.set(out);
    currentPalette = palette;
  }

  function transitionTo(target) {
    if (paletteTimer) clearInterval(paletteTimer);
    if (!currentPalette) { applyPalette(target); return; }
    const from = currentPalette;
    const steps = 18;
    let step = 0;
    paletteTimer = setInterval(() => {
      step += 1;
      const k = step / steps;
      const ease = 1 - Math.pow(1 - k, 3);
      const mixed = {};
      for (const key of Object.keys(target)) {
        const a = from[key] || target[key];
        const b = target[key];
        mixed[key] = b.map((v, i) => (a[i] === undefined ? v : a[i] + (v - a[i]) * ease));
      }
      applyPalette(mixed);
      if (step >= steps) { clearInterval(paletteTimer); paletteTimer = null; }
    }, 50);
  }

  function paint() {
    if (!get("dynamicBackground", true)) {
      if (lastPaintKey !== "off") { theme.reset(); currentPalette = null; lastPaintKey = "off"; }
      return;
    }
    const color = Player.data?.item?.color;
    const rgb = parseColor(color);
    if (!rgb) return;
    const key = color + "|" + get("intensity", 70);
    if (key === lastPaintKey) return;
    lastPaintKey = key;
    transitionTo(buildPalette(rgb));
  }

  // ---------- Metadatos de la canción (defensivo: varias formas posibles) ----------

  function trackInfo() {
    const item = Player.data?.item;
    if (!item) return null;
    const artist =
      (Array.isArray(item.artists) && (item.artists[0]?.name || item.artists[0])) ||
      item.artist?.name || item.artist || item.artists || "";
    const album = item.album?.name || item.album || "";
    const durationMs = Number(Player.getDuration?.() || item.duration?.milliseconds || item.durationMs || 0);
    return {
      uri: item.uri || "",
      name: item.name || "",
      artist: String(artist || ""),
      album: String(album || ""),
      durationSec: durationMs > 0 ? Math.round(durationMs / 1000) : 0,
    };
  }

  // ---------- Letras: LRCLIB + caché local ----------

  let lyricsState = { uri: "", lines: [], plain: "", instrumental: false, status: "idle" };
  let fetchToken = 0;

  function parseLrc(synced) {
    const lines = [];
    for (const raw of String(synced || "").split(/\r?\n/)) {
      const stamps = [...raw.matchAll(/\[(\d{1,2}):(\d{2})(?:[.:](\d{1,3}))?\]/g)];
      if (!stamps.length) continue;
      let text = raw.replace(/\[(\d{1,2}):(\d{2})(?:[.:](\d{1,3}))?\]/g, "").trim();

      // LRC mejorado: tiempos por palabra <mm:ss.xx>
      let words = null;
      if (/<\d{1,2}:\d{2}/.test(text)) {
        words = [];
        const parts = text.split(/(<\d{1,2}:\d{2}(?:[.:]\d{1,3})?>)/g);
        let pendingTime = null;
        for (const part of parts) {
          const m = part.match(/^<(\d{1,2}):(\d{2})(?:[.:](\d{1,3}))?>$/);
          if (m) {
            pendingTime = (Number(m[1]) * 60 + Number(m[2])) * 1000 +
              Number((m[3] || "0").padEnd(3, "0"));
          } else if (part.trim()) {
            for (const w of part.trim().split(/\s+/)) {
              words.push({ time: pendingTime, text: w });
              pendingTime = null;
            }
          }
        }
        text = text.replace(/<\d{1,2}:\d{2}(?:[.:]\d{1,3})?>/g, "").replace(/\s+/g, " ").trim();
        if (!words.length) words = null;
      }

      for (const m of stamps) {
        const time = (Number(m[1]) * 60 + Number(m[2])) * 1000 +
          Number((m[3] || "0").padEnd(3, "0"));
        lines.push({ time, text, words });
      }
    }
    return lines.sort((a, b) => a.time - b.time);
  }

  async function fetchJson(url) {
    const controller = typeof AbortController !== "undefined" ? new AbortController() : null;
    const timer = controller ? setTimeout(() => controller.abort(), 9000) : null;
    try {
      const res = await fetch(url, {
        headers: { Accept: "application/json", "User-Agent": "BeautifulLyricsPlus-Mystify/1.0.1" },
        signal: controller ? controller.signal : undefined,
      });
      if (res.status === 404) return null;
      if (!res.ok) throw new Error("LRCLIB respondió " + res.status);
      return await res.json();
    } finally {
      if (timer) clearTimeout(timer);
    }
  }

  const normalize = (s) =>
    String(s || "").toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "")
      .replace(/\(.*?\)|\[.*?\]/g, "").replace(/[^a-z0-9 ]/g, " ").replace(/\s+/g, " ").trim();

  async function fetchLyrics(info) {
    const token = ++fetchToken;
    lyricsState = { uri: info.uri, lines: [], plain: "", instrumental: false, status: "loading" };

    const cacheKey = "blp:" + (info.uri || normalize(info.artist + " " + info.name));
    try {
      const cached = LocalStorage.get(cacheKey);
      if (cached) {
        const data = JSON.parse(cached);
        lyricsState = {
          uri: info.uri,
          lines: parseLrc(data.syncedLyrics),
          plain: data.plainLyrics || "",
          instrumental: !!data.instrumental,
          status: "ready",
        };
        return lyricsState;
      }
    } catch (e) { /* caché corrupta: se vuelve a buscar */ }

    try {
      const params = new URLSearchParams({
        artist_name: info.artist,
        track_name: info.name,
      });
      if (info.album) params.set("album_name", info.album);
      if (info.durationSec) params.set("duration", String(info.durationSec));

      let record = await fetchJson("https://lrclib.net/api/get?" + params.toString());

      if (!record || (!record.syncedLyrics && !record.plainLyrics && !record.instrumental)) {
        const q = encodeURIComponent((info.artist + " " + info.name).trim());
        const results = await fetchJson("https://lrclib.net/api/search?q=" + q);
        if (Array.isArray(results) && results.length) {
          const wantedTitle = normalize(info.name);
          const wantedArtist = normalize(info.artist);
          record = results
            .map((r) => {
              let score = 0;
              if (r.syncedLyrics) score += 100;
              if (normalize(r.trackName) === wantedTitle) score += 40;
              if (normalize(r.artistName) === wantedArtist) score += 30;
              if (info.durationSec && r.duration) {
                score -= Math.min(50, Math.abs(r.duration - info.durationSec));
              }
              return { r, score };
            })
            .sort((a, b) => b.score - a.score)[0].r;
        }
      }

      if (token !== fetchToken) return lyricsState; // ya cambió la canción
      if (!record) {
        lyricsState = { uri: info.uri, lines: [], plain: "", instrumental: false, status: "notfound" };
        return lyricsState;
      }

      const data = {
        syncedLyrics: record.syncedLyrics || "",
        plainLyrics: record.plainLyrics || "",
        instrumental: !!record.instrumental,
      };
      try {
        LocalStorage.set(cacheKey, JSON.stringify(data));
        // Poda: máximo ~150 letras en caché para no llenar los 8 MB de la extensión.
        let index = [];
        try { index = JSON.parse(LocalStorage.get("blp:index") || "[]"); } catch (e) { index = []; }
        index = index.filter((k) => k !== cacheKey);
        index.push(cacheKey);
        while (index.length > 150) LocalStorage.remove(index.shift());
        LocalStorage.set("blp:index", JSON.stringify(index));
      } catch (e) { /* sin caché, no pasa nada */ }

      lyricsState = {
        uri: info.uri,
        lines: parseLrc(data.syncedLyrics),
        plain: data.plainLyrics,
        instrumental: data.instrumental,
        status: "ready",
      };
    } catch (e) {
      if (token !== fetchToken) return lyricsState;
      lyricsState = { uri: info.uri, lines: [], plain: "", instrumental: false, status: "error", error: e.message };
    }
    return lyricsState;
  }

  // ---------- Vista de letra (modal nativo) ----------

  let modalOpen = false;
  let lastRenderKey = "";

  function currentLineIndex(progressMs) {
    const lines = lyricsState.lines;
    let idx = -1;
    for (let i = 0; i < lines.length; i++) {
      if (lines[i].time <= progressMs) idx = i;
      else break;
    }
    return idx;
  }

  function karaokeText(line, nextTime, progressMs) {
    if (!line.text) return "♪ ♪ ♪";
    if (!get("karaokeWords", true)) return line.text;
    const words = line.text.split(/\s+/);
    if (words.length < 2) return line.text;

    let active = -1;
    if (line.words && line.words.some((w) => w.time !== null)) {
      // Tiempos reales por palabra (LRC mejorado).
      let wi = 0;
      for (const w of line.words) {
        if (w.time !== null && w.time <= progressMs) active = wi;
        wi += 1;
      }
      active = Math.min(active, words.length - 1);
    } else {
      // Estimación proporcional a la longitud de cada palabra.
      const end = Math.min(nextTime || line.time + 5000, line.time + 8000);
      const span = Math.max(500, end - line.time);
      const ratio = clamp((progressMs - line.time) / span, 0, 0.999);
      const weights = words.map((w) => w.length + 1);
      const total = weights.reduce((a, b) => a + b, 0);
      let acc = 0;
      for (let i = 0; i < words.length; i++) {
        acc += weights[i] / total;
        if (ratio < acc) { active = i; break; }
      }
      if (active < 0) active = words.length - 1;
    }
    return words.map((w, i) => (i === active ? "【" + w + "】" : w)).join(" ");
  }

  function renderLyrics(force) {
    if (!modalOpen) return;
    const info = trackInfo();
    if (!info) return;

    const progress = Number(Player.getProgress?.() || 0) + Number(get("lyricsOffsetMs", 0));
    const duration = Number(Player.getDuration?.() || 0);
    const context = clamp(Number(get("contextLines", 2)), 0, 4);

    let body;
    let renderKey;

    if (lyricsState.uri !== info.uri || lyricsState.status === "loading" || lyricsState.status === "idle") {
      body = "Buscando la letra en LRCLIB…";
      renderKey = "loading:" + info.uri;
    } else if (lyricsState.instrumental) {
      body = "♪ Instrumental ♪";
      renderKey = "instrumental:" + info.uri;
    } else if (lyricsState.lines.length) {
      const idx = currentLineIndex(progress);
      const lines = lyricsState.lines;
      const parts = [];

      for (let i = Math.max(0, idx - context); i < idx; i++) {
        if (lines[i].text) parts.push("      " + lines[i].text);
      }

      let currentText;
      let wordKey = "";
      if (idx < 0) {
        const secs = Math.max(0, Math.ceil((lines[0].time - progress) / 1000));
        currentText = "♪ Intro ♪  (" + secs + "s)";
        wordKey = "intro" + secs;
      } else {
        const line = lines[idx];
        const nextTime = lines[idx + 1]?.time;
        const gap = nextTime ? nextTime - line.time : 0;
        if (gap > 9000 && progress > line.time + 4500 && progress < nextTime - 1500) {
          currentText = "♪ ♪ ♪";
          wordKey = "interlude" + idx;
        } else {
          currentText = karaokeText(line, nextTime, progress);
          wordKey = currentText;
        }
      }
      parts.push("▶  " + currentText);

      for (let i = idx + 1; i <= Math.min(lines.length - 1, idx + context); i++) {
        if (lines[i].text) parts.push("      " + lines[i].text);
      }
      body = parts.join("\n\n");
      renderKey = info.uri + "|" + idx + "|" + wordKey + "|" + (Player.isPlaying?.() ? "play" : "pause");
    } else if (lyricsState.plain) {
      body = lyricsState.plain.split(/\r?\n/).slice(0, 60).join("\n");
      renderKey = "plain:" + info.uri;
    } else if (lyricsState.status === "error") {
      body = "No se pudo buscar la letra (" + (lyricsState.error || "error de red") + ").\n\nLa letra nativa de Mystify sigue en la tecla L.";
      renderKey = "error:" + info.uri;
    } else {
      body = "LRCLIB no tiene letra para esta canción.\n\nPrueba la letra nativa de Mystify con la tecla L.";
      renderKey = "notfound:" + info.uri;
    }

    if (!force && renderKey === lastRenderKey) return;
    lastRenderKey = renderKey;

    const seekBy = (ms) => {
      const now = Number(Player.getProgress?.() || 0);
      Player.seek(Math.max(2, now + ms));
      setTimeout(() => renderLyrics(true), 80);
    };

    ui.showModal({
      title: info.name + (info.artist ? " — " + info.artist : ""),
      // La API no avisa si cierras con el botón Close de Mystify, y la letra
      // se reabriría al cambiar de línea. Ctrl+Shift+L sí la cierra del todo.
      text: body + "\n\n— Cierra la letra con Ctrl+Shift+L —",
      progress: duration > 0 ? clamp(progress / duration, 0, 1) : undefined,
      buttons: [
        { id: "back", label: "−10s", onClick: () => seekBy(-10000) },
        {
          id: "toggle",
          label: Player.isPlaying?.() ? "Pausar" : "Reproducir",
          primary: true,
          onClick: () => { Player.togglePlay(); setTimeout(() => renderLyrics(true), 80); },
        },
        { id: "forward", label: "+10s", onClick: () => seekBy(10000) },
        {
          id: "copy",
          label: "Copiar letra",
          onClick: () => {
            const text = lyricsState.plain ||
              lyricsState.lines.map((l) => l.text).filter(Boolean).join("\n");
            if (text && Mystify.Platform?.ClipboardAPI?.copy) {
              Mystify.Platform.ClipboardAPI.copy(text);
              showNotification("Letra copiada");
            }
            setTimeout(() => renderLyrics(true), 80);
          },
        },
        // Mystify añade su propio botón Close y muestra como máximo 4 botones
        // de la extensión. Se cierra de verdad con Ctrl+Shift+L (ver abajo).
      ],
    });
  }

  async function openLyrics() {
    const info = trackInfo();
    if (!info) { showNotification("No hay ninguna canción cargada", true); return; }
    if (modalOpen) {
      // Segundo toque del atajo/botón: cerrar de verdad y dejar de actualizar.
      modalOpen = false;
      lastRenderKey = "";
      try { ui.closeModal?.(); } catch (e) { /* ya estaba cerrado */ }
      return;
    }
    modalOpen = true;
    lastRenderKey = "";
    renderLyrics(true);
    if (lyricsState.uri !== info.uri || lyricsState.status === "idle" || lyricsState.status === "error") {
      await fetchLyrics(info);
      renderLyrics(true);
    }
  }

  // ---------- Arranque y eventos ----------

  new Playbar.Button("Beautiful Lyrics+", "Sparkles", openLyrics);
  Keyboard.registerShortcut("ctrl+shift+l", openLyrics);

  Player.addEventListener("songchange", async () => {
    paint();
    const info = trackInfo();
    if (!info) return;
    if (modalOpen || get("autoOpen", false) || get("prefetchLyrics", true)) {
      if (get("autoOpen", false) && !modalOpen) modalOpen = true;
      renderLyrics(true);
      await fetchLyrics(info);
      renderLyrics(true);
    }
  });
  Player.addEventListener("onplaypause", () => { paint(); renderLyrics(false); });

  try {
    settings.onChange(() => { lastPaintKey = ""; paint(); lastRenderKey = ""; renderLyrics(false); });
  } catch (e) { /* ajustes sin evento: se aplican al reiniciar la extensión */ }

  // El color de la portada a veces llega un poco después que la canción,
  // y el modal se actualiza siguiendo la letra.
  setInterval(() => { paint(); renderLyrics(false); }, 250);

  paint();
  const initial = trackInfo();
  if (initial && get("prefetchLyrics", true)) fetchLyrics(initial);
})();
