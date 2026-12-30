(() => {
  const MARK = "data-limit-akis";
  const seen = (e) => { const r = e.getBoundingClientRect(), c = getComputedStyle(e); return r.width > 0 && r.height > 0 && c.visibility !== "hidden" && c.display !== "none"; };
  const all = (root, s) => [...root.querySelectorAll(s)].filter(seen);
  // İç içe "her öğe için" döngülerinin o turdaki öğesi.
  const inside = (chain) => chain.reduce((root, [s, i]) => root && all(root, s)[i], document);
  const text = (e) => (e.innerText || "").trim();
  const low = (s) => String(s).toLocaleLowerCase("tr");
  const count = (chain, s) => { const r = inside(chain); return r ? all(r, s).length : 0; };
  const FIELDS = "input,textarea,select,[contenteditable=true]";
  const names = (e) => [e.getAttribute("aria-label"), e.getAttribute("placeholder"), e.getAttribute("title"), e.getAttribute("alt"),
    ...[...(e.labels ?? [])].map((l) => l.innerText), /^(submit|button|reset)$/.test(e.type) ? e.value : "", e.matches(FIELDS) ? e.getAttribute("name") : e.innerText]
    .filter(Boolean).map((n) => low(n).replace(/\s+/g, " ").trim());
  // Görünen yazıyla: önce tam eşleşme, sonra içeren; iç içe olanların en küçüğü.
  const byText = (root, t, field) => {
    const want = low(t).replace(/\s+/g, " ").trim(), els = all(root, field ? FIELDS : "a,button,input,select,textarea,summary,label,[role],li,span,div,p,h1,h2,h3,h4,h5,h6,td,th,img,b,strong,em");
    for (const fits of [(n) => n === want, (n) => n.includes(want)]) {
      const hits = els.filter((e) => names(e).some(fits)), small = hits.filter((e) => !hits.some((o) => o !== e && e.contains(o)));
      if (small.length) return small.find((e) => e.closest("a,button,input,summary,[role=button],[role=link],[role=tab],[role=menuitem]")) ?? small[0];
    }
  };
  // Tıklanabilir ve etkin olan, görünen yazısıyla. Son sayfada soluk duran "Sonraki" sayılmaz.
  const button = (root, t) => {
    const e = root && byText(root, t), b = e?.closest("a,button,input,summary,[role=button],[role=link],[role=tab],[role=menuitem]") ?? (e && getComputedStyle(e).cursor === "pointer" ? e : null);
    return !!b && !b.disabled && !b.closest("[aria-disabled=true],.disabled");
  };
  const mark = (chain, s, t, field) => {
    document.querySelectorAll(`[${MARK}]`).forEach((e) => e.removeAttribute(MARK));
    const root = inside(chain), el = root && (t ? byText(root, t, field) : s ? all(root, s)[0] : root);
    if (!el || el === document) return false;
    el.setAttribute(MARK, "");
    return document.visibilityState === "hidden" ? "hidden" : true;
  };
  // Görüntüden bulunan nokta: oradaki düğme ya da alan işaretlenir.
  const at = (x, y, field) => {
    document.querySelectorAll(`[${MARK}]`).forEach((e) => e.removeAttribute(MARK));
    const hit = document.elementFromPoint(x, y), near = hit?.closest("label")?.control;
    const el = field ? hit?.closest(FIELDS) ?? (near?.matches(FIELDS) ? near : hit) : hit?.closest("a,button,input,textarea,select,label,summary,[role=button],[role=link],[role=tab],[role=menuitem]") ?? hit;
    el?.setAttribute(MARK, "");
    return !!el;
  };
  const width = () => innerWidth;
  // Aranan yer ekranda değilse bir ekran aşağı; en alttaysa baştan.
  const roll = () => {
    const e = document.scrollingElement;
    if (!e) return false;
    const end = e.scrollHeight - innerHeight - scrollY < 2;
    scrollTo({ top: end ? 0 : scrollY + innerHeight * 0.7, behavior: "instant" });
    return true;
  };
  // Hedef bulunamadığında: sayfa metni vermeden neden bulunamadığı.
  const diag = (chain, s, t, field) => {
    const root = inside(chain), hits = !root ? [] : t ? [...root.querySelectorAll("*")].filter((e) => (!field || e.matches(FIELDS)) && names(e).some((n) => n.includes(low(t).trim()))) : [...root.querySelectorAll(s || "*")];
    const target = s != null || t ? { item: !!root, matches: hits.length, visible: hits.filter(seen).length } : {};
    return { ...target, page: outline(true), frames: document.querySelectorAll("iframe").length, host: location.host };
  };
  // Tıklama hedefe ulaşmayabilir: iki satıra bölünen bağlantının ortası boşluktur, üstünü bir şey örtebilir, sekme arka plana geçebilir.
  // Yeni sayfaya geçildiyse işaret de yoktur.
  const WAIT = "data-limit-akis-bekler";
  const LEAVING = "data-limit-akis-gidiyor", OLD = "data-limit-akis-eski";
  // Yeni sekme açacak bağlantı, form ve window.open bu sekmede açar.
  const OPEN = Symbol.for("limit-akis-open");
  const stayHere = (on) => {
    if (window[OPEN]) { window.open = window[OPEN]; delete window[OPEN]; }
    if (!on) return;
    const m = document.querySelector(`[${MARK}]`);
    m?.closest("[formtarget]")?.removeAttribute("formtarget");
    for (const e of m ? [m.closest("a"), m.closest("form"), m.closest("button,input")?.form, ...m.querySelectorAll("a")] : []) e?.setAttribute("target", "_self");
    window[OPEN] = window.open;
    window.open = (u) => { if (u) location.assign(u); return window; };
  };
  // Kutu sayfayı dondurur: cevabı baştan bellidir. Cevap verilmemişse "hayır" denir ve ASKED kalır.
  const ASKED = "data-limit-akis-sordu", BOX = Symbol.for("limit-akis-kutu");
  const answer = (say) => {
    const root = document.documentElement, reply = (yes, no) => { if (!say) root.setAttribute(ASKED, ""); return say === "ok" ? yes : no; };
    root.removeAttribute(ASKED);
    window[BOX] ??= { alert: window.alert, confirm: window.confirm, prompt: window.prompt };
    window.alert = () => {};
    window.confirm = () => reply(true, false);
    window.prompt = (_, d) => reply(String(d ?? ""), null);
  };
  const asked = () => document.documentElement.hasAttribute(ASKED);
  const disarm = () => { stayHere(false); Object.assign(window, window[BOX]); delete window[BOX]; return true; };
  const arm = (here, say) => {
    stayHere(here);
    answer(say);
    const root = document.documentElement, stay = () => root.removeAttribute(LEAVING);
    // Yavaş sitede yeni sayfa gelene kadar eskisi durur; bu işaret onunla birlikte gider.
    globalThis.navigation?.addEventListener("navigate", (e) => { if (!e.destination.sameDocument && e.downloadRequest == null) root.setAttribute(LEAVING, ""); });
    for (const e of ["navigatesuccess", "navigateerror"]) globalThis.navigation?.addEventListener(e, stay);
    stay(); // Geri dönülen sayfa bellekten, önceki gidişin işaretiyle gelir.
    root.setAttribute(WAIT, "");
    const got = (e) => {
      const m = document.querySelector(`[${MARK}]`), t = e.composedPath()[0];
      if (!m || !t.closest || m.contains(e.target) || t.closest("a,button,label,summary,[role=button],[role=link],[role=tab],[role=menuitem]")?.contains(m)) root.removeAttribute(WAIT);
    };
    for (const e of ["pointerdown", "mousedown", "click"]) addEventListener(e, got, true);
    return true;
  };
  // Zaten en alttayken "en alta kaydır" olay üretmez; ilk olayı kaçıran liste bir daha uzamaz. Önce biraz yukarı.
  // Arkadaki sekme seyrek çizilir: olay gelmeden inilirse iki kaydırma tek kareye sığar ve yine olay olmaz.
  const nudge = () => {
    const e = document.scrollingElement;
    if (!e || scrollY <= 0 || e.scrollHeight - innerHeight - scrollY > 2) return false;
    return new Promise((done) => {
      addEventListener("scroll", () => done(true), { once: true });
      setTimeout(() => done(true), 1500);
      scrollTo({ top: Math.max(0, scrollY - 300), behavior: "instant" });
    });
  };
  const leaving = () => document.documentElement.hasAttribute(LEAVING);
  // Geri ve yenile: bu belge gitti mi? Tek sayfalık sitede yalnız adres değişir.
  const stamp = () => { document.documentElement.setAttribute(OLD, location.href); return true; };
  const fresh = (reload) => { const was = document.documentElement.getAttribute(OLD); return was === null || (!reload && was !== location.href); };
  const missed = () => document.documentElement.hasAttribute(WAIT) && !!document.querySelector(`[${MARK}]:not(:disabled)`);
  const focus = () => { const e = document.querySelector(`[${MARK}]`); e?.focus(); return !!e; };
  // Dosya alanı çoğu kez gizlidir, görünen onun düğmesidir: düğmeye en yakın tek alan aranır.
  const FILE = Symbol.for("limit-akis-dosya");
  const fileField = (aimed) => {
    const list = (e) => [...e.querySelectorAll("input[type=file]:not(:disabled)")];
    if (!aimed) { const l = list(document); return l.length === 1 ? l[0] : null; }
    const m = document.querySelector(`[${MARK}]`);
    if (m?.matches("input[type=file]")) return m;
    if (m?.control?.matches("input[type=file]")) return m.control;
    for (let e = m; e; e = e.parentElement) { const l = list(e); if (l.length) return l.length === 1 ? l[0] : null; }
    return null;
  };
  const hasFile = (aimed) => !!fileField(aimed);
  const filePart = (b64) => {
    if (b64 === null) window[FILE] = []; else if (window[FILE]) window[FILE].push(Uint8Array.from(atob(b64), (c) => c.charCodeAt(0))); else return false;
    return true;
  };
  const attach = (aimed, name, type) => {
    const e = fileField(aimed), parts = window[FILE];
    delete window[FILE];
    if (!e || !parts) return false;
    const d = new DataTransfer();
    d.items.add(new File(parts, name, { type }));
    e.files = d.files;
    tell(e);
    return true;
  };
  const attr = (n) => {
    const e = document.querySelector(`[${MARK}]`);
    if (n === "value") return e.type === "password" ? null : e.value ?? null;
    if (n !== "href" && n !== "src") return e.getAttribute(n);
    const t = e.hasAttribute(n) ? e : (n === "href" && e.closest("a[href]")) || e.querySelector(`[${n}]`);
    try { return new URL((n === "src" && t.currentSrc) || t.getAttribute(n), document.baseURI).href; } catch { return null; }
  };
  const tell = (e) => { for (const n of ["input", "change"]) e.dispatchEvent(new Event(n, { bubbles: true })); };
  const choose = (v) => {
    const m = document.querySelector(`[${MARK}]`), e = m && (m.matches("select") ? m : m.control ?? m.querySelector("select"));
    if (e?.tagName !== "SELECT" || e.disabled) return false;
    const flat = (t) => low(t).replace(/\s+/g, " ").trim(), want = flat(v), can = [...e.options].filter((o) => !o.disabled);
    const o = can.find((o) => flat(o.text) === want) ?? can.find((o) => o.value === v.trim()) ?? (want && can.find((o) => flat(o.text).includes(want)));
    if (!o) return false;
    if (!o.selected) { o.selected = true; tell(e); }
    return true;
  };
  // Takvim ve saat alanları: true yazıldı, "bad" değer uymadı, false böyle bir alan değil.
  const dated = (v) => {
    const e = document.querySelector(`[${MARK}]`);
    if (!e?.matches("input") || !["date", "time", "month", "week", "datetime-local"].includes(e.type)) return false;
    const iso = v.trim().replace(/^(\d{1,2})[./-](\d{1,2})[./-](\d{4})/, (_, g, a, y) => `${y}-${a.padStart(2, "0")}-${g.padStart(2, "0")}`);
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value").set.call(e, iso);
    if (iso && !e.value) return "bad";
    tell(e);
    return true;
  };
  const cond = (chain, kind, v) => {
    if (kind === "exists" || kind === "missing") return (count(chain, v) > 0) === (kind === "exists");
    if (kind === "button" || kind === "noButton") return button(inside(chain), v) === (kind === "button");
    const root = chain.length ? inside(chain) : document.body;
    return low(root ? root.innerText : "").includes(low(v)) === (kind === "text");
  };

  // ---- kayıt: ekran görüntüsünde işaretlenen noktadaki öğe ----
  const one = (s) => { try { return document.querySelectorAll(s).length === 1; } catch { return false; } };
  const nth = (e) => {
    const same = [...(e.parentElement?.children ?? [])].filter((c) => c.tagName === e.tagName);
    return e.tagName.toLowerCase() + (same.length > 1 ? `:nth-of-type(${same.indexOf(e) + 1})` : "");
  };
  const steady = (id) => id && !/\d{3,}|:/.test(id) && one("#" + CSS.escape(id));
  const path = (el) => {
    const p = [];
    for (let e = el; e && e !== document.documentElement; e = e.parentElement) {
      if (steady(e.id)) { p.unshift("#" + CSS.escape(e.id)); break; }
      p.unshift(nth(e));
    }
    return p.join(" > ");
  };
  const unique = (el) => {
    if (steady(el.id)) return "#" + CSS.escape(el.id);
    const tag = el.tagName.toLowerCase();
    for (const a of ["data-testid", "data-test", "name", "aria-label", "placeholder"]) {
      const v = el.getAttribute(a), s = `${tag}[${a}=${JSON.stringify(v)}]`;
      if (v && one(s)) return s;
    }
    return path(el);
  };
  const label = (e) => (e.getAttribute("aria-label") || e.getAttribute("placeholder") || text(e) || e.tagName.toLowerCase()).replace(/\s+/g, " ").slice(0, 40);
  const pick = (x, y, chain) => {
    const hit = document.elementFromPoint(x, y);
    if (!hit || hit.tagName === "IFRAME" || hit.shadowRoot) return { x, y, label: "koordinat", lists: [] };
    const el = hit.closest("a,button,input,textarea,select,label,[role=button],[role=link],[role=tab],[role=menuitem],[contenteditable=true]") ?? hit;
    const out = { x, y, label: label(el), text: (el.matches(FIELDS) ? names(el)[0] ?? "" : label(el)), selector: unique(el), menu: el.tagName === "SELECT", link: !!el.closest("a[href]"), lists: [] };
    // Etkin döngünün öğelerinden birinin içindeyse seçiciyi o öğeye göre ver.
    const items = chain.reduce((roots, s) => roots.flatMap((r) => all(r, s)), [document]);
    const item = chain.length && items.find((i) => i.contains(el));
    if (item) {
      const p = [];
      for (let e = el; e !== item; e = e.parentElement) p.unshift(nth(e));
      out.item = true;
      out.selector = p.length ? ":scope > " + p.join(" > ") : "";
    }
    // Benzer kardeşleri olan üst öğeler: "hepsi için" döngüsünün adayları.
    for (let e = el; e.parentElement && e !== document.body && e !== item && out.lists.length < 5; e = e.parentElement) {
      const same = [...e.parentElement.children].filter((c) => c.tagName === e.tagName && seen(c));
      if (same.length < 2) continue;
      const cls = [...e.classList].filter((c) => same.every((s) => s.classList.contains(c))).map((c) => "." + CSS.escape(c)).join("");
      let base = path(e.parentElement);
      if (item) {
        const p = [];
        for (let a = e.parentElement; a !== item; a = a.parentElement) p.unshift(nth(a));
        base = [":scope", ...p].join(" > ");
      }
      out.lists.push({ selector: `${base} > ${e.tagName.toLowerCase()}${cls}`, count: same.length, item: !!item, label: label(e) });
    }
    return out;
  };
  // Sayfanın iskeleti: seçiciler ve etiketler. Alan değerleri yok; listelerden yalnız ilk öğe, sayılar 0'lanmış.
  // safe: hiçbir metin yok, yalnız etiketler, seçiciler, sayılar.
  const outline = (safe) => {
    const say = (e) => label(e).replace(/\S+@\S+/g, "…").replace(/\d/g, "0"), ACT = "a[href],button,input:not([type=hidden]),textarea,select,[role=button],[role=tab]";
    const code = (e) => {
      if (steady(e.id)) return "#" + CSS.escape(e.id);
      for (const a of ["data-testid", "data-test", "name"]) { const v = e.getAttribute(a), s = `${e.tagName.toLowerCase()}[${a}=${JSON.stringify(v)}]`; if (v && !/\d{3,}|@|\s/.test(v) && one(s)) return s; }
      return path(e);
    };
    const line = (e, s) => safe ? `${s}  (${e.tagName.toLowerCase()}${e.type ? " " + e.type : ""}${e.children.length || e.matches("input,textarea,select") ? "" : text(e) ? ", metinli" : ", boş"}${e.disabled ? ", devre dışı" : ""})` : `${s}  (${e.tagName.toLowerCase()}${e.type ? " " + e.type : ""}) "${e.matches("input,textarea,select") ? (names(e)[0] ?? "").slice(0, 40) : say(e)}"`;
    const lists = [];
    for (const p of document.querySelectorAll("body *")) {
      if (lists.length >= 12 || lists.some((l) => l.parent.contains(p))) continue;
      const kids = [...p.children].filter((c) => seen(c) && c.tagName === p.lastElementChild.tagName);
      if (kids.length >= 3 || (p.tagName === "TBODY" && kids.length)) lists.push({ parent: p, kids });
    }
    const out = ["LİSTELER (forEach seçicisi, öğe sayısı; altında ilk öğenin içi, item:true ile):"];
    for (const { parent, kids } of lists) {
      out.push(`${path(parent)} > ${kids[0].tagName.toLowerCase()}  ×${kids.length}`);
      const inner = [...kids[0].querySelectorAll("*")].filter((e) => seen(e) && (e.matches(ACT) || !e.children.length)).slice(0, 12);
      for (const e of inner) {
        const p = [];
        for (let a = e; a !== kids[0]; a = a.parentElement) p.unshift(nth(a));
        out.push("    " + line(e, ":scope > " + p.join(" > ")));
      }
    }
    out.push("DÜĞMELER, BAĞLANTILAR, ALANLAR:");
    out.push(...all(document, ACT + ",h1,h2").filter((e) => !lists.some((l) => l.parent.contains(e))).slice(0, safe ? 40 : 80).map((e) => line(e, safe ? code(e) : unique(e))));
    return out.join("\n");
  };
  return { count, outline, diag, mark, at, width, roll, arm, disarm, hasFile, filePart, attach, asked, missed, leaving, stamp, fresh, focus, attr, choose, dated, nudge, cond, pick };
})()
