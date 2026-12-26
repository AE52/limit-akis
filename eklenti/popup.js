const tr = /^tr\b/i.test(navigator.language), $ = (id) => document.getElementById(id);
document.documentElement.lang = tr ? "tr" : "en";
async function draw(m = { type: "state" }) {
  const s = await chrome.runtime.sendMessage(m);
  $("state").textContent = !s.enabled ? (tr ? "Kapalı: akışlar bu Chrome'da çalışmaz." : "Off: flows do not run in this Chrome.")
    : s.ready ? (tr ? "Açık ve programa bağlı." : "On and connected to the program.")
    : (tr ? "Açık, ama program bulunamadı. Terminalde “limit-akis kur” çalıştır." : "On, but the program was not found. Run “limit-akis kur” in a terminal.");
  $("toggle").textContent = s.enabled ? (tr ? "Kapat" : "Turn off") : (tr ? "Aç" : "Turn on");
  $("toggle").onclick = () => draw({ type: "set", on: !s.enabled });
  $("note").textContent = (tr ? "Yalnız kendi açtığı sekmelere dokunur. Sürüm " : "Touches only the tabs it opens. Version ") + s.version;
}
draw();
setInterval(draw, 1000);
