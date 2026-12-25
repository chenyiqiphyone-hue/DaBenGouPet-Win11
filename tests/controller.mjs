import fs from 'node:fs';import vm from 'node:vm';import {createRequire} from 'node:module';
const req=createRequire(new URL('../app/package.json',import.meta.url));const ts=req('typescript');
const source=fs.readFileSync('src/bigDumbDogRenderer.ts','utf8');
const clips=fs.readFileSync('src/dogClips.ts','utf8').replace('export const DOG_CLIPS','const DOG_CLIPS');
const part=source.slice(source.indexOf('type Pose='),source.indexOf('export class BigDumbDogRenderer')).replace(/^const urls=.*;\r?\n/m,'').replace('export class DogAnimationController','class DogAnimationController');
const code=ts.transpile(clips+'\n'+part+'\nglobalThis.Controller=DogAnimationController;', {target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None});
const context={performance:{now:()=>0}};vm.createContext(context);vm.runInContext(code,context);const C=context.Controller;const checks={};
function eq(name,v,w){if(v!==w)throw Error(`${name}: ${v} != ${w}`);checks[name]=v;}
const c=new C(0);c.configure(false,false,2,5,4,3,0);c.jump(100);c.jump(500);eq('manual-with-auto-off',c.select(100).pose,'jump');eq('configured-four-loops',c.select(2979).pose,'jump');eq('repeat-click-does-not-extend',c.select(2980).pose,'idle');
const p=new C(0);p.hover(true,1);p.key(10);p.jump(20);eq('manual-over-input',p.select(30).pose,'jump');eq('privacy-first',p.select(31,true).pose,'idle');p.kiss(200);eq('kiss-priority',p.select(201).pose,'kiss');p.jump(250);eq('no-queue-over-kiss',p.select(251).pose,'kiss');p.hover(false,300);eq('no-residual-jump',p.select(3980).pose,'idle');
const a=new C(0);a.configure(true,true,1,3,2,4,0);eq('auto-fires',a.select(60000).pose,'jump');eq('auto-ends',a.select(61440).pose,'idle');
const html=fs.readFileSync('menu.html','utf8');if(html.includes('你们的大笨狗'))throw Error('Subtitle remains');if(!html.includes('id="jump"')||!html.includes('id="kiss"'))throw Error('Buttons missing');
const menu=fs.readFileSync('src/menuMain.ts','utf8'),main=fs.readFileSync('src/main.ts','utf8'),rust=fs.readFileSync('src-tauri/src/lib.rs','utf8');if(!menu.includes("invoke('bigdumbdog_jump')")||!main.includes("listen('bigdumbdog-jump'")||!rust.includes('fn bigdumbdog_jump('))throw Error('Command chain missing');
console.log(JSON.stringify({method:'Node VM executes TypeScript-transpiled controller with real clip durations; static menu and command checks',checks,subtitleRemoved:true,commandChainPresent:true,browserScreenshot:'Not part of this unit check'},null,2));console.log('PASS',Object.keys(checks).length,'state checks and static UI/command checks');
const custom=new C(0);
custom.configure(false,false,1,1,2,1,0);
custom.setTimes('jump',[50,150]);custom.setTimes('kiss',[1000]);
custom.jump(0);
eq('first',custom.select(49).frame,0);
eq('second',custom.select(50).frame,1);
eq('loop',custom.select(200).frame,0);
eq('end',custom.select(400).pose,'idle');
custom.kiss(410);
eq('photo',custom.select(1409).pose,'kiss');
eq('photo-end',custom.select(1410).pose,'idle');
custom.hover(true,1420);
eq('keep-hover',custom.select(1500).pose,'hover');
custom.key(1501);
eq('keep-typing',custom.select(1502).pose,'typing');
console.log('PASS custom timings and retained actions');

const both = new C(0);
both.configure(true,true,1,1,1,1,0);
both.setTimes('kiss',[1000]);
both.setTimes('jump',[100,150]);
eq('waiting',both.select(59999).pose,'idle');
eq('same-deadline',both.select(60000).pose,'kiss');
eq('next-action',both.select(61000).pose,'jump');
eq('settled',both.select(61250).pose,'idle');
both.key(62000);
both.hover(true,62010);
eq('typing-before-hover',both.select(62219).pose,'typing');
eq('hover-after-typing',both.select(62220).pose,'hover');
both.clearActivity();
eq('pause-clears-activity',both.select(62221).pose,'idle');

const {createHash}=await import('node:crypto');
const bundle=createHash('sha256');
let count=0;
for(const [pose,frames] of Object.entries(vm.runInContext('DOG_CLIPS',context))){
  for(const {file,ms} of frames){
    const path='src/assets/bigdumbdog/clips/'+pose+'/'+file;
    const data=fs.readFileSync(path);
    if(ms<=0 || data.toString('hex',0,8)!=='89504e470d0a1a0a')throw Error(path);
    bundle.update(data);
    count++;
  }
}
// Hash the original PNG files in manifest order, including the idle image.
if(bundle.digest('hex')!=='622a4226bb0c866cdde039e34f2cace0acd5947f41971f987decd8172294ebb6')throw Error('Unexpected built-in PNG change');
console.log('PASS',Object.keys(checks).length,'state checks and',count,'PNG assets');
