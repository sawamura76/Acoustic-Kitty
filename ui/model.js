'use strict';
const RATE = 48000, BLOCK = 240;
const clamp = (x, a, b) => Math.min(b, Math.max(a, x));
const duration = clips => clips.reduce((n, c) => n + c.b - c.a, 0);
function range(clips, start = 0, end = Infinity) {
    const out = [];
    let at = 0;
    for (const c of clips) {
        const next = at + c.b - c.a;
        if (end > at && start < next && end > start) {
            out.push({id:c.id, a:c.a + Math.max(0,start-at), b:c.b - Math.max(0,next-end)});
        }
        if (next >= end) break;
        at = next;
    }
    return out;
}
function replaceRange(clips, a, b, insert = []) {
    return [...range(clips, 0, a), ...insert.map(c=>({...c})), ...range(clips, b)];
}
function occurrences(clips) {
    let at = 0;
    return clips.map((c,i) => {
        const start = at;
        at += c.b - c.a;
        return {c, i, start, end:at};
    });
}
// In a roll, both source points move by the same number of frames. The
// neighboring clips change length in opposite directions, preserving sync.
function editPoint(clips, kind, i, delta, takes) {
    const out = clips.map(c=>({...c}));
    const c = out[i], other = out[i+1];
    let lo = c.a - c.b + 1, hi = takes.get(c.id).frames - c.b;
    if (kind === 'in') {
        lo = -c.a; hi = c.b - c.a - 1;
    } else if (kind === 'roll') {
        lo = Math.max(lo, -other.a);
        hi = Math.min(hi, other.b - other.a - 1);
    }
    const applied = clamp(Math.round(delta), lo, hi);
    if (kind === 'in') c.a += applied;
    else c.b += applied;
    if (kind === 'roll') other.a += applied;
    return {clips:out, applied, lo, hi};
}
function decode(s) {
    const raw = atob(s), bytes = new Uint8Array(raw.length);
    for(let i=0; i<raw.length; ++i) bytes[i] = raw.charCodeAt(i);
    return new Int16Array(bytes.buffer);
}
function combine(a,b,i) {
    a[0]=Math.min(a[0],b[i]);   a[1]=Math.max(a[1],b[i+1]);
    a[2]=Math.min(a[2],b[i+2]); a[3]=Math.max(a[3],b[i+3]);
}
// Incremental min/max pyramid keeps overview drawing independent of duration.
class WaveData {
    constructor() { this.levels = []; }
    push(values, level=0) {
        if (!values.length) return;
        const l = this.levels[level] ??= {data:new Int16Array(1024),size:0};
        const before = l.size;
        if (l.size + values.length > l.data.length) {
            const next = new Int16Array(Math.max(l.size+values.length,l.data.length*2));
            next.set(l.data);
            l.data = next;
        }
        l.data.set(values, l.size);
        l.size += values.length;
        let i = before - (before % 32);
        const buf = new Int16Array(Math.floor((l.size - i)/32)*4);
        let n = 0;
        while(i+32 <= l.size) {
            const bar = [32767,-32768,32767,-32768];
            for(let j=0;j<8;j++,i+=4) combine(bar,l.data,i);
            buf.set(bar,n); n+=4;
        }
        if(n) this.push(buf,level+1);
    }
    read(a,b,out) {
        if (!(b>a)) return;
        let i=Math.max(0,Math.floor(a/BLOCK));
        const end=Math.min(Math.ceil(b/BLOCK),(this.levels[0]?.size || 0)/4);
        while(i<end) {
            let level=0, step=1;
            while(i % (step*8)===0 && i+step*8<=end) {step*=8; ++level;}
            combine(out,this.levels[level].data,4*i/step);
            i+=step;
        }
    }
}
if(typeof module!=='undefined') module.exports={duration,range,replaceRange,occurrences,editPoint,WaveData};
