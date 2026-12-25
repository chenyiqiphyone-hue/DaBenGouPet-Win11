import {customExpression} from './customExpression';
import {DOG_CLIPS} from './dogClips';
type Pose=keyof typeof DOG_CLIPS;
const urls=import.meta.glob('./assets/bigdumbdog/clips/*/*.png',{eager:true,query:'?url',import:'default'}) as Record<string,string>;
/** One monotonic clock; no intervals, accumulated effect queues or event histories. */
export class DogAnimationController {
 private times: Partial<Record<Pose,number[]>>={};
 setTimes(pose:'jump'|'kiss',ms:number[]){this.times[pose]=ms;}
 private duration(pose:Pose){
  return this.times[pose]?.reduce((a,b)=>a+b,0) ?? DOG_CLIPS[pose].reduce((n,f)=>n+f.ms,0);
 }
 private indexAt(pose:Pose,elapsed:number){
  let t=Math.max(0,elapsed)%this.duration(pose);
  const times=this.times[pose];
  for(let i=0;i<(times??DOG_CLIPS[pose]).length;i++){
   t-=times?times[i]:DOG_CLIPS[pose][i].ms;
   if(t<0)return i;
  }
  return 0;
 }
 private lastKey=-Infinity;private typingStart=0;
 private hovered=false;private hoverStart=0;
 private kissStart=-Infinity;private kissManual=false;private jumpStart=-Infinity;private jumpManual=false;
 private jumpEnabled=true;private kissEnabled=true;
 private jumpMs=120000;private kissMs=300000;
 private jumpRepeats=3;private kissRepeats=3;
 private nextJump:number;private nextKiss:number;
 constructor(now=performance.now()){this.nextJump=now+120000;this.nextKiss=now+300000;}
 configure(jump:boolean,kiss:boolean,jumpMinutes=2,kissMinutes=5,jumpRepeats=3,kissRepeats=3,now=performance.now()){
  const minutes=(v:number,fallback:number)=>Number.isFinite(v)?Math.min(1440,Math.max(1,Math.round(v))):fallback;
  const jumpMs=minutes(jumpMinutes,2)*60000,kissMs=minutes(kissMinutes,5)*60000;
  if(jump!==this.jumpEnabled||jumpMs!==this.jumpMs){this.nextJump=now+jumpMs;if(!jump&&!this.jumpManual)this.jumpStart=-Infinity;}
  if(kiss!==this.kissEnabled||kissMs!==this.kissMs){this.nextKiss=now+kissMs;if(!kiss&&!this.kissManual)this.kissStart=-Infinity;}
  this.jumpMs=jumpMs;this.kissMs=kissMs;
  const repeats=(v:number)=>Number.isFinite(v)?Math.min(10,Math.max(1,Math.round(v))):3;
  this.jumpRepeats=repeats(jumpRepeats);this.kissRepeats=repeats(kissRepeats);
  this.jumpEnabled=jump;this.kissEnabled=kiss;
 }
 key(now:number){if(now-this.lastKey>220)this.typingStart=now;this.lastKey=now;}
 hover(value:boolean,now:number){if(value&&!this.hovered)this.hoverStart=now;this.hovered=value;}
 kiss(now:number){if(now-this.kissStart<this.duration('kiss')*this.kissRepeats)return;this.jumpStart=-Infinity;this.jumpManual=false;this.kissStart=now;this.kissManual=true;this.nextKiss=now+this.kissMs;}
 jump(now:number){
  if((this.kissManual&&now-this.kissStart<this.duration('kiss')*this.kissRepeats)||now-this.jumpStart<this.duration('jump')*this.jumpRepeats)return;
  this.kissStart=-Infinity;this.kissManual=false;this.jumpStart=now;this.jumpManual=true;this.nextJump=now+this.jumpMs;
 }
 clearActivity(){this.lastKey=-Infinity;this.hovered=false;}
 select(now:number,privacy=false):{pose:Pose;frame:number}{
  if(privacy)return {pose:'idle',frame:0};
  if(this.kissManual&&now-this.kissStart<this.duration('kiss')*this.kissRepeats)return {pose:'kiss',frame:this.indexAt('kiss',now-this.kissStart)};
  if(this.jumpManual&&now-this.jumpStart<this.duration('jump')*this.jumpRepeats)return {pose:'jump',frame:this.indexAt('jump',now-this.jumpStart)};
  if(now-this.lastKey<220)return {pose:'typing',frame:this.indexAt('typing',now-this.typingStart)};
  if(this.hovered)return {pose:'hover',frame:this.indexAt('hover',Math.min(now-this.hoverStart,400))};
  if(now-this.kissStart<this.duration('kiss')*this.kissRepeats)return {pose:'kiss',frame:this.indexAt('kiss',now-this.kissStart)};
  if(now-this.jumpStart<this.duration('jump')*this.jumpRepeats)return {pose:'jump',frame:this.indexAt('jump',now-this.jumpStart)};
  if(this.kissEnabled&&now>=this.nextKiss){this.kissStart=now;this.kissManual=false;this.nextKiss=now+this.kissMs;return {pose:'kiss',frame:0};}
  if(this.jumpEnabled&&now>=this.nextJump){this.jumpStart=now;this.jumpManual=false;this.nextJump=now+this.jumpMs;return {pose:'jump',frame:0};}
  return {pose:'idle',frame:0};
 }
}
export class BigDumbDogRenderer {
 readonly controller=new DogAnimationController();
 readonly ready:Promise<void>;
 private images={} as Record<Pose,CanvasImageSource[]>;private loaded=false; private customFrames:CanvasImageSource[]=[]; private customTimes:number[]=[]; private customStart=-Infinity;
 constructor(){
  const pending:Promise<void>[]=[];
  for(const pose of Object.keys(DOG_CLIPS) as Pose[]){this.images[pose]=DOG_CLIPS[pose].map(f=>{const i=new Image();i.src=urls[`./assets/bigdumbdog/clips/${pose}/${f.file}`];pending.push(i.decode());return i;});}
  for(const pose of ['jump','kiss'] as const){
   pending.push(customExpression(pose).then(clip=>{
    if(!clip)return;
    this.images[pose]=clip.frames;
    this.controller.setTimes(pose,clip.times);
   }));
  }
  this.ready=Promise.all(pending).then(()=>{this.loaded=true;});
 }
 playCustom(frames:CanvasImageSource[], times:number[]) { this.customFrames=frames; this.customTimes=times; this.customStart=performance.now(); }
 frame(now:number, privacy:boolean) {
  if(!this.loaded) return;
  const total=this.customTimes.reduce((a,b)=>a+b,0);
  if(this.customFrames.length && now-this.customStart<total){ let t=now-this.customStart; let i=0; while(i<this.customTimes.length-1 && t>=this.customTimes[i]){t-=this.customTimes[i];i++;} return this.customFrames[i]; }
  const {pose,frame}=this.controller.select(now,privacy);
  return this.images[pose][frame];
 }
}
