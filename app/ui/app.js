const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = id => document.getElementById(id);
const keep = (k, v) => localStorage.setItem(k, v);

let lang = localStorage.lang === "ta" ? "ta" : "en";
let notes = [], cur = null, day = null;
let state = "idle";  // idle, recording, ending
const levels = Array(8).fill(0);

// ---- look ----
const system = matchMedia("(prefers-color-scheme: dark)");
function theme() {
  const t = localStorage.theme || (system.matches ? "dark" : "light");
  document.documentElement.dataset.theme = t;
  $("theme").textContent = t === "dark" ? "Light" : "Dark";
}
system.onchange = theme;
function flip() { keep("theme", document.documentElement.dataset.theme === "dark" ? "light" : "dark"); theme(); }
function view(pad) {
  keep("view", pad ? "pad" : "notebook");
  document.body.classList.toggle("pad", pad);
  $("sheet").hidden = !pad; $("book").hidden = pad;
  $("notebook").setAttribute("aria-pressed", !pad); $("pad").setAttribute("aria-pressed", pad);
  draw();
}
const isPad = () => localStorage.view === "pad";
function setLang(l) {
  if (state !== "idle") return;
  lang = l; keep("lang", l);
  for (const k of ["en", "ta"]) $(k).setAttribute("aria-pressed", k === l);
  invoke("load", { lang });
}

// ---- notes ----
const dayOf = ms => { const d = new Date(ms); return new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime(); };
const clock = ms => new Date(ms).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
const today = () => dayOf(Date.now());
async function refresh() { notes = await invoke("find", { query: "" }); await draw(); }
async function draw() {
  const q = $("search").value, found = q.trim() ? await invoke("find", { query: q }) : notes;
  $("list").replaceChildren(...found.map(n => {
    const b = document.createElement("button"), t = document.createElement("span"), w = document.createElement("small");
    t.textContent = n.text.trim() || "(no text)";
    w.textContent = dayOf(n.id) === today() ? clock(n.id) : new Date(n.id).toLocaleDateString([], { day: "numeric", month: "short" }) + ", " + clock(n.id);
    b.append(t, w); b.setAttribute("aria-current", n.id === cur); b.onclick = () => select(n.id);
    return b;
  }));
  if (!found.length) $("list").innerHTML = `<p class="none">${q.trim() ? "No matching notes" : "No notes yet"}</p>`;

  const days = [...new Set([...notes.map(n => dayOf(n.id)), today()])].sort((a, b) => a - b);
  if (!days.includes(day)) day = today();
  $("page").replaceChildren(...notes.filter(n => dayOf(n.id) === day).reverse().map(n => {
    const b = document.createElement("button"), w = document.createElement("time"), p = document.createElement("p");
    b.className = "entry"; b.title = "Edit"; w.textContent = clock(n.id); p.textContent = n.text || "(no text)";
    b.append(w, p); b.onclick = () => { $("search").value = ""; view(false); select(n.id); };
    return b;
  }));
  $("page").scrollTop = $("page").scrollHeight;
  const i = days.indexOf(day);
  $("prev").disabled = i === 0; $("next").disabled = i === days.length - 1;
  $("prev").onclick = () => { if (i > 0) { day = days[i - 1]; draw(); } };
  $("next").onclick = () => { if (i < days.length - 1) { day = days[i + 1]; draw(); } };
  $("title").textContent = isPad() ? new Date(day).toLocaleDateString([], { weekday: "long", day: "numeric", month: "long" }) : "Steno Notes";
}
function select(id) {
  silence();
  const n = notes.find(n => n.id === id);
  cur = n ? id : null;
  $("text").value = n ? n.text : ""; $("text").readOnly = !n;
  $("tools").hidden = !n; label();
  draw();
}
$("text").oninput = async () => {
  const n = notes.find(n => n.id === cur);
  n.text = $("text").value;
  try { await invoke("edit", { id: n.id, text: n.text }); } catch (e) { say("Could not save: " + e); }
  draw();
};
async function remove() {
  if (!cur) return;
  try { await invoke("delete", { id: cur }); } catch (e) { return say("Could not delete: " + e); }
  await refresh(); select(notes[0]?.id); say("Moved to the trash");
}
async function copy() {
  const n = notes.find(n => n.id === cur);
  if (n) { try { await navigator.clipboard.writeText(n.text); say("Copied"); } catch (e) { say("Could not copy: " + e); } }
}

// ---- playback ----
let player = null;
function label() {
  const s = notes.find(n => n.id === cur)?.seconds ?? 0;
  $("play").textContent = player ? "Stop playing" : `▶ Play ${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}
function silence() { if (player) { player.pause(); URL.revokeObjectURL(player.src); player = null; label(); } }
async function play() {
  if (player) return silence();
  if (!cur) return;
  try {
    const wav = await invoke("audio", { id: cur });
    player = new Audio(URL.createObjectURL(new Blob([wav], { type: "audio/wav" })));
    player.onended = silence; label();
    await player.play();
  } catch (e) { silence(); say("Could not play: " + e); }
}

// ---- recording ----
let timer;
function say(text) {
  $("pill").className = "message"; $("pill").hidden = false; $("said").textContent = text;
  clearTimeout(timer); timer = setTimeout(() => { if (state === "idle") $("pill").hidden = true; }, 3000);
}
async function record() {
  if (state === "recording") { state = "ending"; $("record").disabled = true; return invoke("stop"); }
  if (state !== "idle") return;
  silence(); state = "recording"; clearTimeout(timer);
  $("record").textContent = "Stop"; $("record").classList.add("on");
  $("pill").className = ""; $("pill").hidden = false; $("said").textContent = "Listening"; levels.fill(0);
  await invoke("start", { lang });
}
function idle() { state = "idle"; $("record").textContent = "Record"; $("record").classList.remove("on"); $("record").disabled = false; }
listen("heard", async ({ payload: m }) => {
  if (m.type === "live") {
    levels.shift(); levels.push(m.level);
    const c = $("wave").getContext("2d"); c.clearRect(0, 0, 96, 44); c.fillStyle = "#8fd3b6";
    levels.forEach((l, i) => { const h = 8 + 36 * Math.min(1, Math.sqrt(l)); c.fillRect(i * 12, (44 - h) / 2, 6, h); });
    if (m.text) $("said").textContent = m.text.replace(/\n/g, " ");
  } else if (m.type === "saved") {
    idle(); $("pill").hidden = true; day = today(); $("search").value = "";
    await refresh(); select(m.id);
  } else { idle(); say(m.why); }
});

// ---- buttons and shortcuts ----
$("record").onclick = record; $("play").onclick = play; $("copy").onclick = copy; $("del").onclick = remove; $("theme").onclick = flip;
$("notebook").onclick = () => view(false); $("pad").onclick = () => view(true);
$("en").onclick = () => setLang("en"); $("ta").onclick = () => setLang("ta");
$("search").oninput = draw;
const keys = { 1: () => view(false), 2: () => view(true), r: record, d: flip, l: () => setLang(lang === "en" ? "ta" : "en"), f: () => { view(false); $("search").focus(); }, p: play };
addEventListener("keydown", e => {
  if (e.altKey && isPad() && (e.key === "ArrowLeft" || e.key === "ArrowRight")) { e.preventDefault(); return $(e.key === "ArrowLeft" ? "prev" : "next").click(); }
  if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
  const k = e.key.toLowerCase();
  const f = e.shiftKey ? (k === "c" ? copy : null) : k === "delete" || k === "backspace" && e.metaKey && document.activeElement !== $("text") ? remove : keys[k];
  if (f) { e.preventDefault(); f(); }
});
const tip = navigator.platform.startsWith("Mac") ? "⌘" : "Ctrl+";
for (const [id, k] of Object.entries({ notebook: "1", pad: "2", record: "R", theme: "D", en: "L", ta: "L", play: "P", copy: "Shift+C", del: "Delete" })) $(id).title = tip + k;

theme(); setLang(lang); view(isPad());
await refresh(); select(notes[0]?.id);
