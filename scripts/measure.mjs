// Measures a locally built macOS app only. No network or settings changes.
import { spawn, execFileSync } from 'node:child_process';
import { performance } from 'node:perf_hooks';
const executable=process.argv[2];
if (!executable) throw new Error('Usage: node scripts/measure.mjs /absolute/path/to/quantum-check');
const results=[];
for(let i=0;i<3;i++) {
  const start=performance.now();
  const child=spawn(executable,[],{env:{...process.env,QUANTUM_CHECK_MEASURE:'1'},stdio:['ignore','pipe','pipe']});
  try {
    const ready=await new Promise((resolve,reject)=>{
      let out='';const timer=setTimeout(()=>reject(new Error('UI readiness timeout')),15000);
      child.stdout.on('data',chunk=>{out+=chunk.toString();const match=out.match(/QUANTUM_CHECK_UI_READY (\d+)/);if(match){clearTimeout(timer);resolve({rustToUiMs:Number(match[1]),spawnToUiMs:Number((performance.now()-start).toFixed(1))});}});
      child.on('error',e=>{clearTimeout(timer);reject(e);});
      child.on('exit',code=>{clearTimeout(timer);reject(new Error(`App exited before UI ready: ${code}`));});
    });
    await new Promise(resolve=>setTimeout(resolve,1000));
    const rows=execFileSync('/bin/ps',['-axo','pid=,ppid=,rss=,comm='],{encoding:'utf8'}).trim().split('\n').map(line=>{const m=line.trim().match(/^(\d+)\s+(\d+)\s+(\d+)\s+(.*)$/);return m?{pid:+m[1],ppid:+m[2],rssKiB:+m[3],name:m[4]}:undefined;}).filter(Boolean);
    const main=rows.find(r=>r.pid===child.pid);
    // WebKit helpers may be reparented to launchd; main RSS is explicitly NOT total WebView RSS.
    results.push({...ready,mainRssKiB:main?.rssKiB});
  } finally {
    child.kill('SIGTERM');
    await new Promise(resolve=>child.once('exit',resolve));
  }
}
console.log(JSON.stringify({date:new Date().toISOString(),runs:results,scope:'warm launch; spawn to first rendered frontend IPC; main-process RSS only; excludes WebKit helpers'},null,2));
