'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const {editor} = require('./editor.cjs');

test('undo and redo straddle the saved edit and a new edit discards redo', async () => {
    const first = await editor();
    await first.run('record()');
    await first.run('record()');
    first.run("a=cursor=0; b=48000; zoomTo(64000); edit('delete'); seek(9000); edit('split')");
    first.undo();
    await first.save();

    const app = await editor(first.file);
    assert.deepEqual(app.ids(), [2]);
    assert.equal(app.run('cursor'), 9000);
    assert.equal(app.nodes.dirty.hidden, true);
    assert.equal(app.nodes.redo.disabled, false);
    app.redo();
    assert.deepEqual(app.ids(), [2, 2]);
    assert.equal(app.nodes.dirty.hidden, false);
    app.undo();
    assert.equal(app.nodes.dirty.hidden, true);
    app.undo();
    assert.deepEqual(app.ids(), [1, 2]);
    assert.equal(app.run('b-a'), 48000);
    assert.equal(app.run('span'), 64000);
    assert.equal(app.nodes.dirty.hidden, false);
    app.undo();
    assert.deepEqual(app.ids(), [1]);
    await app.run('record()');
    assert.deepEqual(app.ids(), [1, 3]);
    assert.equal(app.nodes.redo.disabled, true);
    assert.equal(app.nodes.dirty.hidden, false);
});

test('history can restore the last take after deleting everything and reopening', async () => {
    const first = await editor();
    await first.run('record()');
    first.run("edit('all'); edit('delete')");
    assert.equal(first.nodes.save.disabled, false);
    assert.equal(first.nodes.export.disabled, true);
    await first.save();
    const app = await editor(first.file);
    assert.deepEqual(app.ids(), []);
    app.undo();
    assert.deepEqual(app.ids(), [1]);
    app.redo();
    assert.deepEqual(app.ids(), []);
    assert.equal(app.nodes.dirty.hidden, true);

    // Step back before the original recording. Now only redo references the take.
    app.undo();
    app.undo();
    assert.equal(app.nodes.undo.disabled, true);
    await app.save();
    const restarted = await editor(app.file);
    restarted.redo();
    assert.deepEqual(restarted.ids(), [1]);
    restarted.redo();
    assert.deepEqual(restarted.ids(), []);
});

test('older projects open clean and gain history on the next save', async () => {
    const app = await editor({
        name: 'Legacy', clips: [{ id: 7, a: 0, b: 48000 }],
        takes: [{ id: 7, frames: 48000, name: 'Original' }]
    });
    assert.deepEqual(app.ids(), [7]);
    assert.equal(app.nodes.undo.disabled, true);
    assert.equal(app.nodes.redo.disabled, true);
    assert.equal(app.nodes.dirty.hidden, true);
    await app.run('record()');
    await app.save();
    const next = await editor(app.file);
    next.undo();
    assert.deepEqual(next.ids(), [7]);
});
