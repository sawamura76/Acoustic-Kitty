'use strict';
const test=require('node:test');
const assert=require('node:assert/strict');
const {editor}=require('./editor.cjs');

async function splitSession(){
    const app=await editor();
    const {run,nodes}=app;
    await run('record()');
    run("seek(24000);edit('split')");
    nodes.wave.clientWidth=1049; // 1000 waveform pixels at 48 source frames per pixel
    nodes.wave.getBoundingClientRect=()=>({left:0,top:0});
    return app;
}
const pointer=(x,y=80,shiftKey=false)=>({button:0,pointerId:2,clientX:x,clientY:y,shiftKey});

test('hover advertises a roll and Shift-drag moves the cut without changing the tool or duration',async()=>{
    const {run,nodes,undo,redo}=await splitSession();
    const {wave}=nodes;
    const down=pointer(534,80,true),end=pointer(584);
    wave.onpointermove(pointer(534));
    assert.equal(wave.style.cursor,'ew-resize');
    assert.match(wave.title,/Shift/);
    wave.onpointerdown(down);
    wave.onpointermove(end); // releasing Shift during the gesture retains the roll
    wave.onpointerup(end);
    assert.equal(run('total()'),48000);
    assert.equal(run('roll'),false);
    assert.equal(run('clips[0].b'),26400);
    assert.equal(run('clips[1].a'),26400);
    undo();assert.equal(run('clips[0].b'),24000);
    redo();assert.equal(run('clips[1].a'),26400);
});

test('Shift wins over trim grips and selection boundaries, ordinary gestures stay available',async()=>{
    const {run,nodes}=await splitSession();
    run('a=cursor=24000;b=30000;render()');
    assert.equal(run("hit(532,39,true).kind"),'roll');
    assert.equal(run("hit(532,39).kind"),'out');
    assert.equal(run("hit(534,105,true).kind"),'roll');
    assert.equal(run("hit(534,105).resize"),true);
    assert.equal(run("hit(534,15,true).kind"),'seek');
    assert.equal(run("hit(300,110,true).kind"),'select');
    const before=run('JSON.stringify(snapshot())');
    nodes.wave.onpointerdown(pointer(534,100,true));
    nodes.wave.onpointermove(pointer(450));
    nodes.wave.onlostpointercapture();
    assert.equal(run('JSON.stringify(snapshot())'),before);
    run("edit('roll')");
    assert.equal(run('hit(534,96).kind'),'roll');
});

async function autoSession(){
    let msg,finish,result;
    const app=await editor({},(req,reply)=>{
        if(req.op==='record'&&req.threshold!==undefined){
            msg=req;finish=reply;return true;
        }
        if(req.op==='stop'){finish(result??null);return true;}
        return false;
    });
    function deliver(event,data={}){
        const packet={seq:msg.seq,event,...data};
        app.run('window.deliver('+JSON.stringify(packet)+')');
    }
    return {...app,deliver,request:()=>msg,recorded:value=>{result=value;}};
}

test('cancelling while armed leaves selection, history, view and next id intact',async()=>{
    const {run,nodes,deliver,request}=await autoSession();
    await run('record()');
    run("a=cursor=500;b=2000;paused=true;render()");
    const snapshot='JSON.stringify([projectHistory(),clips,next,takes.size,revision,paused])';
    const before=run(snapshot);
    const done=nodes.autoRecord.onclick();
    assert.equal(request().threshold,-48);
    assert.equal(request().silence_ms,2000);
    assert.deepEqual(request().target,{app:10});
    deliver('armed');deliver('levels',{levels:[32,64]});
    assert.equal(run('mode'),'armed');
    assert.equal(nodes.autoRecord.disabled,false);
    assert.equal(nodes.peak.textContent,'-54.2 dB');
    assert.equal(nodes.status.textContent,'Waiting for audio');
    assert.equal(nodes.inputMode.disabled,true);
    assert.equal(run(snapshot),before);
    nodes.autoRecord.onclick();await done;
    assert.equal(run('mode'),'idle');
    assert.equal(run('live'),null);
    assert.equal(run(snapshot),before);
    assert.equal(nodes.inputMode.disabled,false);
});

test('an input trigger appends one undoable take and leaves manual recording available',async()=>{
    const {run,nodes,deliver,request,recorded,undo,redo,ids}=await autoSession();
    await run('record()');
    run("sourceKind='input';choose({name:'Line In',device:'usb'});prefs.threshold=-32");
    const done=nodes.autoRecord.onclick();
    assert.deepEqual(request().target,{input:'usb'});
    assert.equal(request().threshold,-32);
    deliver('armed');
    assert.equal(run('takes.size'),1);
    deliver('started');
    deliver('peak',{frames:10080,signal:true,peaks:''});
    assert.equal(run('mode'),'record');
    assert.equal(nodes.autoRecord.disabled,false);
    assert.equal(run('total()'),58080);
    recorded({id:2,frames:12000,peaks:'',signal:true,quietFrames:0});
    nodes.record.onclick();await done;
    assert.equal(run('total()'),60000);
    assert.equal(run('cursor'),48000);
    assert.deepEqual(ids(),[1,2]);
    undo();assert.deepEqual(ids(),[1]);
    redo();assert.deepEqual(ids(),[1,2]);
    await nodes.record.onclick({type:'click'});
    assert.deepEqual(ids(),[1,2,3]);
});
