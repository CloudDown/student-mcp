// Fixture-only setup checks. No school, assistant account or real secret is used.
// PLAYWRIGHT_MODULE / STUDENT_MCP_BROWSER select existing development installations.
// STUDENT_MCP_GUIDE_SCREENS optionally saves screenshots for visual review.
import {readFileSync,mkdirSync} from 'node:fs';
import {pathToFileURL} from 'node:url';
import {join} from 'node:path';
import assert from 'node:assert/strict';
const loaded=await import(process.env.PLAYWRIGHT_MODULE?pathToFileURL(process.env.PLAYWRIGHT_MODULE).href:'playwright');
const chromium=loaded.chromium||loaded.default?.chromium;
const browser=await chromium.launch({headless:true,executablePath:process.env.STUDENT_MCP_BROWSER});
const shots=process.env.STUDENT_MCP_GUIDE_SCREENS;
if(shots)mkdirSync(shots,{recursive:true});
const html=readFileSync(new URL('../src/resources/web/index.html',import.meta.url),'utf8');
const css=readFileSync(new URL('../src/resources/web/app.css',import.meta.url),'utf8');
const js=readFileSync(new URL('../src/resources/web/app.js',import.meta.url),'utf8');
const assetNames={moodle:'moodle-icon',omnivox:'omnivox-icon',brightspace:'brightspace-icon',canvas:'canvas-icon',ecoledirecte:'ecoledirecte-icon',pronote:'pronote-icon',grok:'grok-icon',claude:'claude-icon',chatgpt:'chatgpt-icon',gemini:'gemini-icon','app-icon':'app-icon-64'};
const fixture={accounts:[
 {id:'fixture',service:'moodle',url:'https://school.example',enabled:true},
 {id:'paused',service:'omnivox',url:'https://college.example',enabled:false},
],tunnel:'Ready(fixture)',local:true,public:true,autostart:false,link:'https://student.example/mcp/EXAMPLE-NOT-A-REAL-SECRET',local_link:'http://127.0.0.1:3000/mcp/EXAMPLE'};
try{
 const context=await browser.newContext({viewport:{width:1440,height:1000}});
 await context.addInitScript(()=>{
  localStorage.setItem('student-mcp.language','fr');
  Object.defineProperty(navigator,'clipboard',{value:{writeText:async value=>{window.fixtureCopied=value}}});
 });
 const page=await context.newPage(),errors=[],actions=[],requests=[];
 page.on('pageerror',error=>errors.push(error.message));
 await page.route('http://student.test/**',async route=>{
  const path=new URL(route.request().url()).pathname;requests.push(path);
  if(path==='/')return route.fulfill({contentType:'text/html',body:html});
  if(path==='/app.css')return route.fulfill({contentType:'text/css',body:css});
  if(path==='/app.js')return route.fulfill({contentType:'text/javascript',body:js});
  if(path==='/state')return route.fulfill({json:fixture});
   if(path==='/update')return route.fulfill({json:{available:false,current:'0.8.1'}});
  if(path.startsWith('/assets/')){
   const file=path.split('/').at(-1),name=file.replace(/\.png$/,'');
    if(assetNames[name])return route.fulfill({contentType:'image/png',body:readFileSync(new URL(`../src/resources/assets/${assetNames[name]}.png`,import.meta.url))});
    if(['local-opencode','local-omp','local-pi'].includes(name))return route.fulfill({contentType:'image/png',body:readFileSync(new URL('../src/resources/assets/'+file,import.meta.url))});
   if(['livres.webp','crayon.webp'].includes(file))return route.fulfill({contentType:'image/webp',body:readFileSync(new URL('../src/resources/assets/'+file,import.meta.url))});
   if(/^banner-(moodle|brightspace|omnivox|canvas|ecoledirecte|pronote)\.webp$/.test(file))return route.fulfill({contentType:'image/webp',body:readFileSync(new URL('../src/resources/assets/'+file,import.meta.url))});
   if(path.startsWith('/assets/tuto/')){
    const face=file.replace('.webp','-256.webp');
    return route.fulfill({contentType:'image/webp',body:readFileSync(new URL('../src/resources/assets/tuto/'+face,import.meta.url))});
   }
    if(/^guide-(chatgpt|claude|grok|gemini)-(menu|form|chat)\.(mp4|png)$/.test(file))return route.fulfill({contentType:file.endsWith('.mp4')?'video/mp4':'image/png',body:readFileSync(new URL('../src/resources/assets/guides/'+file,import.meta.url))});
  }
   if(['/assistant/others','/assistant/grok','/assistant/chatgpt'].includes(path))throw Error('Web-only guides must not call a local setup endpoint');
   if(path==='/assistants')return route.fulfill({json:{assistants:[{assistant:'claude',name:'Claude Desktop',detected:true,configured:false,reload:'restart'},{assistant:'opencode',name:'OpenCode',detected:true,configured:false,reload:'automatic'},{assistant:'omp',name:'Oh My Pi',detected:false,configured:false}]}});
   if(path.startsWith('/assistant/'))throw Error('Web guides must not scan individual local assistants');
  if(path==='/action'){
   const action=route.request().postDataJSON();actions.push(action);
   if(action.action==='onboarding'){
    fixture.onboarding=action.progress;
    return route.fulfill({json:{onboarding:fixture.onboarding}});
   }
   if(action.action==='links'){
    fixture.public=action.public;
    fixture.tunnel=action.public?'Ready(fixture)':'Stopped';
   }
   if(action.action==='assistant_setup')return route.fulfill({json:{assistant:action.assistant,detected:true,configured:true,reload:action.assistant==='opencode'?'automatic':'restart'}});
   return route.fulfill({json:{}});
  }
  return route.fulfill({status:404,body:''});
 });
  const snapshot=async name=>{if(shots){await page.locator('img').evaluateAll(images=>Promise.all(images.map(img=>{img.loading='eager';return img.decode().catch(()=>{})})));await page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve))));await page.screenshot({path:join(shots,name+'.png'),fullPage:true})}};
 const noOverflow=async()=>assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+1),'Page overflows horizontally');
 const noPageScroll=async label=>{const overflow=await page.evaluate(()=>Math.max(0,document.documentElement.scrollHeight-innerHeight));assert.ok(overflow<=1,`${label} must fit without page scroll (${overflow}px overflow)`)};
  const verticallyCentered=async label=>{const gaps=await page.evaluate(()=>{const screen=document.querySelector('.screen').getBoundingClientRect(),section=document.querySelector('.screen>section').getBoundingClientRect();return {above:section.top-screen.top,below:screen.bottom-section.bottom}});assert.ok(Math.abs(gaps.above-gaps.below)<=1,`${label} must stay vertically centered when it fits (${gaps.above}px above, ${gaps.below}px below)`)};
  const assistantHeader=()=>page.evaluate(()=>{
   const geometry=selector=>{
    const node=document.querySelector(selector),{x,y,width,height}=node.getBoundingClientRect();
    const {borderRadius,padding,fontSize}=getComputedStyle(node);
    return {x,y,width,height,borderRadius,padding,fontSize};
   };
   return ['.assistant-heading .back','.assistant-heading h1','.assistant-modes','[data-assistant-mode="web"]','[data-assistant-mode="local"]'].map(geometry);
  });
 const openGeneral=()=>page.locator('[data-assistant-choose]').click();
 const home=()=>page.getByRole('button',{name:'Retour aux services',exact:true}).click();
 await page.goto('http://student.test/#fixture-only');
 await page.locator('.assistant-entry').waitFor();
 assert.equal(await page.locator('#personal-label').innerText(),'Consignes personnelles');
 assert.equal(await page.locator('#personal-summary').innerText(),'Pour tes assistants');
 assert.equal(await page.locator('#personal-hint').count(),0);
 assert.doesNotMatch(await page.locator('.home-coach').innerText(),/Étape \d sur 3/,'A ready link alone is not a successful first question');
 assert.match(await page.locator('.coach-face img').getAttribute('src'),/milo-clin-doeil/);
 assert.deepEqual(await page.locator('.tile-status').allTextContents(),['Actif','En pause','Connecter','Connecter','Connecter','Connecter']);
 assert.equal(await page.locator('.tile .dot,.tile .status-dot').count(),0);
 for(const theme of ['light','dark']){
  if(theme==='dark'){await page.locator('#settings-button').click();await page.locator('#theme-toggle').click();await page.keyboard.press('Escape')}
  await page.locator('.tile').evaluateAll(tiles=>Promise.all(tiles.flatMap(tile=>tile.getAnimations().map(anim=>anim.finished))));
  const [active,paused,free]=await page.locator('.tile').evaluateAll(tiles=>tiles.map(tile=>getComputedStyle(tile).backgroundColor));
  assert.equal(new Set([active,paused,free]).size,3);
  const [r,g,b]=active.match(/\d+/g).map(Number);
  assert.ok(g>r&&g>b,'An active service has a green fill in both themes');
 }
 await page.locator('#settings-button').click();await page.locator('#theme-toggle').click();await page.keyboard.press('Escape');
 assert.equal(await page.locator('.ai').count(),0,'Assistant choices must not be on the home screen');
 for(const size of [1440,768,390,320]){
  await page.setViewportSize({width:size,height:1000});
  await page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve))));
  const branching=await page.evaluate(()=>{
   const branches=[...document.querySelectorAll('[data-map-assistant]')];
   const root=document.querySelector('.mind-map').getBoundingClientRect(),link=document.querySelector('.link-card').getBoundingClientRect();
   return {count:branches.length,trunk:!!document.querySelector('[data-map-trunk]'),
    attached:branches.every(branch=>{const from=branch.getPointAtLength(0),to=branch.getPointAtLength(branch.getTotalLength()),button=document.querySelector('.assistant-entry').getBoundingClientRect();return Math.abs(from.x-(link.left-root.left+link.width/2))<1&&Math.abs(from.y-(link.bottom-root.top))<1&&Math.abs(to.x-(button.left-root.left+button.width/2))<1&&Math.abs(to.y-(button.top-root.top))<1&&!branch.hasAttribute('marker-end')})};
  });
  assert.deepEqual(branching,{count:1,trunk:false,attached:true},'Home must have one arrow to a single assistant button');
  const serviceBranches=await page.locator('.map-branch:not([data-map-assistant])').evaluateAll(paths=>paths.map(path=>({
   pathLength:path.getAttribute('pathLength'), dash:getComputedStyle(path).strokeDasharray,
  })));
  assert.deepEqual(serviceBranches,[
   {pathLength:null,dash:'0.01px, 7px'},
   {pathLength:'100',dash:'44px, 12px, 44px, 100px'},
   {pathLength:null,dash:'none'},
   {pathLength:null,dash:'none'},
   {pathLength:null,dash:'none'},
   {pathLength:null,dash:'none'},
  ],'Enabled services are dotted, disabled services have one central break, and unconnected services are solid');
  await noOverflow();
  const box=await page.locator('.assistant-entry').boundingBox();assert.ok(box.width>=44&&box.height>=44);
  await snapshot('home-'+size);
 }
 for(const [target,url] of [['home',fixture.link],['local',fixture.local_link],['public',fixture.link]]){
  if(target==='local')await page.locator('.link-open').click();
  const copy=page.locator(`[data-copy="${target}"]`);
  const width=await copy.evaluate(el=>el.offsetWidth);
  assert.equal(await copy.locator('.copy-success').isHidden(),true);
  await copy.click();
  assert.equal(await page.evaluate(()=>window.fixtureCopied),url);
  await copy.locator('.copy-success').waitFor({state:'visible'});
  assert.equal(await copy.locator('.copy-state:not(.copy-success)').isHidden(),true);
  assert.equal(await copy.evaluate(el=>el.offsetWidth),width,'Copy feedback must not resize the button');
 }
 await home();
 await openGeneral();
  assert.equal(await page.locator('.assistant-picker,.assistant-choice-map').count(),0,'There must be no intermediate choice page');
  assert.equal(await page.locator('.assistant-switcher button').count(),4);
   assert.equal(await page.locator('.assistant-switcher [aria-pressed="true"]').getAttribute('data-assistant'),'chatgpt');
   assert.equal(await page.locator('[data-assistant="others"]').count(),0,'The general MCP guide must be removed');
    assert.equal(await page.locator('.video-steps button').count(),2,'The video guide has previous/next controls');
    for(const arrow of await page.locator('.video-steps button').all()){
     const size=await arrow.boundingBox();
     assert.ok(size.width>=44&&size.height>=44,'Guide controls keep the shared touch target');
     assert.equal(await arrow.locator('svg').count(),1,'Guide controls use the shared navigation icon');
    }
    assert.equal(await page.locator('[data-guide-next] svg').evaluate(svg=>getComputedStyle(svg).rotate),'180deg');
    assert.equal(await page.locator('.video-steps span').innerText(),'1 / 3');
    assert.equal(await page.locator('.guide-shot source').getAttribute('src'),'/assets/guide-chatgpt-menu.mp4');
   assert.equal(requests.filter(path=>path.startsWith('/assistant/')).length,0,'ChatGPT must not detect or configure a local assistant');
  for(const width of [1440,768,390,320]){await page.setViewportSize({width,height:1000});await noOverflow();await noPageScroll(`web guide at ${width}×1000`);await verticallyCentered(`web guide at ${width}×1000`);for(const button of await page.locator('.assistant-switcher button').all()){const box=await button.boundingBox();assert.ok(box.width>=44&&box.height>=44)}await snapshot('general-default-'+width)}
  const knownSizes=[[1920,1080],[1600,900],[1440,900],[1440,800],[1366,768],[1280,720],[1024,768],[1024,600],[800,600],[768,1024],[768,800],[390,844],[375,667],[320,568]];
  for(const [width,height] of knownSizes){
   await page.setViewportSize({width,height});
   for(const step of [0,1,2]){
    await page.evaluate(step=>{assistantJourney.step=step;render()},step);
    await noPageScroll(`web guide at ${width}×${height}, step ${step+1}`);
    await verticallyCentered(`web guide at ${width}×${height}, step ${step+1}`);
   }
  }
 // A finished recording advances to the next part and wraps from the third back to the first.
 await page.evaluate(()=>{assistantJourney.step=0;render()});
 await page.locator('video[data-guide-video="guide-chatgpt-menu"]').waitFor();
 await page.locator('video[data-guide-video]').dispatchEvent('ended');
 await page.locator('.guide-capture.is-leaving').waitFor();
 assert.ok(await page.locator('.guide-capture').evaluate(el=>parseFloat(getComputedStyle(el).transitionDuration)>0),'Guide changes fade instead of cutting');
 await page.locator('video[data-guide-video="guide-chatgpt-form"]').waitFor();
 assert.match(await page.locator('.video-steps').innerText(),/2 \/ 3/);
 await page.evaluate(()=>{assistantJourney.step=2;render()});
 await page.locator('video[data-guide-video="guide-chatgpt-chat"]').waitFor();
 await page.locator('video[data-guide-video]').dispatchEvent('ended');
 await page.locator('video[data-guide-video="guide-chatgpt-menu"]').waitFor();
 assert.match(await page.locator('.video-steps').innerText(),/1 \/ 3/);
 await page.getByRole('button',{name:'Retour aux services',exact:true}).click();
 await page.setViewportSize({width:1440,height:1000});
  for(const [id,title] of [['claude','Configurer Claude'],['chatgpt','Configurer ChatGPT'],['gemini','Configurer Gemini'],['grok','Configurer Grok']]){
   await openGeneral();
   await page.getByRole('button',{name:title,exact:true}).click();
   assert.equal(await page.locator('.assistant-switcher [aria-pressed="true"]').getAttribute('data-assistant'),id);
   const accents={grok:'rgb(29, 29, 31)',claude:'rgb(201, 100, 66)',chatgpt:'rgb(15, 157, 120)',gemini:'rgb(59, 130, 246)'};
    assert.equal(await page.locator('.video-steps span').innerText(),'1 / 3','Switching a tutorial must start its web guide');
    assert.equal(await page.locator('.guide-shot source').getAttribute('src'),`/assets/guide-${id}-menu.mp4`);
   assert.equal(actions.length,0,'Opening a guide must not write configuration');
   assert.equal(await page.locator('[data-assistant-route],.assistant-routes,.connection-flow,.setup-intro').count(),0,'Only the web guide remains; remove the route picker, intro and decorative school flow');
   assert.equal(await page.locator('.assistant-local').count(),0,'Automatic local setup is closed by default');
   assert.equal(await page.locator('[data-assistant-setup]').count(),0,'Local setup belongs in its own view');
   assert.equal(await page.locator('[data-assistant-mode]').count(),2);
    assert.equal(await page.locator('.guide-link').getAttribute('href'),({
      claude:'https://claude.ai/customize/connectors',
      chatgpt:'https://chatgpt.com/plugins',
      gemini:'https://gemini.google.com/apps',
      grok:'https://grok.com/'
    })[id]);
   for(const width of [1440,768,390,320]){
    await page.setViewportSize({width,height:1000});
    while(await page.locator('.video-steps span').innerText()!=='1 / 3')await page.locator('[data-guide-previous]').click();
    for(let step=0;step<3;step++){
      if(step>0)await page.locator('[data-guide-next]').click();
      assert.equal(await page.locator('.video-steps span').innerText(),`${step+1} / 3`);
      assert.equal(await page.locator('.guide-shot source').getAttribute('src'),`/assets/guide-${id}-${['menu','form','chat'][step]}.mp4`);
     await page.evaluate(()=>document.querySelector('.screen').scrollTop=0);
     assert.ok(await page.evaluate(()=>{
      const back=document.querySelector('.page-nav .back').getBoundingClientRect();
      const badge=document.querySelector('#update-label').getBoundingClientRect();
      const overlaps=!(back.right<=badge.left||back.left>=badge.right||back.bottom<=badge.top||back.top>=badge.bottom);
      return !badge.width || !overlaps;
     }),'Version badge must not overlap the back button');
    await noOverflow();
      assert.ok(await page.locator('.assistant-switcher').evaluate(track=>[...track.querySelectorAll('button')].every(button=>{const a=track.getBoundingClientRect(),b=button.getBoundingClientRect();return b.left>=a.left&&b.right<=a.right})),'Assistant buttons must fit inside their control');
     assert.equal(await page.locator('.assistant-workspace').count(),1,'The guide uses one coherent workspace');
     assert.equal(await page.locator('.assistant-journey .card').count(),0,'Web setup must not use nested tiles');
    assert.equal(await page.locator('.setup-details,.guide-caption,.guide-legend').count(),0,'No disclosure blocks or small grey captions on the guide');
      assert.ok((await page.locator('.setup-stage').innerText()).split(/\s+/).length<100,'Each step must be labels and visuals, not paragraphs');
     if(width!==320)await snapshot(`${id}-${step+1}-${width}`);
      assert.equal(await page.locator('.guide-shot').count(),1,'One media element per step');
      if(width===1440){
     const isVideo=true;
     if(isVideo){
      await page.waitForFunction(()=>{const v=document.querySelector('.guide-shot');return v&&v.tagName==='VIDEO'&&v.readyState>=2&&v.videoWidth>0});
      const video=page.locator('.guide-shot').first();
      assert.ok((await video.boundingBox()).width>150);
      assert.ok(await video.evaluate(v=>v.videoWidth===1920&&v.videoHeight===1080),'Recorded guide videos are 1920×1080');
      assert.ok(await video.evaluate(v=>v.autoplay&&v.muted&&!v.loop&&v.playsInline));
      await page.waitForFunction(()=>{const v=document.querySelector('.guide-shot');return v&&v.readyState>=2&&!v.paused});
     }else{
      await page.waitForFunction(()=>[...document.querySelectorAll('.guide-shot')].every(img=>img.complete&&img.naturalWidth>0));
      const image=page.locator('.guide-shot').first();
      assert.ok((await image.boundingBox()).width>150);
      assert.ok(await image.evaluate(img=>img.naturalWidth===1440&&img.naturalHeight===1080),'Guide captures are a focused 480×360 panel rendered at 3×');
     }
      const firstShot=page.locator('.guide-shot-link').first();
      await firstShot.click();
      assert.equal(await page.locator('#lightbox').evaluate(dialog=>dialog.open),true,'The media opens in the page, not a new tab');
       if(isVideo){
        await page.locator('#lightbox-video').waitFor({state:'visible'});
        assert.equal(await page.locator('#lightbox-video').isVisible(),true,'The enlarged viewer uses the video');
       }
      await page.locator('[data-lightbox-close]').click();
      assert.equal(await page.locator('#lightbox').evaluate(dialog=>dialog.open),false,'The close button leaves the viewer');
      await firstShot.click();
       await page.keyboard.press('Escape');
       assert.equal(await page.locator('#lightbox').evaluate(dialog=>dialog.open),false,'Escape closes the viewer');
    }
    if(width===390){
     await page.setViewportSize({width,height:844});
     await noOverflow();
      await page.locator('.video-steps').scrollIntoViewIfNeeded();
      assert.ok(await page.locator('.video-steps').isVisible(),`The ${id} guide step ${step+1} controls must remain reachable at 390×844`);
     await page.setViewportSize({width,height:1000});
    }
   }
  }
  await page.locator('[data-guide-previous]').click();
   assert.equal(await page.locator('.video-steps span').innerText(),'2 / 3');
   await page.locator('[data-guide-next]').click();
   assert.equal(await page.locator('.video-steps span').innerText(),'3 / 3');
   assert.equal(await page.locator('[data-assistant-route]').count(),0,'No web/local route choice');
  await home();
 }
 await page.setViewportSize({width:1440,height:1000});
  await openGeneral();
 await page.getByRole('button',{name:'Configurer Claude',exact:true}).click();
   await page.locator('[data-guide-next]').click();
   const webHeader=await assistantHeader();
   await page.waitForFunction(()=>Array.isArray(localAssistants.items),null,{timeout:3000});
   const preloadedScans=requests.filter(path=>path==='/assistants').length;
   await page.locator('[data-assistant-mode="local"]').click();
   await page.locator('[data-local-assistant="claude"]').waitFor();
   assert.equal(requests.filter(path=>path==='/assistants').length,preloadedScans,'Preloaded apps open without a new scan');
   assert.equal(await page.evaluate(()=>localAssistants.scanning),false,'Opening preloaded apps shows no scan animation');
   let finishFirstScan;
   const firstScanGate=new Promise(resolve=>{finishFirstScan=resolve});
   await page.route('http://student.test/assistants',async route=>{
    await firstScanGate;
    await route.fallback();
   },{times:1});
   await page.evaluate(()=>{localAssistants.items=null;render();void scanAssistants({renderStart:true})});
   try{
    assert.equal(await page.locator('.local-apps').evaluate(panel=>{
     const header=panel.querySelector('.local-apps-head');
     return Math.abs(panel.getBoundingClientRect().bottom-header.getBoundingClientRect().bottom)
      <=parseFloat(getComputedStyle(panel).borderBottomWidth);
    }),true,'The initial scan header fills its panel to the bottom border');
   }finally{finishFirstScan()}
   await page.locator('[data-local-assistant="claude"]').waitFor();
   assert.deepEqual(await assistantHeader(),webHeader,'Opening the local view keeps the web header in place');
   assert.equal(await page.locator('.assistant-workspace').count(),0,'The local view must not show web instructions');
   await page.getByRole('button',{name:'Relancer le scan',exact:true}).waitFor();
   assert.equal(await page.locator('.local-apps-head img').count(),0,'The local header has no mascot');
   assert.equal(await page.locator('.local-app-card').count(),3);
   assert.equal(await page.locator('.local-app-card .local-app-logo').count(),3,'Known apps use their bundled logos');
   assert.equal(await page.locator('.local-app-card .local-app-mark').count(),0,'Bundled logos replace monogram marks');
   await page.locator('[data-local-assistant="claude"]').press('Enter');
  assert.equal(await page.locator('[data-assistant-confirm="claude"]').evaluate(button=>button===document.activeElement),true);
 assert.equal(actions.length,0,'The first setup click must not write configuration');
 await page.getByRole('button',{name:'Confirmer la configuration',exact:true}).click();
   await page.locator('[data-assistant-remove="claude"]').waitFor();
   assert.deepEqual(await assistantHeader(),webHeader,'An inline action must not move the header');
   assert.equal(await page.locator('[data-local-assistant="claude"]').evaluate(button=>button===document.activeElement),true,'After setup, focus the configured app, not its removal action');
   assert.equal(await page.locator('[data-local-assistant="claude"] .local-app-state').innerText(),'Configuré');
  assert.deepEqual(actions,[{action:'assistant_setup',assistant:'claude'}]);
 await snapshot('claude-local-configured');
   await page.locator('[data-local-assistant="claude"]').click();
  for(const [width,height] of [...[1440,768,390,320].map(w=>[w,1000]),...knownSizes,[695,640],[540,760]]){
   await page.setViewportSize({width,height});
   await page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(resolve)));
   const label=`local apps at ${width}×${height}`;
   await noOverflow();await noPageScroll(label);
   const localHeader=await assistantHeader();
   await page.locator('[data-assistant-mode="web"]').click();
   assert.deepEqual(await assistantHeader(),localHeader,`The selector stays put after resizing: ${label}`);
   await page.locator('[data-assistant-mode="local"]').click();
   assert.deepEqual(await assistantHeader(),localHeader,`The selector stays put on return: ${label}`);
   if(height===1000)await snapshot('local-apps-'+width);
  }
  await page.setViewportSize({width:320,height:568});
   await page.locator('.other-apps summary').click();
  await noPageScroll('local apps expanded on a 320×568 screen');
   await page.locator('[data-local-assistant="claude"]').click();
   await noPageScroll('selected local app on a 320×568 screen');
   assert.equal(await page.locator('.other-apps').evaluate(details=>details.open),true,'Selecting an app keeps the disclosure open');
   assert.ok((await page.locator('[data-assistant-remove="claude"]').boundingBox()).height>=44);
   // A typical installation, including the monochrome logos that also need to work in dark mode.
   await page.evaluate(()=>{
    localAssistants.selected=null;
    localAssistants.items=[
     ['codex','Codex / ChatGPT Desktop'],['gemini','Gemini CLI'],['opencode','OpenCode'],
     ['grok-build','Grok Build (CLI)'],['pi','Pi'],['omp','Oh My Pi'],
    ].map(([assistant,name])=>({assistant,name,detected:assistant!=='omp',configured:assistant==='opencode'}));
    document.querySelector('.other-apps').open=false;
    render();
   });
   for(const theme of ['dark','light']){
    await page.evaluate(theme=>document.documentElement.dataset.theme=theme,theme);
    for(const [width,height] of [[1440,900],[768,800],[390,844],[320,568]]){
     await page.setViewportSize({width,height});
     await page.evaluate(()=>new Promise(resolve=>requestAnimationFrame(resolve)));
     await noOverflow();await noPageScroll(`${theme} local setup at ${width}×${height}`);
     const controls=page.locator('.local-setup button:visible,.local-setup summary');
     assert.ok(await controls.evaluateAll(els=>els.every(el=>el.offsetWidth>=44&&el.offsetHeight>=44)),'Local controls keep 44px touch targets');
     const rows=page.locator('.local-app-list:not(.is-muted) .local-app-card');
     const columns=width>640?2:1;
     const cards=await rows.evaluateAll(els=>els.map(el=>el.getBoundingClientRect()));
     assert.equal(new Set(cards.map(card=>card.left)).size,columns);
     assert.ok(cards.every((card,i)=>card.top===cards[i-i%columns].top&&(i<columns||card.top>=cards[i-columns].bottom)),`Apps fill ${columns} column(s) in reading order at ${width}px`);
     assert.ok(await rows.locator('img').evaluateAll(async logos=>{
      await Promise.all(logos.map(img=>img.decode()));
      return logos.length===5&&logos.every(img=>!getComputedStyle(img).filter.includes('invert'));
     }),'The logos on white backgrounds stay visible in both themes');
    }
   }
   await page.locator('[data-local-assistant="codex"]').press('Enter');
   await noOverflow();
   assert.ok((await page.locator('[data-assistant-confirm="codex"]').boundingBox()).height>=44);
   assert.equal(actions.length,1,'Selecting another app still requires a separate confirmation');
  await page.locator('[data-assistant-mode="web"]').click();
   assert.equal(await page.locator('.video-steps span').innerText(),'2 / 3','Switching views preserves the web step');
  await page.locator('[data-guide-next]').click();
  await page.evaluate(()=>refresh());
  assert.equal(await page.locator('.video-steps span').innerText(),'3 / 3','Polling must preserve the active step');
 await page.locator('#settings-button').click();
 await page.locator('#language-button').click();
 await page.getByRole('button',{name:'Español'}).click();
    await page.waitForFunction(()=>document.querySelector('.setup-stage h2')?.textContent==='Haz tu primera pregunta');
    assert.equal(await page.locator('#personal-label').innerText(),'Instrucciones personales');
    assert.equal(await page.locator('#personal-summary').innerText(),'Para tus asistentes');
    await noPageScroll('Español guide at 320×568');
 await page.locator('#settings-button').click();
 await page.locator('#language-button').click();
 await page.getByRole('button',{name:'English'}).click();
    await page.waitForFunction(()=>document.querySelector('.setup-stage h2')?.textContent==='Ask your first question');
    assert.equal(await page.locator('#personal-label').innerText(),'Personal instructions');
    await noPageScroll('English guide at 320×568');
 // Keyboard navigation and reduced-motion behavior retain the same guide content.
 await page.emulateMedia({reducedMotion:'reduce'});
  await page.locator('[data-guide-previous]').focus();await page.keyboard.press('Enter');
  assert.equal(await page.locator('.video-steps span').innerText(),'2 / 3');
  await page.locator('[data-guide-next]').focus();await page.keyboard.press('Enter');
  await page.waitForFunction(()=>document.querySelector('.setup-stage h2')?.textContent==='Ask your first question');
  await page.locator('[data-assistant="chatgpt"]').click();
 const reducedVideo=page.locator('.guide-shot');
 await reducedVideo.waitFor();
 assert.equal(await reducedVideo.evaluate(v=>v.tagName),'VIDEO');
  assert.ok(await reducedVideo.evaluate(v=>!v.controls&&!v.autoplay&&v.paused),'Reduced motion disables preview autoplay and controls');
  await page.locator('.guide-shot-link').focus();
  await page.keyboard.press('Enter');
  assert.ok(await page.locator('#lightbox').evaluate(dialog=>dialog.open),'Reduced-motion video can be enlarged by keyboard');
  assert.ok(await page.locator('#lightbox-video').evaluate(v=>v.controls&&v.paused),'Enlarged video offers manual controls without autoplay');
  await page.locator('[data-lightbox-close]').click();
  assert.ok(await page.locator('.guide-shot-link').evaluate(el=>el===document.activeElement),'Closing the video restores focus');
 await snapshot('reduced-motion');
 await page.getByRole('button',{name:'Back to services',exact:true}).click();
 await page.setViewportSize({width:320,height:660});
 await page.locator('.copy-home').click();
 assert.equal(await page.locator('.coach-face img').evaluate(img=>getComputedStyle(img).animationName),'none');
 const button=await page.locator('.assistant-entry').boundingBox(),version=await page.locator('#update-label').boundingBox();
 assert.ok(button.y+button.height<=version.y,`The version badge clears the assistant button on short phones: ${JSON.stringify({button,version})}`);
 await page.locator('#settings-button').click();
 await page.locator('#language-button').click();
 assert.equal(await page.locator('#language-back').isVisible(),true,'Mobile language submenu offers a way back');
 const menuBox=await page.locator('#settings-menu').boundingBox();
 assert.ok(menuBox.x>=0&&menuBox.x+menuBox.width<=320&&menuBox.y+menuBox.height<=660,'Mobile submenu stays within the viewport');
 await page.getByRole('button',{name:'Español'}).click();
 assert.deepEqual(await page.locator('.tile-status').allTextContents(),['Activo','En pausa','Conectar','Conectar','Conectar','Conectar']);
 await page.locator('#settings-button').click();
 await page.getByRole('button',{name:'Ayuda'}).click();
 await page.keyboard.press('ArrowRight');
 assert.equal(await page.locator('#tuto-title').innerText(),'Tu servicio activo');
 assert.equal(await page.locator('#tuto-face').evaluate(img=>img.getAnimations().length),0);
 await page.keyboard.press('ArrowRight');
 assert.match(await page.locator('#tuto-text').innerText(),/asistente de confianza/);
 assert.ok(!(await page.locator('#tuto-dialog').innerText()).includes(fixture.link));
 await page.keyboard.press('Escape');
 await noOverflow();

 // The first account starts a separate guided flow. A tunnel, a finished
 // recording and a copied question must never count as a successful answer.
 const stage=async id=>{
  await page.locator(`.first-setup[data-stage="${id}"]`).waitFor();
  assert.equal(await page.locator('.mind-map,.manage-card').count(),0);
  await noOverflow();
 };
 const setup=name=>page.locator(`[data-setup="${name}"]`).first();
 fixture.onboarding={step:'choose',deferred:false};
 actions.length=0;
 await page.reload();
 await stage('choose');
 assert.equal(await page.locator('.setup-web-apps button').count(),4);
 assert.equal(await page.locator('[data-setup=add]').count(),0,'The assistant choice has no Add another account link');
 assert.equal(await page.locator('[data-setup=later]').count(),1,'Set up later stays available on the assistant choice');
 assert.match(await page.locator('.setup-coach').innerText(),/Étape 2 sur 3/);
 for(const theme of ['dark','light']){
  await page.evaluate(theme=>document.documentElement.dataset.theme=theme,theme);
  const logos=await page.locator('.setup-web-apps img').evaluateAll(async images=>{
   await Promise.all(images.map(img=>img.decode()));
   return images.filter(img=>img.naturalWidth&&getComputedStyle(img).filter==='none').length;
  });
  assert.equal(logos,4,'Web logos must stay visible on white tiles in '+theme+' mode');
 }
 for(const [w,h] of [[320,568],[390,844],[768,800],[1440,900]]){
  await page.setViewportSize({width:w,height:h});
  await noOverflow();await snapshot('first-setup-'+w);
 }
 for(const id of ['chatgpt','claude','gemini','grok']){
  await page.locator(`[data-setup=web][data-app="${id}"]`).press('Enter');
  await stage('web');
  assert.equal(await page.locator('.setup-guide').count(),1,'The onboarding guide is the large video view');
  assert.equal(await page.locator('.setup-columns,.setup-clips,.setup-demo').count(),0,'No split instructions or tabs around the video');
  assert.equal(await page.locator('.guide-shot source').getAttribute('src'),`/assets/guide-${id}-menu.mp4`);
  assert.equal(await page.locator('.first-setup h1').evaluate(h=>h===document.activeElement),true);
  assert.ok(!(await page.locator('.first-setup').innerText()).includes(fixture.link));
  assert.ok((await page.locator('.guide-shot').boundingBox()).width>500,'The video takes the large central display');
  await page.locator('[data-guide-next]').press('Enter');
  assert.equal(await page.locator('.guide-shot source').getAttribute('src'),`/assets/guide-${id}-form.mp4`);
  assert.equal(await page.locator('.video-steps span').innerText(),'2 / 2');
  await page.locator('[data-guide-previous]').press('Enter');
  assert.equal(await page.locator('.guide-shot source').getAttribute('src'),`/assets/guide-${id}-menu.mp4`);
  await page.locator('[data-guide-next]').press('Enter');
  await page.locator('[data-copy=assistant]').click();
  assert.equal(await page.evaluate(()=>window.fixtureCopied),fixture.link);
  await setup('back').click();
  await stage('choose');
 }
 fixture.public=false;fixture.tunnel='Stopped';
 await page.reload();
 await stage('choose');
 await page.locator('[data-app=claude]').click();
 await stage('web');
 assert.equal(await setup('try').count(),0,'The link must be enabled before the continue button appears');
 assert.equal(await page.locator('[data-copy=assistant]').count(),0);
 assert.ok(actions.every(action=>action.action==='onboarding'),'No automatic activation or local setup');
 await setup('enable').click();
 await page.locator('[data-copy=assistant]').waitFor();
 await setup('try').waitFor();
 fixture.tunnel='Failed(fixture)';
 await page.reload();await stage('web');
 assert.match(await page.locator('.setup-guide-note').innerText(),/Lien web indisponible/);
 assert.equal(await setup('try').count(),0);
 await setup('enable').click();
 await page.locator('[data-copy=assistant]').waitFor();
 assert.equal(actions.at(-1).retry,true);
 await setup('later').click();
 await page.locator('.mind-map').waitFor();
 assert.equal(fixture.onboarding.deferred,true);
 await page.reload();
 await page.getByRole('button',{name:'Reprendre la configuration'}).click();
 await stage('web');
 assert.equal(fixture.onboarding.assistant,'claude');
 assert.equal(fixture.onboarding.deferred,false);
 await page.setViewportSize({width:320,height:568});
 await noOverflow();
 await setup('try').click();
 await stage('try_web');
 await page.reload();
 await stage('try_web');
 assert.match(await page.locator('.setup-coach').innerText(),/Étape 3 sur 3/);
 await page.locator('.guide-shot').dispatchEvent('ended');
 await page.locator('[data-copy=question]').press('Enter');
 assert.equal(await page.evaluate(()=>window.fixtureCopied),'Quels sont mes prochains devoirs à rendre ?');
 await stage('try_web');
 await page.locator('.setup-help summary').click();
 assert.ok(await page.evaluate(()=>document.querySelector('.global-bar').getBoundingClientRect().bottom<=document.querySelector('.first-setup').getBoundingClientRect().top),'Header must scroll clear of the guide');
 await page.locator('.setup-help [data-setup=back]').click();
 await stage('web');
 await setup('try').click();
 await stage('try_web');
 await setup('finish').click();
 await page.locator('.mind-map').waitFor();
 assert.equal(fixture.onboarding,null);
 assert.match(await page.locator('.coach-title').innerText(),/Tout est prêt/);
 await page.reload();
 await page.locator('.mind-map').waitFor();

 fixture.onboarding={step:'choose',deferred:false};
 fixture.public=false;fixture.tunnel='Stopped';actions.length=0;
 await page.reload();await stage('choose');
 const localScans=requests.filter(path=>path==='/assistants').length;
 await setup('local').press('Enter');await stage('local');
 await page.locator('[data-local-assistant=opencode]').waitFor();
 assert.equal(requests.filter(path=>path==='/assistants').length,localScans,'Entering local onboarding reuses the background scan');
 assert.equal(await page.locator('.local-scan[aria-disabled="true"]').count(),0,'Entering local onboarding shows no scan animation');
 assert.equal(await page.locator('.first-setup h1').evaluate(h=>h===document.activeElement),true);
 await page.locator('[data-local-assistant=opencode]').click();
 assert.deepEqual(actions.map(action=>action.action),['onboarding']);
 await page.locator('[data-assistant-confirm=opencode]').press('Enter');
 await stage('try_local');
 assert.match(await page.locator('.setup-instructions').innerText(),/OpenCode/);
 assert.equal(await page.locator('[data-assistant-remove]').count(),0);
 assert.equal(actions.filter(action=>action.action==='assistant_setup').length,1);
 assert.ok(!actions.some(action=>action.action==='links'));
 await page.route('http://student.test/assistants',route=>route.fulfill({json:{assistants:[
  {assistant:'opencode',name:'OpenCode',detected:true,configured:true,reload:'automatic'}
 ]}}));
 await page.reload();await stage('try_local');
 await setup('finish').waitFor();
 await setup('back').click();await stage('local');
 await page.locator('[data-local-assistant=opencode]').click();
 await setup('try-local').press('Enter');await stage('try_local');
 assert.equal(actions.filter(action=>action.action==='assistant_setup').length,1,'Retrying must not rewrite a configured app');
 await setup('finish').click();
 await page.locator('.mind-map').waitFor();
 assert.deepEqual(errors,[]);
    console.log('Assistant guides passed: separate web/local views, minimal web guides, lightbox, 320/390/768/1440px, FR/ES/EN, clipboard, polling, keyboard and opt-in automatic local setup.');
}finally{await browser.close()}
