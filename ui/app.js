'use strict';
const $=id=>document.getElementById(id);
const icons = {
    external:'M7 17 18 6M7 6h11v11',
    reset:'M4 10a8 8 0 1 1 1 7M4 4v6h6',
    gear:'M10 2h4l.5 2.5 2.1 1.2 2.4-.8 2 3.5-1.9 1.7v3.8l1.9 1.7-2 3.5-2.4-.8-2.1 1.2L14 22h-4l-.5-2.5-2.1-1.2-2.4.8-2-3.5 1.9-1.7v-3.8L3 8.4l2-3.5 2.4.8 2.1-1.2ZM15.5 12a3.5 3.5 0 1 1-7 0 3.5 3.5 0 0 1 7 0Z',
    levels:'M4 19v-6M8 19V8M12 19V4M16 19v-9M20 19v-4',
    mic:'M9 5a3 3 0 0 1 6 0v7a3 3 0 0 1-6 0zM5 10v2a7 7 0 0 0 14 0v-2M12 19v3M9 22h6',
    plus:'M5 12h14M12 5v14',minus:'M5 12h14',close:'M6 6l12 12M18 6 6 18',
    folder:'M3 8V5a1 1 0 0 1 1-1h6l2 3h7a1 1 0 0 1 1 1v2M2 10h20l-2 9a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1z',
    save:'M4 3h12l5 5v12a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1zM8 3v6h8V3M7 21v-7h10v7',
    export:'M12 3v12m-5-5 5 5 5-5M4 15v4q0 2 2 2h12q2 0 2-2v-4',
    down:'M6 9l6 6 6-6',app:'M4 4h16a1 1 0 0 1 1 1v14a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1zM3 9h18M7 6.5h.1M10 6.5h.1',
    refresh:'M20 10a8 8 0 0 0-14-3l-2 3m0-6v6h6M4 14a8 8 0 0 0 14 3l2-3m0 6v-6h-6',
    search:'M17 10.5a6.5 6.5 0 1 1-13 0 6.5 6.5 0 1 1 13 0ZM16 16l5 5',
    undo:'M8 5l-5 5 5 5M3 10h11q7 0 7 8',redo:'M16 5l5 5-5 5m5-5H10q-7 0-7 8',
    split:'M12 2v20M8 6H3v12h5m8 0h5V6h-5',
    cut:'M9 6a3 3 0 1 1-6 0 3 3 0 1 1 6 0ZM9 18a3 3 0 1 1-6 0 3 3 0 1 1 6 0ZM8 8l13 12M8 16 21 4',
    trim:'M6 3v14a1 1 0 0 0 1 1h14M3 6h14a1 1 0 0 1 1 1v14',
    roll:'M3 7v10m18-10v10M10 4v16M14 4v16M5 12l2-2m-2 2 2 2m12-2-2-2m2 2-2 2',
    fit:'M3 4v16M21 4v16M6 12h12m-9-3-3 3 3 3m6-6 3 3-3 3',
    stereo:'M14 12a6 6 0 1 1-12 0 6 6 0 1 1 12 0ZM22 12a6 6 0 1 1-12 0 6 6 0 1 1 12 0Z',
    wave:'M2 10v4m4-8v12m4-15v18m4-13v8m4-10v12m4-8v4',
    arrow:'M3 12h18m-6-6 6 6-6 6',timer:'M20 14a8 8 0 1 1-16 0 8 8 0 1 1 16 0ZM12 14l3-4M10 2h4m5 5 2-2',
    home:'M5 5v14M19 5 8 12l11 7Z',last:'M19 5v14M5 5l11 7-11 7Z',
    play:'M6.5 4.5v15L19 12Z',stop:'M6 6H18V18H6Z',pause:'M6 5h4v14H6zM14 5h4v14h-4z',
    loop:'M3 11V9a3 3 0 0 1 3-3h14m-3-3 3 3-3 3M21 13v2a3 3 0 0 1-3 3H4m3 3-3-3 3-3',
    keys:'M2 5h20v14H2zM6 9h.1M10 9h.1M14 9h.1M18 9h.1M6 12h.1M10 12h.1M14 12h.1M18 12h.1M8 15h8',
    select:'M3 5h3M3 5v14h3M21 5h-3m3 0v14h-3M8 12h8M12 8v8',
    check:'M4 12l5 5L20 6'
};
function svg(name) {
    const fill=['home','last','play','pause','stop'].includes(name)?'currentColor':'none';
    return '<svg width="18" height="18" viewBox="0 0 24 24" fill="'+fill+'" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="'+icons[name]+'"/></svg>';
}
for(const el of document.querySelectorAll('[data-icon]')){
    el.insertAdjacentHTML('afterbegin',svg(el.dataset.icon));
    if(el.title)el.setAttribute('aria-label',el.title);
}

let serial=0;
const requests=new Map();
function send(op,params={},seq=0){window.ipc.postMessage(JSON.stringify({seq,op,...params}));}
function call(op,params={},progress=null){
    return new Promise((resolve,reject)=>{
        const seq=++serial;
        requests.set(seq,{resolve,reject,progress});
        send(op,params,seq);
    });
}
window.deliver=v=>{
    const r=requests.get(v.seq);
    if(!r)return;
    if(v.event){r.progress?.(v);return;}
    requests.delete(v.seq);
    if(v.error) r.reject(new Error(v.error)); else r.resolve(v.value);
};
let toastTimer;
function toast(msg,err=false){
    const el=$('toast');
    el.classList.toggle('error',err);
    el.querySelector('span').textContent=msg;
    el.hidden=false;clearTimeout(toastTimer);
    toastTimer=setTimeout(()=>el.hidden=true,err?9000:3400);
}
$('toast').querySelector('button').onclick=()=>$('toast').hidden=true;
const pad=n=>String(n).padStart(2,'0');
function time(n,ms=true){
    const t=Math.max(0,Math.round(n/48));
    const hours=Math.floor(t/3600000);
    return (hours?pad(hours)+':':'')+pad(Math.floor(t/60000)%60)+':'+pad(Math.floor(t/1000)%60)+(ms?'.'+String(t%1000).padStart(3,'0'):'');
}
const many=(n,w)=>n+' '+w+(n===1?'':'s');
const set=(id,s)=>{if($(id).textContent!==s) $(id).textContent=s;};
let sourceKind='app', choices=[], source=null, fetching=false, listRequest=0;
const chosen={app:null,input:null};
const isInput=()=>sourceKind==='input';
const sameSource=(item,selected)=>!!selected && (isInput()
    ?item.device===selected.device
    :item.pid===selected.pid && item.name===selected.name);
let takes=new Map(), clips=[], next=1, undo=[], redo=[], clipboard=[];
let revision=0, saved=0, counter=0;
let cursor=0, a=0, b=0, begin=0, span=0, roll=false, repeat=false;
let mode='idle', paused=false, pendingStop=false, drag=null, live=null, detail=null;
const total=()=>duration(clips);
const idle=()=>mode==='idle';
const busy=()=>!idle() || !!drag;
const picked=()=>b>a;
const visible=()=>span||total()||10*RATE;
const dirty=()=>revision!==saved;
const name=()=>$('name').textContent;
const colors=[['#72e6c2','#17302e','#215047'],['#94baff','#1d2a42','#2a426a'],['#e8b4ff','#30233c','#523863'],['#f6c171','#33291f','#624427']];
const color=id=>colors[(id-1)%colors.length];

function sourceIcon(el,src){
    el.replaceChildren();
    if(src?.icon){
        const img=document.createElement('img');img.src=src.icon;img.alt='';el.append(img);
    }else el.innerHTML=svg(isInput()?'mic':'app');
}
function choose(item){
    chosen[sourceKind]=source=item;
    sourceIcon($('srcIcon'),source);
    const prompt=isInput()?'Select input device':'Select running app';
    set('srcName',source?.name||prompt);
    $('active').hidden=!source?.active;
    $('pick').title=!source?prompt:isInput()?source.name:
        [source.title,source.name+' · PID '+source.pid].filter(Boolean).join('\n');
    render();
}
function showSources(){
    const list=$('apps');list.replaceChildren();
    const filter=$('filter').value.toLowerCase().trim();
    for(const item of choices){
        const description=isInput()?(item.default?'Default':''):
            'PID '+item.pid+(item.title?'  ·  '+item.title:'');
        if(!(item.name+' '+description).toLowerCase().includes(filter))continue;
        const row=document.createElement('button');
        sourceIcon(row,item);
        const span=document.createElement('span'),label=document.createElement('b');
        label.textContent=item.name;
        span.append(label);
        if(!isInput()){
            const sub=document.createElement('small');
            sub.textContent=description;span.append(sub);
        }
        row.append(span);
        row.title=item.title||item.name;
        row.setAttribute('role','option');
        const selected=sameSource(item,source);
        row.setAttribute('aria-selected',String(selected));
        if(item.active||item.default){
            const badge=document.createElement('em');badge.textContent=isInput()?'Default':'Active';row.append(badge);
        }
        if(selected){row.insertAdjacentHTML('beforeend',svg('check'));row.className='on';}
        row.onclick=()=>{if(idle()){choose(item);closePop();$('record').focus();}};
        list.append(row);
    }
    if(!list.children.length){
        const note=document.createElement('p');
        note.textContent=fetching?(isInput()?'Looking for inputs…':'Looking for running apps…'):
            filter?'No matches. Try another search.':isInput()?'No available inputs. Connect or enable a Windows recording device, then refresh.':
            'Open the app you want to capture or start audio in it, then refresh.';
        list.append(note);
    }
}
async function refresh(){
    if(fetching || !idle())return;
    const token=++listRequest;
    fetching=true;$('refresh').classList.add('wait');
    showSources();
    try{
        const result=await call(isInput()?'inputs':'list');
        if(token!==listRequest)return;
        choices=result;
        if(source && idle()){
            const current=choices.find(s=>sameSource(s,source));
            if(!current)toast(source.name+' is no longer available. Choose a new source.');
            choose(current||null);
        }
    }catch(e){if(token===listRequest)toast(e.message,true);}
    finally{
        if(token===listRequest){
            fetching=false;$('refresh').classList.remove('wait');showSources();
        }
    }
}
function switchSource(kind){
    if(busy() || sourceKind===kind)return;
    // A hardware scan and an app scan can finish in either order.
    ++listRequest;fetching=false;choices=[];
    closePop();sourceKind=kind;
    $('appMode').setAttribute('aria-pressed',String(!isInput()));
    $('inputMode').setAttribute('aria-pressed',String(isInput()));
    $('filter').placeholder=isInput()?'Search input devices':'Search apps or window titles';
    $('apps').setAttribute('aria-label',isInput()?'Available inputs':'Running apps');
    $('refresh').title=isInput()?'Refresh input devices':'Refresh running apps';
    $('refresh').setAttribute('aria-label',$('refresh').title);
    set('sourceFoot',isInput()?'Only the selected input is recorded. Mono audio plays on both channels.':
        'Includes child processes and all tabs in the selected browser.');
    choose(chosen[kind]);
    if(source)refresh();else openPicker();
}
function closePop(){
    $('picker').hidden=$('menu').hidden=true;
    $('pick').setAttribute('aria-expanded','false');
    $('options').setAttribute('aria-expanded','false');
}
function openPicker(){
    if(!idle())return;
    const show=$('picker').hidden;closePop();
    if(show){
        $('picker').hidden=false;$('pick').setAttribute('aria-expanded','true');
        $('filter').value='';$('filter').focus();showSources();refresh();
    }
}
$('pick').onclick=openPicker;
$('appMode').onclick=()=>switchSource('app');
$('inputMode').onclick=()=>switchSource('input');
$('refresh').onclick=$('again').onclick=refresh;
$('filter').oninput=showSources;
$('filter').onkeydown=e=>{
    if(e.key==='Enter')$('apps').querySelector('button')?.click();
    if(e.key==='ArrowDown')$('apps').querySelector('button')?.focus();
};
const formats=['wav','mp3','flac'];
function defaultPrefs(){
    const profile=format=>({format,rate:48000,channels:2,bits:16,bitrate:192,compression:5});
    return {format:'wav',wav:profile('wav'),mp3:profile('mp3'),flac:profile('flac'),delay:0,threshold:-48,silenceMs:2000,leadMs:0,tailMs:0};
}
let prefs={...defaultPrefs(),...window.initialPreferences}, selectionOnly=false;
const quietTime=()=>prefs.silenceMs/1000+' s';
const trimHint=()=> 'Keep '+prefs.leadMs/1000+' s at the start and '+prefs.tailMs/1000+' s at the end.';
const controls=[];
function optionsFor(format,key,values,label){
    const el=$(format+key[0].toUpperCase()+key.slice(1));
    controls.push({el,format,key});
    for(const value of values){
        const opt=document.createElement('option');
        opt.value=String(value);opt.textContent=label(value);el.append(opt);
    }
}
const rateLabel=r=>r/1000+' kHz', channelLabel=c=>c===1?'Mono':'Stereo';
const bitsLabel=v=>v+'-bit PCM', bitrateLabel=v=>v+' kbps', compressionLabel=v=>'Level '+v;
for(const fmt of formats){
    optionsFor(fmt,'rate',[44100,48000],rateLabel);
    optionsFor(fmt,'channels',[1,2],channelLabel);
    $('choose-'+fmt).onclick=async()=>{
        if(busy())return;
        closePop();$('options').focus();
        if(prefs.format===fmt)return;
        prefs={...prefs,format:fmt};
        showFormat();
        try{await call('settings',{prefs});}
        catch(e){toast(e.message,true);}
    };
}
optionsFor('wav','bits',[16,24,32],bitsLabel);
optionsFor('mp3','bitrate',[96,128,160,192,224,256,320],bitrateLabel);
optionsFor('flac','compression',Array.from({length:13},(_,i)=>i),compressionLabel);
function showFormat(){
    set('exportLabel','Export '+prefs.format.toUpperCase());
    $('export').setAttribute('aria-label',$('exportLabel').textContent+' · '+(selectionOnly?'Selection':'Timeline'));
    for(const fmt of formats){
        const p=prefs[fmt];
        const encoding=fmt==='wav'?bitsLabel(p.bits):fmt==='mp3'?bitrateLabel(p.bitrate):compressionLabel(p.compression);
        set('summary-'+fmt,[rateLabel(p.rate),channelLabel(p.channels),encoding].join(' · '));
        $('choose-'+fmt).setAttribute('aria-checked',String(fmt===prefs.format));
    }
}
showFormat();
$('options').onclick=()=>{
    const show=$('menu').hidden;closePop();
    if(show){
        $('menu').hidden=false;$('options').setAttribute('aria-expanded','true');
        $('choose-'+prefs.format).focus();
    }
};
$('menu').onkeydown=e=>{
    if(e.key==='Tab'){closePop();$('options').focus();return;}
    if(!['ArrowDown','ArrowUp'].includes(e.key))return;
    e.preventDefault();
    const i=formats.findIndex(fmt=>$('choose-'+fmt)===document.activeElement);
    $('choose-'+formats[(i+formats.length+(e.key==='ArrowDown'?1:-1))%formats.length]).focus();
};
$('delay').oninput=()=>set('delayLabel',$('delay').value+' ms');
$('threshold').oninput=()=>set('thresholdLabel',$('threshold').value+' dB');
$('silenceSeconds').oninput=()=>{$('tailSeconds').max=$('silenceSeconds').value;};
function fillPrefs(values){
    for(const {format,key,el} of controls)el.value=String(values[format][key]);
    $('threshold').value=values.threshold;$('threshold').oninput();
    $('silenceSeconds').value=String(values.silenceMs/1000);$('silenceSeconds').oninput();
    $('leadSeconds').value=String(values.leadMs/1000);
    $('tailSeconds').value=String(values.tailMs/1000);
    $('delay').value=values.delay;$('delay').oninput();$('prefsError').hidden=true;
}
$('settings').onclick=()=>{
    if(busy())return;
    closePop();fillPrefs(prefs);$('githubError').hidden=true;
    $('preferences').showModal();$('prefForm').scrollTop=0;
};
$('github').onclick=async()=>{
    if($('github').disabled)return;
    $('githubError').hidden=true;
    enabled('github',false);
    try{await call('github');}
    catch(err){set('githubError',err.message);$('githubError').hidden=false;}
    finally{enabled('github',true);}
};
$('showCredits').onclick=()=>$('credits').showModal();
$('closeCredits').onclick=()=>$('credits').close();
$('closePrefs').onclick=$('cancelPrefs').onclick=()=>$('preferences').close();
$('restoreDefaults').onclick=()=>fillPrefs(defaultPrefs());
$('prefForm').onsubmit=async e=>{
    e.preventDefault();
    if($('applyPrefs').disabled)return;
    const updated=defaultPrefs();
    updated.format=prefs.format;updated.delay=Number($('delay').value);
    updated.threshold=Number($('threshold').value);
    updated.silenceMs=Math.round(Number($('silenceSeconds').value)*1000);
    if(!Number.isFinite(updated.silenceMs)||updated.silenceMs<100||updated.silenceMs>300000){
        set('prefsError','Set Auto Stop between 0.1 and 300 seconds.');$('prefsError').hidden=false;return;
    }
    const lead=Number($('leadSeconds').value),tail=Number($('tailSeconds').value);
    if(!$('leadSeconds').value.trim()||!Number.isFinite(lead)||lead<0||lead>10){
        set('prefsError','Set the silence at the start between 0 and 10 seconds.');
        $('prefsError').hidden=false;return;
    }
    updated.leadMs=Math.round(lead*1000);
    if(!$('tailSeconds').value.trim()||!Number.isFinite(tail)||tail<0||tail>updated.silenceMs/1000){
        set('prefsError','Set the silence at the end between 0 and '+updated.silenceMs/1000+' seconds.');
        $('prefsError').hidden=false;return;
    }
    updated.tailMs=Math.round(tail*1000);
    for(const {format,key,el} of controls)updated[format][key]=Number(el.value);
    enabled('applyPrefs',false);
    try{
        await call('settings',{prefs:updated});
        prefs=updated;showFormat();render();$('preferences').close();
    }catch(err){set('prefsError',err.message);$('prefsError').hidden=false;}
    finally{enabled('applyPrefs',true);}
};
document.addEventListener('pointerdown',e=>{
    if(!e.target.closest('#picker,#pick,#options,#menu'))closePop();
    if(!e.target.closest('#toast'))$('toast').hidden=true;
});
function viewState(){return {cursor,a,b,begin,span};}
function snapshot(){return {clips,revision,...viewState()};}
function projectHistory(){
    // Revision numbers only identify the saved state within a running session.
    const stripRevision=({revision,...state})=>state;
    return {current:viewState(),undo:undo.map(stripRevision),redo:redo.map(stripRevision)};
}
function loadHistory(history){
    if(!history)return;
    const revive=state=>({...state,revision:++counter});
    undo=history.undo.map(revive);
    redo=history.redo.map(revive);
    ({cursor,a,b,begin,span}=history.current);
}
function canSaveProject(){
    return clips.length>0 || undo.some(s=>s.clips.length) || redo.some(s=>s.clips.length);
}
function remember(s){
    undo.push(s);if(undo.length>120)undo.shift();
    redo=[];revision=++counter;paused=false;
}
function restore(s){
    ({clips,cursor,a,b,revision,begin,span}=s);
    roll=false;paused=false;render();
}
function unselect(at=cursor){a=b=cursor=clamp(at,0,total());paused=false;}
function reveal(at=cursor){
    if(span && (at<begin || at>begin+span))begin=clamp(Math.round(at-span*.35),0,total()-span);
}
function commit(out,at,sel=0,original=snapshot()){
    remember(original);
    clips=out;unselect(at);b=clamp(a+sel,a,total());
    if(total()<=span || !total())span=begin=0;
    begin=clamp(begin,0,total()-span);
    if(clips.length<2)roll=false;
    reveal();render();
}
let cutFlash=0;
function splitAtPlayhead(){
    const playing=mode==='play';
    if((!playing&&busy())||pendingStop||cursor<=0||cursor>=total())return;
    const out=replaceRange(clips,cursor,cursor);
    if(out.length===clips.length){
        if(!playing)toast('There is already a cut at the playhead.');
        return;
    }
    if(!playing){commit(out,cursor);return;}
    // Splits leave every sample and offset in place. The original list can
    // finish playing on the audio thread without a seek or a new stream.
    const keepDetail=detail?.key===detailKey();
    remember(snapshot());clips=out;roll=false;
    if(keepDetail)detail.key=detailKey();
    render();
    $('split').classList.add('flash');
    clearTimeout(cutFlash);
    cutFlash=setTimeout(()=>$('split').classList.remove('flash'),160);
    set('tip','Split at '+time(cursor)+'  ·  Press S or C to split again. Undo is available after playback.');
}
// Place a mouse or touch cut at press time. Keyboard and accessibility clicks
// have no pointer press and arrive with a click count of zero.
$('split').onpointerdown=e=>{
    if(e.button!==0||!e.isPrimary)return;
    e.preventDefault();splitAtPlayhead();
};
$('split').onclick=e=>{if(!e?.detail)splitAtPlayhead();};
function edit(op){
    if(op==='split')return splitAtPlayhead();
    if(busy())return;
    const n=total();
    if(op==='undo' && undo.length){redo.push(snapshot());restore(undo.pop());}
    if(op==='redo' && redo.length){undo.push(snapshot());restore(redo.pop());}
    if(op==='all' && n){a=cursor=0;b=n;paused=false;roll=false;render();}
    if(op==='clear'){unselect();roll=false;render();}
    if(op==='roll' && clips.length>1){
        roll=!roll;unselect();
        if(roll && !clips.some((c,i)=>i && (c.a || clips[i-1].b<takes.get(clips[i-1].id).frames))){
            toast('Trim the end of the left clip or start of the right clip first. A roll needs extra audio.');
        }
        render();
    }
    if(op==='paste' && clipboard.length){commit(replaceRange(clips,a,b,clipboard),a,duration(clipboard));}
    if(!picked())return;
    if(op==='copy' || op==='cut'){clipboard=range(clips,a,b);if(op==='copy')toast('Selection copied');}
    if(op==='delete' || op==='cut')commit(replaceRange(clips,a,b),a);
    if(op==='trim' && b-a<n){const out=range(clips,a,b);commit(out,0);fit();}
}
const minSpan=()=>Math.min(total(),Math.round(RATE/50));
const maxZoom=()=>total()?Math.max(0,Math.log2(total()/minSpan())):0;
function zoomTo(amount,ratio=.5,anchor=null){
    if(!idle()||drag||!total())return;
    const width=clamp(Math.round(amount),minSpan(),total());
    const pivot=anchor??begin+ratio*visible();
    span=(width>=total()?0:width);
    begin=span?clamp(Math.round(pivot-ratio*width),0,total()-width):0;
    render();
}
function zoom(factor){
    const anchor=picked()?(a+b)/2:cursor;
    zoomTo(visible()*factor,clamp((anchor-begin)/visible(),0,1));
}
function fit(){if(!busy()){span=begin=0;render();}}
$('zoom').oninput=e=>zoomTo(total()/2**(maxZoom()*e.target.value/1000),.5,
    clamp(picked()?(a+b)/2:cursor,begin,begin+visible()));
$('fit').onclick=fit;$('plus').onclick=()=>zoom(.5);$('minus').onclick=()=>zoom(2);
for(const op of ['undo','redo','cut','trim','clear','roll'])$(op).onclick=()=>edit(op);

// Work only with source frame offsets. Audio never crosses into the browser.
function enabled(id,v){$(id).disabled=!v;}
function meter(l=0,r=0){
    const db=x=>x>0?20*Math.log10(x/32768):-Infinity;
    const v=Math.max(db(l),db(r));
    set('peak',isFinite(v)?v.toFixed(1)+' dB':'−∞ dB');
    const bars=document.querySelectorAll('.meter i');
    for(const [i,x] of [l,r].entries())bars[i].style.left=clamp((db(x)+60)/.6,0,100)+'%';
}
function monitor(data){
    let l=0,r=0;
    for(let i=0;i<data.length;i+=4){
        l=Math.max(l,-data[i],data[i+1]);r=Math.max(r,-data[i+2],data[i+3]);
    }
    meter(l,r);
}
function updateClock(){
    const durationText=time(total());
    set('time',time(cursor));set('total',durationText);
    $('timing').classList.toggle('hours',durationText.length>9);
    const inView=cursor>=begin && cursor<=begin+visible();
    $('head').hidden=!inView;
    $('head').style.left=clamp(X(cursor),6,viewWidth()-6)+'px';
}
function render(){
    const n=total(), free=idle(), recording=mode==='record', playing=mode==='play', testing=mode==='test';
    const armed=mode==='armed';
    updateClock();
    for(const id of ['appMode','inputMode','pick','refresh','new','open','settings','options','exportAll','exportSel'])enabled(id,free);
    for(const id of ['fit','home','last'])enabled(id,free&&n);
    enabled('test',!!source&&(free||testing)&&!pendingStop);
    $('test').setAttribute('aria-pressed',String(testing&&!pendingStop));
    set('testLabel',testing?'Testing…':'Test levels');
    const automatic=armed||(recording&&live?.auto);
    enabled('autoRecord',!!source&&(free||automatic)&&!pendingStop);
    $('autoRecord').setAttribute('aria-pressed',String(!!automatic&&!pendingStop));
    $('autoRecord').title=armed?'Cancel Auto Record (Esc)':automatic?'Stop this take now and keep all recorded audio':
        !source?'Select a source to use Auto Record':
        'Record one clip when sound reaches '+prefs.threshold+' dB. Stop after '+quietTime()+' of silence. '+trimHint();
    $('triggerMark').hidden=!(automatic||testing)||prefs.threshold< -60;
    $('triggerMark').style.setProperty('--ratio',(prefs.threshold+60)/60);
    $('triggerMark').title='Audio threshold at '+prefs.threshold+' dB';
    $('exportAll').setAttribute('aria-pressed',String(!selectionOnly));
    $('exportSel').setAttribute('aria-pressed',String(selectionOnly));
    enabled('export',free&&n&&(!selectionOnly||picked()));
    $('export').title=selectionOnly&&!picked()?'Drag on the waveform to select audio':
        'Export '+(selectionOnly?'selection':'timeline')+' (Ctrl+E)';
    $('export').setAttribute('aria-label',$('exportLabel').textContent+' · '+(selectionOnly?'Selection':'Timeline'));
    enabled('save',free&&canSaveProject());
    for(const id of ['cut','clear'])enabled(id,free&&picked());
    for(const id of ['zoom','plus'])enabled(id,free&&n>minSpan()&&(id==='zoom'||visible()>minSpan()));
    enabled('minus',free&&span);enabled('undo',free&&undo.length);enabled('redo',free&&redo.length);
    enabled('split',(playing||free&&cursor>0&&cursor<n)&&!pendingStop);
    $('split').classList.toggle('on',playing);
    enabled('speed',(free||playing)&&!pendingStop);
    enabled('resetSpeed',(free||playing)&&!pendingStop&&speedPercent!==100);
    enabled('roll',free&&clips.length>1);enabled('trim',free&&picked()&&b-a<n);
    enabled('play',(playing||free)&&n&&!pendingStop);enabled('stop',(playing||recording||testing||armed||paused)&&!pendingStop);
    enabled('loop',!!n&&(playing||free));enabled('record',(free||recording||armed)&&!pendingStop);
    $('play').innerHTML=svg(playing?'pause':'play');
    $('loop').classList.toggle('on',repeat);$('roll').classList.toggle('on',roll);
    $('roll').setAttribute('aria-pressed',String(roll));$('loop').setAttribute('aria-pressed',String(repeat));
    $('stop').classList.toggle('live',recording);
    $('record').classList.toggle('live',recording);
    $('record').classList.toggle('armed',armed);
    $('record').querySelector('span').textContent=armed?'Cancel':recording?'Stop':n?'Append':'Record';
    $('record').title=armed?'Cancel Auto Record (Esc)':recording?'Stop recording (K)':n?'Record another take at the end (Ctrl+R)':'Record the selected source (Ctrl+R)';
    $('record').setAttribute('aria-label',$('record').title);
    $('dirty').hidden=!dirty();
    const status=recording?(live?.started?'Recording':'Connecting…'):testing?'Testing levels':playing?'Playing':mode==='file'?'Working…':paused?'Paused':source?'Ready to record':'Ready';
    const waiting=live?.ready?'Waiting for audio':'Connecting…';
    set('status',pendingStop?'Stopping…':armed?waiting:status);
    $('status').className=armed?'armed':recording?'recording':playing||testing?'playing':'';
    $('empty').hidden=!!n;
    set('guide',recording?'Connecting to Windows Audio…':source?'Ready to record':
        isInput()?'Select an input to start recording':'Select an app to start recording');
    set('guide2',source?'Hold Test levels to check the signal. Press Record or switch on Auto Record.':'You can also open a saved project or WAV to continue editing.');
    if(armed){
        set('guide',waiting);
        set('guide2','Recording starts when either channel reaches '+prefs.threshold+' dB.');
    }else if(testing){
        set('guide','Testing levels');set('guide2','Release to stop. No audio is saved.');
    }else if(!n && !recording && canSaveProject()){
        set('guide','The timeline is empty');
        set('guide2',undo.length?'Press Ctrl+Z to restore the last edit.':'Press Ctrl+Y to redo the last edit.');
    }
    set('start',time(a));set('end',time(b));set('length',time(b-a));
    set('count',many(clips.length,'clip'));
    $('clear').style.visibility=picked()?'visible':'hidden';
    let tip=isInput()?'Only the selected input is recorded. Mono audio plays on both channels.':
        'Only the selected app and its child processes are recorded.';
    if(n)tip='Drag to select  ·  Shift-drag a cut to roll  ·  Drag a top corner to trim  ·  Scroll to zoom';
    if(picked())tip='Space plays the selection. Ripple cut removes it. Trim keeps only the selection.';
    if(roll)tip='Drag a vertical cut to roll it. Trim a clip edge first to make extra audio available.';
    if(selectionOnly&&!picked()&&n&&free)tip='Drag on the waveform to select audio for export.';
    if(testing)tip='Release Test levels to stop. No audio is saved.';
    if(armed)tip='Waiting for sound at '+prefs.threshold+' dB. Auto Record will stop after '+quietTime()+' of silence. Press Esc to cancel.';
    if(recording)tip=live.frames>RATE*2&&!live.signal?
        (isInput()?'No signal yet. Check your input level, mute switch and Windows microphone permissions.':
        'No signal yet. Start playback in the selected app or check the source.'):
        'Recording '+live.name+' at the end of the timeline.';
    if(recording&&live.auto)tip='Auto Record will stop after '+quietTime()+' below '+prefs.threshold+' dB. '+trimHint();
    if(playing)tip='Press S or C to split at the playhead. Drag the speed knob up or down. Space pauses playback.';
    set('tip',tip);
    const z= maxZoom()?Math.log2(n/visible())/maxZoom():0;
    $('zoom').value=1000*z;$('zoom').style.setProperty('--value',z*100+'%');
    draw();scheduleDetail();
}
let playStart=0, stopReason='', afterStop=null;
let speedPercent=100,knobDrag=null;
const knob=$('speed');
function setSpeed(value){
    if((!idle()&&mode!=='play')||!Number.isFinite(value))return;
    const percent=clamp(Math.round(value/5)*5,25,200);
    if(percent!==speedPercent&&mode==='play')send('speed',{percent});
    speedPercent=percent;
    const angle=(percent-100)*(percent<100?1.8:1.35);
    knob.style.setProperty('--angle',angle+'deg');
    knob.setAttribute('aria-valuenow',String(percent));
    const label=(percent/100).toFixed(2)+'×';
    knob.setAttribute('aria-valuetext',label);
    set('speedValue',label);
    enabled('resetSpeed',percent!==100&&!pendingStop);
}
knob.onpointerdown=e=>{
    if(e.button!==0||!e.isPrimary||knob.disabled)return;
    e.preventDefault();knob.setPointerCapture(e.pointerId);
    knobDrag={id:e.pointerId,x:e.clientX,y:e.clientY,percent:speedPercent};
    knob.classList.add('dragging');
};
knob.onpointermove=e=>{
    if(knobDrag?.id!==e.pointerId)return;
    const dx=e.clientX-knobDrag.x,dy=knobDrag.y-e.clientY;
    setSpeed(knobDrag.percent+(Math.abs(dy)>=Math.abs(dx)?dy:dx));
};
knob.onlostpointercapture=knob.onpointercancel=knob.onpointerup=e=>{
    if(knobDrag?.id===e.pointerId){knobDrag=null;knob.classList.remove('dragging');}
};
knob.onwheel=e=>{
    if(knob.disabled)return;
    e.preventDefault();setSpeed(speedPercent-Math.sign(e.deltaY)*5);
};
knob.onkeydown=e=>{
    const keys={ArrowUp:5,ArrowRight:5,ArrowDown:-5,ArrowLeft:-5,PageUp:25,PageDown:-25,Home:25-speedPercent,End:200-speedPercent};
    if(!Object.hasOwn(keys,e.key))return;
    e.preventDefault();e.stopPropagation();setSpeed(speedPercent+keys[e.key]);
};
knob.ondblclick=$('resetSpeed').onclick=()=>setSpeed(100);
function stop(reason='stop',after=null){
    if(idle()){paused=false;if(after)after();render();return;}
    if(mode==='file'||pendingStop)return;
    if(mode==='test'||mode==='armed')meter();
    pendingStop=true;stopReason=reason;afterStop=after;send('stop');render();
}
function done(){
    mode='idle';pendingStop=false;
    meter();render();
    const fn=afterStop;afterStop=null;stopReason='';fn?.();
}
const captureTarget=()=>isInput()?{input:source.device}:{app:source.pid};
let testHold=null;
async function testLevels(hold){
    if(busy()||!source)return;
    closePop();testHold=hold;mode='test';meter();render();
    try{
        await call('test',{target:captureTarget()},v=>{
            if(!pendingStop&&v.event==='levels')meter(...v.levels);
        });
    }catch(e){toast(e.message,true);}
    finally{testHold=null;done();}
}
function releaseTest(){
    if(mode==='test')stop();
}
const testButton=$('test');
testButton.onpointerdown=e=>{
    if(e.button!==0||!e.isPrimary||busy()||!source)return;
    e.preventDefault();testButton.setPointerCapture(e.pointerId);
    return testLevels(e.pointerId);
};
testButton.onpointerup=testButton.onpointercancel=testButton.onlostpointercapture=e=>{
    if(testHold===e.pointerId)releaseTest();
};
testButton.onkeydown=e=>{
    if(e.key!==' '&&e.key!=='Enter')return;
    e.preventDefault();e.stopPropagation();
    if(!e.repeat)return testLevels(e.key);
};
testButton.onkeyup=e=>{if(testHold===e.key)releaseTest();};
testButton.onblur=()=>{if(typeof testHold==='string')releaseTest();};
window.addEventListener('blur',releaseTest);
document.addEventListener('visibilitychange',()=>{if(document.hidden)releaseTest();});
function showPosition(at,origin){
    cursor=origin+at;
    const prev=begin;
    // Step by predictable distances so the waveform for the next view
    // can be ready before the playhead crosses the right edge.
    if(span&&cursor>begin+span){
        const steps=Math.ceil((cursor-begin-span)/pageStep());
        begin=Math.min(total()-span,begin+steps*pageStep());
    }else reveal();
    if(prev!==begin){scheduleDetail();draw();}
    updateClock();
    // Meter the last 30 ms of the preview, including both sides of an edit.
    const peaks=[0,0,0,0];
    for(const {id,a,b} of range(clips,Math.max(origin,cursor-1440),cursor)){
        takes.get(id).wave.read(a,b,peaks);
    }
    monitor(peaks);
}
async function play(){
    if(mode==='play'){stop('pause');return;}
    if(busy()||!total())return;
    closePop();
    const limit=picked()?b:total();
    playStart=picked()&&(!paused||cursor<a||cursor>=b)?a:cursor>=limit?0:cursor;
    cursor=playStart;paused=false;
    mode='play';reveal();render();
    const delay=prefs.delay*RATE/1000, loopStart=picked()?a:0,firstStart=playStart;
    let lastFrame=0,previousFrames=0,lastDevice=0,previousDevice=0;
    // Keep just the output-clock reports spanned by the optional delay.
    // The requested knob value can differ from the rate currently heard.
    const marks=[{device:0,source:0,speed:speedPercent}];
    let scheduled=0,stamp=0,rate=0,advancing=false,shown=0;
    function present(offset,extra=0){
        // Resolve the playhead using the rate actually reaching the device.
        // The knob may already reflect a later packet in the output queue.
        const position=previousDevice+lastDevice;
        const device=Math.max(0,position-offset+extra);
        if(!delay){
            shown=Math.max(shown,Math.min(limit-playStart,lastFrame+Math.round(extra*rate/100)));
            showPosition(shown,playStart);return;
        }
        while(marks.length>1&&marks[1].device<=device)marks.shift();
        const [left,right]=marks;
        let frame=left.source;
        if(device>position){
            frame=previousFrames+lastFrame+Math.round((device-position)*rate/100);
        }else if(right){
            const dx=device-left.device;
            if(left.speed===right.speed){
                frame+=Math.round(dx*(right.source-left.source)/(right.device-left.device));
            }else{
                // Two slopes meet at the queued rate change between reports.
                const from=left.source+dx*left.speed/100;
                const to=right.source-(right.device-device)*right.speed/100;
                frame=clamp(Math.round(left.speed<right.speed?Math.max(from,to):Math.min(from,to)),left.source,right.source);
            }
        }
        // Wrap a delayed display across a loop without delaying the next pass.
        shown=Math.max(shown,Math.min(previousFrames+limit-playStart,frame));
        const wrapped=shown-(limit-firstStart);
        if(wrapped>0)showPosition(1+(wrapped-1)%(limit-loopStart),loopStart);
        else showPosition(shown,firstStart);
    }
    function paintPosition(){
        scheduled=0;
        if(pendingStop)return;
        // Never replay a backlog of old positions. Interpolate at most one
        // device period, and only when the endpoint is actually advancing.
        const age=performance.timeOrigin+performance.now()-stamp;
        // After a blocked refresh, wait for the next current report. Check
        // wall time too in case Windows adjusted its clock since launch.
        if(age>=40&&Date.now()-stamp>=40)return;
        const extra=advancing&&age>=0&&age<40?Math.round(Math.min(age,10)*RATE/1000):0;
        present(delay,extra);
    }
    try{
        let result;
        while(true){
            lastFrame=lastDevice=0;
            if(!delay)shown=0;
            result=await call('play',{clips:range(clips,playStart,limit),speed:speedPercent},v=>{
                if(pendingStop)return;
                const device=v.device??v.at;
                advancing=device>lastDevice;
                lastFrame=v.at;
                lastDevice=device;
                rate=v.speed??100;
                stamp=v.stampMs;
                if(delay)marks.push({device:previousDevice+lastDevice,source:previousFrames+lastFrame,speed:rate});
                if(!stamp||typeof requestAnimationFrame!=='function'){present(delay);return;}
                if(!scheduled)scheduled=requestAnimationFrame(paintPosition);
            });
            if(scheduled){cancelAnimationFrame(scheduled);scheduled=0;}
            if(!pendingStop)present(delay);
            if(!repeat||pendingStop||result.stopped)break;
            previousFrames+=lastFrame;
            previousDevice+=lastDevice;
            playStart=loopStart;
        }
        // Let a delayed display finish the final frames after the device clock
        // stops. Never project ahead of the final position reported by WASAPI.
        if(delay&&!result.stopped&&!pendingStop){
            const end=performance.now()+prefs.delay;
            let remaining=delay;
            while(!pendingStop&&remaining>0){
                await new Promise(resolve=>setTimeout(resolve,10));
                remaining=Math.max(0,Math.round((end-performance.now())*RATE/1000));
                if(!pendingStop)present(remaining);
            }
        }
        // Keep the exact frame shown when Pause was pressed, including
        // latency compensation. Ignore the output driver's final callback.
        paused=stopReason==='pause'&&cursor<limit;
        if(!paused)cursor=picked()?a:result.stopped?playStart:0;
    }catch(e){toast(e.message,true);}
    finally{if(scheduled)cancelAnimationFrame(scheduled);}
    reveal();done();
}
function seek(at){
    if(mode==='play')return stop('seek',()=>seek(at));
    if(busy())return;
    unselect(at);reveal();render();
}
function updateLive(v,trim=0){
    const values=decode(v.peaks);
    live.wave.push(values);live.frames=v.frames;live.signal=v.signal;
    monitor(values);
    if(!live.clip){
        live.clip={id:live.id,a:0,b:0};clips=[...clips,live.clip];
    }
    // Trim only the timeline. Both edges remain recoverable in a project.
    live.clip.a=live.auto?Math.max(0,live.leadingFrames-Math.round(prefs.leadMs*RATE/1000)):0;
    live.clip.b=live.frames-trim;
    cursor=total();
    span=cursor>RATE*30?RATE*30:0;
    begin=span?cursor-span:0;
    render();
}
async function record(auto=false){
    if(mode==='record'||mode==='armed'){stop();return;}
    if(busy())return;
    if(!source){openPicker();return;}
    closePop();
    const original=snapshot(),id=next,wasPaused=paused,wasRoll=roll;
    live={id,name:source.name,auto,frames:0,signal:false,leadingFrames:0};
    function beginTake(leadingFrames){
        if(leadingFrames!==undefined)live.leadingFrames=leadingFrames;
        if(live.wave)return;
        live.wave=new WaveData();takes.set(id,live);
        mode='record';roll=false;unselect(total());reveal();
    }
    if(auto)mode='armed';else beginTake();
    meter();render();
    let added=false;
    try{
        const value=await call('record',{
            target:captureTarget(),name:live.name,id,
            threshold:auto?prefs.threshold:undefined,silence_ms:auto?prefs.silenceMs:0,
            lead_ms:auto?prefs.leadMs:0
        },v=>{
            if(v.event==='armed'){live.ready=true;render();}
            if(v.event==='levels'&&mode==='armed'&&!pendingStop)meter(...v.levels);
            if(v.event==='started'){beginTake(v.leadingFrames);live.started=true;render();}
            if(v.event==='peak')updateLive(v);
        });
        if(value){
            beginTake(value.leadingFrames);
            // Stopping early leaves the ending untouched. The trigger
            // already established the start of an automatic take.
            const trim=auto?Math.max(0,(value.quietFrames??0)-Math.round(prefs.tailMs*RATE/1000)):0;
            updateLive(value,trim);
            next++;remember(original);added=true;
            delete live.clip;
            span=begin=0;
            unselect(duration(original.clips));
            if(value.warning)toast(value.warning,true);
            else if(!live.signal)toast('No audio signal detected in this take. Check the source or undo to remove it.',true);
        }
    }catch(e){toast(e.message,true);}
    if(!added&&live.wave){takes.delete(id);restore(original);paused=wasPaused;roll=wasRoll;}
    live=null;done();
}
function resetState(){
    next=1;clips=[];takes=new Map();undo=[];redo=[];clipboard=[];
    span=begin=0;roll=repeat=selectionOnly=false;
    saved=revision=++counter;
    unselect(0);set('name','Untitled session');
}
async function save(project){
    if(busy()||(project?!canSaveProject():!total()))return false;
    const selection=!project&&selectionOnly;
    if(selection&&!picked()){toast('Select audio on the waveform first.');return false;}
    closePop();mode='file';render();
    try{
        const label=name()==='Untitled session'?'Recording':name();
        const value=await call('save',{
            project, clips:selection?range(clips,a,b):clips,
            name:label+(selection?' - selection':''),
            history:project?projectHistory():undefined,
            preset:project?undefined:prefs[prefs.format]
        },v=>{if(v.event==='encoding')set('status','Exporting '+prefs.format.toUpperCase()+'…');});
        if(!value)return false;
        if(project){saved=revision;set('name',value.name);}
        toast((project?'Project saved  ·  ':'Exported  ·  ')+value.file);
        return true;
    }catch(e){toast(e.message,true);return false;}
    finally{mode='idle';render();}
}
function askSave(){
    if(!dirty())return Promise.resolve(true);
    const d=$('confirm');
    return new Promise(resolve=>{
        d.returnValue='cancel';d.onclose=async()=>{
            if(d.returnValue==='save')resolve(await save(true));
            else resolve(d.returnValue==='discard');
        };
        $('discard').onclick=()=>d.close('discard');
        $('keep').disabled=!canSaveProject();$('keep').onclick=()=>d.close('save');
        $('cancel').onclick=()=>d.close('cancel');
        d.showModal();$('cancel').focus();
    });
}
async function changeSession(op){
    if(mode==='play'||mode==='record'||mode==='armed'||mode==='test'){
        if(pendingStop)afterStop=()=>changeSession(op);
        else stop('close',()=>changeSession(op));
        return;
    }
    if(!idle()||$('confirm').open)return;
    if(drag)cancelDrag();
    closePop();$('help').close();$('credits').close();$('preferences').close();
    if(!await askSave())return;
    if(op==='exit'){send('exit');return;}
    mode='file';render();
    try{
        if(op==='new'){await call('new');resetState();}
        else{
            const loaded=new Map();
            const value=await call('open',{},v=>{
                if(!loaded.has(v.id))loaded.set(v.id,new WaveData());
                loaded.get(v.id).push(decode(v.peaks));
            });
            if(!value)return;
            resetState();
            for(const t of value.takes){
                takes.set(t.id,{...t,wave:loaded.get(t.id)});next=Math.max(next,t.id+1);
            }
            clips=value.clips;loadHistory(value.history);set('name',value.name);
        }
    }catch(e){toast(e.message,true);}
    finally{mode='idle';render();}
}
window.requestClose=()=>changeSession('exit');
$('record').onclick=()=>record();$('play').onclick=play;$('stop').onclick=()=>stop();
$('autoRecord').onclick=()=>{
    if(mode==='armed'||(mode==='record'&&live.auto))stop();
    else if(idle()&&source)return record(true);
};
$('home').onclick=()=>seek(0);$('last').onclick=()=>seek(total());
$('loop').onclick=()=>{repeat=!repeat;render();};
$('new').onclick=()=>changeSession('new');$('open').onclick=()=>changeSession('open');
$('save').onclick=()=>save(true);$('export').onclick=()=>save(false);
$('exportAll').onclick=()=>{selectionOnly=false;render();};
$('exportSel').onclick=()=>{selectionOnly=true;render();};

const wave=$('wave'),mini=$('mini'), L=34,R=15,TOP=30,BAND=24;
const viewWidth=()=>wave.clientWidth;
const inner=()=>viewWidth()-L-R;
const X=frame=>L+(frame-begin)*inner()/visible();
const frameAt=x=>clamp(Math.round(begin+(x-L)*visible()/inner()),0,total());
function surface(c){
    const w=c.clientWidth,h=c.clientHeight,d=devicePixelRatio;
    if(c.width!==Math.round(w*d)||c.height!==Math.round(h*d)){
        c.width=Math.round(w*d);c.height=Math.round(h*d);
    }
    const ctx=c.getContext('2d');ctx.setTransform(d,0,0,d,0,0);
    ctx.clearRect(0,0,w,h);return ctx;
}
function line(ctx,x1,y1,x2,y2,color){
    ctx.strokeStyle=color;ctx.lineWidth=1;ctx.beginPath();ctx.moveTo(x1,y1);ctx.lineTo(x2,y2);ctx.stroke();
}
function box(ctx,x,y,w,h,color){ctx.fillStyle=color;ctx.fillRect(x,y,w,h);}
function interval(){
    const target=visible()*97/inner()/RATE;
    const m=10**Math.floor(Math.log10(target));
    return Math.max(1,Math.round(([1,2,5,10].find(n=>n*m>=target)||10)*m*RATE));
}
function ruler(ctx,w,h){
    const step=interval();
    box(ctx,0,0,w,TOP,'#191b1e');
    ctx.font='11px Consolas,monospace';ctx.textAlign='left';
    for(let i=Math.floor(begin/step);i*step<=begin+visible();i++){
        const x=Math.floor(X(i*step))+.5;
        if(x>=L){
            line(ctx,x,TOP-8,x,h,'#303338');
            const label=time(i*step,step<RATE);
            ctx.fillStyle='#a0a7b0';
            if(x+ctx.measureText(label).width+5<w)ctx.fillText(label,x+3,16);
        }
        for(let j=1;j<=4;j++){
            const xx=Math.floor(X((i+j/5)*step))+.5;
            if(xx<L||xx>w-R)continue;
            line(ctx,xx,TOP-4,xx,TOP,'#42464b');
            line(ctx,xx,TOP,xx,h,'#ffffff08');
        }
    }
    line(ctx,0,TOP-.5,w,TOP-.5,'#35383c');
}
function paintBars(ctx,info,x0,x1,left,right,scale,top,h,small){
    const {c}=info;
    const data=takes.get(c.id)?.wave;
    if(!data)return;
    const ink=color(c.id)[0];
    const bar=[0,0,0,0];
    const precise=!small&&detail?.key===detailKey()&&!drag?.kind;
    const hh=small?h*.47:h*.225;
    const amp=hh/32768;
    ctx.fillStyle=ink;
    for(let x=Math.floor(left);x<right;x++){
        if(precise && x>=L&&x<L+inner()){
            const i=4*(x-L);
            for(let k=0;k<4;k++)bar[k]=detail.data[i+k];
        }else{
            bar[0]=bar[1]=bar[2]=bar[3]=0;
            // The projected clip start already includes the viewport offset.
            const first=c.a+(Math.max(x,x0)-x0)*scale;
            const last=c.a+(Math.min(x+1,x1)-x0)*scale;
            data.read(Math.max(c.a,first),Math.min(c.b,last),bar);
        }
        if(small){
            const hi=Math.max(bar[1],bar[3]),lo=Math.min(bar[0],bar[2]);
            ctx.fillRect(x,top+h/2-hi*amp,1,Math.max(1,(hi-lo)*amp));
        }else{
            for(let k=0;k<2;k++){
                const mid=top+h*(.25+.5*k);
                ctx.fillRect(x,mid-bar[k*2+1]*amp,1,Math.max(1,(bar[k*2+1]-bar[k*2])*amp));
            }
        }
    }
}
function draw(){
    const ctx=surface(wave),w=viewWidth(),h=wave.clientHeight;
    if(w<=L+R||h<=TOP)return;
    const entries=occurrences(clips),n=total();
    const top=TOP+(n?BAND:0),ch=h-top;
    const m=surface(mini),mh=mini.clientHeight;
    const dpr=devicePixelRatio;
    for(const info of entries){
        const {c,start,end}=info;
        const x0=X(start),x1=X(end), left=Math.max(L,x0),right=Math.min(w-R,x1);
        const mx=L+start*inner()/n, mx2=L+end*inner()/n;
        m.globalAlpha=.53;
        paintBars(m,info,mx,mx2,mx,mx2,n/inner(),4,mh-8,true);
        m.globalAlpha=1;
        if(right<=left)continue;
        const [ink,bg,shade]=color(c.id);
        box(ctx,left,TOP,right-left,h-TOP,bg);
        box(ctx,left,TOP,right-left,BAND,shade);
        if(right-left>40){
            ctx.save();ctx.beginPath();ctx.rect(left+6,TOP,right-left-12,BAND);ctx.clip();
            ctx.font='600 11px "Segoe UI",sans-serif';ctx.textAlign='left';ctx.fillStyle=ink;
            ctx.fillText(pad(c.id)+'    '+takes.get(c.id).name,left+12,TOP+16);
            ctx.restore();
        }
    }
    ruler(ctx,w,h);
    for(let k=0;k<2;k++){
        const mid=top+ch*(.25+.5*k);
        line(ctx,L,mid+.5,w-R,mid+.5,n?'#ffffff2b':'#2b2e33');
        for(const side of [-1,1]){
            line(ctx,L,mid+ch*.125*side,w-R,mid+ch*.125*side,'#ffffff0a');
        }
        ctx.fillStyle='#7d858d';ctx.font='11px Consolas';ctx.textAlign='center';
        ctx.fillText(k?'R':'L',17,mid+4);
    }
    line(ctx,L,top+ch*.5,w-R,top+ch*.5,'#ffffff0e');
    for(const info of entries){
        const {c,start,end,i}=info;
        const x0=X(start),x1=X(end),left=Math.max(L,x0),right=Math.min(w-R,x1);
        if(right<=left)continue;
        paintBars(ctx,info,x0,x1,left,right,visible()/inner(),top,ch,false);
        const ink=color(c.id)[0];
        for(const x of [x0,x1]){
            if(x<L-1||x>w-R+1)continue;
            const center=x===x0?x+5:x-5;
            box(ctx,x-1,TOP,1.8,h-TOP,'#0c1115');
            if(x1-x0>18 && !roll)box(ctx,center-1,TOP+6,2,12,ink+'a8');
        }
        if((roll||(drag?.kind==='roll'&&drag.i+1===i))&&i&&x0>=L && x0<=w-R){
            box(ctx,x0-1,TOP,2,h-TOP,'#ff9b55');
            box(ctx,x0-10,TOP+1,20,22,'#ff9b55');
            box(ctx,x0-3,TOP+6,1.5,12,'#3a221a');box(ctx,x0+1.5,TOP+6,1.5,12,'#3a221a');
        }
    }
    if(picked()){
        const x0=X(a),x1=X(b);
        const l=Math.max(L,x0),r=Math.min(w-R,x1);
        if(r>l){
            box(ctx,l,0,r-l,h,'#ffad6030');
            for(const x of [x0,x1])if(x>=L-1&&x<=w-R+1){
                box(ctx,x-.75,0,1.5,h,'#ffab66');
                box(ctx,x-4,0,8,7,'#ffab66');
            }
        }
    }
    const left=L+(n?begin/n*inner():0),right=left+(n?visible()/n:1)*inner();
    if(n){
        if(span){
            box(m,L,1,left-L,mh-2,'#0c0e1277');box(m,right,1,w-R-right,mh-2,'#0c0e1277');
        }
        const ww=Math.max(right-left,2);
        box(m,left,3,ww,mh-6,'#d8e2ed0e');
        m.strokeStyle=span?'#969da7':'#40464b';m.lineWidth=1/dpr;m.strokeRect(left,3.5,ww,mh-7);
        if(ww>18)for(const x of [left+4,right-5])box(m,x,mh*.3,2,mh*.4,'#878f99');
        // Use the overview scale even when the main view is panned or zoomed.
        // Draw after the viewport shading so off-screen cuts remain visible.
        for(const {i,start} of entries){
            if(!i)continue;
            const x=Math.round((L+start/n*inner())*dpr)/dpr;
            box(m,x-1,4,3,mh-8,'#100e0da0');
            box(m,x,4,1,mh-8,'#ffab66');
        }
    }else line(m,L,mh/2,w-R,mh/2,'#34383d');
    updateClock();
}
const pageStep=()=>Math.max(1,Math.round(span*.65));
function detailKey(at=begin){return [revision,at,visible(),inner()].join('/');}
let detailTimer=0;
const pendingDetails=new Set(),nextViews=new Map();
async function fetchDetail(at){
    const key=detailKey(at);
    if(detail?.key===key||pendingDetails.has(key)||nextViews.has(key))return;
    pendingDetails.add(key);
    try{
        const values=await call('detail',{clips:range(clips,at,at+visible()),pixels:inner()});
        if(!values||key!==detailKey(at)||drag||(!idle()&&mode!=='play'))return;
        const view={key,data:decode(values)};
        if(at===begin){detail=view;draw();}
        else if(mode==='play'&&at>begin&&at<=begin+pageStep()*5)nextViews.set(key,view);
    }catch(e){if(key===detailKey()&&idle())toast(e.message,true);}
    finally{pendingDetails.delete(key);}
}
function scheduleDetail(){
    clearTimeout(detailTimer);
    if(mode!=='play')nextViews.clear();
    if(!total()||(!idle()&&mode!=='play')||drag||inner()<1||inner()>8192||visible()>inner()*BLOCK)return;
    if(mode!=='play'){
        detailTimer=setTimeout(()=>fetchDetail(begin),50);return;
    }
    // During playback, the detail worker stays ahead of scrolling. Without
    // these views one 5 ms overview peak could fill a quarter of the screen.
    const current=nextViews.get(detailKey());
    if(current)detail=current;
    const pages=span?clamp(Math.ceil(RATE*.025*(speedPercent/100)/pageStep()),1,5):0;
    const needed=new Set();
    const end=picked()?b:total();
    for(let i=0;i<=pages;i++){
        const at=span?Math.min(total()-span,begin+i*pageStep()):begin;
        needed.add(detailKey(at));
        fetchDetail(at);
        if(at+visible()>=end)break;
    }
    for(const key of nextViews.keys())if(!needed.has(key))nextViews.delete(key);
}
function pointer(e){
    const rect=wave.getBoundingClientRect();
    return {x:e.clientX-rect.left,y:e.clientY-rect.top};
}
function hit(x,y,shift=false){
    const entries=occurrences(clips);
    // Shift takes precedence over a trim grip or a selection edge at a join.
    // Only boundaries between two visible clips can be rolled.
    if((roll||shift)&&y>=TOP){
        let nearest=null,distance=roll?13:7;
        for(let i=0;i<entries.length-1;i++){
            const edge=X(entries[i].end),d=Math.abs(edge-x);
            if(edge<L||edge>viewWidth()-R||d>=distance)continue;
            nearest=entries[i];distance=d;
        }
        if(nearest)return {kind:'roll',i:nearest.i,bound:nearest.end};
    }
    if(!roll && y>=TOP&&y<TOP+BAND){
        for(const {start,end,i} of entries){
            const l=X(start),r=X(end);
            if(x<l||x>r)continue;
            const tolerance=Math.min(11,(r-l)/2);
            if(x-l<=tolerance)return {kind:'in',i,bound:start};
            if(r-x<=tolerance)return {kind:'out',i,bound:end};
        }
    }
    if(picked()&&y>=TOP&&Math.min(Math.abs(X(a)-x),Math.abs(X(b)-x))<6){
        return {kind:'select',anchor:Math.abs(X(a)-x)<Math.abs(X(b)-x)?b:a,resize:true};
    }
    return {kind:y<TOP?'seek':'select'};
}
function hover(e){
    // Advertise the roll gesture before the user presses Shift.
    const {x,y}=pointer(e),h=hit(x,y,true);
    wave.style.cursor=!idle()?'default':h.i!==undefined||h.resize?'ew-resize':y<TOP?'pointer':'crosshair';
    wave.title=!idle()?'':h.kind==='roll'?(roll?'Drag to roll this cut':'Shift-drag to roll this cut'):h.i!==undefined?'Drag to trim or restore this edge':'';
}
function bubble(x,s){
    const el=$('bubble');el.hidden=false;el.textContent=s;
    el.style.left=clamp(x-el.offsetWidth/2,5,viewWidth()-el.offsetWidth-5)+'px';
}
function cancelDrag(){
    if(!drag)return;
    const old=drag.original;
    drag=null;$('bubble').hidden=true;
    if(old)restore(old);else render();
}
wave.onpointerdown=e=>{
    if(e.button!==0||!total()||drag)return;
    const {x,y}=pointer(e);
    if(mode==='play'){seek(frameAt(x));return;}
    if(!idle())return;
    const h=hit(x,y,e.shiftKey);
    drag={...h,from:x,original:snapshot(),delta:0,units:visible()/inner()};
    wave.setPointerCapture(e.pointerId);
    if(h.i!==undefined)wave.style.cursor='ew-resize';
    if(h.i===undefined){
        drag.anchor=h.anchor??(e.shiftKey?cursor:frameAt(x));
        drag.resize=h.resize||e.shiftKey;
        if(!drag.resize)unselect(drag.anchor);
        if(roll)roll=false;
        wave.onpointermove(e);
    }
};
wave.onpointermove=e=>{
    if(!drag)return hover(e);
    if(drag.kind==='pan')return;
    const {x}=pointer(e), f=frameAt(x);
    if(drag.i!==undefined){
        const out=editPoint(drag.original.clips,drag.kind,drag.i,(x-drag.from)*drag.units,takes);
        drag.delta=out.applied;
        drag.blocked=!out.lo&&!out.hi;
        clips=out.clips;
        const n=total();
        span=drag.original.span>=n?0:drag.original.span;
        begin=span?Math.min(drag.original.begin,n-span):0;
        unselect(drag.bound+(drag.kind==='in'?0:drag.delta));
        const label=drag.kind==='roll'?'Roll':'Trim';
        const amount=Math.round(drag.delta/48*100)/100;
        bubble(x,!out.lo&&!out.hi?'Trim a clip at this join first to free up audio.':label+'  '+(amount>0?'+':'')+amount+' ms');
    }else if(drag.kind==='seek')unselect(f);
    else{
        const at=drag.resize||Math.abs(x-drag.from)>=2?f:drag.anchor;
        cursor=a=Math.min(at,drag.anchor);b=Math.max(at,drag.anchor);paused=false;
    }
    render();
};
wave.onpointerup=e=>{
    if(!drag||drag.kind==='pan')return;
    if(drag.i!==undefined){
        if(drag.delta)remember(drag.original);
        else{
            if(drag.kind==='roll'&&drag.blocked)toast('Trim one of the two edges at this join to make audio available for a roll.');
            const selected=roll;cancelDrag();roll=selected;render();return;
        }
    }
    drag=null;$('bubble').hidden=true;render();hover(e);
};
wave.onpointercancel=cancelDrag;
wave.onlostpointercapture=()=>{if(drag&&drag.kind!=='pan')cancelDrag();};
wave.ondblclick=e=>{
    if(!idle()||!total()||roll||e.shiftKey)return;
    const {x,y}=pointer(e);if(y<TOP)return;
    const f=frameAt(x);
    const clip=occurrences(clips).find(c=>f>=c.start&&f<c.end)??occurrences(clips).at(-1);
    a=cursor=clip.start;b=clip.end;render();
};
mini.onpointerdown=e=>{
    if(busy()||!span||e.button!==0)return;
    const f=(pointer(e).x-L)*total()/inner();
    const offset=f<begin||f>begin+span?span/2:f-begin;
    drag={kind:'pan',offset,original:snapshot()};
    mini.setPointerCapture(e.pointerId);mini.onpointermove(e);
};
mini.onpointermove=e=>{
    if(drag?.kind!=='pan')return;
    const f=(pointer(e).x-L)*total()/inner();
    begin=clamp(Math.round(f-drag.offset),0,total()-span);draw();
};
mini.onpointerup=()=>{if(drag?.kind==='pan'){drag=null;render();}};
mini.onpointercancel=cancelDrag;
wave.onwheel=mini.onwheel=e=>{
    e.preventDefault();
    if(busy()||!total())return;
    const ratio=clamp((pointer(e).x-L)/inner(),0,1);
    if(e.shiftKey||Math.abs(e.deltaX)>Math.abs(e.deltaY)){
        begin=span?clamp(begin+Math.round((e.deltaX||e.deltaY)*span/inner()),0,total()-span):0;render();
    }else zoomTo(visible()*(e.deltaY>0?1.4:1/1.4),ratio,e.target===mini?ratio*total():null);
};

const shortcuts=[
    ['Record or stop','Ctrl+R'],['Play / pause','Space'],['Stop','K'],['Loop playback','L'],
    ['Split at playhead','S or C'],['Reset speed','Double-click knob'],
    ['Move cut','Shift + drag'],['Roll edit mode','R'],['Keep selection','T'],['Ripple delete','Del'],
    ['Cut / copy / paste','Ctrl+X / C / V'],['Undo / redo','Ctrl+Z / Y'],['Select all','Ctrl+A'],['Clear or cancel','Esc'],
    ['Seek 0.1 seconds','← / →'],['Go to start / end','Home / End'],['Zoom in / out','+ / −'],['Fit timeline','F'],
    ['New session','Ctrl+N'],['Open file','Ctrl+O'],['Save project','Ctrl+S'],['Export audio','Ctrl+E']
];
for(const [action,key] of shortcuts){
    const row=document.createElement('div');row.className='row';row.textContent=action;
    const spacer=document.createElement('div');spacer.className='grow';
    const k=document.createElement('kbd');k.textContent=key;row.append(spacer,k);$('shortcuts').append(row);
}
$('keys').onclick=()=>$('help').showModal();
$('help').querySelector('button').onclick=()=>$('help').close();
window.addEventListener('keydown',e=>{
    if(document.querySelector('dialog[open]'))return;
    const k=e.key.toLowerCase();
    if(k==='escape'){
        e.preventDefault();
        if(!$('menu').hidden){closePop();$('options').focus();return;}
        if(!$('picker').hidden){closePop();return;}
        if(drag)cancelDrag();else if(!idle())stop();else edit('clear');
        return;
    }
    if(e.target===$('filter')||!$('picker').hidden||!$('menu').hidden||e.altKey||drag)return;
    const actions=e.ctrlKey?{
        a:()=>edit('all'),c:()=>edit('copy'),x:()=>edit('cut'),v:()=>edit('paste'),
        z:()=>edit(e.shiftKey?'redo':'undo'),y:()=>edit('redo'),r:record,s:()=>save(true),
        e:()=>save(false),o:()=>{if(idle())changeSession('open');},n:()=>{if(idle())changeSession('new');}
    }:{
        ' ':()=>mode==='record'||mode==='armed'?stop():play(),k:()=>stop(),s:splitAtPlayhead,c:splitAtPlayhead,r:()=>edit('roll'),
        t:()=>edit('trim'),delete:()=>edit('delete'),backspace:()=>edit('delete'),l:()=>$('loop').click(),
        home:()=>seek(0),end:()=>seek(total()),f:fit,'+':()=>zoom(.5),'=':()=>zoom(.5),'-':()=>zoom(2),
        arrowleft:()=>seek(cursor-(e.shiftKey?48:4800)),arrowright:()=>seek(cursor+(e.shiftKey?48:4800)),
        '?':()=>$('keys').click()
    };
    if(Object.hasOwn(actions,k)){
        e.preventDefault();
        if(!e.repeat||['arrowleft','arrowright','+','-','='].includes(k))actions[k]();
    }
});
new ResizeObserver(()=>{draw();scheduleDetail();}).observe($('view'));
render();refresh();
