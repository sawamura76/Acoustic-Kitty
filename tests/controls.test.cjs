'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const {editor} = require('./editor.cjs');
const noop=()=>{};
const pointer={button:0,pointerId:13,isPrimary:true,preventDefault:noop};
const key={key:' ',preventDefault:noop,stopPropagation:noop};

test('Credits and GitHub preserve pending settings and never submit the form',async()=>{
    const requests=[];
    let finish;
    const {nodes,run}=await editor({},(msg,reply)=>{
        if(msg.op==='list')return false;
        requests.push(msg);finish=reply;return true;
    });
    nodes.settings.onclick();
    nodes.leadSeconds.value='0.125';
    nodes.showCredits.onclick();
    assert.equal(nodes.credits.open,true);
    nodes.closeCredits.onclick();
    assert.equal(nodes.credits.open,false);
    assert.equal(requests.length,0);
    const open=nodes.github.onclick();
    assert.equal(nodes.github.disabled,true);
    await nodes.github.onclick();
    assert.equal(requests.length,1);
    assert.deepEqual(requests[0],{seq:requests[0].seq,op:'github'});
    finish(null);
    await open;
    assert.equal(nodes.github.disabled,false);
    assert.equal(nodes.githubError.hidden,true);
    assert.equal(nodes.preferences.open,true);
    assert.equal(nodes.leadSeconds.value,'0.125');
    assert.equal(run('prefs.leadMs'),0);
    nodes.cancelPrefs.onclick();
    nodes.settings.onclick();
    assert.equal(nodes.leadSeconds.value,'0');
});

test('a failed browser launch leaves a readable fallback and allows retry',async()=>{
    let failed=true;
    const {nodes,run}=await editor({},(msg,reply)=>{
        if(msg.op!=='github')return false;
        if(failed)run('window.deliver('+JSON.stringify({seq:msg.seq,error:'Visit the project URL'})+')');
        else reply(null);
        return true;
    });
    nodes.settings.onclick();
    await nodes.github.onclick();
    assert.equal(nodes.githubError.hidden,false);
    assert.equal(nodes.githubError.textContent,'Visit the project URL');
    assert.equal(nodes.preferences.open,true);
    failed=false;
    await nodes.github.onclick();
    assert.equal(nodes.githubError.hidden,true);
});

function testingSource(){
    const log=[];
    let finish;
    function intercept(msg,reply){
        if(msg.op==='test'){log.push(msg);finish=reply;return true;}
        if(msg.op==='stop'){log.push(msg);finish(null);return true;}
        return false;
    }
    return {log,intercept};
}

test('holding Test levels updates meters and leaves takes, history and selection unchanged',async()=>{
    const {log,intercept}=testingSource();
    const {run,nodes}=await editor({},intercept);
    await run('record()');
    run('a=cursor=3000;b=6000;render()');
    const state='JSON.stringify([next,takes.size,projectHistory(),revision,clips])';
    const before=run(state);
    const done=nodes.test.onpointerdown(pointer);
    assert.equal(nodes.record.disabled,true);
    assert.equal(nodes.inputMode.disabled,true);
    assert.deepEqual(log[0].target,{app:10});
    run('window.deliver({seq:'+log[0].seq+',event:"levels",levels:[16384,1024]})');
    assert.equal(nodes.peak.textContent,'-6.0 dB');
    nodes.test.onpointerup({pointerId:14});
    assert.equal(log.length,1);
    nodes.test.onpointerup(pointer);
    nodes.test.onlostpointercapture(pointer);
    await done;
    assert.equal(log.length,2);
    assert.equal(nodes.peak.textContent,'−∞ dB');
    assert.equal(nodes.record.disabled,false);
    assert.equal(run(state),before);
});

test('input meter stops on release, cancelled pointer, loss of focus or hidden window',async()=>{
    const {log,intercept}=testingSource();
    const {nodes,run,events}=await editor({},intercept);
    run("sourceKind='input';choose({name:'Line in',device:'line-2'})");
    for(const release of [()=>nodes.test.onpointercancel(pointer),()=>nodes.test.onlostpointercapture(pointer),
            events.blur,()=>{run('document.hidden=true');events.visibilitychange();}]){
        const done=nodes.test.onpointerdown(pointer);
        assert.deepEqual(log.at(-1).target,{input:'line-2'});
        release();await done;
        assert.equal(run('mode'),'idle');
    }
    const done=nodes.test.onkeydown(key);
    nodes.test.onkeydown({...key,repeat:true});
    nodes.test.onkeyup(key);
    await done;
    assert.equal(log.length,10);
    assert.equal(run('takes.size'),0);
    assert.equal(run('dirty()'),false);
});

test('range buttons do not export, Ctrl+E honors range, Save Project always keeps everything',async()=>{
    const saves=[];
    const {run,nodes,events}=await editor({},(msg,reply)=>{
        if(msg.op==='settings'){reply(null);return true;}
        if(msg.op!=='save')return false;
        saves.push(msg);reply({name:'Test',file:'Test'});return true;
    });
    await run('record()');await run('record()');
    nodes.exportSel.onclick();
    assert.equal(nodes.export.disabled,true);
    assert.equal(await run('save(false)'),false);
    run('a=36000;b=60000;render()');
    await nodes['choose-mp3'].onclick();
    assert.equal(saves.length,0);
    assert.equal(nodes.exportLabel.textContent,'Export MP3');
    events.keydown({key:'e',ctrlKey:true,preventDefault:noop});
    await new Promise(resolve=>setImmediate(resolve));
    assert.deepEqual(saves[0].clips,[{id:1,a:36000,b:48000},{id:2,a:0,b:12000}]);
    assert.equal(saves[0].preset.format,'mp3');
    assert.equal(saves[0].history,undefined);
    await nodes.save.onclick();
    assert.equal(saves[1].history.undo.length,2);
    assert.equal(saves[1].preset,undefined);
    nodes.exportAll.onclick();
    await nodes['choose-flac'].onclick();
    await nodes.export.onclick();
    assert.equal(saves[2].preset.format,'flac');
    assert.deepEqual(saves[2].clips,[{id:1,a:0,b:48000},{id:2,a:0,b:48000}]);
    assert.deepEqual(saves[1].clips,saves[2].clips);
});

test('format profiles survive restart and cancelling defaults leaves them in effect',async()=>{
    let saved;
    const {nodes}=await editor({},(msg,reply)=>{
        if(msg.op!=='settings')return false;
        saved=msg.prefs;reply(null);return true;
    });
    await nodes['choose-flac'].onclick();
    nodes.settings.onclick();
    nodes.wavBits.value='24';nodes.mp3Bitrate.value='320';nodes.mp3Rate.value='44100';
    nodes.flacChannels.value='1';nodes.flacCompression.value='9';nodes.delay.value='105';
    await nodes.prefForm.onsubmit({preventDefault:noop});
    const next=await editor({},undefined,saved);
    assert.equal(next.nodes.exportLabel.textContent,'Export FLAC');
    assert.match(next.nodes['summary-flac'].textContent,/Mono · Level 9/);
    assert.match(next.nodes['summary-mp3'].textContent,/44.1 kHz · Stereo · 320 kbps/);
    next.nodes.settings.onclick();
    assert.equal(next.nodes.delayLabel.textContent,'105 ms');
    next.nodes.restoreDefaults.onclick();
    assert.equal(next.nodes.wavBits.value,'16');
    next.nodes.cancelPrefs.onclick();
    next.nodes.settings.onclick();
    assert.equal(next.nodes.wavBits.value,'24');
    assert.equal(next.nodes.flacCompression.value,'9');
});

test('panned waveform reads the trimmed source at the playhead, including after a splice',async()=>{
    const {run}=await editor();
    const pixels=run(`(()=>{
        wave.clientWidth=1049;
        begin=42000;span=10000;
        const reads=[];
        takes.set(2,{wave:{read:(a,b)=>reads.push([a,b])}});
        const c={id:2,a:8500,b:108500};
        paintBars({fillRect(){}},{c,start:30000},X(30000),X(130000),L,L+2,visible()/inner(),54,120,false);
        return reads;
    })()`);
    assert.deepEqual(structuredClone(pixels),[[20500,20510],[20510,20520]]);
});

test('playhead uses the device position relative to the selection and optional display delay',async()=>{
    let play,finish;
    const {run}=await editor({},(msg,reply)=>{
        if(msg.op==='play'){play=msg;finish=reply;return true;}
        if(msg.op==='stop'){finish({stopped:true});return true;}
        return false;
    });
    await run('record()');
    run('a=cursor=9600;b=36000');
    for(const delay of [0,100]){
        const done=run('prefs.delay='+delay+';play()');
        assert.deepEqual(play.clips,[{id:1,a:9600,b:36000}]);
        run('window.deliver({seq:'+play.seq+',event:"position",at:7200})');
        assert.equal(run('cursor'),9600+7200-delay*48);
        run('stop()');await done;
    }
});

test('delayed playhead wraps into the previous pass without delaying audio on repeat',async()=>{
    const plays=[];
    const {run}=await editor({},(msg,reply)=>{
        if(msg.op==='play'){plays.push({seq:msg.seq,reply});return true;}
        if(msg.op==='stop'){plays.at(-1).reply({stopped:true});return true;}
        return false;
    });
    await run('record()');
    const done=run('a=cursor=9600;b=33600;repeat=true;prefs.delay=100;play()');
    const report=at=>run('window.deliver({seq:'+plays.at(-1).seq+',event:"position",at:'+at+'})');
    report(24000);plays[0].reply({stopped:false});
    await new Promise(resolve=>setImmediate(resolve));
    assert.equal(plays.length,2);
    report(1200);
    assert.equal(run('cursor'),33600+1200-4800);
    report(6000);
    assert.equal(run('cursor'),9600+6000-4800);
    run('stop()');await done;
});
