import {collectionView,matchingWordCounts,matchCount,matchesPosition} from './src/collection-view.js';
import {createInterface} from 'node:readline';
import {readFile} from 'node:fs/promises';
import {basename,join} from 'node:path';
import {existsSync} from 'node:fs';
import {DatabaseSync} from 'node:sqlite';
import {readRunTotals} from './server/run-stats.js';
import {randomUUID} from 'node:crypto';
import {gpuBridge,validateConfig} from './gpu/bridge.js';
import {createSavedStore} from './server/saved-store.js';
import {RESULT_WORD_CATEGORIES,resultWordFilter,selectedWords,loadExpandedWords} from './src/word-packs.js';
import {SEARCH_ZONES} from './src/search-zones.js';
import {SEARCH_STYLES} from './src/search-styles.js';
import {exactListIssue,possible} from './src/matching.js';
import {fitTypedWord} from './src/hunt-options.js';
import {compileHunt} from './src/discovery.js';
import {estimatePattern} from './src/probability.js';
import {RARITIES} from './src/rarity.js';

const directory=process.argv[2];
const send=(type, fields={})=>process.stdout.write(JSON.stringify({type,...fields})+'\n');
let store,devices=[],draft,active=false,closing=false,lastCache;
async function archive(){return store ||= await createSavedStore(directory);}
function lifetimeTotals(){
  if(store)return store.runTotals();
  const empty={checked:'0',elapsedMs:'0',runs:'0',current:null},path=join(directory,'collections.sqlite');
  if(!existsSync(path))return empty;
  const reader=new DatabaseSync(path,{readOnly:true});
  try{return reader.prepare("SELECT 1 FROM sqlite_master WHERE type='table' AND name='generation_runs'").get()?readRunTotals(reader):empty;}
  finally{reader.close();}
}
const runner=gpuBridge({saveWallets:wallets=>store.save(wallets), saveRun:run=>store.recordRun(run)}).native;
let kept=0,rareCount=0;
const session={search:new Map(),rare:new Map()};
let revision=0,finishedAttempts=0;
function retain(group,w){
  const {privateKey,phrase,...summary}=w;
  summary.id=w.chain+':'+w.address;
  delete summary.discoveryMatch;
  session[group].set(summary.id,{...summary,hasPhrase:!!phrase,matchCount:matchCount(w)});
}
async function sessionPage(m){
  const rows=Array.from(session[m.group].values()),f=m.filters;
  const category=resultWordFilter(f.category,f.category==='expanded'?await loadExpandedWords():[]);
  const options={...f,wordFilter:category};
  let ordered=collectionView(rows,options);
  const words=f.includeWords==='true'?matchingWordCounts(ordered,options):[];
  if(f.matchWord){
    const wordFilter=word=>word.toLowerCase()===f.matchWord;
    ordered=ordered.filter(wallet=>wallet.hits.some(wordFilter)&&matchesPosition(wallet,f.position,{...options,showRepeated:false,wordFilter}));
  }
  const pageSize=Math.min(100,Math.max(1,f.pageSize)),page=Math.max(0,Math.min(f.page,Math.ceil(ordered.length/pageSize)-1));
  const best=rows.reduce((best,w)=>!best||w.score>best.score?w:best,null);
  send('session',{group:m.group,revision,wallets:ordered.slice(page*pageSize,(page+1)*pageSize),words,page,pageSize,total:rows.length,filtered:ordered.length,best:best?.rank||'—',primary:session.search.size,overflow:session.rare.size});
}
function report(){
  if(!active)return;
  const data=runner.drain();
  for(const id of data.removed)session.search.delete(id);
  for(const w of data.wallets)retain('search',w);
  for(const w of data.rareWallets)retain('rare',w);
  if(data.removed.length||data.wallets.length||data.rareWallets.length)revision++;
  kept+=data.wallets.length;rareCount+=data.rareWallets.length;
  send('progress',{attempts:data.attempts,elapsed:data.elapsedMs,revision,sessionAttempts:finishedAttempts+data.attempts,ready:data.ready,kept,rareCount});
  if(data.done){
    finishedAttempts+=data.attempts;active=false;send('done',{message:data.error || (data.reason==='target'?'Collection target reached.':'Hunt stopped.'), error:!!data.error});
    if(closing)shutdown();
  }
}
const timer=setInterval(report,250);
function shutdown(){clearInterval(timer);store?.close();process.exit(0);}
const catalog=RESULT_WORD_CATEGORIES.filter(([id])=>id!=='all');
try {devices=await runner.getDevices();}catch(error){send('notice',{message:error.message});}
send('catalog',{devices,packs:catalog,zones:Object.entries(SEARCH_ZONES).map(([id,z])=>[id,z.label]),styles:SEARCH_STYLES,ranks:RARITIES});

async function begin(m){
  if(active || draft)throw Error('A hunt is already preparing or running.');
  const settings=m.settings, slot=settings.mode==='exact';
  const cache=slot && lastCache?.key===m.key && lastCache.chain===settings.chain;
  if(slot&&!cache)lastCache=undefined;
  draft={preload:m.preload===true,id:m.id,settings,key:m.key,words:cache?lastCache.words:new Set(),skipped:cache?lastCache.skipped:0,examples:cache?lastCache.examples:[],cache};
  send('load',{cached:!!cache});
}
function addWords(words){
  if(!draft || draft.cache)return;
  for(const word of words){
    const issue=exactListIssue(word,draft.settings.chain);
    if(issue){draft.skipped++;if(draft.examples.length<3)draft.examples.push(word.slice(0,64)+' ('+issue+')');}
    else draft.words.add(word);
  }
}
async function selectedPacks(s){
  return selectedWords(Object.fromEntries(s.packs.map(id=>[id,true])),s.packs.includes('expanded')?await loadExpandedWords():[]);
}
async function filteredTargets(s,packs,extra){
    const typed=s.direct.toLowerCase().split(/[\s,]+/).filter(Boolean);
    const direct=!!typed.length;
    const fit=w=>fitTypedWord(w,s.scope,s.fit);
    const packWords=direct?typed.map(fit):[...await packs(),...extra.map(fit)];
    const eligible=w=>possible(w,s.chain,s.leet)&&w.length<=SEARCH_ZONES[s.scope].length&&(s.scope!=='joined'||w.length===8)&&w.length>=(direct?2:s.min_length);
    if(direct&&packWords.some(w=>!eligible(w)))throw Error('Some direct words cannot fit the selected network or zone.');
    return {direct, words:[...new Set(packWords.filter(eligible))]};
}
async function preview(s){
  if(s.mode!=='filtered')return {probability:s.mode==='any'?1:0};
  const {words,direct}=await filteredTargets(s,()=>s.library?selectedPacks(s):[],s.custom.toLowerCase().split(/[\s,]+/).filter(Boolean));
  return {...estimatePattern({chain:s.chain,scope:s.scope,words,leet:s.leet,searchStyles:s.styles,directSearch:direct,minLength:direct?2:s.min_length,prefix:fitTypedWord(s.prefix.trim().toLowerCase(),s.scope,s.fit,'first'),suffix:fitTypedWord(s.suffix.trim().toLowerCase(),s.scope,s.fit,'last')}),eligible:words.length};
}
async function start(index){
  if(!draft)return;
  const {settings:s,key,words:input,skipped,examples,preload}=draft;
  draft=null;
  const exact=s.mode==='exact'||s.mode==='pack_exact',normal=s.mode==='filtered';
  const packs=async()=>s.library===false&&normal?[]:selectedPacks(s);
  const extra=s.custom.toLowerCase().split(/[\s,]+/).filter(Boolean);
  let words=[],direct=false;
  if(exact){
    if(s.mode==='pack_exact')words=(await packs()).filter(w=>!exactListIssue(w,s.chain));
    else {words=Array.isArray(input)?input:Array.from(input);index??=lastCache?.index;lastCache??={key,chain:s.chain,words,skipped,examples,index};}
    if(!words.length)throw Error('No eligible targets. '+examples.join(', '));
  }else if(normal){
    ({words,direct}=await filteredTargets(s,packs,extra));
  }
  const selected=s.processor==='cpu'?[]:s.processor==='all'||s.processor==='hybrid'?devices.map(d=>d.index):devices.filter(d=>String(d.index)===s.processor).map(d=>d.index);
  if(!preload&&s.processor!=='cpu'&&!selected.length)throw Error('No selected GPU is available. Choose a detected GPU or CPU.');
  if(!preload&&selected.length&&s.chain==='eth'&&s.generation==='recovery-phrase')throw Error('Ethereum recovery uses CPU. Choose CPU or switch to Fast mode.');
  const config={chain:s.chain,generationMode:s.generation,scope:normal?s.scope:'any',words,continuous:exact,exactText:exact,
    directSearch:exact||direct,leet:normal&&s.leet,minLength:normal&&!direct?s.min_length:2,minRank:normal&&!direct?s.rank:0,
    target:exact?1:s.target,onlyMatches:exact||direct||(normal&&s.only),prefix:normal?fitTypedWord(s.prefix.trim().toLowerCase(),s.scope,s.fit,'first'):'',suffix:normal?fitTypedWord(s.suffix.trim().toLowerCase(),s.scope,s.fit,'last'):'',
    searchStyles:normal?s.styles:[],requiredRepeat:normal?s.repeat:0,ignoreRepeated:normal&&s.ignore_repeats,ignoreRepeatedMax:7,
    discoveryRank:normal?s.overflow:0,discoveryRemaining:s.overflow_limit,keepBest:normal&&s.best,runId:randomUUID(),
    gpuWorkload:s.gpu_workload ?? 100,
    cpuWorkers:s.processor==='cpu'||s.processor==='hybrid'?s.workers:0};
  if(normal&&s.single)config.target=1;
  else if(normal&&s.best)config.bestExisting=Array.from(session.search.values(),({chain,address,level,score})=>({chain,address,level,score}));
  else if(normal&&!exact)config.target-=session.search.size;
  if(config.target<1)throw Error('Increase Collect / keep or clear the current search collection.');
  if(config.discoveryRank) {
    config.discoveryRemaining-=session.rare.size;
    const source=s.overflow_source;
    config.discoveryOptions={source,scope:s.overflow_scope,minLength:s.overflow_min,leet:s.overflow_leet,ignoreRepeated:s.overflow_ignore};
    if(source!=='builtin')config.discoveryOptions.words=source==='search'?words:source==='library'?[...new Set([...await packs(),...extra])]:s.overflow_words.trim().toLowerCase().split(/[\s,]+/).filter(Boolean);
  }
  if(config.ignoreRepeated&&config.requiredRepeat)throw Error('Choose either a required repeat or ignore repeats.');

  // CPU supports Ethereum recovery as well as every GPU-supported combination.
  const cpuRecovery=(preload||!selected.length)&&config.chain==='eth'&&config.generationMode==='recovery-phrase';
  if(s.mode==='exact' && !lastCache.matcher)send('finalizing',{stage:'Validating targets and preparing matcher'});
  const valid=validateConfig(cpuRecovery?{...config,generationMode:'private-key'}:config);
  if(cpuRecovery)valid.generationMode='recovery-phrase';
  if(s.mode==='exact' && s.processor!=='cpu')lastCache.matcher??=compileHunt(valid.chain,valid);
  if(preload){send('loaded',{eligible:words.length,skipped,examples});return;}
  await archive();
  const odds=estimatePattern(valid);
  runner.start(valid,selected,index,Array.from(session.search.keys()),Array.from(session.rare.keys()),s.mode==='exact'?lastCache.matcher:undefined);kept=0;rareCount=0;active=true;
  send('started',{eligible:words.length,skipped,examples,odds,devices:selected.length});
}

const input=createInterface({input:process.stdin,crlfDelay:Infinity});
for await(const line of input){
  let m;
  try{
    m=JSON.parse(line);
    switch(m.type){
      case 'preview':{let odds;try{odds=await preview(m.settings);}catch(error){odds={unavailable:error.message};}send('preview',{odds});break;}
      case 'begin':await begin(m);break;
      case 'words':if(draft?.id===m.id)addWords(m.words);break;
      case 'end':if(draft?.id===m.id)await start(m.index);break;
      case 'cancel':if(draft && draft.id!==m.id)break;draft=null;if(active)runner.stop();else send('done',{message:'Preparation cancelled.'});break;
      case 'session':await sessionPage(m);break;
      case 'clearSession':if(active)throw Error('Stop the hunt before clearing.');for(const g of m.group==='both'?['search','rare']:[m.group])session[g].clear();revision++;await sessionPage({...m,group:m.group==='both'?'search':m.group});break;
      case 'exportSession':{const ids=m.group==='both'?[...session.search.keys(),...session.rare.keys()]:Array.from(session[m.group].keys());const result=await(await archive()).exportFile({ids,importBatch:!!m.importBatch});send('notice',{message:'Exported '+result.count+' wallets to '+result.path});break;}
      case 'list':send('list',await (await archive()).list(m.filters));break;
      case 'reveal':send('reveal',{wallet:(await archive()).get(m.id)});break;
      case 'export':send('notice',{message:'Exported to '+(await (await archive()).exportFile(m.selection)).path});break;
      case 'batches':send('batches',{rows:(await archive()).listBatches()});break;
      case 'delete':{const db=await archive();m.batch?db.deleteBatch(m.id):db.deleteWallet(m.id);send('refresh');break;}
      case 'import':{
        const db=await archive(),data=JSON.parse(await readFile(m.path,'utf8'));
        if(!Array.isArray(data.wallets))throw Error('Choose a wallet export JSON file.');
        const batch=db.beginImport(basename(m.path));
        try{for(let i=0;i<data.wallets.length;i+=500)db.save(data.wallets.slice(i,i+500),batch.id);db.finishImport(batch.id);}
        catch(e){db.deleteBatch(batch.id);throw e;}
        send('refresh');break;
      }
      case 'totals':send('totals',lifetimeTotals());break;
      case 'quit':closing=true;draft=null;if(active)runner.stop();else shutdown();break;
    }
  }catch(error){if(['begin','end','words'].includes(m?.type)){draft=null;send('done',{message:error.message,error:true});}else send('notice',{message:error.message});}
}
closing=true;if(active)runner.stop();else shutdown();
