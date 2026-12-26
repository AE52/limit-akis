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
  const mark = (chain, s, t, field) => {
    document.querySelectorAll(`[${MARK}]`).forEach((e) => e.removeAttribute(MARK));
    const root = inside(chain), el = root && (t ? byText(root, t, field) : s ? all(root, s)[0] : root);
    if (!el || el === document) return false;
    el.setAttribute(MARK, "");
    return document.visibilityState === "hidden" ? "hidden" : true;
  };
  // Hedef bulunamadığında: sayfa metni vermeden neden bulunamadığı.
  const diag = (chain, s, t, field) => {
    const root = inside(chain), hits = !root ? [] : t ? [...root.querySelectorAll("*")].filter((e) => (!field || e.matches(FIELDS)) && names(e).some((n) => n.includes(low(t).trim()))) : [...root.querySelectorAll(s || "*")];
    const target = s != null || t ? { item: !!root, matches: hits.length, visible: hits.filter(seen).length } : {};
    return { ...target, page: outline(true), frames: document.querySelectorAll("iframe").length, host: location.host };
  };
  const focus = () => { const e = document.querySelector(`[${MARK}]`); e?.focus(); return !!e; };
  const cond = (chain, kind, v) => {
    if (kind === "exists" || kind === "missing") return (count(chain, v) > 0) === (kind === "exists");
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
    const out = { x, y, label: label(el), selector: unique(el), lists: [] };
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
  return { count, outline, diag, mark, focus, cond, pick };
})()
