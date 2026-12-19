// A small, deterministic packer for the provided TS controller and Three modules.
// TypeScript transpilation preserves the reference controller's own decisions.
import {createRequire} from 'node:module';
import * as fs from 'node:fs';
import * as path from 'node:path';
import {fileURLToPath} from 'node:url';
import {createHash} from 'node:crypto';
const require=createRequire(import.meta.url),engine=fileURLToPath(new URL('../',import.meta.url));
const work=path.resolve(engine);
const provided=path.resolve(work,'client/vendor/web-lol'),out=path.join(engine,'play');
const ts=require(path.join(engine,'.dev-deps/typescript-5.9.3/lib/typescript.js'));
fs.mkdirSync(out,{recursive:true});
function bundle(entries,external={}){
 const modules=new Map();
 const digest=createHash('sha256');
 function add(abs){
   if(modules.has(abs))return modules.get(abs).id;
   if(!abs.startsWith(work+path.sep))throw Error('Unexpected dependency path');
   const raw=fs.readFileSync(abs,'utf8');
   const id=modules.size,m={id,code:null};
   modules.set(abs,m);
   const label=path.relative(work,abs).replaceAll('\\','/');
   // Keep the original logical source name in the controller fingerprint.
   digest.update(label.replace('client/vendor/web-lol/', 'practice/web-lol-main/')).update(raw);
   if(abs.endsWith('.json')){m.code='module.exports={default:'+JSON.stringify(JSON.parse(raw))+'}';return id}
   // ESM initializes imports before top-level constants, even for imports
   // placed later in the text. Preserve that ordering when emitting CommonJS.
   const hoist=()=>node=>ts.factory.updateSourceFile(node,[
     ...node.statements.filter(ts.isImportDeclaration),...node.statements.filter(x=>!ts.isImportDeclaration(x))
   ]);
   const result=ts.transpileModule(raw,{fileName:abs,transformers:{before:[hoist]},compilerOptions:{
     module:ts.ModuleKind.CommonJS,target:ts.ScriptTarget.ES2022,allowJs:true,
     removeComments:true,sourceMap:false,importsNotUsedAsValues:ts.ImportsNotUsedAsValues.Remove,
   }});
   m.code=result.outputText.replace(/\brequire\(["']([^"']+)["']\)/g,(_match,key)=>{
      if(Object.hasOwn(external,key))return external[key];
      if(!key.startsWith('.'))throw Error(label+' imports '+key);
      const base=path.resolve(path.dirname(abs),key);
      const resolved=['','.ts','.js','.json','/index.ts'].map(s=>base+s).find(v=>fs.existsSync(v)&&fs.statSync(v).isFile());
      if(!resolved)throw Error('Cannot resolve '+key+' of '+label);
      return 'use('+add(resolved)+')'
   });
   if(m.code.includes('import.meta'))throw Error('import.meta requires explicit handling in '+label);
   return id;
 }
 const index=Object.entries(entries).map(([key,file])=>JSON.stringify(key)+':use('+add(file)+')');
 const lines=['(()=>{const modules=['];
 for(const {code} of modules.values())lines.push('function(module,exports,use){',code,'},');
 lines.push('],cache=[];function use(n){if(cache[n])return cache[n].exports;let m=cache[n]={exports:{}};modules[n](m,m.exports,use);return m.exports}',
   'return {'+index.join(',')+'}})()');
 const code=lines.join('\n'),hash=digest.digest('hex');
 console.log(modules.size,'modules',code.length,'chars',hash.slice(0,12));
 return {code,hash,modules:[...modules.keys()].map(n=>path.relative(work,n).replaceAll('\\','/'))}
}
const src=path.join(provided,'src');
const addons=path.join(engine,'.dev-deps/three-0.180.0/examples/jsm');
const three=bundle({loader:path.join(addons,'loaders/GLTFLoader.js'),skeleton:path.join(addons,'utils/SkeletonUtils.js')},{three:'globalThis.THREE'});
const core=fs.readFileSync(path.join(work,'client/vendor/three.cjs'),'utf8');
const license=fs.readFileSync(path.join(engine,'.dev-deps/three-0.180.0/LICENSE'),'utf8');
fs.writeFileSync(path.join(out,'three.js'),'/*\n'+license+'*/\n(function(exports){\n'+core+'\n})(globalThis.THREE={});\nglobalThis.ThreeRift='+three.code+';\n');
const modules=bundle({rules:path.join(src,'content/rules.ts'),lane:path.join(src,'simulation/lane-match.ts'),rift:path.join(src,'content/rift.ts'),nav:path.join(src,'simulation/navgrid.ts')});
fs.writeFileSync(path.join(out,'reference.js'),'globalThis.__SIMULATION_HASH__='+JSON.stringify(modules.hash)+';globalThis.RiftReference='+modules.code+';\n');
fs.writeFileSync(path.join(out,'modules.json'),JSON.stringify({reference:modules.hash,paths:modules.modules,three:three.hash},null,2)+'\n');
