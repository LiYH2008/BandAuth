import { connectAstroboxWeb } from './astrobox-web.js';

const byId = id => document.getElementById(id);
const draft = byId('text');
const entries = byId('entries');
let state;
let mode = 'view';
let order = [];
let selected = new Set();
let icons = [];
let sending = false;

function message(text, error = false) {
  const node = byId('status');
  node.textContent = text;
  node.hidden = !text;
  node.classList.toggle('error', error);
}

function showError(error) {
  if (!state) byId('device').textContent = '未连接到 AstroBox';
  message(error.message || '无法连接插件，请在 AstroBox 中重新打开。', true);
}

function updateControls() {
  const count = state.list?.labels.length ?? 0;
  const editing = mode !== 'view';
  const full = count === state.capacity;
  byId('panel').disabled = state.busy || sending;
  byId('read').disabled = editing;
  byId('listTitle').textContent = mode === 'select' ? '已选 ' + selected.size + ' 项'
    : mode === 'sort' ? '调整顺序' : '手环上的 TOTP';
  byId('sort').hidden = editing || count < 2;
  byId('select').hidden = editing || count === 0;
  byId('cancel').hidden = !editing;
  byId('all').hidden = byId('remove').hidden = mode !== 'select';
  byId('all').textContent = selected.size === count ? '取消全选' : '全选';
  byId('remove').disabled = selected.size === 0;
  byId('save').hidden = mode !== 'sort';
  byId('save').disabled = order.every((index, pos) => index === pos);
  byId('file').disabled = !state.list || editing || full;
  byId('submit').disabled = byId('file').disabled || !draft.value.trim();
  byId('clear').hidden = !draft.value;
}

function renderEntries() {
  const labels = state.list?.labels ?? [];
  byId('empty').hidden = labels.length > 0;
  byId('empty').textContent = state.busy ? '正在等待手环列表…'
    : state.list ? '手环上还没有 TOTP，可从备份或链接添加。'
    : '读取后可查看服务、调整顺序或批量删除。';
  const rows = order.map((index, position) => {
    const item = document.createElement('li');
    const name = labels[index].trim() || '未命名服务';
    const label = document.createElement(mode === 'select' ? 'label' : 'div');
    label.className = 'entry';
    const logo = document.createElement('span');
    logo.className = 'logo';
    logo.ariaHidden = 'true';
    if (icons[index]) {
      const img = new Image();
      img.alt = '';
      img.src = icons[index];
      logo.append(img);
    } else {
      logo.textContent = Array.from(name)[0];
    }
    const issuer = document.createElement('span');
    issuer.className = 'issuer';
    issuer.textContent = name;
    label.append(logo, issuer);
    item.append(label);
    if (mode === 'select') {
      const check = document.createElement('input');
      check.type = 'checkbox';
      check.checked = selected.has(index);
      check.onchange = () => {
        if (check.checked) selected.add(index);
        else selected.delete(index);
        updateControls();
      };
      label.append(check);
    }
    if (mode === 'sort') {
      const number = document.createElement('span');
      number.className = 'number';
      number.textContent = position + 1;
      item.prepend(number);
      for (const direction of [-1, 1]) {
        const adjacent = position + direction;
        const button = document.createElement('button');
        button.textContent = direction < 0 ? '↑' : '↓';
        button.ariaLabel = (direction < 0 ? '上移 ' : '下移 ') + name;
        button.disabled = adjacent < 0 || adjacent >= order.length;
        button.onclick = () => {
          [order[position], order[adjacent]] = [order[adjacent], order[position]];
          renderEntries();
          const moved = entries.children[adjacent];
          const buttons = moved.querySelectorAll('button');
          const next = buttons[direction < 0 ? 0 : 1];
          (next.disabled ? moved.querySelector('button:enabled') : next).focus();
        };
        item.append(button);
      }
    }
    return item;
  });
  entries.replaceChildren(...rows);
  updateControls();
}

function edit(next) {
  mode = next;
  selected.clear();
  order = Array.from(state.list?.labels.keys() ?? []);
  renderEntries();
}

async function loadIcons({ token, labels }) {
  const images = [];
  while (images.length < labels.length) {
    const page = await web.request('icons', { token, offset: images.length });
    if (state.list?.token !== token) return;
    images.push(...page);
  }
  icons = images;
  renderEntries();
}

function receive(next) {
  if (state && next.revision <= state.revision) return;
  const changed = !state || next.list?.token !== state.list?.token;
  if (state && state.imported !== next.imported) draft.value = '';
  state = next;
  const { list, choices, busy, capacity } = state;
  byId('device').textContent = state.device || (choices.length ? '选择手环' : '尚未读取手环');
  byId('hint').textContent = list
    ? '已用 ' + list.labels.length + ' / ' + capacity + ' 项' + (list.labels.length === capacity ? ' · 容量已满' : '')
    : choices.length ? '已连接 ' + choices.length + ' 台设备' : '请先在 AstroBox 中连接手环。';
  byId('read').textContent = choices.length ? '刷新连接' : list ? '重新读取' : '读取手环数据';
  byId('read').classList.toggle('primary', !list && !choices.length);
  byId('chooser').hidden = !choices.length;
  if (choices.length) {
    byId('devices').replaceChildren(...choices.map(({ name, addr }) =>
      new Option((name || '手环') + ' · ' + addr, addr, false, addr === state.selected)));
  }
  message(state.message || (busy ? '正在处理…' : ''), state.error);
  if (changed) {
    icons = [];
    edit('view');
    if (list?.labels.length) loadIcons(list).catch(error => {
      if (state.list?.token === list.token) showError(error);
    });
  } else if (!list) {
    renderEntries();
  } else {
    updateControls();
  }
}

async function sendText(token) {
  const value = draft.value;
  if (new TextEncoder().encode(value).length > 512 * 1024) throw new Error('粘贴内容超过 512 KiB。');
  // Even JSON-escaped control characters take at most six bytes per UTF-16 unit.
  let upload = null;
  for (let start = 0; start < value.length;) {
    let end = Math.min(start + 40000, value.length);
    if (end < value.length && /[\uD800-\uDBFF]/.test(value[end - 1])) end--;
    upload = await web.request('import.text', {
      token, upload, text: value.slice(start, end), last: end === value.length,
    });
    start = end;
  }
}

async function act(method, payload) {
  if (sending || state.busy) return;
  sending = true;
  updateControls();
  try {
    if (method === 'import.text') await sendText(state.list.token);
    else await web.request(method, payload);
    receive(await web.request('state'));
  } catch (error) {
    showError(error);
  } finally {
    sending = false;
    updateControls();
  }
}

byId('read').onclick = () => act('read');
byId('choose').onclick = () => act('device.read', byId('devices').value);
byId('cancelDevice').onclick = () => act('device.cancel');
byId('about').onclick = () => act('about');
byId('sort').onclick = () => edit('sort');
byId('select').onclick = () => edit('select');
byId('cancel').onclick = () => edit('view');
byId('all').onclick = () => {
  selected = selected.size === order.length ? new Set() : new Set(order);
  renderEntries();
};
byId('remove').onclick = () => act('delete', { token: state.list.token, indexes: [...selected] });
byId('save').onclick = () => act('reorder', { token: state.list.token, indexes: order });
draft.oninput = updateControls;
byId('clear').onclick = () => {
  draft.value = '';
  draft.focus();
  updateControls();
};
byId('file').onclick = () => act('import.file', { token: state.list.token });
byId('submit').onclick = () => act('import.text');

let web;
try {
  web = connectAstroboxWeb();
  window.addEventListener('pagehide', () => web.close(), { once: true });
  const media = matchMedia('(prefers-color-scheme: dark)');
  const followSystem = () => {
    document.documentElement.dataset.theme = media.matches ? 'dark' : 'light';
  };
  if (!['light', 'dark'].includes(window.__ASTROBOX_WEB_APPEARANCE__)) {
    media.addEventListener('change', followSystem);
  }
  web.on('astrobox.appearance', mode => {
    if (mode !== 'light' && mode !== 'dark') return;
    media.removeEventListener('change', followSystem);
    document.documentElement.dataset.theme = mode;
  });
  web.on('state.changed', receive);
  web.request('state').then(receive).catch(showError);
} catch (error) {
  showError(error);
}
