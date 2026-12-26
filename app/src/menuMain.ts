import './dogUi.css';
import {invoke} from '@tauri-apps/api/core';
import {listen,emit} from '@tauri-apps/api/event';
import {EXPRESSION_NAMES} from './expressionLibrary';
import type {DogSettings} from './dogSettings';
let settings:DogSettings;let busy=false;
const status=document.querySelector('#status')!;const expressionList=document.querySelector<HTMLDivElement>('#expression-list')!;
for(const name of EXPRESSION_NAMES){ const button=document.createElement('button'); button.type='button'; button.textContent=name; button.title='播放'+name; button.addEventListener('click',async()=>{ status.textContent='正在播放：'+name; try { const data=await invoke<ArrayBuffer>('custom_expression',{action:name}); const bytes=Array.from(new Uint8Array(data)); await emit('bigdumbdog-expression',{bytes}); status.textContent='已播放：'+name; } catch { status.textContent='表情播放失败'; } }); expressionList.appendChild(button); }
const scale=document.querySelector<HTMLInputElement>('#scale')!;
const fields=['alwaysOnTop','clickThroughLocked','occasionalJump','occasionalKiss','autostart','listeningPaused'] as const;
const intervals=['jumpIntervalMinutes','kissIntervalMinutes','jumpRepeats','kissRepeats'] as const;
function render(){
 scale.value=String(Math.round(settings.scale*420));
 document.querySelector('output')!.textContent=`${Math.round(settings.scale*420)} px`;
 for(const key of fields)document.querySelector<HTMLInputElement>(`#${key}`)!.checked=settings[key];
 for(const key of intervals)document.querySelector<HTMLInputElement>(`#${key}`)!.value=String(settings[key]);
 document.querySelector<HTMLInputElement>('#jumpIntervalMinutes')!.disabled=!settings.occasionalJump;
 document.querySelector<HTMLInputElement>('#kissIntervalMinutes')!.disabled=!settings.occasionalKiss;
 document.querySelector<HTMLInputElement>('#jumpRepeats')!.disabled=!settings.occasionalJump;
 document.querySelector<HTMLInputElement>('#kissRepeats')!.disabled=!settings.occasionalKiss;
}
async function save(patch:Partial<DogSettings>){
 if(busy)return;busy=true;
 document.querySelectorAll<HTMLInputElement>('input').forEach(e=>e.disabled=true);
 try{settings=await invoke<DogSettings>('update_settings',{patch:{...settings,...patch}});render();status.textContent='设置会自动保存';}
 catch{status.textContent='保存失败，请重试';render();}
 finally{busy=false;document.querySelectorAll<HTMLInputElement>('input').forEach(e=>e.disabled=false);render();}
}
scale.addEventListener('input',()=>{document.querySelector('output')!.textContent=`${scale.value} px`;});
scale.addEventListener('change',()=>void save({scale:Number(scale.value)/420}));
for(const key of fields)document.querySelector<HTMLInputElement>(`#${key}`)!.addEventListener('change',e=>void save({[key]:(e.target as HTMLInputElement).checked}));
document.querySelector('#close')!.addEventListener('click',()=>void invoke('close_context_menu'));
for(const key of intervals)document.querySelector<HTMLInputElement>(`#${key}`)!.addEventListener('change',e=>{
 const field=e.target as HTMLInputElement;const value=field.valueAsNumber;
 const max=key.endsWith('Repeats')?10:1440;
 if(!Number.isInteger(value)||value<1||value>max){status.textContent=`请输入 1–${max} 的整数`;return;}
 if(value===settings[key])return;
 void save({[key]:value});
});
document.querySelector('#kiss')!.addEventListener('click',()=>void invoke('bigdumbdog_kiss'));
document.querySelector('#jump')!.addEventListener('click',()=>void invoke('bigdumbdog_jump'));
document.querySelector('#reset')!.addEventListener('click',()=>void invoke('reset_position'));
document.querySelector('#quit')!.addEventListener('click',()=>void invoke('quit_app'));
document.addEventListener('keydown',e=>{if(e.key==='Escape')void invoke('close_context_menu');});
async function start(){
 await listen<DogSettings>('kuro-settings',e=>{settings=e.payload;render();});
 settings=await invoke<DogSettings>('get_settings');render();
}
void start().catch(()=>{status.textContent='暂时无法读取设置';});


