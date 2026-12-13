import type { BrowserCheck, Finding } from '../types/index';
export function parseTrace(text:string):Finding {
  const unknown=(detail:string):Finding=>({state:'unknown',detail,algorithms:[]});
  if(text.length>65536)return unknown('入力が長すぎます。kexの行だけを入力してください');
  const lines=text.split(/\r?\n/).map(s=>s.trim()).filter(s=>s.startsWith('kex='));
  if(lines.length!==1)return unknown('kexフィールドがないか重複しています');
  const value=lines[0].slice(4).trim();
  if(['X25519MLKEM768','SecP256r1MLKEM768','SecP384r1MLKEM1024','X25519Kyber768Draft00'].includes(value)) return {state:'confirmed',detail:value==='X25519Kyber768Draft00'?'ユーザー入力：旧Kyberドラフトのハイブリッド鍵交換（ML-KEMとは別）':'ユーザー入力：ML-KEMハイブリッド鍵交換を確認',algorithms:[value]};
  if(['X25519','P-256','P-384','P-521'].includes(value))return{state:'classical',detail:'ユーザー入力：この通信は従来型の鍵交換です',algorithms:[value]};
  return unknown('未知の鍵交換方式です。対応・非対応を断定できません');
}

export function parseEchTrace(text:string):Finding {
  const unknown=(detail:string):Finding=>({state:'unknown',detail,algorithms:[]});
  if(text.length>65536)return unknown('入力が長すぎるためECHを判定できません');
  const values=text.split(/\r?\n/).map(s=>s.trim()).filter(s=>s.startsWith('sni='));
  if(values.length!==1)return unknown('sniフィールドがないか重複しているためECHを判定できません');
  const value=values[0].slice(4).trim();
  if(value==='encrypted')return {state:'confirmed',detail:'ユーザー入力（sni=encrypted）：この接続で接続先名の暗号化（ECH）を確認しました。耐量子暗号とは別の判定です',algorithms:[]};
  if(value==='plaintext')return {state:'classical',detail:'ユーザー入力（sni=plaintext）：この接続では接続先名が平文です。DNS・接続先・ポリシー等にも依存するため、ブラウザのECH非対応を意味しません',algorithms:[]};
  return unknown('未知のsni値のためECHを判定できません');
}

export function parseBrowserTrace(text: string): BrowserCheck {
  return { pqc: parseTrace(text), ech: parseEchTrace(text) };
}
