import { Channel, invoke } from '@tauri-apps/api/core';
export interface UpdateInfo { version: string; currentVersion: string; notes: string }
export interface UpdateProgress { phase: 'downloading'|'verifying'|'restarting'; downloaded: number; total: number|null }
export const updates = {
  preferences: () => invoke<{checkOnStartup:boolean;lastResult:'success'|'rolled-back'|'failed'|null}>('update_preferences'),
  setPreferences: (checkOnStartup:boolean) => invoke<void>('set_update_preferences', {checkOnStartup}),
  check: () => invoke<UpdateInfo|null>('check_update', {consent:true}),
  install: (onProgress:(value:UpdateProgress)=>void) => {
    const progress = new Channel<UpdateProgress>();
    progress.onmessage = onProgress;
    return invoke<void>('install_update', {consent:true,progress});
  },
};
