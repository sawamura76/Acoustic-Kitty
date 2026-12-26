'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const {editor} = require('./editor.cjs');
const settle = () => new Promise(resolve => setImmediate(resolve));
const app = {name:'Test source',pid:10,title:'Example'};
const mic = {name:'USB Mic',device:'id1',default:true};
const line = {name:'Line In',device:'id2',default:false};

test('switching app to input to app appends three takes and remembers both selections', async () => {
    let devices=[mic, line];
    const targets=[];
    const {run,nodes,ids,undo,redo}=await editor({}, (msg,reply)=>{
        if(msg.op==='list'){reply([app]);return true;}
        if(msg.op==='inputs'){reply(devices);return true;}
        if(msg.op==='record')targets.push(msg.target);
        return false;
    });
    await run('record()');
    nodes.inputMode.onclick();await settle();
    assert.equal(nodes.apps.children.length,2);
    assert.equal(run('source'),null);
    nodes.filter.value='line';nodes.filter.oninput();
    assert.equal(nodes.apps.children.length,1);
    nodes.apps.children[0].onclick();
    assert.equal(nodes.srcName.textContent,'Line In');
    const recording=run('record()');
    assert.equal(nodes.appMode.disabled,true);
    nodes.appMode.onclick();
    assert.equal(run('sourceKind'),'input');
    await recording;
    nodes.appMode.onclick();await settle();
    assert.equal(nodes.srcName.textContent,app.name);
    await run('record()');
    assert.deepEqual(targets,[{app:10},{input:'id2'},{app:10}]);
    assert.deepEqual(ids(),[1,2,3]);
    undo();assert.deepEqual(ids(),[1,2]);
    redo();assert.deepEqual(ids(),[1,2,3]);
    nodes.inputMode.onclick();await settle();
    assert.equal(run('source.device'),'id2');
    // The new default must never replace a disconnected input.
    devices=[mic];await run('refresh()');
    assert.equal(run('source'),null);
    await run('record()');
    assert.equal(targets.length,3);
    assert.equal(nodes.picker.hidden,false);
});

test('a late device scan cannot overwrite the app list or app selection', async () => {
    let deliver;
    const {run,nodes}=await editor({}, (msg,reply)=>{
        if(msg.op==='inputs'){deliver=reply;return true;}
        if(msg.op==='list'){reply([app]);return true;}
        return false;
    });
    nodes.inputMode.onclick();
    nodes.appMode.onclick();await settle();
    deliver([mic]);await settle();
    assert.equal(run('source.pid'),10);
    assert.equal(run('choices[0].pid'),10);
    assert.equal(run('fetching'),false);
});
