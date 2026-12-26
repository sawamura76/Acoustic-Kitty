'use strict';

const assert = require('node:assert/strict');
const vm = require('node:vm');
const fs = require('node:fs');
const path = require('node:path');
const scripts = ['model.js', 'app.js'].map(file =>
    new vm.Script(fs.readFileSync(path.join(__dirname, '../ui', file), 'utf8'), { filename: file }));

// Load the real editor in a fresh window for each restart. A zero-sized canvas
// skips drawing while render() still updates the buttons and dirty indicator.
async function editor(file = {}, intercept = () => false, initialPreferences = null) {
    const noop = () => {};
    const events = {};
    const addEventListener = (name, fn) => { events[name]=fn; };
    const element = () => ({
        value: '', children: [], clientWidth: 0, clientHeight: 0,
        classList: { add: noop, remove: noop, toggle: noop }, style: { setProperty: noop },
        append(...items) { this.children.push(...items); },
        replaceChildren(...items) { this.children = items; },
        setAttribute: noop, focus: noop, insertAdjacentHTML: noop, setPointerCapture: noop,
        showModal(){this.open=true;}, close(){this.open=false;},
        querySelector: element, getContext: () => ({ setTransform: noop, clearRect: noop })
    });
    const nodes = {};
    const document = {
        addEventListener, createElement: element, querySelector: () => null,
        getElementById: id => nodes[id] ??= element(),
        querySelectorAll: s => s === '.meter i' ? [element(), element()] : []
    };
    const takes = structuredClone(file.takes ?? []);
    const window = { addEventListener, initialPreferences, ipc: { postMessage(raw) {
        const msg = JSON.parse(raw);
        const { seq, op, id, name, project, clips, history } = msg;
        const reply = value => window.deliver({ seq, value });
        if (intercept(msg, reply)) return;
        if (op === 'list') return reply([]);
        if (op === 'record') {
            takes.push({ id, name, frames: 48000 });
            return reply({ frames: 48000, signal: true, peaks: '' });
        }
        if (op === 'save' && project) {
            Object.assign(file, { name, clips, history, takes });
            return reply({ name, file: name + '.sdeck' });
        }
        if (op === 'open') {
            for (const t of takes) window.deliver({ seq, event: 'load', id: t.id, peaks: '' });
            return reply(structuredClone(file));
        }
        throw Error('Unexpected command ' + op);
    }}};
    const context = vm.createContext({
        document, window, atob, devicePixelRatio: 1, setTimeout: noop, clearTimeout: noop,
        ResizeObserver: class { observe() {} }
    });
    for (const script of scripts) script.runInContext(context);
    const run = code => vm.runInContext(code, context);
    await Promise.resolve(); // Finish the app list refresh.
    if (file.clips) await run("changeSession('open')");
    run("choose({pid: 10, name: 'Test source'})");
    return {
        run, file, nodes, events,
        ids: () => Array.from(run('clips'), c => c.id),
        save: async () => assert.equal(await run('save(true)'), true),
        undo: () => nodes.undo.onclick(), redo: () => nodes.redo.onclick()
    };
}

module.exports = {editor};
