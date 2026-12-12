import { invoke, isTauri } from '@tauri-apps/api/core';
import type { Report, Finding } from '../types';
export const desktop = isTauri();
export const api = {
  ready: ()=>invoke<void>('frontend_ready'),
  diagnose: (host:string)=>invoke<Report>('diagnose',{host}),
  schannel: (consent:boolean)=>invoke<Finding>('test_schannel',{consent}),
  ssh: (host:string,port:number,consent:boolean)=>invoke<Finding>('test_ssh',{host,port,consent}),
  browser: (id:string,consent:boolean)=>invoke<void>('open_browser_trace',{id,consent}),
};
