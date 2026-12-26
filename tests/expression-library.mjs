import fs from 'node:fs';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const dir = path.join(root, '我的表情', '素材库');
const files = fs.readdirSync(dir).filter(f => f.toLowerCase().endsWith('.gif')).sort((a,b)=>a.localeCompare(b,'zh-CN'));
if (files.length !== 95) throw new Error(`expected 95 GIF files, got ${files.length}`);
if (!fs.existsSync(path.join(root,'我的表情','kiss.gif'))) throw new Error('missing 我的表情/kiss.gif');
if (!fs.existsSync(path.join(root,'我的表情','jump.gif'))) throw new Error('missing 我的表情/jump.gif');
const source = fs.readFileSync(path.join(root,'app','src','expressionLibrary.ts'),'utf8');
for (const file of files) {
  const name = path.basename(file,'.gif');
  if (!source.includes(JSON.stringify(name))) throw new Error(`missing expression mapping: ${name}`);
}
if (/EXPRESSIONS?\s*=.*\.gif/.test(source)) throw new Error('expression titles must not include .gif');
console.log(`expression test passed: ${files.length} GIF files and mappings verified`);


