import type { UpdateInfo } from '../types';
import { escape } from '../services/html.js';

// Notes are plain text, never trusted HTML or executable Markdown.
export function updatePanel(update: UpdateInfo | null, message: string, disabled: boolean): string {
  return `<section class="updates-panel" aria-labelledby="updates-title">
    <div class="update-check"><h2 id="updates-title">アプリの更新</h2>
      <button id="check-update" ${disabled ? 'disabled' : ''}>更新を確認</button>
      <p id="update-message" role="status" aria-live="polite">${escape(message)}</p>
    </div>
    ${update ? `<div class="update-available">
      <p class="update-version">現在 v${escape(update.currentVersion)} <span aria-hidden="true">→</span><span class="sr-only">から</span> 新しい版 v${escape(update.version)}</p>
      <section class="update-release-notes" aria-labelledby="update-notes-title">
        <h3 id="update-notes-title">v${escape(update.version)}の変更内容</h3>
        <div class="update-notes" tabindex="0" role="region" aria-label="変更内容">${escape(update.notes.trim() || '変更内容は公開されていません。')}</div>
      </section>
      <div class="update-install">
        <p>本体を更新して再起動します。現在の診断結果は再起動すると消えます。</p>
        <button id="install-update" class="primary" ${disabled ? 'disabled' : ''}>v${escape(update.version)}へ更新して再起動</button>
      </div>
    </div>` : ''}
    <details class="update-connection"><summary>更新時の通信と検証について</summary>
      <p>更新確認はgithub.com、ダウンロードはgithub.comとrelease-assets.githubusercontent.comへ接続します。署名とバージョンを検証し、「更新して再起動」を押した場合だけ適用します。診断中は更新できません。</p>
    </details>
  </section>`;
}
