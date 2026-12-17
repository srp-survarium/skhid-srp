// The page's own words in the reader's language (site-texts/README.md): the web server fills the
// page's <script type="application/json" id="page-words"> with every text its script asks for
// with T, Tc (a context first) and Tf (a template and its places), from words/<code>.tsv. Each
// takes its English text as a literal (the server and the words test find them so); English is
// what a text has no row for.
const PAGE_WORDS = JSON.parse(document.getElementById("page-words").textContent);
// (None calls another: each call in a script is a text's.)
const Tc = (context, english) => PAGE_WORDS[context]?.[english] ?? english;
const T = english => PAGE_WORDS[""]?.[english] ?? english;
const Tf = (english, values) => (PAGE_WORDS[""]?.[english] ?? english)
  .replace(/\{(\w+)\}/g, (place, name) => (name in values ? String(values[name]) : place));

// Calculator-style chooser: lobby icons, class groups, level ordering,
// punctuation-insensitive search and arrow/Enter/Escape keyboard controls.
// The hidden select owns the selection, including URL and catalogue updates.
// `weapons` are the elements offered (the weapons page's rows, or the
// modifiers page's item entries and the weapons page's rounds, which carry
// their name in data-title); `offer(ids)` narrows them to those ids. Its
// words are the page's (site-texts/words.js).
function WikiWeaponPicker(select, weapons, collator, words = {
  search: T('Search weapons'), none: T('No weapons match.')}) {
  const host = document.getElementById(`${select.id}-picker`);
  const make = (tag, attrs = {}, ...children) => {
    const element = document.createElement(tag);
    for (const [key, value] of Object.entries(attrs)) element.setAttribute(key, value);
    element.append(...children);
    return element;
  };
  const bare = text => text.normalize('NFKC').toLocaleLowerCase().replace(/[^\p{L}\p{N}]+/gu, '');
  const title = weapon => weapon.dataset.title || weapon.querySelector('.weapon-title strong').textContent;
  // The pictures wait until shown while the page loads, then all load once it is idle, so an
  // opened chooser shows them at once (loadPictures).
  let eager = false;
  const icon = weapon => {
    const source = weapon?.querySelector('img');
    return source ? make('img', {src: source.src, alt: '', width: 54, height: 26, loading: eager ? 'eager' : 'lazy'}) : make('span', {class: 'noimg'});
  };
  const level = (item, shown = item.dataset.level) => make('small', {}, Tf('lvl {n}', {n: shown}));
  const button = make('button', {type: 'button', class: 'wpick-btn', id: `${select.id}-btn`,
    'aria-haspopup': 'listbox', 'aria-expanded': 'false', 'aria-controls': `${select.id}-list`,
    'aria-labelledby': `${select.id}-label ${select.id}-value`});
  const list = make('div', {class: 'wpick-list', role: 'listbox', id: `${select.id}-list`, 'aria-labelledby': `${select.id}-label`});
  const search = make('input', {type: 'search', class: 'wpick-search', role: 'combobox', autocomplete: 'off',
    'aria-controls': list.id, 'aria-expanded': 'false', 'aria-autocomplete': 'list',
    'aria-label': words.search, placeholder: T('Search…')});
  const empty = make('p', {class: 'wpick-empty', role: 'status'}, words.none);
  const popup = make('div', {class: 'wpick-pop', hidden: ''}, search, list, empty);
  host.append(button, popup);
  const options = [], groups = new Map();
  let active = null, offered = new Set(weapons.map(weapon => weapon.id));
  function activate(option, scroll = true) {
    active?.element.classList.remove('active');
    active = option || null;
    if (!active) { search.removeAttribute('aria-activedescendant'); return; }
    active.element.classList.add('active');
    search.setAttribute('aria-activedescendant', active.element.id);
    if (scroll) active.element.scrollIntoView({block: 'nearest'});
  }
  for (const weapon of weapons) {
    const label = weapon.dataset.class;
    if (!groups.has(label)) groups.set(label, []);
    groups.get(label).push(weapon);
  }
  for (const [label, items] of groups) {
    const heading = make('div', {class: 'wpick-group', id: `${select.id}-group-${groups.size}-${options.length}`}, label);
    const group = make('div', {role: 'group', 'aria-labelledby': heading.id}, heading);
    list.append(group);
    for (const weapon of items.sort((a, b) => Number(a.dataset.level) - Number(b.dataset.level) || collator.compare(title(a), title(b)))) {
      const element = make('div', {class: 'wpick-opt', role: 'option', id: `${select.id}-${weapon.id}`, 'aria-selected': 'false'},
        icon(weapon), make('span', {class: 'n'}, title(weapon)), level(weapon));
      const option = {element, group, weapon, text: [title(weapon), weapon.dataset.searchName].map(bare).join(' ')};
      element.addEventListener('mousemove', () => { if (active !== option) activate(option, false); });
      element.addEventListener('mousedown', event => event.preventDefault());
      element.addEventListener('click', () => choose(weapon.id));
      group.append(element); options.push(option);
    }
  }
  const visible = () => options.filter(option => !option.element.hidden);
  function filter() {
    const query = bare(search.value);
    for (const option of options) option.element.hidden = !offered.has(option.weapon.id) || !option.text.includes(query);
    for (const group of list.children) group.hidden = !options.some(option => option.group === group && !option.element.hidden);
    const matches = visible();
    empty.hidden = matches.length !== 0;
    activate(matches.find(option => option.weapon.id === select.value) || matches[0]);
  }
  function close(refocus = false) {
    popup.hidden = true;
    button.setAttribute('aria-expanded', 'false'); search.setAttribute('aria-expanded', 'false');
    if (refocus) button.focus();
  }
  function open() {
    // Opening the other chooser closes this one through focusout.
    popup.hidden = false;
    button.setAttribute('aria-expanded', 'true'); search.setAttribute('aria-expanded', 'true');
    popup.style.left = '';
    const overflow = popup.getBoundingClientRect().right - (document.documentElement.clientWidth - 16);
    if (overflow > 0) popup.style.left = `${-overflow}px`;
    search.value = ''; filter(); search.focus({preventScroll: true});
  }
  function choose(id) {
    close(true);
    if (id === select.value) return;
    select.value = id; select.dispatchEvent(new Event('change'));
  }
  button.addEventListener('click', () => popup.hidden ? open() : close(true));
  button.addEventListener('keydown', event => {
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') { event.preventDefault(); open(); }
  });
  search.addEventListener('input', filter);
  search.addEventListener('keydown', event => {
    const matches = visible(), index = matches.indexOf(active);
    if (event.key === 'ArrowDown') { event.preventDefault(); activate(matches[Math.min(matches.length - 1, index + 1)]); }
    else if (event.key === 'ArrowUp') { event.preventDefault(); activate(matches[Math.max(0, index - 1)]); }
    else if (event.key === 'Enter') { event.preventDefault(); if (active) choose(active.weapon.id); }
    else if (event.key === 'Escape') { event.preventDefault(); close(true); }
    else if (event.key === 'Tab') close();
  });
  const loadPictures = () => (window.requestIdleCallback || setTimeout)(() => {
    eager = true;
    for (const image of host.querySelectorAll('img')) image.loading = 'eager';
  });
  if (document.readyState === 'complete') loadPictures(); else addEventListener('load', loadPictures, {once: true});
  document.addEventListener('mousedown', event => { if (!host.contains(event.target)) close(); });
  host.addEventListener('focusout', event => { if (!host.contains(event.relatedTarget)) close(); });
  return {
    offer(ids) { offered = new Set(ids); },
    paint(shownLevel) {
      const selected = weapons.find(weapon => weapon.id === select.value);
      button.replaceChildren(...(selected ? [icon(selected)] : []),
        make('span', {class: 'n', id: `${select.id}-value`}, selected ? title(selected) : select.options[0].textContent),
        ...(selected ? [level(selected, shownLevel)] : []));
      for (const option of options) option.element.setAttribute('aria-selected', String(option.weapon.id === select.value));
    }
  };
}

// The modifiers page's item chooser: the weapons page's chooser over every
// item that takes a modifier. Choosing one asks the server for the page with
// that item's modifiers (?item=<its dictionary name>).
(() => {
  const select = document.getElementById('item-choice');
  if (!select) return;
  const lang = document.documentElement.lang;
  const items = [...document.querySelectorAll('#item-options [data-key]')];
  const picker = WikiWeaponPicker(select, items, new Intl.Collator(lang),
    {search: T('Search items'), none: T('No items match.')});
  picker.paint();
  select.addEventListener('change', () => {
    const item = items.find(element => element.id === select.value);
    if (!item) return;
    location.assign(`?lang=${lang}&item=${encodeURIComponent(item.dataset.key)}#item`);
  });
})();
