'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const { duration, range, replaceRange, occurrences, editPoint, WaveData } =
    require('../ui/model.js');

const clip = (id, a, b) => ({ id, a, b });
const takes = new Map([[1, {frames: 40}], [2, {frames: 140}]]);
// Timeline boundaries 0 / 10 / 25 / 30. The same take occurs twice.
const original = Object.freeze([
    clip(1, 10, 20), clip(2, 110, 125), clip(1, 0, 5)
].map(Object.freeze));

test('trim uses timeline offsets, including exact joins and partial source clips', () => {
    assert.equal(duration(original), 30);
    assert.deepEqual(occurrences(original), [
        {c: original[0], i: 0, start: 0, end: 10},
        {c: original[1], i: 1, start: 10, end: 25},
        {c: original[2], i: 2, start: 25, end: 30}
    ]);
    assert.deepEqual(range(original, 7, 28), [
        clip(1, 17, 20), original[1], clip(1, 0, 3)
    ]);
    assert.deepEqual(range(original, 10, 25), [original[1]]);
    assert.deepEqual(range(original, -5, 99), original);
    assert.deepEqual(range(original, 13, 13), []);
    assert.deepEqual(range(original, 30), []);
});

test('split and ripple delete preserve the surviving source frames', () => {
    const split = replaceRange(original, 6, 6);
    assert.deepEqual(split, [
        clip(1, 10, 16), clip(1, 16, 20), original[1], original[2]
    ]);
    assert.equal(duration(split), duration(original));
    assert.deepEqual(replaceRange(original, 7, 28), [clip(1, 10, 17), clip(1, 3, 5)]);
    assert.deepEqual(replaceRange(original, 0, 30), []);
    assert.deepEqual(replaceRange(original, 10, 25), [original[0], original[2]]);
});

test('paste inserts at a cursor, replaces a range, or appends another take', () => {
    const copy = range(original, 7, 12);
    const pasted = replaceRange(original, 16, 16, copy);
    assert.deepEqual(pasted, [
        original[0], clip(2, 110, 116), clip(1, 17, 20), clip(2, 110, 112),
        clip(2, 116, 125), original[2]
    ]);
    assert.equal(duration(pasted), 35);
    assert.deepEqual(replaceRange(original, 8, 27, copy), [
        clip(1, 10, 18), ...copy, clip(1, 2, 5)
    ]);
    pasted[2].a += 1;
    assert.equal(copy[0].a, 17, 'editing a paste must not change the clipboard');
    const next = [clip(2, 0, 140)];
    assert.deepEqual(replaceRange([], 0, 0, next), next);
    assert.deepEqual(replaceRange(original, 30, 30, next), [...original, ...next]);
});

test('in and out trims clamp to the source while retaining at least one frame', () => {
    for (const [kind, delta, a, b] of [
        ['in', -999, 0, 20], ['in', 999, 19, 20],
        ['out', -999, 10, 11], ['out', 999, 10, 40]
    ]) {
        const {clips} = editPoint(original, kind, 0, delta, takes);
        assert.deepEqual(clips, [clip(1, a, b), original[1], original[2]]);
    }
});

test('rolling a join changes both source points without shifting later clips', () => {
    const cases = [
        [original, -9, 14], // Clip lengths limit both directions.
        [[clip(1, 4, 37), clip(2, 2, 30)], -2, 3], // Available source material limits both.
        [[clip(1, 0, 40), clip(2, 0, 140)], 0, 0] // No unused material.
    ];
    for (const [before, min, max] of cases) {
        for (const delta of [-500, -1.8, 0, 2.6, 500]) {
            const {clips, applied, lo, hi} = editPoint(before, 'roll', 0, delta, takes);
            const expected = Math.min(max, Math.max(min, Math.round(delta)));
            assert.equal(lo + 0, min);
            assert.equal(hi + 0, max);
            assert.equal(applied + 0, expected);
            assert.deepEqual(clips, [
                {...before[0], b: before[0].b + expected},
                {...before[1], a: before[1].a + expected},
                ...before.slice(2)
            ]);
            assert.equal(duration(clips), duration(before));
        }
    }
});

// Rust emits one [left min, left max, right min, right max] record per
// 240 stereo frames. Scan every intersecting record as an independent oracle.
const block = 240;
const empty = () => [32767, -32768, 32767, -32768];
function scan(peaks, count, a, b) {
    const out = empty();
    for (let i = 0; i < count; i++) {
        if (a >= b || i * block >= b || (i + 1) * block <= a) continue;
        out[0] = Math.min(out[0], peaks[4 * i]);
        out[1] = Math.max(out[1], peaks[4 * i + 1]);
        out[2] = Math.min(out[2], peaks[4 * i + 2]);
        out[3] = Math.max(out[3], peaks[4 * i + 3]);
    }
    return out;
}

test('wave reads accumulate signed stereo extrema over multiple clips', () => {
    const wave = new WaveData();
    const out = empty();
    wave.read(0, 100, out);
    assert.deepEqual(out, empty());
    wave.push(Int16Array.of(-32768, -21, 10, 32767, -90, 80, -70, 50));
    wave.read(13, block, out);
    assert.deepEqual(out, [-32768, -21, 10, 32767]);
    wave.read(block, block + 1, out);
    assert.deepEqual(out, [-32768, 80, -70, 32767]);
});

test('empty and reversed reads inside a peak block leave the accumulator alone', () => {
    const wave = new WaveData();
    wave.push(Int16Array.of(-22, 33, -44, 55));
    for (const [a, b] of [[15, 15], [20, 10], [0, 0], [block, block]]) {
        const out = [-1, 1, -2, 2];
        wave.read(a, b, out);
        assert.deepEqual(out, [-1, 1, -2, 2]);
    }
});

test('incremental peak pyramid matches a flat stereo scan across uneven chunks', () => {
    // Feed just before, on, and across 8, 64, 512 and 4096-block boundaries.
    const ends = [0, 1, 7, 8, 63, 64, 75, 257, 511, 512, 519, 1987, 4095, 4096, 8197];
    const peaks = new Int16Array(4 * ends.at(-1));
    for (let i = 0; i < ends.at(-1); i++) {
        peaks.set([-(i * 971 % 31013), i * 37 % 23767,
                   -(i * 13 % 17777), i * 293 % 32003], 4 * i);
    }
    const wave = new WaveData();
    let previous = 0;
    for (const count of ends) {
        wave.push(peaks.subarray(4 * previous, 4 * count));
        const check = (a, b) => {
            const out = empty();
            wave.read(a, b, out);
            assert.deepEqual(out, scan(peaks, count, a, b),
                'read [' + a + ', ' + b + ') after ' + count + ' blocks');
        };
        check(-23, count * block + 77);
        check(previous * block - 1, previous * block + 1);
        check(count * block, (count + 1) * block);
        for (const span of [1, 8, 64, 512, 4096]) {
            if (count < span) continue;
            const end = Math.floor(count / span) * span * block;
            check(end - span * block, end);
            check(end - span * block + 53, end + 81);
            check((count - span) * block - 3, count * block - 1);
        }
        previous = count;
    }
});
