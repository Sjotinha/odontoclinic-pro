// Bateria portatil (Fase 7): driver CDP usado por scripts/test-portable.ps1.
// Uso: node scripts/portable-smoke.mjs <porta-cdp> <modo> [argumento]
// Modos: fresh-setup | post-login <raiz-esperada> | after-reletter <raiz-esperada> | ping | finish
import process from "node:process";

const PORT = Number(process.argv[2] || 9340);
const MODE = process.argv[3] || "";
const ARG = process.argv[4] || "";

const HELPERS = String.raw`
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const norm = (s) => (s || "").normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase().replace(/\s+/g, " ").trim();
const visible = (el) => !!(el && (el.offsetWidth || el.offsetHeight || el.getClientRects().length));
const setNative = (el, value) => {
  const proto = el.tagName === "TEXTAREA" ? HTMLTextAreaElement.prototype : el.tagName === "SELECT" ? HTMLSelectElement.prototype : HTMLInputElement.prototype;
  const desc = Object.getOwnPropertyDescriptor(proto, "value");
  desc.set.call(el, value);
  el.dispatchEvent(new Event("input", { bubbles: true }));
  el.dispatchEvent(new Event("change", { bubbles: true }));
};
const byId = (id) => { const el = document.getElementById(id); if (!el) throw new Error("Elemento #" + id + " nao encontrado"); return el; };
const fill = (id, v) => { const el = byId(id); setNative(el, v); return el.value; };
const btn = (text, root = document) => {
  const list = Array.from(root.querySelectorAll("button, a")).filter(visible);
  const t = norm(text);
  const exact = list.filter((b) => norm(b.textContent) === t);
  if (exact.length) return exact[0];
  const partial = list.filter((b) => norm(b.textContent).includes(t));
  if (partial.length) return partial[0];
  throw new Error("Botao nao encontrado: " + text + " | candidatos: " + list.map((b) => norm(b.textContent)).filter(Boolean).slice(0, 40).join(" | "));
};
const click = (text, root = document) => { const b = btn(text, root); b.click(); return norm(b.textContent); };
const sidebarText = () => { const a = document.querySelector('aside[aria-label="Barra lateral"]'); return a ? a.innerText : ""; };
const mainText = () => { const m = document.querySelector("main"); return m ? m.innerText : ""; };
const waitFor = async (fn, timeout = 12000, label = "condicao") => {
  const end = Date.now() + timeout; let last;
  while (Date.now() < end) {
    try { last = fn(); if (last) return last; } catch (e) { last = e; }
    await sleep(150);
  }
  throw new Error("Timeout aguardando " + label + " | ultimo=" + (last && last.message ? last.message : JSON.stringify(last)));
};
const invoke = (cmd, args = {}) => {
  const f = window.__TAURI_INTERNALS__ && window.__TAURI_INTERNALS__.invoke;
  if (!f) throw new Error("__TAURI_INTERNALS__.invoke indisponivel");
  return f(cmd, args).then((v) => ({ ok: true, value: v })).catch((e) => ({ ok: false, error: e && typeof e === "object" ? { code: e.code, message: e.message } : String(e) }));
};
const invokeOk = async (cmd, args = {}) => {
  const r = await invoke(cmd, args);
  if (!r.ok) throw new Error(cmd + " falhou: " + JSON.stringify(r.error));
  return r.value;
};
const loginAsAdmin = async (password) => {
  for (let i = 0; i < 24; i++) {
    if (document.querySelector('aside[aria-label="Barra lateral"]')) { await sleep(500); return; }
    if (document.getElementById("login-password")) break;
    await sleep(250);
  }
  if (document.querySelector('aside[aria-label="Barra lateral"]')) { await sleep(500); return; }
  await waitFor(() => document.getElementById("login-password"), 15000, "tela de login");
  for (let i = 0; i < 40; i++) {
    const pw = document.getElementById("login-password");
    if (pw && !pw.disabled) break;
    const userBtn = Array.from(document.querySelectorAll("button")).filter(visible).find((b) => norm(b.innerText).includes("admin portatil") || norm(b.innerText).includes("@admin"));
    if (userBtn) userBtn.click();
    await sleep(200);
  }
  await waitFor(() => { const pw = document.getElementById("login-password"); return pw && !pw.disabled; }, 8000, "campo de senha habilitado");
  fill("login-password", password);
  click("Entrar");
  await waitFor(() => document.querySelector('aside[aria-label="Barra lateral"]'), 15000, "shell autenticado");
  await sleep(900);
};
const patientInput = (name, cpf, phone, email) => ({
  id: null, nome_completo: name, cpf, rg: "", data_nascimento: "1990-05-20", sexo: "", estado_civil: "", profissao: "",
  telefone: phone, whatsapp: phone, email, cep: "01310-100", logradouro: "Av. Paulista", numero: "1000", complemento: "",
  bairro: "Bela Vista", cidade: "Sao Paulo", uf: "SP", responsavel_nome: "", responsavel_cpf: "", responsavel_telefone: "",
  price_table_id: null, origem: "", notas_administrativas: "",
});
`;

const CLINIC = "OdontoPortatil Teste";
const ADMIN_NAME = "Admin Portatil";
const ADMIN_PASSWORD = "Portatil123";
const PATIENT = "Paciente Portatil Teste";
const PATIENT_CPF = "111.444.777-35";
const PATIENT_CPF_DIGITS = "11144477735";
const SECOND = "Paciente Pos Backup";
const SECOND_CPF = "529.982.247-25";

async function connect(port) {
  let page = null;
  for (let i = 0; i < 160 && !page; i++) {
    try {
      const res = await fetch(`http://127.0.0.1:${port}/json`);
      const list = await res.json();
      const pages = list.filter((t) => t.type === "page" && t.webSocketDebuggerUrl);
      page = pages.find((p) => /tauri\.localhost|localhost:1420|index\.html/i.test(p.url)) || pages[0];
    } catch {
      /* ainda subindo */
    }
    if (!page) await new Promise((r) => setTimeout(r, 300));
  }
  if (!page) throw new Error("Nenhum alvo CDP na porta " + port);
  const ws = new WebSocket(page.webSocketDebuggerUrl);
  let nextId = 1;
  const pending = new Map();
  const requests = [];
  const consoleErrors = [];
  ws.addEventListener("message", (ev) => {
    const msg = JSON.parse(typeof ev.data === "string" ? ev.data : Buffer.from(ev.data).toString("utf8"));
    if (msg.method === "Network.requestWillBeSent") requests.push(msg.params.request.url);
    if (msg.method === "Runtime.exceptionThrown") consoleErrors.push(msg.params.exceptionDetails?.text || "exception");
    if (msg.method === "Runtime.consoleAPICalled" && msg.params.type === "error") consoleErrors.push("console.error");
    if (msg.id && pending.has(msg.id)) {
      const { resolve, reject } = pending.get(msg.id);
      pending.delete(msg.id);
      if (msg.error) reject(new Error(JSON.stringify(msg.error)));
      else resolve(msg.result);
    }
  });
  await new Promise((resolve, reject) => {
    ws.addEventListener("open", () => resolve());
    ws.addEventListener("error", () => reject(new Error("CDP ws error")));
  });
  const send = (method, params = {}) => {
    const id = nextId++;
    return new Promise((resolve, reject) => {
      pending.set(id, { resolve, reject });
      ws.send(JSON.stringify({ id, method, params }));
    });
  };
  await send("Network.enable");
  await send("Runtime.enable");
  // O alvo do WebView2 aparece no /json antes de a pagina terminar de carregar; aguarda o documento estavel.
  for (let i = 0; i < 40; i++) {
    try {
      const r = await send("Runtime.evaluate", { expression: "document.readyState", returnByValue: true });
      if (r.result && r.result.value === "complete") break;
    } catch {
      /* contexto ainda em navegacao */
    }
    await new Promise((r) => setTimeout(r, 250));
  }
  await new Promise((r) => setTimeout(r, 350));
  return { ws, send, requests, consoleErrors };
}

async function run(client, body) {
  const expr = `(async () => { ${HELPERS}\n${body}\n })()`;
  let lastErr;
  for (let attempt = 0; attempt < 10; attempt++) {
    try {
      const r = await client.send("Runtime.evaluate", { expression: expr, returnByValue: true, awaitPromise: true });
      if (r.exceptionDetails) {
        const d = r.exceptionDetails.exception?.description || JSON.stringify(r.exceptionDetails);
        throw new Error("Erro no evaluate: " + d);
      }
      return r.result?.value;
    } catch (e) {
      const msg = String((e && e.message) || e);
      if (/Execution context was destroyed|Cannot find context|Inspected target navigated/i.test(msg)) {
        lastErr = e;
        await new Promise((r) => setTimeout(r, 400));
        continue;
      }
      throw e;
    }
  }
  throw lastErr;
}

function analyzeRequests(urls) {
  const allowed = /^(http:\/\/tauri\.localhost|https:\/\/tauri\.localhost|tauri:\/\/localhost|http:\/\/ipc\.localhost|ipc:\/\/localhost|data:|blob:|about:|chrome-extension:|devtools:)/i;
  const origins = [...new Set(urls.map((u) => { try { return new URL(u).origin; } catch { return u.split(":")[0] + ":"; } }))].sort();
  const external = [...new Set(urls.filter((u) => !allowed.test(u)))];
  return { total: urls.length, origins, external };
}

const client = await connect(PORT);
let result;

if (MODE === "fresh-setup") {
  result = await run(
    client,
    `
  await waitFor(() => document.getElementById("clinicName"), 20000, "wizard de configuracao");
  await sleep(400);
  fill("clinicName", ${JSON.stringify(CLINIC)});
  fill("adminName", ${JSON.stringify(ADMIN_NAME)});
  fill("username", "admin");
  fill("password", ${JSON.stringify(ADMIN_PASSWORD)});
  fill("confirm", ${JSON.stringify(ADMIN_PASSWORD)});
  click("Criar clínica e continuar");
  await waitFor(() => norm(document.body.innerText).includes("guarde seu codigo de recuperacao"), 25000, "tela do codigo de recuperacao");
  await sleep(500);
  const groups = Array.from(document.querySelectorAll("div.tnum.grid span")).map((s) => s.innerText.trim()).filter(Boolean);
  const formatOk = groups.length === 10 && groups.every((g) => /^[0-9A-F]{4}$/i.test(g));
  const label = Array.from(document.querySelectorAll("label")).find((l) => norm(l.innerText).includes("confirmo que anotei"));
  if (!label) throw new Error("Checkbox de confirmacao do codigo nao encontrado");
  label.click();
  await sleep(250);
  await waitFor(() => { const b = Array.from(document.querySelectorAll("button")).find((x) => norm(x.innerText) === "continuar para o login"); return b && !b.disabled; }, 6000, "confirmacao marcada");
  click("Continuar para o login");
  await loginAsAdmin(${JSON.stringify(ADMIN_PASSWORD)});
  const info = await invokeOk("app_info");
  const summary = await invokeOk("dashboard_summary");
  return { recoveryGroups: groups.length, recoveryFormatOk: formatOk, root: info.portable_root, version: info.app_version, webview2Fixed: info.webview2_fixed_runtime, sidebar: norm(sidebarText()).slice(0, 160), dashboardLoaded: norm(mainText()).length > 20, summaryPatients: summary.patients_active ?? null };
`,
  );
  result.network = analyzeRequests(client.requests);
  result.consoleErrors = client.consoleErrors;
  if (!result.recoveryFormatOk) throw new Error("Codigo de recuperacao fora do formato esperado");
  if (result.network.external.length) throw new Error("Requisicoes externas detectadas: " + JSON.stringify(result.network.external));
  if (result.consoleErrors.length) throw new Error("Erros de console: " + JSON.stringify(result.consoleErrors));
} else if (MODE === "post-login" || MODE === "after-reletter") {
  const firstRun = MODE === "post-login";
  result = await run(
    client,
    `
  await loginAsAdmin(${JSON.stringify(ADMIN_PASSWORD)});
  const info = await invokeOk("app_info");
  if (${JSON.stringify(MODE === "after-reletter")} && !info.portable_root.toLowerCase().startsWith(${JSON.stringify(ARG.toLowerCase())})) {
    throw new Error("Raiz portatil inesperada: " + info.portable_root + " (esperado iniciar com " + ${JSON.stringify(ARG)} + ")");
  }
  const before = (await invokeOk("patients_list", { filter: { query: "", status: "all" } })).items || [];
  const namesBefore = before.map((p) => p.nome_completo);
  const out = { root: info.portable_root, dbPath: info.db_path, patients: namesBefore, auditInLogsCheck: null };

  if (${JSON.stringify(firstRun)}) {
    const created = await invokeOk("patient_save", { input: patientInput(${JSON.stringify(PATIENT)}, ${JSON.stringify(PATIENT_CPF)}, "(11) 98765-4321", "portatil@example.com") });
    out.patientId = created.id;
    const backup = await invokeOk("backup_create");
    out.backup = backup.file_name;
    const list1 = await invokeOk("backup_list");
    out.backupsAfterCreate = list1.backups.length;

    await invokeOk("patient_save", { input: patientInput(${JSON.stringify(SECOND)}, ${JSON.stringify(SECOND_CPF)}, "(11) 3333-4444", "pos@example.com") });
    const withTwo = (await invokeOk("patients_list", { filter: { query: "", status: "all" } })).items || [];
    out.patientsWithTwo = withTwo.map((p) => p.nome_completo);

    const report = await invokeOk("backup_restore", { input: { file_name: backup.file_name } });
    out.restore = { restoredFrom: report.restored_from ?? report.backup_file ?? null, keys: Object.keys(report) };

    const after = (await invokeOk("patients_list", { filter: { query: "", status: "all" } })).items || [];
    out.patientsAfterRestore = after.map((p) => p.nome_completo);
    if (out.patientsAfterRestore.length !== 1 || out.patientsAfterRestore[0] !== ${JSON.stringify(PATIENT)}) {
      throw new Error("Restauracao nao voltou ao estado do backup: " + JSON.stringify(out.patientsAfterRestore));
    }
    const backupsAfterRestore = await invokeOk("backup_list");
    out.backupsAfterRestore = backupsAfterRestore.backups.map((b) => b.file_name);

    const audit = await invokeOk("audit_list", { limit: 50 });
    const auditJson = JSON.stringify(audit);
    out.auditEntries = (audit.events || []).length;
    out.auditContainsPatientName = auditJson.toLowerCase().includes(${JSON.stringify(PATIENT.toLowerCase())});
    out.auditContainsCpf = auditJson.includes(${JSON.stringify(PATIENT_CPF_DIGITS)}) || auditJson.includes(${JSON.stringify(PATIENT_CPF)});
    if (out.auditContainsPatientName || out.auditContainsCpf) throw new Error("Auditoria contem PII de paciente");
    const summary = await invokeOk("dashboard_summary");
    out.summaryOk = !!summary;
  } else {
    if (!namesBefore.includes(${JSON.stringify(PATIENT)})) throw new Error("Paciente nao persistiu apos troca de letra: " + JSON.stringify(namesBefore));
    if (namesBefore.includes(${JSON.stringify(SECOND)})) throw new Error("Estado pos-backup reapareceu apos troca de letra");
    const backups = await invokeOk("backup_list");
    out.backups = backups.backups.map((b) => b.file_name);
    if (!out.backups.length) throw new Error("Backups nao encontrados apos troca de letra");
    const audit = await invokeOk("audit_list", { limit: 30 });
    out.auditEntries = (audit.events || []).length;
    const summary = await invokeOk("dashboard_summary");
    out.summaryOk = !!summary;
    const cash = await invokeOk("cash_current");
    out.cashClosed = cash === null;
  }
  return out;
`,
  );
  result.network = analyzeRequests(client.requests);
  result.consoleErrors = client.consoleErrors;
  if (result.network.external.length) throw new Error("Requisicoes externas detectadas: " + JSON.stringify(result.network.external));
  if (result.consoleErrors.length) throw new Error("Erros de console: " + JSON.stringify(result.consoleErrors));
} else if (MODE === "ping") {
  result = await run(
    client,
    `
  const info = await invokeOk("app_info");
  const patients = (await invokeOk("patients_list", { filter: { query: "", status: "all" } })).items || [];
  return { root: info.portable_root, patients: patients.map((p) => p.nome_completo), sidebar: norm(sidebarText()).slice(0, 80) };
`,
  );
} else if (MODE === "finish") {
  result = await run(
    client,
    `
  const report = await invokeOk("safe_removal_prepare", { input: { run_backup: true } });
  await sleep(400);
  const after = await invoke("session_current");
  return { report, sessionAfter: after.ok ? "still-open" : after.error.code };
`,
  );
  if (!result.report.integrity_ok || !result.report.db_closed || !result.report.instance_lock_released) {
    throw new Error("Remocao segura incompleta: " + JSON.stringify(result.report));
  }
} else {
  throw new Error("Modo desconhecido: " + MODE);
}

console.log(JSON.stringify(result, null, 2));
client.ws.close();
process.exit(0);
