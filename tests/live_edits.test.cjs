'use strict';
const test=require('node:test');
const assert=require('node:assert/strict');
const {editor}=require('./editor.cjs');
const noop=()=>{};
const key={key:'c',preventDefault:noop,stopPropagation:noop};
const down={button:0,isPrimary:true,pointerId:8,preventDefault:noop};

async function playback(){
    const log=[];
    let seq,end;
    const app=await editor({},(msg,reply)=>{
        if(msg.op==='play'){seq=msg.seq;end=reply;}
        if(msg.op==='stop')end({stopped:true});
        if(!['play','speed','stop'].includes(msg.op))return false;
        log.push(msg);return true;
    });
    await app.run('record()');
    function report(at,device,speed){
        const packet={seq,event:'position',at,device,speed};
        app.run('window.deliver('+JSON.stringify(packet)+')');
    }
    return {...app,report,log,finish:()=>end({stopped:false})};
}

test('C and Split edit without restarting playback and survive a project save with history',async()=>{
    const {run,save,file,nodes,events,report,log,finish}=await playback();
    run('a=cursor=4800;b=38400;setSpeed(50)');
    const done=run('play()');
    assert.equal(log[0].speed,50);
    report(2400,4800,50);
    events.keydown(key);
    events.keydown(key); // the same boundary cannot be cut twice
    report(2600,5200,50);
    events.keydown({...key,repeat:true});
    events.keydown({...key,ctrlKey:true});
    run('setSpeed(150)');
    report(18000,16000,150);
    nodes.split.onpointerdown(down);
    report(18600,16400,150);
    nodes.split.onclick({detail:1}); // no second split on mouse release
    nodes.resetSpeed.onclick();
    assert.deepEqual(log.map(m=>m.op),['play','speed','speed']);
    assert.deepEqual(log.slice(1).map(m=>m.percent),[150,100]);
    assert.equal(nodes.speedValue.textContent,'1.00×');
    assert.equal(run('total()'),48000);
    assert.equal(run('mode'),'play');
    assert.equal(run('b-a'),33600);
    report(33600,31400,100);
    finish();await done;
    assert.equal(run('cursor'),4800);
    assert.equal(nodes.split.disabled,false);
    await save();
    const reopened=await editor(file);
    const points=()=>Array.from(reopened.run('clips'),c=>[c.a,c.b]);
    assert.deepEqual(points(),[[0,7200],[7200,22800],[22800,48000]]);
    reopened.undo();
    assert.deepEqual(points(),[[0,7200],[7200,48000]]);
    reopened.undo();
    assert.deepEqual(points(),[[0,48000]]);
    reopened.redo();reopened.redo();
    assert.equal(reopened.run('dirty()'),false);
});

test('clip names stay left-aligned after the channel labels are drawn',async()=>{
    const {run,nodes}=await playback();
    const labels=[];
    const canvas=()=>new Proxy({measureText:()=>({width:40})},{get:(obj,k)=>obj[k]??noop});
    const main=canvas(),mini=canvas();
    main.textAlign='left';
    main.fillText=text=>{if(text.includes('Test source'))labels.push(main.textAlign);};
    nodes.wave.getContext=()=>main;nodes.mini.getContext=()=>mini;
    nodes.wave.clientWidth=nodes.mini.clientWidth=1049;
    nodes.wave.clientHeight=200;nodes.mini.clientHeight=30;
    run('draw();draw()');
    assert.deepEqual(labels,['left','left']);
});

test('C and S work stopped and playing, and the mini timeline shows cuts outside the zoom',async()=>{
    const {run,nodes,events,report,finish,undo}=await playback();
    run('seek(12000)');events.keydown(key);
    run('seek(24000)');events.keydown({...key,key:'s'});
    run('seek(0)');
    const done=run('play()');
    report(36000,36000,100);events.keydown({...key,key:'s'});
    finish();await done;
    const lines=[];
    const canvas=()=>new Proxy({measureText:()=>({width:40})},{get:(obj,k)=>obj[k]??noop});
    const main=canvas(),mini=canvas();
    mini.fillRect=(x,y,w,h)=>{if(w===1&&h===22)lines.push(x);};
    nodes.wave.getContext=()=>main;nodes.mini.getContext=()=>mini;
    nodes.wave.clientWidth=nodes.mini.clientWidth=1049;
    nodes.wave.clientHeight=200;nodes.mini.clientHeight=30;
    run('span=6000;begin=0;draw()');
    assert.deepEqual(lines,[284,534,784]); // 34 px left margin + quarter points.
    lines.length=0;undo();
    assert.deepEqual(lines,[284,534]);
});

test('speed knob is bounded and reset works from drag, wheel and keyboard',async()=>{
    const {run,nodes,log}=await playback();
    const knob=nodes.speed;
    knob.onpointerdown({...down,clientX:50,clientY:100});
    knob.onpointermove({...down,clientX:50,clientY:230});
    assert.equal(run('speedPercent'),25);
    knob.onpointerup(down);
    knob.onwheel({deltaY:-120,preventDefault:noop});
    assert.equal(run('speedPercent'),30);
    knob.onkeydown({...key,key:'End'});
    knob.onkeydown({...key,key:'ArrowRight'});
    assert.equal(run('speedPercent'),200);
    knob.ondblclick();
    assert.equal(run('speedPercent'),100);
    assert.equal(nodes.resetSpeed.disabled,true);
    assert.equal(log.length,0);
});

test('cut follows the delayed audible frame across a queued speed change',async()=>{
    const {run,nodes,events,report}=await playback();
    const done=run('prefs.delay=100;setSpeed(50);play()');
    report(4800,9600,50);
    assert.equal(run('cursor'),2400);
    run('setSpeed(150)');
    report(6600,11600,150); // rate changed at output frame 10800
    report(11100,14600,150);
    assert.equal(run('cursor'),4900);
    events.keydown(key);
    report(13500,16200,150);
    assert.equal(run('cursor'),6300);
    nodes.split.onclick({detail:0});
    run('stop()');await done;
    assert.deepEqual(Array.from(run('clips'),c=>c.b),[4900,6300,48000]);
});

test('pause, split and resume share the displayed frame across speeds and output delay',async()=>{
    for(const speed of [25,50,100,200]){
        const {run,report,log,nodes}=await playback();
        const done=run('prefs.delay=100;setSpeed('+speed+');seek(3000);play()');
        report(9600*speed/100,9600,speed);
        const audible=3000+4800*speed/100;
        assert.equal(run('cursor'),audible);
        nodes.play.onclick();
        report(10080*speed/100,10080,speed); // driver completion after pause
        await done;
        assert.equal(run('cursor'),audible);
        nodes.split.onclick();
        assert.equal(run('clips[0].b'),audible);
        const resumed=run('play()');
        assert.equal(log.at(-1).clips[0].a,audible);
        run('stop()');await resumed;
    }
});

test('a display refresh uses the newest endpoint report and never advances a stalled clock',async()=>{
    const {run,nodes}=await playback();
    run('let paint,requestsMade=0;globalThis.performance={timeOrigin:1000,now:()=>105};'+
        'globalThis.requestAnimationFrame=f=>{paint=f;return ++requestsMade};globalThis.cancelAnimationFrame=()=>{}');
    const done=run('play()');
    const notify=(at,ms)=>run('window.deliver({seq:serial,event:"position",device:'+at+',at:'+at+',speed:100,stampMs:'+ms+'})');
    notify(480,1010);notify(2400,1050);notify(4800,1100);
    assert.equal(run('requestsMade'),1);
    run('paint()');
    assert.equal(run('cursor'),5040); // five ms since most recent clock reading
    notify(4800,1101);run('paint()');
    assert.equal(run('cursor'),5040);
    notify(6000,1105);run('paint()');
    assert.equal(run('cursor'),6000);
    run('performance.now=()=>175');
    notify(6480,1115);run('paint()');
    assert.equal(run('cursor'),6000); // Discard a stale report after a 60 ms freeze.
    notify(9360,1175);run('paint()');
    assert.equal(run('cursor'),9360);
    nodes.play.onclick();await done;
    assert.equal(run('cursor'),9360);
});

test('high zoom preloads the next view and aligns a one-frame peak with the scrolling head',async()=>{
    let seq,finish;
    const queries=[];
    const {run,nodes}=await editor({},(msg,reply)=>{
        if(msg.op==='play'){seq=msg.seq;finish=reply;return true;}
        if(msg.op==='stop'){finish({stopped:true});return true;}
        if(msg.op!=='detail')return false;
        const {a,b}=msg.clips[0];
        queries.push(a);
        const bars=Buffer.alloc(msg.pixels*8);
        if(1200>=a&&1200<b)bars.writeInt16LE(32767,8*(1200-a)+2);
        reply(bars.toString('base64'));return true;
    });
    await run('record()');
    nodes.wave.clientWidth=1009;
    const done=run('span=960;begin=0;play()');
    await new Promise(resolve=>setImmediate(resolve));
    assert.ok(queries.includes(624));
    run('window.deliver({seq:'+seq+',event:"position",at:1200,device:1200,speed:100})');
    assert.equal(run('begin'),624);
    assert.equal(run('detail.key===detailKey()'),true);
    const x=run('X(cursor)');
    assert.equal(x,610);
    assert.equal(nodes.head.style.left,'610px');
    const peaks=run('(()=>{const result=[];paintBars({fillRect(x,y,w,h){if(h>1)result.push(x)}},'+
        '{c:clips[0]},X(0),X(total()),L,L+inner(),1,54,120,false);return result;})()');
    assert.deepEqual(Array.from(peaks),[610]);
    run('stop()');await done;
});
