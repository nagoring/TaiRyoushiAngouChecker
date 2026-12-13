import { invoke, isTauri } from '@tauri-apps/api/core';
import type { Report, Finding, State } from '../types';
export const desktop = isTauri();
type Action = 'ready'|'diagnose'|'schannel'|'browserOpen'|'browserTest'|'browserImport'|'reportCopy';
export let logStatus = desktop ? '操作ログ：初期化中' : '操作ログ：表示プレビューでは保存しません';
let logFailed = false;
export async function record(action:Action, outcome:'started'|'completed'|'failed'|'blocked', states:State[]=[]):Promise<void> {
  if (!desktop) return;
  try {
    const enabled = await invoke<boolean>('log_action', {action,outcome,states});
    if (!logFailed) logStatus = enabled ? '操作ログ：data/log に保存中（判定状態のみ。IP・接続先・生ログは保存しません）' : '操作ログ：この版はWindowsのみ対応';
  } catch {
    logFailed = true;
    logStatus = '操作ログの保存に失敗しました。今回の記録は不完全です。data/logを確認してください';
  }
  window.dispatchEvent(new Event('journal-status'));
}
async function tracked<T>(action:Action, run:()=>Promise<T>, states:(value:T)=>State[] = ()=>[]):Promise<T> {
  await record(action,'started');
  try {
    const value = await run();
    await record(action,'completed',states(value));
    return value;
  } catch (error) {
    await record(action,'failed');
    throw error;
  }
}
export const api = {
  ready: ()=>tracked('ready',()=>invoke<void>('frontend_ready')),
  diagnose: ()=>tracked('diagnose',()=>invoke<Report>('diagnose'),r=>[r.tls,...r.browsers].flatMap(d=>[d.support.state,d.configuration.state,d.connection.state])),
  schannel: (consent:boolean)=>tracked('schannel',()=>invoke<Finding>('test_schannel',{consent}),f=>[f.state]),
  browser: (id:string,consent:boolean,ech=false)=>tracked('browserOpen',()=>invoke<void>(ech ? 'open_browser_ech' : 'open_browser_trace',{id,consent})),
  browserEch: (id:string,consent:boolean)=>tracked('browserTest',()=>invoke<Finding>('test_browser_ech',{id,consent}),f=>[f.state]),
  browserTest: (id:string,consent:boolean)=>tracked('browserTest',()=>invoke<Finding>('test_browser',{id,consent}),f=>[f.state]),
};
