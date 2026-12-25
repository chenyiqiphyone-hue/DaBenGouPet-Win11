import './dogUi.css';
import {invoke} from '@tauri-apps/api/core';
import {listen} from '@tauri-apps/api/event';
import {decodeExpression} from './customExpression';
import {getCurrentWindow} from '@tauri-apps/api/window';
import {DogEngine} from './dogEngine';
import type {DogSettings} from './dogSettings';
const canvas=document.querySelector<HTMLCanvasElement>('#pet-canvas')!;
const engine=new DogEngine(canvas);
let settings:DogSettings;let dragging=false;
const cleanup:Array<()=>void>=[];
function apply(s:DogSettings){settings=s;engine.apply(s);}
type Input={kind:string;vk?:number};
async function start(){
 cleanup.push(await listen<DogSettings>('kuro-settings',e=>apply(e.payload)));
 cleanup.push(await listen('bigdumbdog-kiss',()=>engine.kissDog()));
 cleanup.push(await listen('bigdumbdog-jump',()=>engine.jumpDog()));
 cleanup.push(await listen<{bytes:number[]}>('bigdumbdog-expression',async e=>{ try { const clip=await decodeExpression(new Uint8Array(e.payload.bytes).buffer); if(clip)engine.playCustom(clip.frames,clip.times); } catch(err){ console.warn('expression decode failed',err); } }));
 cleanup.push(await listen<{relX:number;relY:number;insideWindow:boolean}>('kuro-cursor',e=>{
  engine.dogCursor(e.payload.relX,e.payload.relY,e.payload.insideWindow&&!dragging&&!settings?.listeningPaused);
 }));
 cleanup.push(await listen<Input>('kuro-input',e=>{
  if(settings?.listeningPaused)return;
  const p=e.payload;
  if(p.kind==='keyDown' && p.vk!==undefined)engine.key(p.vk);
 }));
 cleanup.push(await listen<boolean>('kuro-privacy',e=>engine.setPrivacyMode(e.payload)));
 apply(await invoke<DogSettings>('get_settings'));engine.start();
}
canvas.addEventListener('contextmenu',e=>{e.preventDefault();void invoke('open_context_menu');});
canvas.addEventListener('pointermove',e=>{
 const r=canvas.getBoundingClientRect();
 engine.dogCursor((e.clientX-r.left)/r.width,(e.clientY-r.top)/r.height,!dragging&&!settings?.listeningPaused,true);
});
canvas.addEventListener('mouseleave',()=>engine.dogCursor(0,0,false));
canvas.addEventListener('mousedown',async e=>{
 if(e.button!==0||dragging)return;dragging=true;
 try{await invoke('close_context_menu');await invoke('set_dragging',{dragging:true});
  if(!await invoke<boolean>('start_pet_drag'))await getCurrentWindow().startDragging();
 }finally{dragging=false;await invoke('set_dragging',{dragging:false});await invoke('save_window_pos');}
});
window.addEventListener('beforeunload',()=>{engine.stop();cleanup.forEach(f=>f());});
void start().catch(console.error);


