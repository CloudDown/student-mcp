// Node-only state/markup checks. No browser, local installation or credential is used.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import vm from 'node:vm';

const source=readFileSync(new URL('../src/resources/web/app.js',import.meta.url),'utf8');
new vm.Script(source); // Check the entire embedded script, including startup.
const listeners=new Map(),requests=[];
const node={hidden:true,dataset:{},classList:{add(){},remove(){},toggle(){}},setAttribute(){},removeAttribute(){},focus(){},addEventListener(){},querySelector(){return node},querySelectorAll(){return []}};
const apps=[
 {assistant:'opencode',name:'OpenCode',detected:true,configured:false,reload:'automatic'},
 {assistant:'cursor',name:'Cursor',detected:true,configured:false,reload:'restart'},
 {assistant:'grok-build',name:'Grok Build',detected:true,configured:false,reload:'restart'},
 {assistant:'omp',name:'Oh My Pi',detected:false,configured:false,reload:'mcp'},
];
let scanError=false,setupError=false,releaseSetup=null;
const response=(ok,value)=>({ok,text:async()=>JSON.stringify(value)});
const context=vm.createContext({
 document:{documentElement:{},body:node,getElementById:()=>node,querySelector:()=>null,querySelectorAll:()=>[],addEventListener:(type,fn)=>{if(!listeners.has(type))listeners.set(type,[]);listeners.get(type).push(fn)}},
 window:{addEventListener(){}},location:{hash:'#fixture',pathname:'/'},history:{replaceState(){}},
 sessionStorage:{getItem(){return null},setItem(){}},localStorage:{getItem(){return 'fr'},setItem(){}},navigator:{language:'fr'},setTimeout,clearTimeout,
 fetch:async(path,options)=>{
  const body=options.body?JSON.parse(options.body):null;requests.push({path,body});
   if(path==='/assistants')return response(!scanError,scanError?{error:'Fixture scan failed'}:{assistants:structuredClone(apps)});
  assert.equal(path,'/action');assert.equal(body.action,'assistant_setup');
  if(releaseSetup)await new Promise(resolve=>{releaseSetup=resolve});
  const app=apps.find(app=>app.assistant===body.assistant);
   return response(!setupError,setupError?{error:'Fixture config refused'}:{...app,configured:true});
 },
});
vm.runInContext(source.slice(0,source.lastIndexOf('refresh();const timer='))+`
 render=()=>{};
 globalThis.fixture={state,localAssistants,assistantJourney,openAssistant,assistantScreen,scanAssistants,preloadAssistants,configureAssistant};
`,context);
const ui=context.fixture;
async function click(attribute,value=''){
 const key=attribute.replace(/-([a-z])/g,(_,c)=>c.toUpperCase());
 const target={id:'',dataset:{[key]:value},closest(selector){return selector.split(',').some(s=>s.trim()===`[data-${attribute}]`)?this:null}};
 for(const handler of listeners.get('click'))await handler({target});
}

await ui.openAssistant('grok');
assert.equal(requests.length,0,'Opening a web guide must not scan or write');
assert.match(ui.assistantScreen(),/data-assistant-mode="web" aria-pressed="true"/);
assert.doesNotMatch(ui.assistantScreen(),/data-local-assistant|data-assistant-setup/);
const preload=ui.preloadAssistants();
assert.equal(ui.localAssistants.scanning,false,'Background preload never shows the scan animation');
assert.deepEqual(requests,[{path:'/assistants',body:null}]);
await preload;
assert.equal(ui.localAssistants.items.length,apps.length);
ui.assistantJourney.step=1;
await click('assistant-mode','local');
assert.equal(requests.length,1,'Preloaded apps open without a second scan');
assert.equal(ui.assistantJourney.step,1,'Local setup must preserve the web step');
let rendered=ui.assistantScreen();
assert.doesNotMatch(rendered,/assistant-workspace/i);
assert.match(rendered,/data-local-assistant="cursor"/);
assert.match(rendered,/data-local-assistant="grok-build"/);
assert.match(rendered,/<button class="local-app-card" data-local-assistant="omp"[^>]*disabled/,'An undetected app stays visible but cannot be configured');
assert.match(rendered,/Applications non détectées \(1\)/);
await click('local-assistant','cursor');
assert.equal(requests.length,1,'Selecting an app must not write before confirmation');
assert.match(ui.assistantScreen(),/data-assistant-confirm="cursor"/);
await click('assistant-cancel');
assert.equal(requests.length,1);
await click('local-assistant','opencode');
releaseSetup=true;
const setup=ui.configureAssistant('opencode');
await ui.configureAssistant('opencode');
assert.equal(requests.filter(r=>r.path==='/action').length,1,'Double-clicking must never replay setup');
assert.match(ui.assistantScreen(),/Connecting…|Connexion…/);
releaseSetup();releaseSetup=null;await setup;
assert.equal(ui.state.assistantStatus.configured,true);
assert.match(ui.assistantScreen(),/data-assistant-remove="opencode"/);
assert.equal(ui.localAssistants.items.find(app=>app.assistant==='cursor').configured,false);
await click('assistant-cancel');
setupError=true;
await click('local-assistant','grok-build');
await click('assistant-confirm','grok-build');
assert.equal(ui.state.assistantStatus.configured,false);
assert.equal(ui.state.notice.text,'Fixture config refused');
assert.match(ui.assistantScreen(),/data-assistant-confirm="grok-build"/,'A failed setup can be retried');
await click('assistant-mode','web');
assert.equal(ui.assistantJourney.step,1);
assert.match(ui.assistantScreen(),/assistant-workspace/);
scanError=true;await click('assistant-mode','local');await ui.scanAssistants();
assert.equal(ui.localAssistants.scanning,false);
assert.match(ui.assistantScreen(),/role="alert">Fixture scan failed/);
scanError=false;
const scanStart=Date.now(),quickScan=ui.scanAssistants();
await new Promise(resolve=>setTimeout(resolve,60));
assert.equal(ui.localAssistants.scanning,true,'Fast local scans keep their loading state visible');
await quickScan;
assert.ok(Date.now()-scanStart>=850,'Scan feedback completes one visible rotation');
const newlyInstalled=apps.find(app=>app.assistant==='opencode');
newlyInstalled.detected=false;
await ui.scanAssistants();
assert.match(ui.assistantScreen(),/<button class="local-app-card" data-local-assistant="opencode"[^>]*disabled/);
newlyInstalled.detected=true;
const scansBefore=requests.filter(request=>request.path==='/assistants').length;
await click('assistant-scan');
assert.equal(requests.filter(request=>request.path==='/assistants').length,scansBefore+1,'Scan again must request a fresh scan');
assert.doesNotMatch(ui.assistantScreen(),/<button[^>]*data-local-assistant="opencode"[^>]*disabled/);
apps.forEach(app=>{app.detected=false});await ui.scanAssistants();
const empty=ui.assistantScreen();
assert.match(empty,/Aucune application locale compatible/);
assert.equal((empty.match(/data-local-assistant=/g)||[]).length,apps.length,'Missing apps stay in the dimmed gallery');
assert.equal((empty.match(/disabled>/g)||[]).length,apps.length,'Every undetected card is disabled');
assert.equal(empty.includes('data-assistant-confirm'),false,'No confirmation panel without a detected app');
console.log('Local assistants passed: separate web/local views, read-only scan, selection/confirmation, duplicate-click protection, native setup status, errors, retry and empty state.');
