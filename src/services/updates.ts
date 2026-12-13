import { Channel, invoke } from '@tauri-apps/api/core';
import type { UpdateInfo } from '../types';
export type { UpdateInfo } from '../types';
export interface UpdateProgress { phase: 'downloading'|'verifying'|'restarting'; downloaded: number; total: number|null }
export const updates = {
  status: () => invoke<'success'|'rolled-back'|'failed'|null>('update_status'),
  check: () => invoke<UpdateInfo|null>('check_update', {consent:true}),
  install: (onProgress:(value:UpdateProgress)=>void) => {
    const progress = new Channel<UpdateProgress>();
    progress.onmessage = onProgress;
    return invoke<void>('install_update', {consent:true,progress});
  },
};
