// The world is drawn in integer pixels. Only the actors change between frames.
const T = 24, W = 32, H = 20, ink = '#252238', shadow = '#33203a40';
const swatches = ['#bb97ff', '#49d6bd', '#ff948b', '#79b6ff', '#f2bf57', '#fc89bc', '#97ce75', '#65d5ed', '#cb83f3', '#ff9860', '#90aaff', '#71ddac'];
const hair = ['#733c52', '#343045', '#a44d35', '#533344', '#362935', '#df9246', '#765037', '#49486b', '#5b3257', '#985254', '#494057', '#c47a43'];
const skin = ['#ffcf9f', '#c98059', '#f6bb94', '#94503d', '#f3bb84', '#ffe0bb'];
const choose = (arr, n) => arr[n % arr.length];
function box(c, x, y, w, h, color) { c.fillStyle = color; c.fillRect(x, y, w, h); }
function panel(c, x, y, w, h, color, border = ink) {
    box(c, x, y, w, h, border);
    box(c, x + 1, y + 1, w - 2, h - 2, color);
}
function text(c, s, x, y, color = '#faf7ef', size = 9) {
    c.font = 'bold ' + size + 'px monospace';
    c.textAlign = 'center';
    c.fillStyle = color;
    c.fillText(s, x, y);
}
function actor(c, id, step, back, action) {
    const n = id % 12, coat = swatches[n], face = choose(skin, n), cut = hair[n];
    const r = (...a) => box(c, ...a);
    r(-10, -3, 20, 5, shadow);
    r(-7, -5, 14, 6, ink);
    r(-6, -5, 5, step ? 4 : 5, '#485174');
    r(1, -5, 5, step ? 5 : 4, '#485174');
    r(step ? -6 : 1, -1, 5, 1, '#e1d4ce');
    c.save();
    if (step)
        c.translate(0, -1);
    panel(c, -8, -14, 16, 10, coat);
    r(-6, -6, 12, 1, shadow);
    r(-1, -12, 2, 7, shadow);
    for (const x of [-10, 6]) {
        const y = action && (x > 0 || step) ? -15 : -11;
        panel(c, x, y, 5, 7, coat);
        r(x + 1, y + 4, 3, 3, face);
    }
    if (n % 3 === 0) {
        panel(c, -10, -24, 20, 14, cut);
    }
    panel(c, -9, -26, 18, 14, cut);
    panel(c, -7, -28, 14, 5, cut);
    r(-8, -24, 16, 4, cut);
    r(-6, -26, 8, 2, '#ffffff25');
    if (n % 4 === 2) {
        panel(c, 2, -31, 6, 5, cut);
        r(3, -27, 4, 1, coat);
    }
    if (n % 4 === 1) {
        r(-10, -25, 19, 3, coat);
        r(-9, -25, 12, 1, '#ffffff77');
    }
    if (!back) {
        r(-7, -21, 14, 8, face);
        r(-5, -13, 10, 1, face);
        r(-7, -21, 14, 1, '#a850453d');
        r(-7, -22, 4, 3, cut);
        r(3, -22, 4, 2, cut);
        if (!(n % 2))
            r(-5, -22, 5, 2, cut);
        for (const x of [-5, 3]) {
            if (n % 3 === 1)
                panel(c, x - 1, -19, 5, 4, '#927a84');
            r(x, -18, 2, 3, ink);
            r(x, -18, 1, 1, 'white');
        }
        r(-1, -14, 2, 1, '#a25553');
        r(-2, -11, 4, 2, '#fff2dc');
    }
    else {
        r(-6, -16, 12, 2, '#0002');
        r(-3, -13, 6, 2, face);
    }
    if (action === 'ceo') {
        r(-7, -32, 14, 5, '#ffc450');
        for (const x of [-7, -1, 5])
            r(x, -35, 2, 4, '#ffeaa0');
        r(-6, -28, 12, 1, '#b97431');
        r(-1, -31, 2, 2, '#fffadd');
    }
    c.restore();
}
export function portrait(id, ceo = false) {
    const el = document.createElement('canvas');
    el.width = 36;
    el.height = 36;
    const c = el.getContext('2d');
    box(c, 0, 0, 36, 36, swatches[id] + '30');
    c.translate(18, 37);
    actor(c, id, false, false, ceo ? 'ceo' : false);
    return el;
}
function furniture(c, kind, x, y) {
    c.save();
    c.translate(x, y);
    const r = (...a) => box(c, ...a), p = (...a) => panel(c, ...a);
    r(2, 17, 22, 6, shadow);
    switch (kind) {
        case 'plant':
            p(5, 8, 14, 13, '#c8734e');
            p(4, 7, 16, 5, '#efaa75');
            r(7, 12, 3, 7, '#eb976b');
            for (const [a, b, col] of [[5, -8, '#28536a'], [11, -16, '#337e67'], [1, -5, '#317962'], [14, -7, '#3f9468'], [6, 0, '#2c694f']]) {
                r(a + 3, b - 3, 4, 16, col);
                r(a, b, 10, 9, col);
                r(a + 2, b, 5, 3, '#83c968');
            }
            break;
        case 'books':
            p(0, -13, 24, 34, '#925747');
            r(1, -12, 22, 3, '#ebad73');
            for (let j = 0; j < 2; j++) {
                r(2, -8 + j * 13, 20, 11, '#4e3947');
                for (let i = 0; i < 5; i++) {
                    r(3 + i * 4, -6 + j * 13 + i % 2, 3, 9 - i % 2, choose(['#df7862', '#6fbfb1', '#f6ca7b', '#8b8bca', '#d2998f'], i + j));
                    r(3 + i * 4, -1 + j * 13, 3, 1, '#fff5');
                }
                r(1, 3 + j * 13, 22, 2, '#d99560');
            }
            break;
        case 'lamp':
            p(5, 16, 14, 5, '#a7654e');
            p(10, -6, 4, 23, '#f8b364');
            p(3, -11, 18, 12, '#ffc465');
            r(5, -9, 14, 7, '#ffe19a');
            r(8, 1, 8, 2, '#fff4bf');
            break;
        case 'chair':
            p(5, 9, 15, 12, '#43445f');
            p(3, 3, 18, 13, '#657297');
            r(5, 4, 14, 2, '#959fbb');
            r(6, 13, 12, 2, '#4b5072');
            break;
        case 'box':
            p(2, 0, 21, 21, '#c88855');
            r(3, 1, 19, 7, '#e5af77');
            r(10, 1, 5, 13, '#fde1a0');
            break;
        case 'wall':
            p(0, -8, 24, 30, '#68607b');
            r(1, -7, 22, 7, '#9b93ab');
            r(1, 16, 22, 4, '#403952');
            break;
        case 'desk':
            desk(c, 0, 0, 24);
            break;
        case 'coffee':
            p(0, 0, 24, 21, '#8e5d52');
            r(1, 1, 22, 8, '#ffdea8');
            p(4, -11, 16, 18, '#c2c3c4');
            r(6, -6, 12, 11, ink);
            r(9, 0, 6, 4, '#fff2dd');
            r(7, -9, 4, 2, '#f76462');
            break;
    }
    c.restore();
}
function desk(c, x, y, w, style = 'desk') {
    c.save();
    c.translate(x, y);
    const r = (...a) => box(c, ...a), p = (...a) => panel(c, ...a);
    r(2, 17, w, 8, shadow);
    p(0, -2, w, 24, '#8c5142');
    p(0, -3, w, 19, '#dda06c');
    r(1, -2, w - 2, 2, '#ffd7a1');
    r(2, 14, w - 4, 1, '#f1b881');
    r(5, 17, w - 10, 5, '#463044');
    if (style === 'meeting') {
        for (let i = 0; i < 4; i++) {
            r(9 + i * 24, 3, 11, 8, '#fff5cc');
            r(11 + i * 24, 5, 6, 1, '#b2a1a1');
        }
    }
    else {
        const mid = w >> 1;
        r(mid - 7, 6, 14, 2, '#705156');
        p(mid - 2, -3, 4, 10, '#525572');
        p(mid - 11, -11, 22, 16, '#474668');
        r(mid - 9, -9, 18, 11, '#23304c');
        for (let i = 0; i < 4; i++)
            r(mid - 7 + i % 2 * 3, -7 + i * 2, [8, 10, 5, 11][i], 1, choose(['#6de7d0', '#b6a1ff', '#5ca7e4'], i));
        r(mid - 7, 10, 14, 4, '#494159');
        r(mid - 6, 11, 12, 1, '#aba8b5');
        if (w > 26) {
            r(6, 4, 10, 7, '#ffefcc');
            r(9, 6, 6, 1, '#b1a4ac');
            p(w - 13, 3, 7, 8, '#f4dbc3');
            r(w - 12, 4, 5, 2, '#623d45');
        }
    }
    c.restore();
}
function windowArt(c, x, y) {
    panel(c, x, y, 64, 33, '#433e63');
    box(c, x + 2, y + 2, 60, 27, '#88bde9');
    box(c, x + 2, y + 13, 60, 14, '#ffc7ad');
    box(c, x + 10, y + 6, 10, 9, '#ffecbb');
    for (let i = 0; i < 10; i++) {
        const h = 4 + (i * 7 + Math.floor(x / 4)) % 12;
        box(c, x + 2 + i * 6, y + 29 - h, 6, h, i % 2 ? '#62729f' : '#8087b1');
        box(c, x + 4 + i * 6, y + 31 - h, 2, 2, '#ffd58a');
    }
    for (const n of [20, 41])
        box(c, x + n, y + 1, 3, 28, '#4e4861');
    box(c, x + 1, y + 29, 62, 3, '#f4c38b');
}
const stations = [[11, 5], [15, 5], [19, 5], [11, 9], [15, 9], [19, 9], [11, 15], [15, 15], [19, 15]];
const index = (x, y) => x + y * W;
const point = (k) => [k % W, Math.floor(k / W)];
function scene(items) {
    const canvas = document.createElement('canvas');
    canvas.width = W * T + 24;
    canvas.height = H * T + 56;
    const c = canvas.getContext('2d');
    c.translate(12, 40);
    const r = (...a) => box(c, ...a), p = (...a) => panel(c, ...a);
    const blocked = new Set(), props = new Map(), paint = new Map(items.map(i => [index(i.x, i.y), i.kind]));
    const add = (x, y, k) => props.set(index(x, y), k);
    // Raised shell and staggered floorboards.
    p(-8, -34, W * T + 16, H * T + 45, '#514560');
    r(-6, -32, W * T + 12, 49, '#b4a1ac');
    r(-5, -30, W * T + 10, 5, '#ebccd1');
    r(-5, 9, W * T + 10, 10, '#705768');
    for (let y = 0; y < H; y++)
        for (let x = 0; x < W; x++) {
            const k = index(x, y), mode = paint.get(k);
            const floor = ['wood', 'tile', 'carpet'].includes(mode ?? '') ? mode : (x < 9 && y < 9 || x < 9 && y >= 12 ? 'wood' : x >= 23 && y >= 12 ? 'tile' : 'carpet');
            const X = x * T, Y = y * T;
            if (floor === 'wood') {
                for (let i = 0; i < 3; i++) {
                    r(X, Y + i * 8, 24, 8, '#ad7459');
                    r(X, Y + i * 8, 24, 7, choose(['#d9976f', '#d69269', '#de9e70'], x + y + i));
                    r(X + (y + i) % 2 * 12, Y + i * 8, 1, 7, '#ba8268');
                }
            }
            else {
                const pale = floor === 'tile';
                r(X, Y, 24, 24, pale ? '#998e96' : '#737996');
                r(X, Y, 23, 23, pale ? '#c2b9b7' : (x + y) % 2 ? '#9294ab' : '#9699af');
                r(X + 2, Y + 2, 5, 1, '#ffffff15');
                r(X + 13, Y + 17, 4, 1, '#00000009');
            }
            if (!y || !x || x === 31 || y === 19)
                blocked.add(k);
        }
    r(0, 0, W * T, 10, shadow);
    for (const x of [25, 118, 258, 351, 444, 580, 675])
        windowArt(c, x, -29);
    function wall(x, y, w, h) {
        p(x * T, y * T - 8, w * T, h * T + 8, '#635875');
        r(x * T + 1, y * T - 7, w * T - 2, h * T - 2, '#ac9caf');
        r(x * T + 1, y * T - 7, w * T - 2, 3, '#e6cad0');
        r(x * T, y * T + h * T, w * T, 4, shadow);
        for (let i = x; i < x + w; i++)
            for (let j = y; j < y + h; j++)
                blocked.add(index(i, j));
    }
    for (const x of [8, 23]) {
        wall(x, 0, 1, 6);
        wall(x, 7, 1, 2);
        wall(x, 12, 1, 2);
        wall(x, 16, 1, 4);
    }
    for (const x of [0, 24]) {
        wall(x, 8, 3, 1);
        wall(x + 5, 8, 3, 1);
        wall(x, 12, 3, 1);
        wall(x + 5, 12, 3, 1);
    }
    function rug(x, y, w, h, col, line) {
        p(x, y, w, h, col, '#514759');
        p(x + 4, y + 4, w - 8, h - 8, col, line);
        for (let i = 10; i < w - 6; i += 9) {
            r(x + i, y + 7, 3, 2, line);
            r(x + i, y + h - 9, 3, 2, line);
        }
    }
    rug(30, 46, 132, 119, '#8b4e64', '#e9a475');
    rug(590, 45, 158, 115, '#517184', '#94c6bc');
    rug(22, 340, 143, 110, '#b86856', '#ffc380');
    for (const [x, y] of [[1, 1], [7, 1], [1, 6], [9, 1], [21, 1], [24, 1], [30, 1], [30, 6], [1, 13], [7, 18], [24, 18], [30, 18], [9, 18], [21, 18], [22, 9], [9, 9]])
        add(x, y, 'plant');
    for (const x of [2, 3, 4, 5])
        add(x, 1, 'books');
    for (const x of [12, 13, 17, 18])
        add(x, 1, 'books');
    add(6, 1, 'lamp');
    add(7, 6, 'lamp');
    add(24, 6, 'lamp');
    add(6, 13, 'lamp');
    for (const [x, y] of stations) {
        for (let i = -1; i <= 1; i++)
            add(x + i, y - 1, 'station' + (i + 1));
    }
    for (const x of [26, 28])
        for (const y of [2, 5])
            add(x, y, 'chair');
    for (const y of [3, 4])
        for (let x = 25; x < 30; x++)
            blocked.add(index(x, y));
    desk(c, 604, 85, 110, 'meeting');
    // Lounge, kitchenette and central reading nook.
    function sofa(x, y, w, col) {
        p(x, y, w, 32, col);
        r(x + 3, y + 2, w - 6, 4, '#ffffff48');
        r(x + 4, y + 14, w - 8, 2, shadow);
        for (let i = 0; i < 3; i++)
            r(x + 4 + i * (w - 8) / 3, y + 16, (w - 8) / 3 - 1, 11, '#ffffff21');
        for (const a of [x, x + w - 7])
            p(a, y + 9, 7, 22, col);
        for (let i = 0; i < w / 24; i++)
            blocked.add(index(x / T + i, Math.ceil(y / T)));
    }
    sofa(48, 336, 96, '#37877d');
    sofa(48, 408, 96, '#408d87');
    desk(c, 65, 382, 62, 'meeting');
    for (let x = 2; x < 6; x++)
        blocked.add(index(x, 16));
    for (let x = 25; x <= 29; x++) {
        add(x, 13, 'coffee');
        add(x, 16, x % 2 ? 'chair' : 'plant');
    }
    for (let x = 13; x < 18; x++)
        add(x, 18, 'books');
    for (const [k, v] of paint) {
        if (['tile', 'wood', 'carpet', 'empty'].includes(v))
            props.delete(k);
        else
            props.set(k, v);
    }
    for (const [k, v] of props) {
        const [x, y] = point(k);
        blocked.add(k);
        if (v === 'station0')
            desk(c, x * T, y * T, 72);
        else if (!v.startsWith('station'))
            furniture(c, v, x * T, y * T);
    }
    desk(c, 49, 100, 94);
    for (let x = 2; x < 6; x++)
        blocked.add(index(x, 4));
    for (const [x, y, label] of [[96, 194, 'DIRECCIÓN'], [660, 194, 'REUNIONES'], [96, 290, 'DESCANSO'], [660, 290, 'CAFETERÍA'], [384, 270, 'ESTUDIO']]) {
        p(x - 39, y - 8, 78, 16, '#39354e');
        text(c, label, x, y + 3, '#fff2d6');
    }
    return { canvas, blocked };
}
// Breadth-first search keeps each walk on accessible tiles.
function path(from, to, blocked) {
    if (from === to || blocked.has(to))
        return [];
    const prev = new Map([[from, -1]]), queue = [from];
    for (let i = 0; i < queue.length; i++) {
        const k = queue[i];
        for (const n of [k + 1, k - 1, k + W, k - W]) {
            if (n < 0 || n >= W * H || prev.has(n) || blocked.has(n))
                continue;
            prev.set(n, k);
            queue.push(n);
            if (n === to) {
                const result = [];
                for (let j = n; j !== from; j = prev.get(j))
                    result.push(j);
                return result.reverse();
            }
        }
    }
    return [];
}
export class OfficeView {
    canvas;
    select;
    paint;
    c;
    zoom = 1;
    pan = [0, 0];
    people = [];
    edit = false;
    layout = '';
    map;
    timer;
    hold;
    drag = null;
    constructor(canvas, select, paint) {
        this.canvas = canvas;
        this.select = select;
        this.paint = paint;
        this.canvas = canvas;
        this.c = canvas.getContext('2d');
        this.select = select;
        this.paint = paint;
        this.zoom = 1;
        this.pan = [0, 0];
        this.people = [];
        this.setLayout([]);
        new ResizeObserver(() => this.resize()).observe(canvas);
        this.resize();
        const local = (e) => [e.clientX - canvas.getBoundingClientRect().left, e.clientY - canvas.getBoundingClientRect().top];
        const hit = (e) => {
            const [x, y] = local(e), [ox, oy, s] = this.transform();
            const a = (x - ox) / s, b = (y - oy) / s;
            return this.people.find(p => Math.abs(p.x - a) < 15 && b < p.y + 4 && b > p.y - 39);
        };
        canvas.addEventListener('contextmenu', e => { e.preventDefault(); const p = hit(e); if (p && !this.edit)
            this.select(p.id, e); });
        canvas.addEventListener('wheel', e => { e.preventDefault(); this.scale(e.deltaY < 0 ? 1.12 : 1 / 1.12); }, { passive: false });
        canvas.onpointerdown = e => {
            if (e.button !== 0)
                return;
            canvas.setPointerCapture(e.pointerId);
            this.drag = { x: e.clientX, y: e.clientY, pan: this.pan, p: hit(e) };
            if (e.pointerType === 'touch' && this.drag.p && !this.edit)
                this.hold = setTimeout(() => { if (this.drag?.p)
                    this.select(this.drag.p.id, e); this.drag = null; }, 600);
        };
        canvas.onpointermove = e => {
            if (!this.drag) {
                canvas.style.cursor = this.edit ? 'crosshair' : hit(e) ? 'pointer' : 'grab';
                return;
            }
            const dx = e.clientX - this.drag.x, dy = e.clientY - this.drag.y;
            if (Math.hypot(dx, dy) > 4) {
                clearTimeout(this.hold);
                this.drag.moved = true;
                this.pan = [this.drag.pan[0] + dx, this.drag.pan[1] + dy];
                this.draw();
            }
        };
        canvas.onpointercancel = () => { clearTimeout(this.hold); this.drag = null; };
        canvas.onpointerup = e => {
            clearTimeout(this.hold);
            if (this.drag && !this.drag.moved) {
                if (this.edit) {
                    const [x, y] = local(e), [ox, oy, s] = this.transform();
                    this.paint(Math.floor((x - ox) / s / T), Math.floor((y - oy) / s / T));
                }
                else if (this.drag.p)
                    this.select(this.drag.p.id, e);
            }
            this.drag = null;
        };
        this.timer = setInterval(() => { if (!document.hidden && canvas.clientWidth)
            this.tick(); }, 80);
    }
    resize() {
        const dpr = Math.min(devicePixelRatio, 2);
        this.canvas.width = Math.round(this.canvas.clientWidth * dpr);
        this.canvas.height = Math.round(this.canvas.clientHeight * dpr);
        this.c.setTransform(dpr, 0, 0, dpr, 0, 0);
        this.draw();
    }
    scale(f) { this.zoom = f ? Math.max(.7, Math.min(3, this.zoom * f)) : 1; if (!f)
        this.pan = [0, 0]; this.draw(); }
    transform() {
        const w = this.canvas.clientWidth, h = this.canvas.clientHeight;
        const s = Math.min((w - 24) / 792, (h - 24) / 536) * this.zoom;
        return [(w - W * T * s) / 2 + this.pan[0], (h - H * T * s) / 2 + 12 * s + this.pan[1], s];
    }
    setLayout(items) {
        this.layout = JSON.stringify(items);
        this.map = scene(items);
        for (const p of this.people)
            p.path = [];
    }
    sync(o, user) {
        if (!this.edit && JSON.stringify(o.items) !== this.layout)
            this.setLayout(o.items);
        const old = this.people;
        const places = new Set();
        this.people = [{ id: 'ceo', avatar: 10, name: user, auto: false }, ...o.agents].map((a, i) => {
            const [x, y] = i === 0 ? [3.5, 5] : stations[i - 1] || [9 + (i - 10) % 13, 11 + Math.floor((i - 10) / 13) * 5];
            let home = index(x, y);
            if (i > 0)
                while (this.map.blocked.has(home) || places.has(home))
                    home = (home + 1) % (W * H);
            places.add(home);
            const p = old.find(p => p.id === a.id) || { id: a.id, x: x * T + 12, y: y * T + 21, k: home, path: [], rest: 15 + i * 11, busy: false, back: false, say: "" };
            const task = o.tasks.find(t => t.agent === a.id && t.status === 'running');
            if (task && !p.busy) {
                p.path = path(p.k, home, this.map.blocked);
                p.rest = 0;
            }
            if (!task && p.busy) {
                p.say = 'Listo';
                p.rest = 36;
                p.back = false;
            }
            if (task && p.k === home)
                p.back = true;
            return Object.assign(p, { home, busy: !!task, name: a.name, avatar: a.avatar, auto: a.auto });
        });
        this.draw();
    }
    tick() {
        if (this.edit || matchMedia('(prefers-reduced-motion: reduce)').matches)
            return;
        let active = false;
        for (const p of this.people.slice(1)) {
            if (p.path.length) {
                const [x, y] = point(p.path[0]), dx = x * T + 12 - p.x, dy = y * T + 21 - p.y;
                p.x += Math.sign(dx) * Math.min(4, Math.abs(dx));
                p.y += Math.sign(dy) * Math.min(4, Math.abs(dy));
                p.back = dy < 0;
                p.step = !p.step;
                active = true;
                if (Math.abs(dx) <= 4 && Math.abs(dy) <= 4) {
                    p.k = p.path.shift();
                    if (!p.path.length) {
                        p.back = p.busy;
                        p.step = false;
                    }
                }
            }
            else if (p.busy) {
                active = true;
                p.step = !p.step;
            }
            else if (--p.rest <= 0) {
                const other = this.people[1 + Math.floor(Math.random() * (this.people.length - 1))];
                const visiting = other !== p && Math.random() < .45;
                const goal = p.k !== p.home ? p.home : visiting ? other.k + 1 : choose([index(6, 16), index(26, 6), index(27, 14), index(15, 11), index(4, 7)], Math.floor(Math.random() * 5));
                p.path = path(p.k, goal, this.map.blocked);
                p.rest = 60 + Math.random() * 110;
                p.say = '';
                active = true;
            }
            else if (!p.say && p.k !== p.home && this.people.some(q => q !== p && Math.abs(q.k - p.k) === 1)) {
                p.say = '¡Hola!';
                active = true;
            }
        }
        if (active)
            this.draw();
    }
    draw() {
        const c = this.c, [ox, oy, s] = this.transform();
        if (s <= 0)
            return;
        c.clearRect(0, 0, this.canvas.width, this.canvas.height);
        c.save();
        c.translate(ox, oy);
        c.scale(s, s);
        c.imageSmoothingEnabled = false;
        c.drawImage(this.map.canvas, -12, -40);
        if (this.edit) {
            for (let x = 0; x < W; x++)
                for (let y = 0; y < H; y++)
                    box(c, x * T, y * T, 23, 23, x <= 8 && y <= 8 ? '#23193899' : '#fff2');
        }
        for (const p of [...this.people].sort((a, b) => a.y - b.y)) {
            c.save();
            c.translate(p.x, p.y);
            const ceo = p.id === 'ceo';
            actor(c, p.avatar, p.step, p.back, ceo ? 'ceo' : p.busy || !!p.say);
            const label = ceo ? 'TÚ · CEO' : p.busy ? '•••' : p.say || p.name.slice(0, 12);
            const w = Math.max(26, label.length * 6 + 12), bg = p.busy ? '#7ce4bc' : ceo ? '#ffd27d' : p.say ? '#fff5dc' : '#272639ed';
            panel(c, -w / 2, -51, w, 15, bg);
            box(c, -2, -36, 4, 2, bg);
            text(c, label, 0, -40, p.busy || ceo || p.say ? ink : 'white', 10);
            c.restore();
        }
        c.restore();
    }
}
