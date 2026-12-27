// Limit Akış eklentisi: programın adımlarını bu Chrome profilinde uygular.
//
// Yalnız bu bilgisayardaki programla konuşur (Chrome'un yerel mesajlaşması); hiçbir sunucuya bağlanmaz.
// Yalnız kendi açtığı sekmelere dokunur: başka sekmenin numarası verilse de iş yapılmaz, adresi okunmaz.

const HOST = "dev.limit_akis.kopru";
const VERSION = chrome.runtime.getManifest().version;
const LOAD_MS = 30000;
const MAC = /Mac/.test(navigator.userAgent);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

let port = null, ready = false, lastError = "", retry = null, lastCall = 0, running = 0;
const attached = new Set();
const canceled = new Set(); // kullanıcı Chrome'un hata ayıklama çubuğunda "İptal"e bastı

// ---------- durum ----------

const enabled = async () => (await chrome.storage.local.get("enabled")).enabled !== false;

// Oturum durumu, Chrome bu betiği uyutup uyandırsa da kalır; Chrome kapanınca silinir.
const session = async () => ({ tabs: [], windowId: null, groupId: null, ...(await chrome.storage.session.get(["tabs", "windowId", "groupId"])) });

// Oku-değiştir-yaz işleri sıraya girer: aynı anda başlayan akışlar birbirinin kaydını ezmez.
let queue = Promise.resolve();
const inOrder = (f) => { const r = queue.then(f); queue = r.catch(() => {}); return r; };

async function badge() {
  const on = await enabled();
  await chrome.action.setBadgeText({ text: !on ? "OFF" : ready ? "" : "…" });
  await chrome.action.setBadgeBackgroundColor({ color: "#80868b" });
}

// ---------- programla bağlantı ----------

async function installId() {
  let { id } = await chrome.storage.local.get("id");
  if (!id) await chrome.storage.local.set({ id: (id = "la-" + crypto.randomUUID()) });
  return id;
}

let connecting = false;
async function connect() {
  if (port || connecting) return;
  connecting = true;
  try {
    if (!(await enabled())) return;
    const [id, who] = [await installId(), await chrome.identity.getProfileUserInfo({ accountStatus: "ANY" }).catch(() => ({}))];
    const p = (port = chrome.runtime.connectNative(HOST));
    p.onMessage.addListener((m) => onMessage(p, m));
    p.onDisconnect.addListener(() => {
      lastError = chrome.runtime.lastError?.message || "";
      if (port === p) { port = null; ready = false; }
      badge();
      retry ??= setTimeout(() => { retry = null; connect(); }, 5000);
    });
    p.postMessage({ type: "hello", id, email: who.email || "", version: VERSION });
  } finally {
    connecting = false;
    badge();
  }
}

async function onMessage(p, m) {
  if (m.type === "ready") { ready = true; lastError = ""; badge(); return; }
  if (m.type !== "call") return;
  const reply = { type: "result", id: m.id };
  running++;
  try { reply.result = await handle(m.method, m.params || {}); } catch (e) { reply.error = String(e?.message || e); }
  running--;
  lastCall = Date.now();
  try { p.postMessage(reply); } catch (_) { /* program kapandı */ }
}

async function setEnabled(on) {
  await chrome.storage.local.set({ enabled: on });
  if (on) { canceled.clear(); await connect(); return; }
  for (const t of [...attached]) await detach(t);
  port?.disconnect();
  port = null; ready = false;
  await badge();
}

// ---------- sekmeler ----------

async function open(url) {
  const { windowId, groupId, tabs } = await session();
  const window = windowId == null ? null : await chrome.windows.get(windowId).catch(() => null);
  const tab = window ? await chrome.tabs.create({ windowId, url, active: true })
    : (await chrome.windows.create({ url, focused: false, width: 1280, height: 985, type: "normal" })).tabs[0];
  await chrome.storage.session.set({ tabs: [...tabs, tab.id], windowId: tab.windowId });
  const old = window && groupId != null ? await chrome.tabGroups.get(groupId).catch(() => null) : null;
  const group = await chrome.tabs.group(old ? { tabIds: [tab.id], groupId } : { tabIds: [tab.id], createProperties: { windowId: tab.windowId } });
  await chrome.tabGroups.update(group, { title: "Limit Akış", color: "orange" });
  await chrome.storage.session.set({ groupId: group });
  return tab.id;
}

const forget = (id) => inOrder(async () => chrome.storage.session.set({ tabs: (await session()).tabs.filter((t) => t !== id) }));

async function own(tab) {
  if (!(await session()).tabs.includes(tab) || !(await chrome.tabs.get(tab).catch(() => null))) throw new Error(`tab ${tab} is closed`);
  if (canceled.has(tab)) throw new Error("stopped: canceled in Chrome");
  return tab;
}

/// Yükleme bitene kadar; hemen ardından başlayan yönlendirmeyi de bekler.
async function loaded(tab) {
  const end = Date.now() + LOAD_MS;
  let calm = 0;
  while (calm < 3 && Date.now() < end) {
    await sleep(100);
    calm = (await chrome.tabs.get(tab)).status === "complete" ? calm + 1 : 0;
  }
}

chrome.tabs.onRemoved.addListener((id) => { attached.delete(id); canceled.delete(id); forget(id); });

// ---------- hata ayıklayıcı ----------

async function attach(tab) {
  if (attached.has(tab)) return;
  try {
    await chrome.debugger.attach({ tabId: tab }, "1.3");
  } catch (e) {
    // Betik uyuyup uyandıysa bağlantı bizimdir ve sürer.
    if (!String(e?.message).includes("Another debugger")) throw e;
  }
  attached.add(tab);
  const send = (m, p) => chrome.debugger.sendCommand({ tabId: tab }, m, p);
  await send("Page.enable");
  // Pencere arkada kalsa da sayfa kendini açık ve odakta sayar: zamanlayıcıları yavaşlamaz.
  await send("Emulation.setFocusEmulationEnabled", { enabled: true });
}

async function detach(tab) {
  if (attached.delete(tab)) await chrome.debugger.detach({ tabId: tab }).catch(() => {});
}

async function cdp(tab, method, params = {}) {
  await attach(tab);
  return chrome.debugger.sendCommand({ tabId: tab }, method, params);
}

chrome.debugger.onDetach.addListener(({ tabId }, reason) => {
  attached.delete(tabId);
  if (reason === "canceled_by_user") canceled.add(tabId);
});

// Uyarı kutusu sayfayı dondurur, başında kimse yoktur. Soru soran kutular (confirm, prompt) kullanıcıya kalır.
chrome.debugger.onEvent.addListener(({ tabId }, method, p) => {
  if (method === "Page.javascriptDialogOpening" && (p.type === "alert" || p.type === "beforeunload")) {
    chrome.debugger.sendCommand({ tabId }, "Page.handleJavaScriptDialog", { accept: true }).catch(() => {});
  }
});

async function evaluate(tab, expression) {
  const r = await cdp(tab, "Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true, userGesture: true, timeout: 30000 });
  if (r.exceptionDetails) throw new Error("exception: " + (r.exceptionDetails.exception?.description || r.exceptionDetails.text));
  return r.result.value;
}
const inPage = (tab, f, ...args) => evaluate(tab, `(${f})(...${JSON.stringify(args)})`);

// ---------- sayfada çalışanlar ----------

function centre(selector) {
  const e = [...document.querySelectorAll(selector)].find((e) => {
    const r = e.getBoundingClientRect(), c = getComputedStyle(e);
    return r.width > 0 && r.height > 0 && c.visibility !== "hidden" && c.display !== "none";
  });
  if (!e) return null;
  e.scrollIntoView({ block: "center", inline: "center", behavior: "instant" });
  const r = e.getBoundingClientRect();
  return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
}
function press(selector) {
  const e = document.querySelector(selector);
  e?.click();
  return !!e;
}
const textOf = (selector) => { const e = selector ? document.querySelector(selector) : document.body; return e && e.innerText; };
// Sayfa kaydırıldığını öğrenene kadar bekler; arkadaki sekme seyrek çizilir. Olay hiç gelmezse sayfaya biz bildiririz:
// aşağı indikçe yükleyen liste yoksa orada kalır.
const scrollTo_ = (to) => new Promise((done) => {
  const was = scrollY;
  let late;
  addEventListener("scroll", () => { clearTimeout(late); done(); }, { once: true });
  window.scrollTo({ top: to === "top" ? 0 : document.documentElement.scrollHeight, behavior: "instant" });
  if (scrollY === was) done();
  else late = setTimeout(() => document.dispatchEvent(new Event("scroll", { bubbles: true })), 1500);
}).then(() => true);
const isReady = () => document.readyState === "complete";

// ---------- fare ve klavye ----------

const KEYS = { enter: ["Enter", 13, "\r"], tab: ["Tab", 9], escape: ["Escape", 27], esc: ["Escape", 27], backspace: ["Backspace", 8], delete: ["Delete", 46], space: [" ", 32, " ", "Space"],
  arrowup: ["ArrowUp", 38], arrowdown: ["ArrowDown", 40], arrowleft: ["ArrowLeft", 37], arrowright: ["ArrowRight", 39], home: ["Home", 36], end: ["End", 35], pageup: ["PageUp", 33], pagedown: ["PageDown", 34] };
for (let i = 1; i <= 12; i++) KEYS["f" + i] = ["F" + i, 111 + i];

async function key(tab, name, extra = {}) {
  const one = [...String(name)].length === 1, up = String(name).toUpperCase();
  const def = KEYS[String(name).toLowerCase()] || (one && [name, up.codePointAt(0), name, /^[A-Z]$/.test(up) ? "Key" + up : /^\d$/.test(up) ? "Digit" + up : ""]);
  if (!def) throw new Error("unknown key");
  const [k, vk, text, code = k] = def;
  const base = { key: k, code, windowsVirtualKeyCode: vk, nativeVirtualKeyCode: vk, ...extra };
  const typed = text && !extra.modifiers ? { text, unmodifiedText: text } : {};
  await cdp(tab, "Input.dispatchKeyEvent", { type: typed.text ? "keyDown" : "rawKeyDown", ...base, ...typed });
  await cdp(tab, "Input.dispatchKeyEvent", { type: "keyUp", ...base, commands: undefined });
}

async function click(tab, x, y) {
  const at = { x, y, button: "left", clickCount: 1 };
  await cdp(tab, "Input.dispatchMouseEvent", { type: "mouseMoved", x, y });
  await cdp(tab, "Input.dispatchMouseEvent", { type: "mousePressed", buttons: 1, ...at });
  await cdp(tab, "Input.dispatchMouseEvent", { type: "mouseReleased", buttons: 0, ...at });
}

async function screenshot(tab, p) {
  if (!(await chrome.tabs.get(tab)).active) { await chrome.tabs.update(tab, { active: true }); await sleep(150); }
  const m = await cdp(tab, "Page.getLayoutMetrics");
  const { clientWidth: w, clientHeight: h } = m.cssVisualViewport, dpr = m.visualViewport.clientWidth / w || 1;
  const jpeg = p.format === "jpeg", params = { format: jpeg ? "jpeg" : "png", fromSurface: true };
  if (jpeg) params.quality = p.quality || 70;
  if (p.width && p.width < w * dpr) params.clip = { x: m.cssVisualViewport.pageX, y: m.cssVisualViewport.pageY, width: w, height: h, scale: p.width / w / dpr };
  const { data } = await cdp(tab, "Page.captureScreenshot", params);
  return { [jpeg ? "jpeg" : "png"]: data, viewW: Math.round(w), viewH: Math.round(h) };
}

// ---------- komutlar ----------

async function handle(method, p) {
  if (!(await enabled())) throw new Error("stopped: switched off in Chrome");
  if (method === "open") {
    if (!/^https?:\/\//i.test(p.url)) throw new Error("bad url");
    const tab = await inOrder(() => open(p.url));
    await loaded(tab);
    return { tab };
  }
  if (method === "tabs") {
    const tabs = [];
    for (const tab of (await session()).tabs) tabs.push({ tab, url: await evaluate(tab, "location.href").catch(() => "") });
    return { tabs };
  }
  const tab = await own(p.tab);
  switch (method) {
    case "close": await detach(tab); await chrome.tabs.remove(tab); await forget(tab); return {};
    case "release": await detach(tab); return {};
    case "navigate":
      if (!/^https?:\/\//i.test(p.url)) throw new Error("bad url");
      await chrome.tabs.update(tab, { url: p.url }); await loaded(tab); return {};
    case "back": await chrome.tabs.goBack(tab); await loaded(tab); return {};
    case "reload": await chrome.tabs.reload(tab); await loaded(tab); return {};
    case "screenshot": return screenshot(tab, p);
    case "eval": return { value: JSON.stringify((await evaluate(tab, p.js)) ?? null) };
    case "text": {
      const text = await inPage(tab, textOf, p.selector || "");
      if (text == null) throw new Error("no element matches");
      return { text: text.slice(0, 20000) };
    }
    case "click": {
      let { x, y } = p;
      if (p.selector && p.js) {
        if (!(await inPage(tab, press, p.selector))) throw new Error("no element matches");
        return {};
      }
      if (p.selector) {
        const at = await inPage(tab, centre, p.selector);
        if (!at) throw new Error("no visible element matches");
        ({ x, y } = at);
        await sleep(80);
      }
      await click(tab, x, y);
      await sleep(150);
      return {};
    }
    case "type":
      if (p.clear) { await key(tab, "a", { modifiers: MAC ? 4 : 2, commands: ["selectAll"] }); await key(tab, "backspace"); }
      if (p.text) await cdp(tab, "Input.insertText", { text: p.text });
      if (p.submit) await key(tab, "enter");
      return {};
    case "key": await key(tab, p.key); return {};
    case "scroll": {
      if (p.to) await inPage(tab, scrollTo_, p.to);
      else {
        const { clientWidth: w, clientHeight: h } = (await cdp(tab, "Page.getLayoutMetrics")).cssVisualViewport;
        await cdp(tab, "Input.dispatchMouseEvent", { type: "mouseWheel", x: w / 2, y: h / 2, deltaX: 0, deltaY: p.dy ?? Math.round(h * 0.8) });
      }
      await sleep(250);
      return {};
    }
    case "wait": {
      const end = Date.now() + Math.min(p.timeout || 15, 55) * 1000;
      while (!(await inPage(tab, isReady).catch(() => false))) {
        await own(tab);
        if (Date.now() > end) throw new Error("timeout");
        await sleep(200);
      }
      return {};
    }
  }
  throw new Error("unknown method");
}

// ---------- düğme ve yaşam ----------

chrome.runtime.onMessage.addListener((m, _, answer) => {
  (async () => {
    if (m.type === "set") await setEnabled(m.on);
    answer({ enabled: await enabled(), ready, error: lastError, version: VERSION });
  })();
  return true;
});

// Paketlenmemiş eklenti yüklediği dosyalarla çalışır: "limit-akis kur" yenilerini yazınca, iş yokken kendini yeniler.
async function update() {
  if (running || Date.now() - lastCall < 60000) return;
  const m = await fetch(chrome.runtime.getURL("manifest.json"), { cache: "no-store" }).then((r) => r.json()).catch(() => null);
  if (m?.version && m.version !== VERSION) chrome.runtime.reload();
}

chrome.runtime.onStartup.addListener(connect);
chrome.runtime.onInstalled.addListener(connect);
chrome.alarms.create("bak", { periodInMinutes: 1 });
chrome.alarms.onAlarm.addListener(() => { update(); connect(); });
connect();
