(() => {
  const MARK = "data-limit-akis";
  const seen = (e) => { const r = e.getBoundingClientRect(), c = getComputedStyle(e); return r.width > 0 && r.height > 0 && c.visibility !== "hidden" && c.display !== "none"; };
  const all = (root, s) => [...root.querySelectorAll(s)].filter(seen);
  // İç içe "her öğe için" döngülerinin o turdaki öğesi.
  const inside = (chain) => chain.reduce((root, [s, i]) => root && all(root, s)[i], document);
  const text = (e) => (e.innerText || "").trim();
  const low = (s) => String(s).toLocaleLowerCase("tr");
  const count = (chain, s) => { const r = inside(chain); return r ? all(r, s).length : 0; };
  const mark = (chain, s) => {
    document.querySelectorAll(`[${MARK}]`).forEach((e) => e.removeAttribute(MARK));
    const root = inside(chain), el = root && (s ? all(root, s)[0] : root);
    if (!el || el === document) return false;
    el.setAttribute(MARK, "");
    return document.visibilityState === "hidden" ? "hidden" : true;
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
  return { count, mark, focus, cond, pick };
})()
