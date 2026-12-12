import type { Diagnostic } from '../types';

export function windowsSettingsGuide(d: Diagnostic): string {
  const alreadyConfirmed = d.connection.state === 'confirmed';
  const alreadyEnabled = d.configuration.state === 'supported' || d.configuration.state === 'confirmed';
  return `
    ${alreadyConfirmed ? '<div class="guide-confirmed" role="status"><strong>このPCでは、すでに実際の通信で耐量子暗号対応を確認しています。</strong><strong class="guide-confirmed-action">確認できた通信のための追加設定は不要です。</strong></div>' : alreadyEnabled ? '<p class="guide-enabled"><strong>有効な方式の一覧に耐量子暗号を検出しています。まず「チェックする」で通信を確認してください。有効化コマンドを繰り返す必要はありません。</strong></p>' : ''}
    <p>この画面は手順の案内です。実際の操作は利用者がWindows側で行います。アプリが設定を変更したり、下記コマンドを実行したりすることはありません。</p>
    <p class="notice"><strong>手動で設定を適用すると、レジストリを含むWindowsの暗号設定が変更されます。</strong><br>変更はアプリ内だけでなく、Windows標準の通信を使うほかのソフトにも影響します。アプリを削除しても元には戻りません。変更前の状態を記録してください。</p>
    <h3>1. 変更が必要かを確認する</h3>
    <p>Windows Updateで更新し、下記のMicrosoft公式資料で、お使いのOS・ビルド・更新プログラムがML-KEMに対応する条件を満たすか確認します。提供がプレビューに限られる場合もあります。未対応のWindowsは、設定を追加するだけでは対応しません。</p>
    <p>会社・学校などの管理対象PCや、暗号設定のポリシーがあるPCでは、管理者に依頼してください。以下は、管理ポリシーがない個人管理の対応PCで、新たに有効化する場合の例です。</p>
    <h3>2. 変更前の一覧と順番を記録する</h3>
    <p>Windowsの検索で「Windows PowerShell」を探し、「管理者として実行」で開きます。次の確認コマンドを実行し、表示された一覧と順番をメモなどに保存してください。この確認コマンド自体は設定を変更しません。</p>
    <pre class="command"><code>Get-TlsEccCurve</code></pre>
    <p><code>x25519_mlkem768</code> がすでに一覧にある場合は、下の追加コマンドを実行せず、先にアプリで通信をチェックしてください。一覧にないことだけで、OSが未対応だとは断定できません。</p>
    <h3>3. 対応PCでML-KEMハイブリッドを追加する</h3>
    <p><strong>ここからはWindowsの設定を変更する操作です。</strong>OSの対応条件を確認でき、変更前の一覧にこの方式がない場合に限り、まず変更予定を確認します。</p>
    <pre class="command"><code>Enable-TlsEccCurve -Name 'x25519_mlkem768' -Position 0 -WhatIf</code></pre>
    <p><code>-WhatIf</code> は予定の確認のみで、変更しません。ただし、OSの対応や変更の成功を保証する検査ではありません。内容を確認し、適用すると決めた場合は次を実行します。既存の従来方式を削除せず、先頭に追加する例です。</p>
    <pre class="command"><code>Enable-TlsEccCurve -Name 'x25519_mlkem768' -Position 0 -Confirm</code></pre>
    <p>エラーになった場合は中止してください。レジストリを直接編集して回避したり、ほかの暗号方式を無効化したりしないでください。すでに有効な方式の並べ替え手順として、この例を使わないでください。</p>
    <h3>4. 再起動して通信を確認する</h3>
    <p>作業中の内容を保存してWindowsを再起動します。アプリを開き直し、「PC情報確認」→OS標準通信の「チェックする」で実際の結果を確認してください。設定しても、接続先が対応していなければ耐量子暗号は使われません。</p>
    <h3>元に戻す場合</h3>
    <p><strong>変更前には一覧になく、今回の操作で新しく追加した場合だけ</strong>、次のコマンドで追加分を取り除けます。元から有効だった方式を無効化しないでください。</p>
    <pre class="command"><code>Disable-TlsEccCurve -Name 'x25519_mlkem768' -Confirm</code></pre>
    <p>これもレジストリを含むOS設定の変更です。再起動後、<code>Get-TlsEccCurve</code> の一覧・順番を変更前の記録と照合し、通信を再チェックします。元の設定が分からない場合は推測で削除せず、管理者に確認してください。</p>
    <details><summary>グループポリシーで管理する場合</summary>
      <p>対応するWindowsエディションでは、「グループポリシーの編集」から「コンピューターの構成」→「管理用テンプレート」→「ネットワーク」→「SSL構成設定」→「ECC曲線の順序（ECC Curve Order）」で管理できます。</p>
      <p>変更前の「未構成／有効」などの状態と一覧を記録し、現在有効な方式を保持したまま、利用する方式の全一覧を1行に1つずつ指定します。方式を1つだけ指定して既存の一覧を消さないでください。反映後は再起動します。戻す際は元の状態と全一覧に戻します。</p>
      <p>このポリシーは次のレジストリキーに対応します。場所の説明であり、直接書き換える指示ではありません。</p>
      <pre class="command"><code>HKEY_LOCAL_MACHINE\\SOFTWARE\\Policies\\Microsoft\\Cryptography\\Configuration\\SSL\\00010002</code></pre>
      <p>会社・学校で配布されているポリシーは、利用者が上書きせず管理者に依頼してください。編集機能がない場合も、追加ツールや直接のレジストリ編集で回避しないでください。</p>
    </details>
    <details><summary>Microsoft公式資料（確認日：2026年12月13日）</summary>
      <p>各URLをコピーしてブラウザで開けます。OSの対応条件は更新されるため、操作前に公式資料を確認してください。</p>
      <p>対応する鍵交換方式・提供条件<br><code>https://learn.microsoft.com/en-us/windows/win32/secauthn/tls-supported-groups-in-windows-11-24h2-and-later</code></p>
      <p>有効化コマンド<br><code>https://learn.microsoft.com/en-us/powershell/module/tls/enable-tlsecccurve</code></p>
      <p>無効化コマンド<br><code>https://learn.microsoft.com/en-us/powershell/module/tls/disable-tlsecccurve</code></p>
      <p>設定方法・再起動<br><code>https://learn.microsoft.com/en-us/windows-server/security/tls/manage-tls</code></p>
      <p>グループポリシーの保存先<br><code>https://learn.microsoft.com/en-us/windows/client-management/mdm/policy-csp-admx-ciphersuiteorder</code></p>
    </details>`;
}
