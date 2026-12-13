import './styles.css';
import { api, desktop, logStatus, record } from './services/api';
import { updates, type UpdateInfo } from './services/updates';
import { updatePanel } from './components/updates-panel';
import { parseBrowserTrace } from './services/trace';
import { setDiagnosticConnection, setBrowserCheck } from './services/result';
import { card, browserTable, escape } from './components/card';
import type { BrowserCheck, Finding, Report } from './types';

let report: Report | undefined;
let lastDate = '';
let busy = false;
let statusMessage = '';
let statusError = false;
let updateMessage = '更新を確認するとGitHubへ通信します。';
let availableUpdate: UpdateInfo | null = null;
const root = document.querySelector<HTMLDivElement>('#app')!;
const manualFallback = new Set<string>();
const automatic = (id: string): boolean => !manualFallback.has(id) && ['Windows', 'macOS'].includes(report?.system.os ?? '') && (['chrome', 'edge', 'brave', 'firefox'].includes(id) || (report?.system.os === 'macOS' && id === 'safari'));

function render(): void {
  const all = report ? [report.tls, ...report.browsers] : [];
  const confirmed = all.filter(d => d.connection.state === 'confirmed').length;
  root.innerHTML = `<header><div><h1>Quantum Check</h1><p>このPCの暗号通信を確認するツール</p></div><span class="readonly">設定変更なし · v0.1.6</span></header>
  <main><h2>このPCの通信を調べる</h2>
  <p class="intro">このPCやブラウザが、量子コンピューターに備えた「耐量子暗号」に対応しているかを調べます。ブラウザの接続先名を隠すECHも別に確認できます。</p>
  ${!desktop ? '<p class="notice">表示プレビューです。PCの検査はデスクトップアプリで実行してください。</p>' : ''}
  <section class="start-box" aria-label="確認の手順"><ol><li><strong>PC情報確認</strong> — OSとインストール済みブラウザを確認します。外部通信はしません。</li><li><strong>通信を確認する</strong> — 普段使うブラウザからチェックしてください。OS標準通信は別に確認できます。通信先を確認してから開始します。</li></ol><button id="diagnose" class="primary" ${busy || !desktop ? 'disabled' : ''}>${busy ? '確認しています…' : 'PC情報確認'}</button></section>
  <div id="message" class="${statusMessage ? statusError ? 'message error' : 'message' : ''}" role="status" aria-live="polite">${escape(statusMessage)}</div>
  ${report ? `<section class="overview"><h3>${confirmed ? `${confirmed}項目で耐量子暗号対応を確認しました` : 'PCの情報を確認しました'}</h3><p>${confirmed ? '今回の接続についての結果です。' : '各ブラウザのチェックボタンから通信を確認できます。'}</p></section>
  <div class="system-bar"><span>${escape(`${report.system.os} ${report.system.version} · ${report.system.arch}`)}</span><span>確認日時：${escape(lastDate)}</span></div>
  <section class="section"><div class="section-heading"><h2>2. ブラウザの通信を確認する</h2><p>1回のチェックで、耐量子暗号とECHをまとめて確認します。</p></div>${report.browsers.length ? browserTable(report.browsers) : '<p class="empty">対応するブラウザが標準のインストール先に見つかりませんでした。</p>'}</section>
  <section class="section"><div class="section-heading"><h2>OSの標準通信</h2><p>ブラウザとは別に、OS標準の通信機能を調べます。</p></div>${card(report.tls, 'tls', ['Windows', 'macOS'].includes(report.system.os))}</section>` : ''}
  <details class="help"><summary>結果の見方・検査の範囲</summary>
    <p>結果は今回の接続についてのものです。PC全体や電子署名・証明書の安全性は保証しません。未使用・確認できない場合も、ブラウザやOSが非対応とは限りません。</p>
    <p>ブラウザの自動確認は専用の一時環境を使います。普段の設定を確認する場合は手動確認をご利用ください。macOS標準通信はURLSessionの接続を確認し、Safariやほかのアプリの結果とは区別します。</p>
    <p>耐量子暗号はkex、ECHはsniから独立して判定します。Windowsの「有効・通信は未確認」は設定一覧だけを確認した状態です。</p>
  </details>
  ${updatePanel(availableUpdate, updateMessage, !desktop || busy)}
  <footer><button id="recommend">結果が気になったら</button><button id="copy" ${report ? '' : 'disabled'}>結果をコピーする</button><p>PCの設定は変更しません。診断結果を外部送信する機能はありません。</p><details class="journal"><summary id="journal-summary">${logStatus.includes('失敗') ? '操作ログの保存に失敗しています' : '操作ログについて'}</summary><p id="log-status" role="status">${escape(logStatus)}</p></details></footer></main><dialog id="dialog" aria-labelledby="dialog-title"></dialog>`;
  bind();
}

function message(text: string, error = false): void {
  statusMessage = text;
  statusError = error;
  const el = document.querySelector<HTMLDivElement>('#message');
  if (el) { el.textContent = text; el.className = error ? 'message error' : 'message'; }
}
async function task(fn: () => Promise<void>): Promise<void> {
  if (busy) return;
  busy = true;
  document.querySelectorAll<HTMLButtonElement>('button').forEach(b => b.disabled = true);
  try { await fn(); }
  catch (e) { message(typeof e === 'string' ? e : '確認に失敗しました。もう一度お試しください。', true); }
  finally { busy = false; render(); }
}
async function diagnose(id?: string): Promise<void> {
  await task(async () => {
    message('PCの情報を確認しています。外部通信は行いません。');
    const next = await api.diagnose();
    if (id === 'tls' && report) report.tls = next.tls;
    else report = next;
    lastDate = new Date().toLocaleString('ja-JP');
    message(id ? '設定情報を更新しました。通信チェックは行っていません。' : 'PCの確認が終わりました。次は各項目の「チェックする」を押してください。');
  });
}
function show(html: string): HTMLDialogElement {
  const dialog = document.querySelector<HTMLDialogElement>('#dialog')!;
  dialog.innerHTML = html + '<button id="close-dialog">閉じる</button>';
  dialog.showModal();
  dialog.querySelector('#close-dialog')!.addEventListener('click', () => dialog.close());
  return dialog;
}
const destination = '<p>Cloudflareのチェッカーを使います。<br><small>https://www.cloudflare.com/cdn-cgi/trace</small></p>';
function browserDialog(id: string): void {
  const d = report?.browsers.find(b => b.id === id);
  if (!d) return;
  const canAuto = automatic(id);
  const update = (checks: BrowserCheck): void => {
    setBrowserCheck(d, checks);
    lastDate = new Date().toLocaleString('ja-JP');
  };
  const dialog = show(`<h2 id="dialog-title">${escape(d.name)}の耐量子暗号・ECHをチェック</h2>${destination}
    <p>耐量子暗号とECHをまとめて確認します。自動確認には一時的なブラウザ環境を使います。</p>
    ${id === 'safari' && manualFallback.has(id) ? `<p>${escape(d.connection.detail)}</p>` : ''}
    ${id === 'safari' ? '<p>Safariの自動確認には「リモートオートメーションを許可」が必要です。</p>' : ''}
    ${canAuto ? '<button id="auto-browser" class="primary">まとめてチェックする</button>' : '<p>このブラウザは手動で確認します。</p>'}
    <p class="progress" id="dialog-message" role="status" aria-live="polite"></p>
    <details class="browser-environment"><summary>確認する環境について</summary><p>普段のプロファイルやDNS設定とは条件が異なります。${id === 'firefox' ? 'Firefoxの一時環境では外部DoH通信を無効化しています。' : ''}普段の環境は「手動で確認する」からチェックできます。アプリは設定を変更しません。</p></details>
    <details ${canAuto ? '' : 'open'}><summary>手動で確認する</summary><ol><li>下のボタンでチェックページを開きます。</li><li>ページの内容をコピーして貼り付けます。kexとsniの2行だけでも確認できます。</li></ol><p>片方の行がない場合、その項目だけ判定不能になります。</p><button id="open-browser">${escape(d.name)}でページを開く</button><label>コピーしたページの内容<textarea id="trace" placeholder="kex=…&#10;sni=…" maxlength="65536" rows="4"></textarea></label><button id="import-trace">${escape(d.name)}の結果として確認する</button></details>`);
  const status = dialog.querySelector<HTMLParagraphElement>('#dialog-message')!;
  dialog.querySelector<HTMLButtonElement>('#auto-browser')?.focus();
  dialog.querySelector('#auto-browser')?.addEventListener('click', () => {
    status.textContent = '耐量子暗号とECHをまとめてチェックしています…';
    void task(async () => {
      try {
        update(await api.browserTest(id, true));
        message(`${d.name}の耐量子暗号・ECHのチェックが終わりました。`);
      } catch (error) {
        const failure: Finding = { state: 'error', detail: String(error), algorithms: [] };
        update({pqc: failure, ech: failure});
        if (id === 'safari') manualFallback.add(id);
        message(`${d.name}のチェックに失敗しました。「詳細」を確認してください。`, true);
      }
    }).then(() => { if (id === 'safari' && manualFallback.has(id)) browserDialog(id); });
  });
  const open = dialog.querySelector<HTMLButtonElement>('#open-browser')!;
  open.addEventListener('click', async () => {
    if (busy) { status.textContent = 'ほかのチェックが終わるまでお待ちください。'; return; }
    busy = true;
    const buttons = Array.from(dialog.querySelectorAll<HTMLButtonElement>('button')).map(b => [b, b.disabled] as const);
    buttons.forEach(([b]) => b.disabled = true);
    status.textContent = 'ブラウザを開いています…';
    try { await api.browser(id, true); status.textContent = '開いたページをコピーして、下の欄に貼り付けてください。'; }
    catch (error) { status.textContent = String(error); }
    finally { busy = false; buttons.forEach(([b, disabled]) => b.disabled = disabled); }
  });
  dialog.querySelector('#import-trace')!.addEventListener('click', () => {
    const checks = parseBrowserTrace(dialog.querySelector<HTMLTextAreaElement>('#trace')!.value);
    update(checks);
    void record('browserImport', 'completed', [checks.pqc.state, checks.ech.state]);
    message(`${d.name}の耐量子暗号・ECHの結果を確認しました。`);
    render();
  });
}
function tlsDialog(): void {
  const dialog = show(`<h2 id="dialog-title">${escape(report?.system.os ?? 'OS')}標準の通信をチェック</h2>${destination}<button id="run-tls" class="primary">チェックを開始する</button><p id="dialog-message" role="status"></p>`);
  dialog.querySelector('#run-tls')!.addEventListener('click', () => {
    dialog.querySelector('#dialog-message')!.textContent = 'チェックしています…';
    void task(async () => {
      try { setConnection('tls', await api.schannel(true)); }
      catch (e) { setConnection('tls', { state: 'error', detail: String(e), algorithms: [] }); }
    });
  });
}
function setConnection(id: 'tls', finding: Finding): void {
  if (!report) return;
  setDiagnosticConnection(report[id], finding);
  lastDate = new Date().toLocaleString('ja-JP');
  message(finding.state === 'error' ? 'チェックに失敗しました。「詳細」を確認してください。' : 'チェックが終わりました。', finding.state === 'error');
}
function setUpdateMessage(text: string): void {
  updateMessage = text;
  const status = document.querySelector('#update-message');
  if (status) status.textContent = text;
}
async function checkUpdates(): Promise<void> {
  if (!desktop || busy) return;
  availableUpdate = null;
  setUpdateMessage('新しい版を確認しています…');
  await task(async () => {
    try {
      availableUpdate = await updates.check();
      setUpdateMessage(availableUpdate ? '新しい版があります。内容を確認してから更新してください。' : '現在の版は最新です。');
    } catch (error) { setUpdateMessage(String(error)); }
  });
}
async function installUpdate(): Promise<void> {
  if (!desktop || busy || !availableUpdate) return;
  setUpdateMessage('更新ファイルをダウンロードしています…');
  await task(async () => {
    try {
      await updates.install(progress => {
        setUpdateMessage(progress.phase === 'verifying' ? '更新ファイルの署名を検証しています…'
          : progress.phase === 'restarting' ? '更新して再起動します…'
          : progress.total ? `ダウンロード中… ${Math.min(100, Math.floor(progress.downloaded / progress.total * 100))}%` : '更新ファイルをダウンロードしています…');
      });
    } catch (error) { availableUpdate = null; setUpdateMessage(`${String(error)}。再度「更新を確認」からお試しください。`); }
  });
}
function bind(): void {
  document.querySelector('#check-update')!.addEventListener('click', () => void checkUpdates());
  document.querySelector('#install-update')?.addEventListener('click', () => void installUpdate());
  document.querySelector('#diagnose')!.addEventListener('click', () => void diagnose());
  document.querySelectorAll<HTMLButtonElement>('[data-action]').forEach(b => b.addEventListener('click', () => {
    if (!desktop || busy) return;
    if (b.dataset.action === 'browser') browserDialog(b.dataset.id!);
    else if (b.dataset.action === 'browser-details') {
      const row = document.getElementById(`browser-details-${b.dataset.id}`);
      if (!row) return;
      row.hidden = !row.hidden;
      b.setAttribute('aria-expanded', String(!row.hidden));
      b.textContent = row.hidden ? '▸ 詳細' : '▾ 詳細';
    }
    else if (b.dataset.action === 'tls') tlsDialog();
    else void diagnose(b.dataset.id);
  }));
  document.querySelector('#recommend')!.addEventListener('click', () => show('<h2 id="dialog-title">結果が気になったら</h2><p>まずはOSとブラウザを、それぞれの公式の更新機能で最新にしてください。会社や学校のPCでは管理者に相談してください。</p><p>「従来の方式で通信」の場合、接続先やVPN・プロキシの影響も考えられます。PQCを使っていないという結果だけで、PCが危険とは判断しません。</p><p>「確認できません」の場合は、各項目に表示された理由を確認してください。このツールが設定を自動変更することはありません。</p>'));
  document.querySelector('#copy')!.addEventListener('click', () => {
    if (!report) return;
    const text = JSON.stringify({ app: 'Quantum Check 0.1.6', diagnosedAt: lastDate, scope: '鍵交換とブラウザのECHの検査。ECHは接続先名の暗号化であり、PQCとは別の判定です。PC全体・署名・証明書の保証ではありません。ブラウザの自動確認は一時環境、手動確認はユーザー入力です。', ...report }, null, 2);
    const dialog = show(`<h2 id="dialog-title">確認した結果</h2><p>IP・生の通信ログは含みません。コピーできない場合はテキストを選択してコピーできます。</p><textarea id="report-text" rows="10" readonly>${escape(text)}</textarea><button id="clipboard" class="primary">クリップボードにコピーする</button><p id="copy-message" role="status"></p>`);
    const area = dialog.querySelector<HTMLTextAreaElement>('#report-text')!;
    area.select();
    dialog.querySelector('#clipboard')!.addEventListener('click', async () => {
      try { await navigator.clipboard.writeText(text); void record('reportCopy', 'completed'); dialog.querySelector('#copy-message')!.textContent = 'コピーしました。'; }
      catch { void record('reportCopy', 'failed'); area.select(); dialog.querySelector('#copy-message')!.textContent = '選択したテキストをOSのコピー操作でコピーしてください。'; }
    });
  });
}
window.addEventListener('journal-status', () => {
  const el = document.querySelector('#log-status');
  if (el) el.textContent = logStatus;
  const summary = document.querySelector('#journal-summary');
  if (summary) summary.textContent = logStatus.includes('失敗') ? '操作ログの保存に失敗しています' : '操作ログについて';
});
render();
if (desktop) {
  void api.ready().catch(() => {});
  void updates.status().then(lastResult => {
    if (busy || availableUpdate) return;
    if (lastResult === 'rolled-back') setUpdateMessage('前回の更新後に画面を起動できず、元の版へ戻しました。');
    else if (lastResult === 'failed') setUpdateMessage('前回の更新を完了できませんでした。現在の版を確認し、必要なら手動で更新してください。');
  }).catch(error => {
    updateMessage = String(error);
    const status = document.querySelector('#update-message');
    if (status) status.textContent = updateMessage;
  });
}
