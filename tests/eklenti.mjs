// Eklentinin kendi davranışı: kapatma düğmesi, Chrome çubuğundaki İptal, yeni sürüme geçiş. tests/chromium.sh çalıştırır.
import fs from "node:fs";
import net from "node:net";
import path from "node:path";
import assert from "node:assert/strict";

const [data, links, folder] = process.argv.slice(2), ID = "nmdfbgmnnedkcklambkbdfmbkclpgfgi";
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function until(what, f, ms = 20000) {
  for (const end = Date.now() + ms; ;) {
    const r = await Promise.resolve().then(f).catch(() => null);
    if (r) return r;
    if (Date.now() > end) throw new Error("olmadı: " + what);
    await sleep(150);
  }
}
const record = () => { const f = fs.readdirSync(links).find((f) => f.endsWith(".json")); return f && JSON.parse(fs.readFileSync(path.join(links, f), "utf8")); };
/// Programın yaptığı gibi bağlanır.
const call = (method, params) => new Promise((done, fail) => {
  const r = record(), s = net.connect(r.port, "127.0.0.1", () => s.write(r.key + "\n"));
  let text = "", asked = false;
  s.setEncoding("utf8").on("error", fail).on("data", (d) => {
    text += d;
    const lines = text.split("\n");
    if (!asked && lines.length > 1) { asked = true; assert.equal(lines[0], r.proof); s.write(JSON.stringify({ method, params }) + "\n"); }
    if (lines.length > 2) { s.end(); done(JSON.parse(lines[1])); }
  });
});
const port = await until("hata ayıklama kapısı", () => fs.readFileSync(path.join(data, "DevToolsActivePort"), "utf8").split("\n")[0]);
const web = (p, o) => fetch(`http://127.0.0.1:${port}/json/${p}`, o).then((r) => r.json());
/// Bir eklenti sayfasında ya da arka plan betiğinde ifade çalıştırır.
async function run(target, expression) {
  const ws = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((r, f) => { ws.onopen = r; ws.onerror = f; });
  const answer = new Promise((r) => { ws.onmessage = (m) => { const v = JSON.parse(m.data); if (v.id === 1) r(v); }; });
  ws.send(JSON.stringify({ id: 1, method: "Runtime.evaluate", params: { expression, awaitPromise: true, returnByValue: true } }));
  const { result, error } = await answer;
  ws.close();
  assert.ok(!error && !result.exceptionDetails, JSON.stringify(error || result.exceptionDetails));
  return result.result.value;
}
const worker = () => until("arka plan betiği", async () => (await web("list")).find((t) => t.type === "service_worker" && t.url.includes(ID)));
const popup = await web(`new?chrome-extension://${ID}/popup.html`, { method: "PUT" });
await until("düğme", () => run(popup, "!!document.getElementById('toggle').onclick"));

// Kapat: bağlantı ve kaydı gider. Aç: geri gelir.
await run(popup, "document.getElementById('toggle').click()");
await until("kapanınca kayıt silinir", () => !record());
await run(popup, "document.getElementById('toggle').click()");
await until("açılınca bağlanır", () => record());
console.log("✓ aç/kapat");

// İptal: o sekmedeki akış durur, başka sekme sürer.
const { result: { tab } } = await call("open", { url: `http://127.0.0.1:${port}/json/version` });
assert.deepEqual((await call("eval", { tab, js: "1+1" })).result, { value: "2" });
await run(await worker(), `chrome.debugger.onDetach.dispatch({ tabId: ${tab} }, "canceled_by_user")`);
assert.match((await call("eval", { tab, js: "1" })).error, /^stopped/);
const other = (await call("open", { url: `http://127.0.0.1:${port}/json/version` })).result.tab;
assert.equal((await call("eval", { tab: other, js: "1" })).result.value, "1");
await call("close", { tab: other });
console.log("✓ iptal");

// Yeni sürüm: dosyalar değişince eklenti kendini yeniler ve yeniden bağlanır.
// Kullanıcının açtığı Geliştirici modu: o kapalıyken Chrome, yenilenen eklentiyi geri yüklemez.
const settings = await web("new?chrome://extensions", { method: "PUT" });
await until("geliştirici modu", () => run(settings, "chrome.developerPrivate.updateProfileConfiguration({ inDeveloperMode: true }).then(() => true)"));
const file = path.join(folder, "manifest.json"), m = JSON.parse(fs.readFileSync(file, "utf8")), since = record().since;
fs.writeFileSync(file, JSON.stringify({ ...m, version: "99.0.0" }));
await run(await worker(), "lastCall = Date.now(); update()");
await sleep(1000);
assert.equal(record().since, since, "akış sürerken yenilenmez");
await run(await worker(), "lastCall = 0; void setTimeout(update, 50)");
await until("yenilenip bağlanır", () => record()?.since > since, 30000);
assert.equal(await run(await worker(), "chrome.runtime.getManifest().version"), "99.0.0");
console.log("✓ yenilenme");
process.exit(0);
