(() => {
  const HOME = '/home/visitor';
  const TRASH = `${HOME}/.local/share/Trash/files`;
  const NEEDS_MARS = 'That needs the real Mars';
  const MOST_RECENT = 60;
  const MOST_SEARCH_HITS = 200;
  const MOST_KEPT_JOBS = 20;
  const DISK_BYTES = 512e9;
  const FREE_BYTES = 387e9;
  const FOLDER_BYTES = 4096;
  const HOUR_MS = 3600000;
  const LIST_FOLLOWS_REPLY_MS = 30;

  const SPECIAL = {
    [`${HOME}/Desktop`]: 'desktop', [`${HOME}/Documents`]: 'documents', [`${HOME}/Downloads`]: 'download',
    [`${HOME}/Music`]: 'music', [`${HOME}/Pictures`]: 'pictures', [`${HOME}/Videos`]: 'videos',
  };

  const TYPES = {
    txt: ['text/plain', 'text', 'Plain text document', true],
    md: ['text/markdown', 'text', 'Markdown document', true],
    zshrc: ['text/x-shellscript', 'code', 'Shell script', true],
    sh: ['text/x-shellscript', 'code', 'Shell script', true],
    py: ['text/x-python', 'code', 'Python script', true],
    pdf: ['application/pdf', 'pdf', 'PDF document'],
    jpg: ['image/jpeg', 'image', 'JPEG image'],
    png: ['image/png', 'image', 'PNG image'],
    mp3: ['audio/mpeg', 'audio', 'MP3 audio'],
    flac: ['audio/flac', 'audio', 'FLAC audio'],
    mp4: ['video/mp4', 'video', 'MPEG-4 video'],
    zip: ['application/zip', 'archive', 'Zip archive'],
    odt: ['application/vnd.oasis.opendocument.text', 'document', 'Text document'],
    ods: ['application/vnd.oasis.opendocument.spreadsheet', 'spreadsheet', 'Spreadsheet'],
    odp: ['application/vnd.oasis.opendocument.presentation', 'slides', 'Presentation'],
  };
  const PLAYED_KINDS = ['audio', 'video'];

  const FAMILIES = {
    'files.places': 'state', 'files.templates': 'state', 'files.choices': 'state', 'files.place': 'state',
    'files.folder': 'list', 'files.recent': 'list', 'files.search': 'list', 'trash.items': 'list',
    'trash.summary': 'state', 'drives.list': 'list', 'fileops.jobs': 'list', 'props.size': 'state', 'props.folder_size': 'state',
  };
  const SINGLE_TOPICS = ['fileops.jobs'];

  const picture = (file, width, height, size) => ({ thumb: `/demo/${file}`, width, height, size });

  const HOME_TREE = {
    '.zshrc': { text: 'export EDITOR=nano\nalias ll="eza -l"\n' },
    Desktop: {
      'Welcome to Mars.txt': { age: 2, text: 'This is the Files app of Mars, running in your browser.\n\nMake folders, rename things, drag them around and move them to the Trash.\nNothing leaves this tab, and a reload starts over.\n' },
    },
    Documents: {
      'Meeting notes.txt': { age: 5, text: 'Monday with Alice and Bob\n\n- Ship the garden plan on Friday\n- Bob books the room\n- Alice writes the summary\n' },
      'Trip to Lisbon.md': { age: 30, text: '# Trip to Lisbon\n\n- Flights on the 14th\n- Tram 28 in the morning\n- Dinner near the river with Alice\n' },
      'Budget 2026.ods': { age: 80, size: 48213 },
      'Talk slides.odp': { age: 200, size: 2381004 },
      'Cover letter.odt': { age: 400, size: 26180 },
      Projects: {
        'garden-plan.md': { age: 8, text: '# Garden plan\n\nTomatoes by the south wall, herbs near the kitchen door.\n' },
        'backup.sh': { age: 600, text: '#!/bin/sh\nrsync -a ~/Documents/ /run/media/$USER/Backup/Documents/\n' },
        'rename_photos.py': { age: 900, text: 'from pathlib import Path\n\nfor number, photo in enumerate(sorted(Path(".").glob("*.jpg")), 1):\n    photo.rename(f"Holiday {number:02}.jpg")\n' },
      },
    },
    Downloads: {
      'Invoice December.pdf': { age: 3, size: 182334 },
      'Soup recipe.txt': { age: 50, text: 'Bob\'s tomato soup\n\n6 tomatoes, 1 onion, 2 cloves of garlic, basil.\nRoast, blend, season.\n' },
      'holiday-photos.zip': { age: 26, size: 18442110 },
      'Train ticket.pdf': { age: 120, size: 94012 },
    },
    Music: {
      'Morning Drive.mp3': { age: 700, size: 6120448 },
      'Red Dust.mp3': { age: 720, size: 7340032 },
      'Slow Orbit.flac': { age: 1500, size: 31457280 },
    },
    Pictures: {
      'Olympus Mons.jpg': { age: 48, ...picture('olympus-mons.jpg', 2560, 1440, 444452) },
      'Waterfall.jpg': { age: 6, ...picture('thumbs/f6696d63cded11b11a46.jpg', 480, 320, 214532) },
      'Beach.jpg': { age: 7, ...picture('thumbs/997be634d0fd28b35e8d.jpg', 533, 300, 302114) },
      'Harbour.jpg': { age: 75, ...picture('thumbs/53b2f1da72f92741686a.jpg', 480, 320, 188420) },
      'Falls at dusk.jpg': { age: 150, ...picture('thumbs/164c65ace6b9dff3c931.jpg', 480, 320, 167903) },
      'Valley road.jpg': { age: 160, ...picture('thumbs/40357537656b710ff631.jpg', 533, 300, 199871) },
      'Rocky coast.jpg': { age: 300, ...picture('thumbs/16f0082f37ae6a45c54f.jpg', 480, 360, 176022) },
      Screenshots: {
        'Night street.jpg': { age: 20, ...picture('thumbs/524e98cca3ef7df822d8.jpg', 480, 853, 98211) },
      },
    },
    Videos: {
      'Alice birthday.mp4': { age: 90, size: 84213760 },
      'Bob cycling.mp4': { age: 1000, size: 132120576 },
    },
  };

  const failure = (code, msg) => ({ code, msg });
  const needsMars = () => { throw failure('unavailable', NEEDS_MARS); };
  const parentOf = (path) => path.slice(0, path.lastIndexOf('/')) || '/';
  const nameOf = (path) => path.slice(path.lastIndexOf('/') + 1);
  const joined = (folder, name) => `${folder === '/' ? '' : folder}/${name}`;
  const within = (path, folder) => path === folder || path.startsWith(folder === '/' ? '/' : `${folder}/`);
  const tilde = (path) => (within(path, HOME) ? `~${path.slice(HOME.length)}` : path);
  const fileUri = (path) => `file://${path.split('/').map(encodeURIComponent).join('/')}`;
  const extensionOf = (name) => (name.includes('.') ? name.slice(name.lastIndexOf('.') + 1).toLowerCase() : '');
  const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: 'base' });

  function typeOf(path, node) {
    if (node.dir) return ['inode/directory', 'folder', 'Folder'];
    return TYPES[extensionOf(nameOf(path))] ?? ['application/octet-stream', 'other', 'Unknown file'];
  }

  function seededNodes() {
    const nodes = new Map();
    const now = Date.now();
    const plant = (path, entry) => {
      const file = 'text' in entry || 'size' in entry;
      if (file) {
        const { age = 24, size, ...rest } = entry;
        nodes.set(path, { dir: false, modified: now - age * HOUR_MS, size: size ?? new TextEncoder().encode(entry.text).length, ...rest });
        return;
      }
      for (const [name, child] of Object.entries(entry)) plant(joined(path, name), child);
      const dates = Object.keys(entry).map((name) => nodes.get(joined(path, name)).modified);
      nodes.set(path, { dir: true, modified: dates.length ? Math.max(...dates) : now - 24 * HOUR_MS });
    };
    for (const folder of ['/', '/home']) nodes.set(folder, { dir: true, modified: now });
    plant(HOME, HOME_TREE);
    for (const folder of [`${HOME}/.local`, `${HOME}/.local/share`, parentOf(TRASH), TRASH]) nodes.set(folder, { dir: true, modified: now });
    return nodes;
  }

  globalThis.createDemoFiles = (io) => {
    const nodes = seededNodes();
    const trashed = new Map();
    const views = new Map([[`${HOME}/Pictures`, 'grid']]);
    let pinned = [`${HOME}/Pictures`, `${HOME}/Music`];
    let choices = { order: 'name', hidden: false, preview: false };
    let lastClip = { paths: [], cut: false };
    let jobs = [];
    let undoStack = [];
    let serial = 0;

    const exists = (path) => nodes.has(path);
    const isFolder = (path) => nodes.get(path)?.dir === true;
    const childrenOf = (folder) => [...nodes.keys()].filter((path) => path !== '/' && parentOf(path) === folder);
    const subtree = (top) => [...nodes.keys()].filter((path) => within(path, top));

    function bytesIn(paths) {
      const all = paths.filter(exists).flatMap(subtree);
      const files = all.filter((path) => !nodes.get(path).dir);
      return { bytes: files.reduce((sum, path) => sum + nodes.get(path).size, 0), files: files.length, folders: all.length - files.length };
    }

    function touch(folder) {
      const node = nodes.get(folder);
      if (node) node.modified = Date.now();
    }

    function moveTree(from, to) {
      for (const path of subtree(from)) {
        const node = nodes.get(path);
        nodes.delete(path);
        nodes.set(to + path.slice(from.length), node);
      }
      pinned = pinned.map((path) => (within(path, from) ? to + path.slice(from.length) : path));
      touch(parentOf(from));
      touch(parentOf(to));
    }

    function copyTree(from, to) {
      for (const path of subtree(from)) nodes.set(to + path.slice(from.length), { ...nodes.get(path) });
      touch(parentOf(to));
    }

    function removeTree(top) {
      for (const path of subtree(top)) {
        nodes.delete(path);
        trashed.delete(path);
      }
      touch(parentOf(top));
    }

    function freeName(folder, name) {
      if (!exists(joined(folder, name))) return joined(folder, name);
      const dot = name.indexOf('.', 1);
      const [stem, extension] = dot < 0 || isFolder(joined(folder, name)) ? [name, ''] : [name.slice(0, dot), name.slice(dot)];
      let count = 2;
      while (exists(joined(folder, `${stem} ${count}${extension}`))) count += 1;
      return joined(folder, `${stem} ${count}${extension}`);
    }

    function nameProblem(name) {
      if (!name) return 'empty';
      if (name.includes('/')) return 'slash';
      if (name === '.' || name === '..') return 'dot';
      return new TextEncoder().encode(name).length > 255 ? 'too_long' : null;
    }

    function fileRow(path, id = nameOf(path)) {
      const node = nodes.get(path);
      const [mime, kind, , textual] = typeOf(path, node);
      const row = { id, name: nameOf(path), path, kind, mime, size: node.dir ? null : node.size, modified: node.modified, link: false,
        broken: false, matches: true, image: false, thumb: node.thumb ?? null, browsable: false, textual: !!textual, arriving: null };
      if (SPECIAL[path]) row.special = SPECIAL[path];
      return row;
    }

    function rowOrder(order) {
      const [by, direction] = order.split('-');
      const sign = direction === 'desc' ? -1 : 1;
      const key = { modified: (row) => row.modified, size: (row) => row.size ?? 0, deleted: (row) => row.deleted ?? 0 }[by];
      return (a, b) => {
        if (by !== 'deleted' && (a.kind === 'folder') !== (b.kind === 'folder')) return a.kind === 'folder' ? -1 : 1;
        const compared = key ? key(a) - key(b) : by === 'kind' ? collator.compare(a.mime, b.mime) : 0;
        return sign * (compared || collator.compare(a.name, b.name));
      };
    }

    function folderRows(order, hidden, filter, folder) {
      return childrenOf(folder)
        .filter((path) => hidden === 'shown' || !nameOf(path).startsWith('.'))
        .map((path) => ({ ...fileRow(path), matches: filter !== 'folders' || isFolder(path) }))
        .sort(rowOrder(order));
    }

    const visibleFiles = (top) => subtree(top).filter((path) => path !== top && !path.slice(top.length).includes('/.'));
    const located = (path) => ({ ...fileRow(path, path), where: tilde(parentOf(path)) });

    function recentRows() {
      return visibleFiles(HOME)
        .filter((path) => !isFolder(path))
        .map(located)
        .sort((a, b) => b.modified - a.modified)
        .slice(0, MOST_RECENT)
        .map((row, at) => ({ ...row, fresh: at < 6 && Date.now() - row.modified < 24 * HOUR_MS }));
    }

    function searchRows(top, query) {
      if (!query) return [];
      const wanted = query.toLowerCase();
      return visibleFiles(top)
        .filter((path) => nameOf(path).toLowerCase().includes(wanted))
        .map(located)
        .sort((a, b) => (a.kind === 'folder' ? 0 : 1) - (b.kind === 'folder' ? 0 : 1) || b.modified - a.modified)
        .slice(0, MOST_SEARCH_HITS);
    }

    function crumbsOf(folder) {
      const start = within(folder, HOME) ? HOME : '/';
      const crumbs = [{ name: start === HOME ? '~' : '/', path: start }];
      let at = start;
      for (const part of folder.slice(start.length).split('/').filter(Boolean)) {
        at = joined(at, part);
        crumbs.push({ name: part, path: at });
      }
      return crumbs;
    }

    function placeState(folder) {
      const found = isFolder(folder);
      return { path: folder, name: folder === HOME ? 'Home' : nameOf(folder) || '/', crumbs: crumbsOf(folder), exists: found, readable: found,
        writable: found && within(folder, HOME) && !within(folder, TRASH), trash: 'home', free: FREE_BYTES, total: DISK_BYTES, live: true,
        view: views.get(folder) ?? 'list', loading: false, count: childrenOf(folder).length, truncated: false,
        error: found ? null : 'missing', archive: null };
    }

    function placesOf(mode) {
      const place = (path, glyph, extra = {}) => ({ id: path, name: nameOf(path), path, glyph, removable: false, home: false, ...extra });
      const places = [place(HOME, 'home', { name: 'Home', home: true }), place(`${HOME}/Desktop`, 'desktop'),
        place(`${HOME}/Documents`, 'documents'), place(`${HOME}/Downloads`, 'downloads')].filter((entry) => isFolder(entry.path));
      if (mode === 'open') places.unshift({ id: 'recent', name: 'Recents', path: null, glyph: 'recent', removable: false, home: false });
      return { sections: [{ kind: 'places', title: 'Places', places },
        { kind: 'pinned', title: 'Pinned', places: pinned.filter(isFolder).map((path) => place(path, 'folder')) }] };
    }

    function trashRows(order) {
      return [...trashed].filter(([path]) => exists(path)).map(([path, info]) => ({
        ...fileRow(path, path), name: nameOf(info.original), original: info.original, original_folder: tilde(parentOf(info.original)),
        deleted: info.deleted, drive: null, orphan: false, trash: parentOf(TRASH), trash_name: nameOf(path), device: 1, inode: info.inode, born: null,
      })).sort(rowOrder(order));
    }

    function trashSummary() {
      const count = childrenOf(TRASH).length;
      return { count, empty: count === 0, trashes: [{ top: null, path: parentOf(TRASH), count }], truncated: false, unavailable: [] };
    }

    function read(name) {
      if (name === 'fileops.jobs') return jobs;
      const [family, ...args] = name.split('/');
      const parts = args.map(decodeURIComponent);
      switch (family) {
        case 'files.places': return placesOf(parts[0]);
        case 'files.templates': return { templates: [] };
        case 'files.choices': return { ...choices };
        case 'files.place': return placeState(parts[0]);
        case 'files.folder': return folderRows(...parts);
        case 'files.recent': return recentRows();
        case 'files.search': return searchRows(parts[1], parts[2]);
        case 'trash.items': return trashRows(parts[0]);
        case 'trash.summary': return trashSummary();
        case 'drives.list': return [];
        case 'props.size': {
          const size = bytesIn(parts[0].split('\0'));
          return { ...size, on_disk: size.bytes, unreadable: 0, other_mounts: 0, done: true, stalled: false };
        }
        case 'props.folder_size': return { bytes: bytesIn([parts[0]]).bytes, partial: false, done: true };
        default: return undefined;
      }
    }

    function listOps(before, after) {
      const ops = [];
      const kept = new Set(after.map((row) => row.id));
      const now = before.slice();
      for (let at = now.length - 1; at >= 0; at--) {
        if (kept.has(now[at].id)) continue;
        now.splice(at, 1);
        ops.push({ op: 'remove', at, n: 1 });
      }
      after.forEach((row, at) => {
        const from = now.findIndex((old, index) => index >= at && old.id === row.id);
        if (from < 0) {
          now.splice(at, 0, row);
          ops.push({ op: 'insert', at, rows: [row] });
          return;
        }
        if (from !== at) {
          now.splice(at, 0, ...now.splice(from, 1));
          ops.push({ op: 'move', from, to: at });
        }
        if (JSON.stringify(now[at]) !== JSON.stringify(row)) ops.push({ op: 'update', at, id: row.id, set: row });
      });
      return ops;
    }

    function refresh() {
      for (const name of io.subscribed) {
        if (!handles(name)) continue;
        const topic = io.topic(name);
        const data = read(name);
        if (JSON.stringify(topic.data) === JSON.stringify(data)) continue;
        if (!Array.isArray(data)) {
          io.publish(name, data);
          continue;
        }
        const ops = listOps(topic.data, data);
        topic.data = data;
        topic.seq += 1;
        io.emit({ t: 'list', topic: name, seq: topic.seq, ops });
      }
    }

    const refreshAfterReply = () => setTimeout(refresh, LIST_FOLLOWS_REPLY_MS);

    function handles(name) {
      const family = name.split('/')[0];
      return family in FAMILIES;
    }

    function remember(window, undo) {
      const token = `undo-${++serial}`;
      undoStack.push({ token, window, undo });
      return token;
    }

    function finishedJob(kind, window, sources, into, undo) {
      const id = `files-job-${++serial}`;
      const count = sources.length;
      jobs = [{ id, kind, phase: 'done', window: window ?? null, from: sources[0] ? parentOf(sources[0]) : null, into,
        sources: sources.slice(0, 3), source_count: count, current: null, items_done: count, items_total: count, bytes_done: 0,
        bytes_total: 0, fraction: 1, rate: null, eta: null, waits_for: null, ask: null, actions: ['dismiss'], outcome: [],
        problems: [], problems_more: 0, left_in_both: [], undo, forever: null, trashless: 0, started: Date.now(), ended: Date.now() },
        ...jobs].slice(0, MOST_KEPT_JOBS);
      refreshAfterReply();
      return { job: id };
    }

    function mustExist(paths) {
      if (!paths?.length) throw failure('bad_request', 'Nothing was chosen');
      if (!paths.every(exists)) throw failure('not_found', 'That isn’t there any more');
    }

    function mustTake(sources, folder) {
      mustExist(sources);
      if (!isFolder(folder) || within(folder, TRASH)) throw failure('not_found', 'That folder can’t take files');
      if (sources.some((source) => isFolder(source) && within(folder, source))) throw failure('into_itself', 'A folder can’t go inside itself');
    }

    function transfer(kind, { sources, into, window }) {
      mustTake(sources, into);
      const done = [];
      for (const source of sources) {
        if (kind === 'move' && parentOf(source) === into) continue;
        const target = freeName(into, nameOf(source));
        (kind === 'move' ? moveTree : copyTree)(source, target);
        done.push([source, target]);
      }
      const undo = remember(window, () => {
        for (const [source, target] of done) {
          if (kind !== 'move') removeTree(target);
          else if (exists(target) && !exists(source)) moveTree(target, source);
        }
      });
      return finishedJob(kind, window, sources, into, undo);
    }

    function throwAway(path) {
      const kept = freeName(TRASH, nameOf(path));
      moveTree(path, kept);
      trashed.set(kept, { original: path, deleted: Date.now(), inode: ++serial });
      return kept;
    }

    function putBack(kept) {
      const info = trashed.get(kept);
      if (!info || !exists(kept)) return null;
      const missing = [];
      for (let folder = parentOf(info.original); !exists(folder); folder = parentOf(folder)) missing.push(folder);
      for (const folder of missing) nodes.set(folder, { dir: true, modified: Date.now() });
      const target = freeName(parentOf(info.original), nameOf(info.original));
      trashed.delete(kept);
      moveTree(kept, target);
      return target;
    }

    function make(folder, name, node, window) {
      if (!isFolder(folder) || within(folder, TRASH)) throw failure('not_found', 'That folder can’t take files');
      const problem = nameProblem(name);
      if (problem) throw failure('bad_request', 'That name can’t be used');
      const path = freeName(folder, name);
      nodes.set(path, { ...node, modified: Date.now() });
      touch(folder);
      const undo = remember(window, () => removeTree(path));
      refreshAfterReply();
      return { path, undo };
    }

    function rename({ path, name, window }) {
      mustExist([path]);
      const problem = nameProblem(name);
      if (problem) throw failure('bad_request', 'That name can’t be used');
      const target = joined(parentOf(path), name);
      if (target === path) return { path };
      if (exists(target)) throw failure('exists', `“${name}” is already taken`);
      moveTree(path, target);
      remember(window, () => { if (exists(target) && !exists(path)) moveTree(target, path); });
      refreshAfterReply();
      return { path: target };
    }

    function details({ path }) {
      mustExist([path]);
      const node = nodes.get(path);
      const [mime, kind, label, textual] = typeOf(path, node);
      return { kind_text: label, mime, kind: PLAYED_KINDS.includes(kind) ? 'other' : kind, textual: !!textual, size: node.dir ? null : node.size,
        modified: node.modified, items: node.dir ? childrenOf(path).length : null, items_more: false,
        ...(node.width ? { width: node.width, height: node.height } : {}) };
    }

    function peek({ path }) {
      const text = nodes.get(path)?.text;
      if (text === undefined) throw failure('failed', 'This file has no text to show');
      return { text, more: false, markdown: false };
    }

    function resolve({ text, under }) {
      const nothing = { folder: null, rest: '', target: null, target_is_folder: false, folders: [], address: null };
      if (/^\s*(smb|sftp|ftp|dav|davs):\/\//.test(text)) return { ...nothing, address: text.trim() };
      const full = under ? `${under}/${text}` : text === '~' || text.startsWith('~/') ? HOME + text.slice(1) : text;
      if (!full.startsWith('/')) return nothing;
      const parts = [];
      for (const part of full.split('/')) {
        if (part === '..') parts.pop();
        else if (part && part !== '.') parts.push(part);
      }
      let folder = '/';
      let target = parts.length ? null : '/';
      let used = 0;
      for (const part of parts) {
        const found = childrenOf(folder).find((path) => nameOf(path).toLowerCase() === part.toLowerCase());
        if (!found) break;
        used += 1;
        if (used === parts.length) target = found;
        if (!isFolder(found)) break;
        folder = found;
      }
      const rest = parts.slice(used).join('/');
      const start = (parts[used] ?? '').toLowerCase();
      const folders = childrenOf(folder)
        .filter((path) => isFolder(path) && nameOf(path).toLowerCase().startsWith(start) && (start.startsWith('.') || !nameOf(path).startsWith('.')))
        .sort(collator.compare)
        .slice(0, 6)
        .map((path) => ({ name: nameOf(path), path }));
      return { folder, rest, target, target_is_folder: target !== null && isFolder(target), folders, address: null };
    }

    function checkName({ folder, name }) {
      const path = joined(folder, name);
      return { exists: !!name && exists(path), is_folder: isFolder(path), problem: name ? nameProblem(name) : 'empty', extension: null,
        writable: isFolder(folder) && within(folder, HOME) && !within(folder, TRASH) };
    }

    function clip({ paths, cut }) {
      mustExist(paths);
      lastClip = { paths: paths.slice(), cut: !!cut };
      const uris = paths.map(fileUri);
      const types = { 'x-special/gnome-copied-files': [cut ? 'cut' : 'copy', ...uris].join('\n'), 'text/uri-list': uris.join('\r\n'),
        'text/plain;charset=utf-8': paths.join('\n') };
      if (cut) types['application/x-kde-cutselection'] = '1';
      return { types };
    }

    function clipped({ types }) {
      const listed = types['x-special/gnome-copied-files']?.split('\n') ?? null;
      const lines = listed?.slice(1) ?? (types['text/uri-list'] ?? types['text/plain;charset=utf-8'] ?? types['text/plain'] ?? '').split(/\r?\n/);
      const paths = lines.filter(Boolean).map((line) => (line.startsWith('file://') ? decodeURIComponent(line.slice(7)) : line));
      if (!paths.every(exists)) return { paths: [], cut: false };
      const ours = paths.join('\n') === lastClip.paths.join('\n');
      const cut = listed ? listed[0] === 'cut' : types['application/x-kde-cutselection'] === '1' || (ours && lastClip.cut);
      return { paths, cut };
    }

    function propsOf(path) {
      const node = nodes.get(path);
      if (!node) return { path, error: 'not_found', message: 'That isn’t there any more' };
      const owner = { uid: 1000, name: 'visitor' };
      return { path, owner, group: { gid: 1000, name: 'visitor' }, mode: node.dir ? '0755' : '0644', kind: node.dir ? 'folder' : 'file',
        access: { owner: 'write', group: 'read', other: 'read' }, runnable: false, created: node.modified, accessed: node.modified,
        modified: node.modified, changed: node.modified, link_target: null, mount: null, free: FREE_BYTES, mine: true,
        groups: [{ gid: 1000, name: 'visitor' }] };
    }

    const handlers = {
      'explorer.show': ({ folders, items }) => {
        io.open('files', folders?.[0] ?? (items?.[0] ? parentOf(items[0]) : ''));
        return {};
      },
      'explorer.ready': () => ({}),
      'explorer.leaving': () => ({}),
      'explorer.went': () => ({}),
      'explorer.pasting': () => ({}),
      'files.view': ({ path, view }) => { views.set(path, view); refreshAfterReply(); return {}; },
      'files.order': ({ by, order }) => {
        if (by === 'explorer') choices = { ...choices, order };
        refreshAfterReply();
        return {};
      },
      'files.hidden': ({ shown }) => { choices = { ...choices, hidden: shown }; refreshAfterReply(); return {}; },
      'files.preview': ({ shown }) => { choices = { ...choices, preview: shown }; refreshAfterReply(); return {}; },
      'files.pin': ({ path }) => {
        if (!pinned.includes(path)) pinned = [...pinned, path];
        refreshAfterReply();
        return {};
      },
      'files.unpin': ({ path }) => { pinned = pinned.filter((entry) => entry !== path); refreshAfterReply(); return {}; },
      'files.details': details,
      'files.peek': peek,
      'files.resolve': resolve,
      'files.check_name': checkName,
      'files.rename': rename,
      'files.page': needsMars,
      'files.unpack': needsMars,
      'files.pick': needsMars,
      'files.renaming_set': needsMars,
      'fileops.rename': rename,
      'fileops.new_folder': ({ folder, name, window }) => make(folder, name ?? 'New folder', { dir: true }, window),
      'fileops.new_file': ({ folder, name, window }) => make(folder, name ?? 'New text file.txt', { dir: false, size: 0, text: '' }, window),
      'fileops.copy': (args) => transfer('copy', args),
      'fileops.move': (args) => transfer('move', args),
      'fileops.duplicate': ({ sources, window }) => {
        mustExist(sources);
        const made = sources.map((source) => {
          const target = freeName(parentOf(source), nameOf(source));
          copyTree(source, target);
          return target;
        });
        return finishedJob('duplicate', window, sources, null, remember(window, () => made.forEach(removeTree)));
      },
      'fileops.trash': ({ paths, window }) => {
        mustExist(paths);
        if (paths.some((path) => within(TRASH, path) || within(path, TRASH))) throw failure('no_trash', 'That can’t go to the Trash');
        const kept = paths.map(throwAway);
        return finishedJob('trash', window, paths, null, remember(window, () => kept.forEach(putBack)));
      },
      'fileops.delete': ({ paths, window }) => {
        mustExist(paths);
        paths.forEach(removeTree);
        return finishedJob('delete', window, paths, null, null);
      },
      'fileops.restore': ({ items, window }) => {
        const kept = items.map((item) => joined(TRASH, item.trash_name));
        mustExist(kept);
        const restored = kept.map(putBack);
        return finishedJob('restore', window, kept, null, remember(window, () => restored.filter(exists).forEach(throwAway)));
      },
      'fileops.purge': ({ items, all, window }) => {
        const gone = all || !items ? childrenOf(TRASH) : items.map((item) => joined(TRASH, item.trash_name));
        gone.forEach(removeTree);
        return finishedJob(all ? 'empty' : 'purge', window, gone, null, null);
      },
      'fileops.undo': ({ undo, window }) => {
        const at = undoStack.findLastIndex((entry) => (undo ? entry.token === undo : entry.window === window));
        if (at < 0) throw failure('not_found', 'There is nothing to undo');
        const [entry] = undoStack.splice(at, 1);
        entry.undo();
        return finishedJob('undo', window, [], null, null);
      },
      'fileops.clip': clip,
      'fileops.clipped': clipped,
      'fileops.cancel': () => ({}),
      'fileops.dismiss': ({ job }) => { jobs = jobs.filter((row) => row.id !== job); refreshAfterReply(); return {}; },
      'fileops.compress': needsMars,
      'fileops.extract': needsMars,
      'fileops.rename_many': needsMars,
      'fileops.permissions': needsMars,
      'props.details': ({ paths }) => ({ details: paths.map(propsOf) }),
      'props.permissions': needsMars,
      'handlers.open': ({ paths = [] }) => {
        const pictures = paths.filter((path) => exists(path) && typeOf(path, nodes.get(path))[1] === 'image');
        if (!pictures.length) needsMars();
        pictures.forEach((path) => {
          const beside = childrenOf(parentOf(path)).filter((other) => nodes.get(other).thumb);
          Promise.allSettled(beside.map((other) => io.place(nodes.get(other).thumb, other))).then(() => io.open('viewer', path));
        });
        return {};
      },
      'handlers.list': needsMars,
      'handlers.all': needsMars,
      'handlers.set_default': needsMars,
      'drives.connect': needsMars,
      'drives.mount': needsMars,
      'drives.unmount': needsMars,
      'drives.eject': needsMars,
      'drives.disconnect': needsMars,
      'spawn.cmd': ({ argv, terminal }) => {
        if (!terminal || argv?.length) needsMars();
        io.open('terminal', '');
        return {};
      },
    };

    const catalog = Object.entries(FAMILIES).map(([family, kind]) => ({ name: SINGLE_TOPICS.includes(family) ? family : `${family}/*`, kind }));

    return { catalog, handlers, handles, read };
  };
})();
