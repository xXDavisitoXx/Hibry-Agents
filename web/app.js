import { OfficeView, portrait, objectPreview, isExecutive, OFFICE_WIDTH, OFFICE_HEIGHT } from './office.js';
function el(tag, text = '', cls = '') {
    const e = document.createElement(tag);
    e.className = cls;
    e.textContent = text;
    return e;
}
const by = (id) => document.getElementById(id);
const side = by('side'), board = by('board'), dialog = by('dialog');
const projects = by('projects');
let session, office, project = 0, controller, notice;
let connections = [], sideTab = 'agents';
const health = new Map();
function notify(msg) {
    const box = by('toast');
    clearTimeout(notice);
    box.hidden = false;
    box.textContent = msg;
    notice = setTimeout(() => box.hidden = true, 4500);
}
function report(e) {
    const msg = e instanceof Error ? e.message : String(e);
    if (dialog.open) {
        dialog.querySelector('.error')?.remove();
        dialog.append(el('div', msg, 'error'));
    }
    else
        notify(msg);
}
window.addEventListener('unhandledrejection', e => report(e.reason));
function button(label, action, cls = '') {
    const b = el('button', label, cls);
    b.type = 'button';
    b.onclick = action;
    return b;
}
function row(...children) { const node = el('div', '', 'row'); node.append(...children); return node; }
function modal(title) {
    dialog.replaceChildren();
    const bar = row(el('h2', title), button('×', () => dialog.close()));
    bar.className = 'bar';
    dialog.append(bar);
    if (!dialog.open)
        dialog.showModal();
}
function field(name, value = '', type = 'text') {
    const node = el('input');
    node.type = type;
    node.value = value;
    node.required = true;
    node.name = name;
    node.placeholder = name;
    return node;
}
function label(text, node) { const l = el('label', text); l.append(node); return l; }
function folderPicker(initial, onChoose) {
    const box = el('div', '', 'folder-picker'), current = el('small', 'Cargando carpetas…'), folders = el('div', '', 'folder-list');
    let parent = '', sequence = 0;
    const up = button('↑ Subir', () => void open(parent));
    up.disabled = true;
    const choose = button('Usar esta carpeta', () => onChoose(current.textContent || ''), 'primary');
    choose.disabled = true;
    box.append(current, row(up, choose), folders);
    async function open(path) {
        const ticket = ++sequence;
        try {
            const listing = await api('workspaces' + (path ? '?path=' + encodeURIComponent(path) : ''));
            if (ticket !== sequence)
                return;
            current.textContent = listing.path;
            parent = listing.parent;
            up.disabled = listing.path === listing.root;
            choose.disabled = false;
            folders.replaceChildren();
            if (!listing.folders.length)
                folders.append(el('small', 'No hay subcarpetas.'));
            for (const folder of listing.folders)
                folders.append(button('📁 ' + folder.name, () => void open(folder.path)));
        }
        catch (e) {
            if (path)
                void open('');
            else
                report(e);
        }
    }
    void open(initial);
    return box;
}
function form(target, submit, action, ...nodes) {
    const f = el('form'), b = el('button', submit, 'primary');
    f.append(...nodes, b);
    target.append(f);
    f.onsubmit = async (e) => { e.preventDefault(); b.disabled = true; try {
        await action();
    }
    catch (e) {
        report(e);
    }
    finally {
        b.disabled = false;
    } };
}
async function api(url, body, signal) {
    const res = await fetch('/api/' + url, { signal, method: body ? 'POST' : 'GET', headers: { 'X-Hybrid': '1', 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
    if (res.status === 204)
        return null;
    const data = await res.json().catch(() => null);
    if (!res.ok) {
        if (res.status === 401 && session?.user)
            location.reload();
        throw Error(data?.error || 'No se pudo completar la operación (' + res.status + ')');
    }
    return data;
}
const base = { id: '', name: '', avatar: 0, role: 'Asistente', provider: 'llama', connection: '', model: 'Qwen3.5-9B-Q5_K_M', limit: 1024, auto: false, workspace: null };
const view = new OfficeView(by('scene'), id => menu(id), paint);
function credentials(target, create = false) {
    const name = field('Usuario'), password = field('Contraseña', '', 'password'), code = field('Código de la consola');
    const workspace = field('Ruta absoluta de la carpeta de la oficina');
    workspace.readOnly = true;
    password.minLength = 12;
    password.autocomplete = create || session.setup ? 'new-password' : 'current-password';
    name.autocomplete = 'username';
    form(target, create ? 'Crear usuario' : session.setup ? 'Crear administrador' : 'Entrar a la oficina', async () => {
        if ((create || session.setup) && !workspace.value)
            throw Error('Selecciona una carpeta para la primera oficina');
        await api('session', { name: name.value, password: password.value, workspace: workspace.value.trim(), code: code.value.trim(), create });
        if (create) {
            dialog.close();
            notify('Usuario creado');
        }
        else
            location.reload();
    }, ...(session.setup ? [label('Código de alta inicial', code)] : []), label('Usuario', name), label('Contraseña · mínimo 12 caracteres', password), ...(create || session.setup ? [label('Workspace de la primera oficina', workspace), folderPicker('', p => workspace.value = p)] : []));
}
async function init() {
    session = await api('session');
    if (!session.user) {
        side.className = 'login';
        side.replaceChildren(el('div', 'Hybrid Agents   /   Acceso', 'kicker'), el('h1', session.setup ? 'Crea tu oficina' : 'Bienvenido de nuevo'), el('p', session.setup ? 'Introduce el código de la terminal y elige las credenciales de administración.' : 'Inicia sesión para dirigir a tu equipo.'));
        credentials(side);
        view.sync({ name: '', workspace: '', paused: false, revision: 0, items: [], tasks: [], agents: ['Vera', 'Leo', 'Mía', 'Noah', 'Ada', 'Kai'].map((name, i) => ({ ...base, name, id: String(i), avatar: i })) }, 'CEO');
        return;
    }
    by('identity').textContent = session.user.name + ' · CEO';
    by('logout').hidden = false;
    for (const key of ['officeControls', 'nav'])
        by(key).hidden = false;
    for (const [id, name] of session.projects)
        projects.add(new Option(name, String(id)));
    connections = await api('connections');
    await openProject(Number(projects.value));
    setInterval(() => { if (sideTab === 'providers') for (const c of connections) void refreshHealth(c); }, 30000);
}
async function refreshHealth(c) {
    health.set(c.id, 'checking');
    if (sideTab === 'providers') renderSide();
    try { const models = await api('models/' + c.id); health.set(c.id, models.length ? 'ok' : 'empty'); }
    catch { health.set(c.id, 'error'); }
    if (sideTab === 'providers') renderSide();
}
function connectionForm(c = { id: '', name: '', kind: 'ollama', url: 'http://127.0.0.1:11434/api' }) {
    modal(c.id ? 'Editar proveedor' : 'Nuevo proveedor');
    const name = field('Nombre', c.name), kind = el('select'), url = field('URL base', c.url), key = field('Clave API', '', 'password');
    const presets = [['ollama', 'Ollama local', 'ollama', 'http://127.0.0.1:11434/api'], ['llama', 'llama.cpp local', 'llama', 'http://127.0.0.1:8080/v1'], ['openai', 'OpenAI', 'api', 'https://api.openai.com/v1'], ['claude', 'Claude · API directa', 'api', 'https://api.anthropic.com/v1'], ['gemini', 'Google Gemini · API directa', 'api', 'https://generativelanguage.googleapis.com/v1beta/openai'], ['deepseek', 'DeepSeek · API directa', 'api', 'https://api.deepseek.com'], ['glm', 'GLM · Z.AI', 'api', 'https://api.z.ai/api/paas/v4'], ['alibaba', 'Alibaba Qwen · Model Studio', 'api', 'https://dashscope-intl.aliyuncs.com/compatible-mode/v1'], ['openrouter', 'OpenRouter', 'api', 'https://openrouter.ai/api/v1'], ['nebius', 'Nebius Token Factory', 'api', 'https://api.tokenfactory.nebius.com/v1'], ['together', 'Together AI', 'api', 'https://api.together.ai/v1'], ['groq', 'Groq', 'api', 'https://api.groq.com/openai/v1'], ['fireworks', 'Fireworks AI', 'api', 'https://api.fireworks.ai/inference/v1'], ['mistral', 'Mistral AI', 'api', 'https://api.mistral.ai/v1'], ['meta', 'Meta Llama · vía OpenRouter', 'api', 'https://openrouter.ai/api/v1'], ['custom', 'Otra API compatible', 'api', 'https://example.com/v1']];
    for (const [value, title] of presets) kind.add(new Option(title, value));
    kind.value = presets.find(([, title, type, address]) => title === c.name && type === c.kind && address === c.url)?.[0] || presets.find(([, , type, address]) => type === c.kind && address === c.url)?.[0] || (c.kind === 'api' ? 'custom' : c.kind);
    kind.onchange = () => { const selected = presets.find(([value]) => value === kind.value); url.value = selected[3]; if (!c.id || !name.value.trim()) name.value = selected[1]; };
    key.autocomplete = 'new-password'; key.required = false; key.placeholder = c.id ? 'Dejar en blanco para conservar' : kind.value === 'ollama' || kind.value === 'llama' ? 'Opcional para LLM local' : 'Introduce tu clave API';
    kind.addEventListener('change', () => { key.placeholder = kind.value === 'ollama' || kind.value === 'llama' ? 'Opcional para LLM local' : 'Introduce tu clave API'; });
    form(dialog, 'Guardar conexión', async () => {
        const selected = presets.find(([value]) => value === kind.value);
        await api('connections', { id: c.id, name: name.value.trim(), kind: selected[2], url: url.value.trim(), api_key: key.value });
        connections = await api('connections'); dialog.close(); renderSide();
        const saved = connections.find(x => x.id === c.id) || connections.at(-1);
        if (saved) void refreshHealth(saved);
    }, label('Nombre', name), label('Tipo', kind), label('URL base', url), label('Clave API', key));
    if (c.id) dialog.append(button('Eliminar conexión', async () => {
        if (!confirm('¿Eliminar esta conexión?')) return;
        try { await api('connections/' + c.id, {}); connections = await api('connections'); health.delete(c.id); dialog.close(); renderSide(); }
        catch (e) { report(e); }
    }, 'danger'));
}
async function openProject(id) {
    const result = await api('projects/' + id);
    controller?.abort();
    controller = new AbortController();
    project = id;
    projects.value = String(id);
    office = result;
    view.people = [];
    render();
    void listen(id, controller.signal);
}
async function listen(id, signal) {
    while (!signal.aborted) {
        try {
            const next = await api('projects/' + id + '?since=' + office.revision, undefined, signal);
            if (next && !signal.aborted && next.revision > office.revision) {
                office = next;
                render();
            }
        }
        catch {
            if (signal.aborted)
                return;
            notify('Conexión perdida. Reconectando…');
            await new Promise(r => setTimeout(r, 4000));
        }
    }
}
async function change(edit, revision = office.revision) {
    const id = project;
    const next = await api('projects/' + id, { ...edit, revision });
    if (id === project && next.revision >= office.revision) {
        office = next;
        render();
    }
    dialog.close();
}
function render() {
    view.sync(office, session.user.name);
    by('pause').textContent = office.paused ? 'Reanudar cola' : 'Pausar cola';
    renderSide();
    if (!board.hidden) tasks();
}
function renderSide() {
    const tabs = el('div', '', 'side-tabs');
    for (const [id, title] of [['agents', 'Agentes'], ['providers', 'Proveedores']]) {
        const b = button(title, () => { sideTab = id; renderSide(); if (id === 'providers') for (const c of connections) void refreshHealth(c); }, id === sideTab ? 'active' : '');
        b.setAttribute('aria-pressed', String(id === sideTab)); tabs.append(b);
    }
    side.replaceChildren(tabs);
    if (sideTab === 'providers') {
        const head = row(el('h2', 'Proveedores · ' + connections.length), button('＋ Conexión', () => connectionForm())); head.className = 'bar'; side.append(head);
        if (!connections.length) side.append(el('p', 'Crea una conexión local o una API para asignarla a tus agentes.'));
        for (const c of connections) {
            const state = health.get(c.id) || 'checking';
            const b = button('', () => connectionForm(c), 'provider-card');
            const dot = el('span', '', 'status-dot ' + state);
            dot.setAttribute('aria-label', state === 'ok' ? 'Conectado' : state === 'empty' ? 'Conectado sin modelos' : state === 'error' ? 'Sin conexión' : 'Comprobando');
            const info = el('span', c.name); info.append(el('small', c.kind === 'api' ? 'API' : c.kind === 'llama' ? 'llama.cpp' : 'Ollama'), el('small', c.url));
            b.append(dot, info); side.append(b);
        }
        side.append(el('small', 'Verde: disponible · Amarillo: comprobando o sin modelos · Rojo: sin conexión'));
        side.append(button('Comprobar conexiones', () => { for (const c of connections) void refreshHealth(c); }));
        return;
    }
    const running = office.tasks.filter(t => t.status === 'running');
    const head = row(el('h2', 'Equipo · ' + office.agents.length), button('＋ Agente', () => profile()));
    head.className = 'bar';
    side.append(head);
    for (const a of office.agents) {
        const b = button('', () => menu(a.id), 'person'), info = el('span', a.name);
        info.append(el('small', a.role.slice(0, 30)));
        const busy = running.some(t => t.agent === a.id);
        b.append(portrait(a.avatar), info, el('em', busy ? 'En curso' : a.auto ? 'Auto' : 'Estático', busy || a.auto ? 'on' : ''));
        side.append(b);
    }
    const total = office.tasks.reduce((n, t) => n + (t.tokens ?? 0), 0);
    side.append(button('＋ Nueva tarea', () => assign(), 'primary'), el('div', '', 'bar'), el('small', total.toLocaleString('es') + ' tokens registrados · ' + running.length + ' en curso'), el('small', 'Clic derecho o pulsación larga sobre un personaje para ver opciones.'));
}
function menu(id) {
    if (view.edit)
        return;
    if (id === 'ceo') {
        modal('Despacho del CEO');
        dialog.append(el('p', session.user.name + ' · Dirección de ' + office.name), button('Asignar tarea', () => assign()), button('Abrir tablero', () => { dialog.close(); tab(true); }));
        return;
    }
    const a = office.agents.find(a => a.id === id);
    if (!a)
        return;
    modal(a.name);
    dialog.append(portrait(a.avatar), el('p', a.role + ' · ' + a.model), button('Asignar tarea', () => assign(id), 'primary'), button('Editar personaje y modelo', () => profile(a)), button(a.auto ? 'Cambiar a estático' : 'Activar modo autónomo', () => {
        if (!a.auto && !confirm('Se iniciarán las tareas pendientes de este agente cuando estén listas. ¿Continuar?'))
            return;
        return change({ op: 'save', agent: { ...a, auto: !a.auto } });
    }), button('Ver tareas', () => { dialog.close(); tab(true); }), button('Retirar agente', () => { if (confirm('¿Retirar este personaje?'))
        return change({ op: 'remove', id }); }, 'danger'));
}
function profile(a = base) {
    modal(a.id ? 'Editar agente' : 'Nuevo agente');
    const name = field('Nombre', a.name), role = field('Rol', a.role), model = field('Modelo', a.model), limit = field('Límite', String(a.limit), 'number');
    const workspace = field('Ruta absoluta', a.workspace || '');
    workspace.required = false;
    workspace.readOnly = true;
    workspace.placeholder = 'Usar el workspace de la oficina';
    limit.min = '64';
    limit.max = '4096';
    const provider = el('select'), models = el('select'), avatars = el('div', '', 'avatar');
    let avatar = a.avatar;
    for (let i = 0; i < 12; i++) {
        const b = button('', () => { avatars.querySelector('.active')?.classList.remove('active'); avatar = i; b.classList.add('active'); }, i === avatar ? 'active' : '');
        b.title = 'Avatar ' + (i + 1);
        b.append(portrait(i));
        avatars.append(b);
    }
    provider.add(new Option('llama.cpp · 8080', 'llama'));
    provider.add(new Option('Ollama · 11434', 'ollama'));
    if (session.api)
        provider.add(new Option('API · ' + session.api, 'api'));
    for (const c of connections) provider.add(new Option(c.name + ' · ' + (c.kind === 'api' ? 'API' : c.kind), c.id));
    provider.value = a.connection || a.provider;
    if (!provider.value) provider.value = 'llama';
    async function discover() {
        const p = provider.value;
        models.replaceChildren(new Option('Buscando modelos…', ''));
        try {
            const list = await api('models/' + p);
            if (p !== provider.value)
                return;
            models.replaceChildren(new Option('Modelos disponibles · ' + list.length, ''));
            for (const m of list)
                models.add(new Option(m.name + (m.loaded ? ' · cargado' : '') + (m.context ? ' · ' + m.context : ''), m.name));
            if (!model.value && list.length)
                model.value = list[0].name;
        }
        catch {
            if (p === provider.value)
                models.replaceChildren(new Option('Sin conexión · introduce el modelo', ''));
        }
    }
    provider.onchange = () => { model.value = ''; void discover(); };
    models.onchange = () => { if (models.value)
        model.value = models.value; };
    void discover();
    form(dialog, 'Guardar agente', () => change({ op: 'save', agent: { ...a, name: name.value, role: role.value, provider: connections.find(c => c.id === provider.value)?.kind || provider.value, connection: connections.some(c => c.id === provider.value) ? provider.value : '', model: model.value, avatar, limit: Number(limit.value), workspace: workspace.value.trim() || null } }), avatars, label('Nombre', name), label('Rol e instrucciones', role), label('Proveedor', provider), models, label('Modelo', model), label('Máximo de tokens de salida por tarea', limit), label('Workspace propio · vacío para usar el de la oficina (' + (office.workspace || 'sin asignar') + ')', workspace), button('Usar workspace de la oficina', () => workspace.value = ''), folderPicker(a.workspace || office.workspace, p => workspace.value = p));
}
function assign(agent = '', parent = '') {
    if (!office.agents.length)
        return profile();
    modal('Nueva tarea');
    const who = el('select'), prompt = el('textarea'), before = el('select'), manual = el('select'), dest = el('small');
    for (const a of office.agents)
        who.add(new Option(a.name + ' · ' + a.role, a.id));
    if (agent)
        who.value = agent;
    before.add(new Option('Sin dependencia', ''));
    for (const t of office.tasks)
        if (['pending', 'running', 'done'].includes(t.status))
            before.add(new Option(t.name + ' · ' + t.prompt.slice(0, 42), t.id));
    before.value = parent;
    prompt.required = true;
    prompt.placeholder = 'Describe el resultado que necesitas…';
    manual.add(new Option('Autorizar inicio al estar lista', 'yes'));
    manual.add(new Option('Según el modo del agente', 'no'));
    function destination() { const a = office.agents[who.selectedIndex]; const c = connections.find(c => c.id === a.connection); dest.textContent = (c?.name || (a.provider === 'api' ? 'Envío externo a ' + session.api : a.provider === 'llama' ? 'llama.cpp' : 'Ollama')) + ' · ' + a.model + ' · ' + a.limit + ' tokens de salida · Workspace: ' + (a.workspace || office.workspace || 'sin asignar') + (a.provider === 'api' ? ' · Los archivos leídos se enviarán a esta API' : ''); }
    who.onchange = destination;
    destination();
    form(dialog, 'Asignar tarea', async () => {
        await change({ op: 'assign', agent: who.value, prompt: prompt.value, parent: before.value || null, manual: manual.value === 'yes' });
        notify('Tarea asignada. Consulta el tablero de tareas.');
    }, label('Responsable', who), dest, label('Instrucciones', prompt), label('Incluir entrega anterior al finalizar', before), label('Ejecución', manual));
}
const statusText = { running: 'En curso', pending: 'Pendiente', done: 'Completada', failed: 'Error', cancelled: 'Cancelada', interrupted: 'Interrumpida' };
function tasks() {
    board.replaceChildren(el('h2', 'Tareas · ' + office.name));
    if (!office.tasks.length)
        board.append(el('p', 'Aquí aparecerán las tareas que asignes y los resultados de tu equipo.'));
    for (const t of [...office.tasks].reverse()) {
        const box = el('article'), buttons = row(), id = t.id;
        const parent = office.tasks.find(p => p.id === t.parent);
        box.append(el('small', t.name + ' · ' + t.model + ' · ' + statusText[t.status] + (t.tokens != null ? ' · ' + t.tokens + ' tokens' : '')), el('h3', t.prompt));
        if (parent)
            box.append(el('small', 'Depende de ' + parent.name + ' · ' + statusText[parent.status]));
        box.append(el('pre', t.result), buttons);
        if (t.status === 'pending' && !t.manual)
            buttons.append(button('Iniciar', () => change({ op: 'start', id })));
        if (t.status === 'running' || t.status === 'pending')
            buttons.append(button('Cancelar', () => change({ op: 'cancel', id })));
        else
            buttons.append(button('Eliminar', () => { if (confirm('¿Eliminar esta tarea y su resultado?'))
                return change({ op: 'forget', id }); }));
        if (['done', 'running', 'pending'].includes(t.status))
            buttons.append(button('Delegar siguiente paso', () => assign('', t.id), 'primary'));
        board.append(box);
    }
}
function tab(show) {
    if (view.edit)
        return;
    by('world').hidden = show;
    board.hidden = !show;
    by('officeControls').hidden = show;
    by('office').classList.toggle('active', !show);
    by('tasks').classList.toggle('active', show);
    render();
}
by('tasks').onclick = () => tab(true);
by('office').onclick = () => tab(false);
function settings() {
    modal('Ajustes');
    dialog.append(el('p', session.user.name + ' · ' + (session.user.admin ? 'Administración' : 'Usuario'), 'settings-account'));
    dialog.append(el('h3', 'Configuración', 'settings-heading'));
    if (session.user.admin) {
        dialog.append(button('Escucha  ›', listenSettings, 'settings-item'));
    }
    dialog.append(button('Importar/Exportar  ›', transferSettings, 'settings-item'));
    if (session.user.admin)
        dialog.append(el('h3', 'Administración', 'settings-heading'), button('Crear usuario  ›', () => { modal('Crear usuario'); dialog.append(button('← Ajustes', settings, 'settings-back')); credentials(dialog, true); }, 'settings-item'));
    dialog.append(el('h3', 'Cuenta', 'settings-heading'), button('Cerrar sesión', async () => { await api('logout', {}); location.reload(); }, 'settings-item danger'));
}
function listenSettings() {
    modal('Escucha');
    dialog.append(button('← Ajustes', settings, 'settings-back'), el('p', 'Configura dónde escucha el servidor HTTPS. El cambio se aplicará al reiniciar.'));
    const input = field('IP y puerto', session.listen);
    form(dialog, 'Guardar dirección', async () => {
        if (!input.value.startsWith('127.') && !confirm('La aplicación quedará accesible desde la red. ¿Continuar?'))
            return;
        await api('network', { listen: input.value });
        session.listen = input.value;
        dialog.close();
        notify('Se aplicará al reiniciar');
    }, label('Dirección IPv4 y puerto', input));
}
function transferSettings() {
    modal('Importar/Exportar');
    dialog.append(button('← Ajustes', settings, 'settings-back'), el('p', 'Guarda o recupera las oficinas y los perfiles de sus agentes. Las tareas y sus resultados no se incluyen.'));
    dialog.append(button('Exportar configuración', async () => {
        const data = await api('config');
        const url = URL.createObjectURL(new Blob([JSON.stringify(data, null, 2)], { type: 'application/json' }));
        const link = el('a');
        link.href = url;
        link.download = 'hybrid-agents-configuracion.json';
        link.click();
        setTimeout(() => URL.revokeObjectURL(url), 1000);
    }, 'settings-item'));
    const file = el('input');
    file.type = 'file';
    file.accept = '.json,application/json';
    file.hidden = true;
    file.onchange = async () => {
        const selected = file.files?.[0];
        if (!selected)
            return;
        try {
            if (selected.size > 1_048_576)
                throw Error('El archivo supera el límite de 1 MB');
            const data = JSON.parse(await selected.text());
            if (!data || typeof data !== 'object' || !('offices' in data) || !Array.isArray(data.offices))
                throw Error('Archivo de configuración inválido');
            const count = data.offices.length;
            if (!confirm(`Se crearán ${count} oficinas nuevas. ¿Importar?`))
                return;
            const created = await api('config', data);
            for (const [id, name] of created)
                projects.add(new Option(name, String(id)));
            await openProject(created[0][0]);
            dialog.close();
            notify(`${created.length} oficinas importadas`);
        }
        catch (e) {
            report(e);
        }
        finally {
            file.value = '';
        }
    };
    dialog.append(button('Importar configuración', () => file.click(), 'settings-item'), file);
}
by('settings').onclick = settings;
by('logout').onclick = async () => {
    try {
        await api('logout', {});
        location.reload();
    }
    catch (e) {
        report(e);
    }
};
projects.onchange = () => openProject(Number(projects.value));
by('addProject').onclick = () => {
    modal('Crear proyecto');
    const name = field('Nombre'), workspace = field('Ruta absoluta de la carpeta');
    workspace.readOnly = true;
    form(dialog, 'Crear', async () => { if (!workspace.value)
        throw Error('Selecciona una carpeta para la oficina'); const id = await api('projects', { name: name.value, workspace: workspace.value }); projects.add(new Option(name.value, String(id))); dialog.close(); await openProject(id); }, label('Nombre', name), label('Workspace de la oficina', workspace), folderPicker(office.workspace, p => workspace.value = p));
};
by('workspace').onclick = () => {
    modal('Workspace de ' + office.name);
    const workspace = field('Ruta absoluta de la carpeta', office.workspace);
    workspace.readOnly = true;
    dialog.append(el('p', 'Los agentes sin workspace propio usan esta carpeta. Pueden leer y escribir archivos de texto directamente. La ruta debe existir en el servidor.'));
    form(dialog, 'Guardar workspace', async () => { await change({ op: 'workspace', workspace: workspace.value }); view.setLayout(drafts.at(-1)); }, label('Carpeta de la oficina', workspace), folderPicker(office.workspace, p => workspace.value = p));
};
by('pause').onclick = () => change({ op: 'pause', paused: !office.paused });
by('plus').onclick = () => view.scale(1.2);
by('minus').onclick = () => view.scale(1 / 1.2);
by('reset').onclick = () => view.scale(0);
let drafts = [], initial = '';
const catalog = [
    { name: 'Muebles', items: [['desk', 'Escritorio'], ['workstation', 'Puesto de trabajo'], ['officeDesk', 'Mesa de despacho'], ['executiveDesk', 'Escritorio amplio'], ['boardTable', 'Mesa de conferencias'], ['meetingTable', 'Mesa de reuniones'], ['chair', 'Silla'], ['executiveChair', 'Sillón de cuero'], ['sofa', 'Sofá'], ['books', 'Estantería'], ['cabinet', 'Armario'], ['sideTable', 'Mesa auxiliar'], ['box', 'Caja']] },
    { name: 'Electrodomésticos', items: [['coffee', 'Cafetera'], ['fridge', 'Frigorífico'], ['microwave', 'Microondas'], ['counter', 'Encimera'], ['cup', 'Taza']] },
    { name: 'Ocio y tecnología', items: [['tv', 'Pantalla'], ['conferenceScreen', 'Pantalla panorámica'], ['speaker', 'Altavoz'], ['camera', 'Cámara'], ['tablet', 'Tableta'], ['microphone', 'Micrófono'], ['console', 'Consola'], ['arcade', 'Máquina recreativa'], ['billiards', 'Billar'], ['dartboard', 'Diana']] },
    { name: 'Decoración', items: [['plant', 'Planta'], ['lamp', 'Lámpara'], ['readingLamp', 'Lámpara de lectura']] },
    { name: 'Suelo', items: [['wood', 'Madera'], ['tile', 'Baldosa'], ['carpet', 'Moqueta'], ['boardCarpet', 'Moqueta azul'], ['executiveCarpet', 'Moqueta granate'], ['rug', 'Alfombra']] },
    { name: 'Paredes', items: [['wall', 'Muro'], ['glass', 'Cristal'], ['window', 'Ventana'], ['door', 'Puerta']] },
    { name: 'Edición', items: [['empty', 'Borrar objeto'], ['restore', 'Restaurar original']] },
];
let category = 0, selectedTool = 'desk';
function renderPalette() {
    const categories = by('categories'), palette = by('palette');
    categories.replaceChildren(); palette.replaceChildren();
    catalog.forEach((group, i) => {
        const b = button(group.name, () => { category = i; selectedTool = group.items[0][0]; renderPalette(); }, i === category ? 'active' : '');
        b.setAttribute('aria-pressed', String(i === category)); categories.append(b);
    });
    for (const [kind, name] of catalog[category].items) {
        const b = button('', () => {
            selectedTool = kind;
            palette.querySelectorAll('button').forEach(option => {
                const active = option.dataset.kind === kind;
                option.classList.toggle('active', active);
                option.setAttribute('aria-pressed', String(active));
            });
            by('selectedTool').textContent = 'Seleccionado: ' + name;
        }, kind === selectedTool ? 'active' : '');
        b.dataset.kind = kind;
        b.append(objectPreview(kind), el('span', name)); b.title = name; b.setAttribute('aria-label', name);
        b.setAttribute('aria-pressed', String(kind === selectedTool)); palette.append(b);
    }
    by('selectedTool').textContent = 'Seleccionado: ' + (palette.querySelector('button.active')?.textContent || '');
}
renderPalette();
function editing(on) {
    view.edit = on;
    by('editor').hidden = !on;
    by('officeControls').hidden = on;
    if (on) {
        initial = JSON.stringify(office.items);
        drafts = [office.items.slice()];
        notify('Selecciona un objeto y pulsa en la cuadrícula para editar cualquier sala.');
    }
    else
        view.setLayout(office.items);
    render();
}
function paint(x, y) {
    if (x < 0 || x >= OFFICE_WIDTH || y < 0 || y >= OFFICE_HEIGHT)
        return;
    const width = selectedTool === 'boardTable' ? 6 : selectedTool === 'executiveDesk' ? 5 : selectedTool === 'conferenceScreen' ? 4 : selectedTool === 'officeDesk' ? 3 : ['workstation', 'meetingTable'].includes(selectedTool) ? 2 : 1;
    if (x + width > OFFICE_WIDTH)
        return notify('Este objeto no cabe en esa zona');
    const items = drafts.at(-1).filter(i => i.x !== x || i.y !== y);
    if (items.some(i => i.y === y && x < i.x + (i.kind === 'boardTable' ? 6 : i.kind === 'executiveDesk' ? 5 : i.kind === 'conferenceScreen' ? 4 : i.kind === 'officeDesk' ? 3 : ['workstation', 'meetingTable'].includes(i.kind) ? 2 : 1) && i.x < x + width))
        return notify('Ya hay otro objeto en esas casillas');
    if (selectedTool !== 'restore')
        items.push({ x, y, kind: selectedTool });
    if (items.length > 200)
        return notify('Máximo de 200 cambios por escenario');
    drafts.push(items);
    view.setLayout(items);
    view.draw();
}
by('edit').onclick = () => editing(true);
by('discard').onclick = () => editing(false);
by('undo').onclick = () => { if (drafts.length > 1)
    drafts.pop(); view.setLayout(drafts.at(-1)); view.draw(); };
by('save').onclick = async () => {
    if (initial !== JSON.stringify(office.items))
        return notify('Otra sesión ha cambiado el escenario. Cancela y revisa los cambios.');
    await change({ op: 'layout', items: drafts.at(-1) });
    editing(false);
};
init().catch(e => { side.replaceChildren(el('h2', 'No se pudo abrir la oficina'), el('p', String(e)), button('Reintentar', () => location.reload())); });
