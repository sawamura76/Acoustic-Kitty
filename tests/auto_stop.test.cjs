'use strict';
const test=require('node:test');
const assert=require('node:assert/strict');
const {editor}=require('./editor.cjs');

const take=(id,frames,quietFrames=0)=>({id,frames,quietFrames,peaks:'',signal:true});

async function session(prefs){
    const commands=[];
    let capture,finish,pressed;
    const app=await editor({},(req,reply)=>{
        if(req.op==='list')return false;
        commands.push(req);
        if(req.op==='record'){capture=req;finish=reply;}
        else if(req.op==='settings')reply(null);
        else if(req.op!=='stop')return false;
        return true;
    },prefs);
    // The editor fixture does not normally store DOM attributes.
    app.nodes.autoRecord.setAttribute=(name,value)=>{
        if(name==='aria-pressed')pressed=value;
    };
    app.run('render()');
    function deliver(event,data={}){
        const packet={seq:capture.seq,event,...data};
        app.run('window.deliver('+JSON.stringify(packet)+')');
    }
    // Native progress updates and the single final record reply are distinct.
    return {...app,commands,deliver,complete:value=>finish(value),pressed:()=>pressed};
}

test('a source ending before the trigger leaves no clip, undo entry or pending recording',async()=>{
    const {run,nodes,deliver,complete,pressed,commands}=await session();
    const done=nodes.autoRecord.onclick();
    deliver('armed');
    deliver('levels',{levels:[0,0]});
    assert.equal(pressed(),'true');
    assert.equal(run('takes.size'),0);
    complete(null);
    await done;
    assert.equal(pressed(),'false');
    assert.equal(run('mode'),'idle');
    assert.equal(run('live'),null);
    assert.equal(run('next'),1);
    assert.equal(run('total()'),0);
    assert.equal(run('takes.size'),0);
    assert.equal(run('undo.length'),0);
    assert.equal(run('dirty()'),false);
    assert.deepEqual(commands.map(c=>c.op),['record']);
});

test('Auto Record stays lit through capture, stops after one clip and requires another click',async()=>{
    const {run,nodes,commands,deliver,complete,pressed,ids,undo,redo}=await session({
        threshold:-35,silenceMs:300,tailMs:50
    });
    assert.equal(pressed(),'false');
    for(const id of [1,2]){
        const done=nodes.autoRecord.onclick();
        const req=commands.at(-1);
        assert.equal(req.id,id);
        assert.equal(req.threshold,-35);
        assert.equal(req.silence_ms,300);
        assert.equal(pressed(),'true');
        deliver('armed',{id});
        assert.equal(run('mode'),'armed');
        assert.equal(nodes.status.textContent,'Waiting for audio');
        assert.equal(run('takes.size'),id-1);
        assert.equal(pressed(),'true');
        deliver('started',{id});
        deliver('peak',take(id,20000));
        assert.equal(run('mode'),'record');
        assert.equal(pressed(),'true');
        assert.equal(nodes.autoRecord.disabled,false);
        assert.equal(run('undo.length'),id-1);
        complete(take(id,24001,14400));
        await done;
        assert.equal(run('mode'),'idle');
        assert.equal(pressed(),'false');
        assert.equal(nodes.autoRecord.disabled,false);
        assert.equal(run('next'),id+1);
        assert.equal(run('takes.size'),id);
        assert.equal(run('undo.length'),id);
        assert.equal(run('total()'),12001*id);
        assert.equal(run('cursor'),12001*(id-1));
        assert.equal(commands.length,id);
    }
    assert.deepEqual(commands.map(c=>c.op),['record','record']);
    assert.deepEqual(ids(),[1,2]);
    undo();assert.deepEqual(ids(),[1]);
    assert.equal(run('total()'),12001);
    undo();assert.deepEqual(ids(),[]);
    redo();redo();assert.deepEqual(ids(),[1,2]);
    assert.equal(run('total()'),24002);
});

for(const [leadMs,start] of [[0,9723],[25,8523],[200,123],[500,0],[10000,0]]){
    test('Start '+leadMs+' ms trims to the measured onset, bounded by available audio',async()=>{
        const {run,nodes,commands,deliver,complete,undo,redo}=await session({leadMs,silenceMs:300,tailMs:50});
        const done=nodes.autoRecord.onclick();
        assert.equal(commands[0].lead_ms,leadMs);
        deliver('armed');
        // 200 ms of buffered input plus 123 quiet frames in the first loud packet.
        deliver('started',{id:1,leadingFrames:9723});
        deliver('peak',take(1,10300));
        assert.equal(run('clips[0].a'),start);
        assert.equal(run('total()'),10300-start);
        complete({...take(1,24700,14400),leadingFrames:9723});
        await done;
        assert.equal(run('clips[0].a'),start);
        assert.equal(run('clips[0].b'),12700);
        assert.equal(run('takes.get(1).frames'),24700);
        assert.equal(run("editPoint(clips,'in',0,-48000,takes).clips[0].a"),0);
        assert.equal(run("editPoint(clips,'out',0,48000,takes).clips[0].b"),24700);
        undo();assert.equal(run('total()'),0);
        redo();assert.equal(run('total()'),12700-start);
    });
}

test('reopening preserves both Auto Record trims for export and lets either edge be restored',async()=>{
    const first=await session({leadMs:25,tailMs:50,silenceMs:300});
    const done=first.nodes.autoRecord.onclick();
    first.deliver('armed');
    first.deliver('started',{id:1,leadingFrames:9723});
    first.complete({...take(1,48000,14400),leadingFrames:9723});
    await done;
    await first.save();
    const trimmed=[{id:1,a:8523,b:36000}];
    assert.deepEqual(first.file.clips,trimmed);
    // The capture stub intercepted Record. Supply the original take metadata
    // that the native project reader returns alongside the saved editor state.
    first.file.takes=[{id:1,frames:48000,name:'Test source'}];
    const exports=[];
    const app=await editor(first.file,(req,reply)=>{
        if(req.op!=='save'||req.project)return false;
        exports.push(req.clips);
        reply({file:'Test.wav'});
        return true;
    });
    const {wave}=app.nodes;
    wave.clientWidth=1049;
    wave.getBoundingClientRect=()=>({left:0,top:0});
    const extend=(x,delta)=>{
        const point=clientX=>({button:0,pointerId:1,clientY:39,clientX});
        wave.onpointerdown(point(x));
        wave.onpointermove(point(x+delta));
        wave.onpointerup(point(x+delta));
    };
    await app.nodes.export.onclick();
    assert.deepEqual(exports[0],trimmed);
    extend(app.run('X(0)+1'),-1000);
    assert.equal(app.run('total()'),36000);
    extend(app.run('X(total())-1'),1000);
    assert.equal(app.run('total()'),48000);
    app.undo();app.undo();
    await app.nodes.export.onclick();
    assert.deepEqual(exports[1],trimmed);
    app.redo();app.redo();
    await app.nodes.export.onclick();
    assert.deepEqual(exports[2],[{id:1,a:0,b:48000}]);
});

test('early Stop preserves the ending while keeping the automatic start trim',async()=>{
    const {run,nodes,deliver,complete}=await session({leadMs:5,tailMs:25});
    const done=nodes.autoRecord.onclick();
    deliver('armed');deliver('started',{id:1,leadingFrames:480});
    nodes.stop.onclick();
    complete({...take(1,8000),leadingFrames:480});
    await done;
    assert.equal(run('clips[0].a'),240);
    assert.equal(run('clips[0].b'),8000);
});

test('a short trigger with zero padding leaves exactly one audible frame',async()=>{
    const {run,nodes,complete}=await session({silenceMs:100});
    const done=nodes.autoRecord.onclick();
    complete({...take(1,9601,4800),leadingFrames:4800});
    await done;
    assert.equal(run('clips[0].a'),4800);
    assert.equal(run('total()'),1);
    assert.equal(run('cursor'),0);
});

for(const [tailMs,end] of [[0,48000],[125,54000],[2000,144000]]){
    test('keeping '+tailMs+' ms of silence trims only the timeline and preserves the source',async()=>{
        const {run,nodes,deliver,complete,undo,redo}=await session({silenceMs:2000,tailMs});
        const done=nodes.autoRecord.onclick();
        deliver('armed');
        deliver('started',{id:1});
        deliver('peak',take(1,135000));
        assert.equal(run('total()'),135000);
        complete(take(1,144000,96000));
        await done;
        assert.equal(run('clips[0].b'),end);
        assert.equal(run('takes.get(1).frames'),144000);
        assert.equal(run("editPoint(clips,'out',0,96000,takes).clips[0].b"),144000);
        undo();assert.equal(run('total()'),0);
        redo();assert.equal(run('total()'),end);
        assert.equal(run('takes.get(1).frames'),144000);
    });
}

test('ordinary Record keeps silence and never sends a trigger threshold or timeout',async()=>{
    const {run,nodes,commands,deliver,complete,pressed,undo}=await session({
        threshold:-35,silenceMs:100,tailMs:25
    });
    const done=nodes.record.onclick();
    assert.equal(commands[0].threshold,undefined);
    assert.equal(commands[0].lead_ms,0);
    assert.equal(commands[0].silence_ms,0);
    assert.equal(nodes.autoRecord.disabled,true);
    deliver('started',{id:1});
    deliver('peak',{...take(1,96000),signal:false});
    assert.equal(run('mode'),'record');
    assert.equal(pressed(),'false');
    assert.equal(run('total()'),96000);
    assert.deepEqual(commands.map(c=>c.op),['record']);
    nodes.record.onclick();
    assert.deepEqual(commands.map(c=>c.op),['record','stop']);
    complete({...take(1,97000),signal:false});
    await done;
    assert.equal(run('mode'),'idle');
    assert.equal(run('total()'),97000);
    assert.equal(nodes.autoRecord.disabled,false);
    undo();assert.equal(run('total()'),0);
});

for(const [button,label] of [['autoRecord','Auto Record'],['stop','Stop']]){
    test('ending an automatic take early with '+label+' keeps every recorded frame',async()=>{
        const {run,nodes,commands,deliver,complete,pressed,undo,redo}=await session();
        const done=nodes.autoRecord.onclick();
        deliver('armed');
        deliver('started',{id:1});
        deliver('peak',take(1,18000));
        assert.equal(pressed(),'true');
        assert.equal(nodes[button].disabled,false);
        nodes[button].onclick();
        assert.deepEqual(commands.map(c=>c.op),['record','stop']);
        assert.equal(run('pendingStop'),true);
        complete(take(1,18500));
        await done;
        assert.equal(pressed(),'false');
        assert.equal(run('mode'),'idle');
        assert.equal(run('clips[0].b'),18500);
        assert.equal(run('takes.get(1).frames'),18500);
        undo();assert.equal(run('total()'),0);
        redo();assert.equal(run('total()'),18500);
    });
}

test('older settings retain the original threshold and use defaults for missing recording intervals',async()=>{
    const {nodes,run,pressed}=await session({format:'mp3',threshold:-32,delay:65});
    nodes.settings.onclick();
    assert.equal(nodes.silenceSeconds.value,'2');
    assert.equal(nodes.tailSeconds.value,'0');
    assert.equal(nodes.thresholdLabel.textContent,'-32 dB');
    assert.equal(nodes.leadSeconds.value,'0');
    assert.equal(nodes.delayLabel.textContent,'65 ms');
    assert.equal(run('prefs.format'),'mp3');
    assert.equal(pressed(),'false');
    const partial=await session({silenceMs:800});
    assert.equal(partial.run('prefs.silenceMs'),800);
    assert.equal(partial.run('prefs.tailMs'),0);
    assert.equal(partial.run('prefs.threshold'),-48);
});

test('settings validate seconds, store milliseconds and remember the interval without arming',async()=>{
    const {nodes,commands}=await session();
    const submit=()=>nodes.prefForm.onsubmit({preventDefault(){}});
    nodes.settings.onclick();
    assert.equal(nodes.silenceSeconds.value,'2');
    assert.equal(nodes.tailSeconds.value,'0');
    for(const value of ['','0.09','301','NaN']){
        nodes.silenceSeconds.value=value;
        await submit();
        assert.equal(nodes.prefsError.hidden,false);
        assert.equal(commands.length,0);
    }
    nodes.silenceSeconds.value='0.3';
    nodes.silenceSeconds.oninput();
    assert.equal(nodes.tailSeconds.max,'0.3');
    for(const value of ['','-0.1','0.301','NaN']){
        nodes.tailSeconds.value=value;
        await submit();
        assert.equal(nodes.prefsError.hidden,false);
        assert.equal(commands.length,0);
    }
    nodes.tailSeconds.value='0.125';
    for(const value of ['','-0.001','10.001','NaN']){
        nodes.leadSeconds.value=value;
        await submit();
        assert.equal(nodes.prefsError.hidden,false);
        assert.equal(commands.length,0);
    }
    nodes.leadSeconds.value='1.245';
    await submit();
    assert.equal(commands[0].prefs.leadMs,1245);
    assert.equal(commands[0].prefs.silenceMs,300);
    assert.equal(commands[0].prefs.tailMs,125);
    const restart=await session(commands[0].prefs);
    assert.equal(restart.pressed(),'false');
    assert.equal(restart.run('mode'),'idle');
    restart.nodes.settings.onclick();
    assert.equal(restart.nodes.silenceSeconds.value,'0.3');
    assert.equal(restart.nodes.tailSeconds.value,'0.125');
    assert.equal(restart.nodes.leadSeconds.value,'1.245');
    restart.nodes.restoreDefaults.onclick();
    assert.equal(restart.nodes.silenceSeconds.value,'2');
    assert.equal(restart.nodes.tailSeconds.value,'0');
    assert.equal(restart.nodes.leadSeconds.value,'0');
    restart.nodes.cancelPrefs.onclick();
    assert.equal(restart.run('prefs.silenceMs'),300);
    assert.equal(restart.run('prefs.tailMs'),125);
    assert.equal(restart.run('prefs.leadMs'),1245);
});
