import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';
import { fileURLToPath, pathToFileURL } from 'node:url';

const MEMORY_BYTES = 96 << 20;
const SETTLE_MS = 3000;
const WARM_SESSION = 63;
const PROMPT = '➜';
const HERE = path.dirname(fileURLToPath(import.meta.url));
const HOME = 'tree/board/overlay/home/visitor';
const SESSION_FILES = [
  ['/etc/xdg/fastfetch/config.jsonc', 'fastfetch.jsonc'],
  ['/home/visitor/.zshrc', `${HOME}/.zshrc`],
  ['/home/visitor/welcome.txt', `${HOME}/welcome.txt`],
  ['/home/visitor/.mars-pacman', 'tree/board/overlay/usr/bin/pacman'],
];
const COMMAND_LINE = ['base-devel', 'bat', 'btop', 'curl', 'docker', 'fd', 'ffmpeg', 'fzf', 'gcc', 'git', 'go', 'htop', 'neovim', 'nodejs',
  'python', 'ripgrep', 'rustup', 'tmux', 'vim', 'wget', 'zig'];
const GIVE_UP_MS = 180000;
const FRAME_LIMIT = 65535;
const CHUNK = 1024;
const CHUNK_GAP_MS = 30;

const [page] = process.argv.slice(2);
const vm = path.join(page, 'vm');
const { V86 } = await import(pathToFileURL(path.join(vm, 'libv86.mjs')).href);
const read = (file) => {
  const bytes = fs.readFileSync(path.join(vm, file));
  return { buffer: bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) };
};
const emulator = new V86({
  wasm_path: path.join(vm, 'v86.wasm'),
  bios: read('seabios.bin'),
  vga_bios: read('vgabios.bin'),
  bzimage: read('bzImage'),
  cmdline: 'console=ttyS0 quiet loglevel=3 tsc=reliable mitigations=off random.trust_cpu=on init_on_free=1',
  memory_size: MEMORY_BYTES,
  vga_memory_size: 2 << 20,
  autostart: true,
  disable_keyboard: true,
  disable_mouse: true,
  disable_speaker: true,
  virtio_console: true,
});

const giveUp = setTimeout(() => {
  console.error('the machine never showed a prompt');
  process.exit(1);
}, GIVE_UP_MS);

let sending = Promise.resolve();
function send(type, mux, body) {
  const head = Buffer.from([type.charCodeAt(0), mux, body.length & 255, body.length >> 8]);
  const frame = Buffer.concat([head, body]);
  sending = sending.then(async () => {
    for (let at = 0; at < frame.length; at += CHUNK) {
      emulator.bus.send('virtio-console0-input-bytes', new Uint8Array(frame.subarray(at, at + CHUNK)));
      await new Promise((resolve) => setTimeout(resolve, CHUNK_GAP_MS));
    }
  });
}

function writeInside(target, content) {
  const body = Buffer.concat([Buffer.from(`${target}\0`), Buffer.from(content)]);
  if (body.length > FRAME_LIMIT) throw new Error(`${target}: ${body.length} bytes is more than one frame holds`);
  send('W', 0, body);
}

function packageList() {
  const { apps, recent } = JSON.parse(fs.readFileSync(path.join(page, 'demo-store.json'), 'utf8'));
  const versions = new Map(recent.filter((row) => row.version).map((row) => [row.package, row.version]));
  const rows = new Map();
  const add = (name, source, summary) => {
    if (!name || rows.has(name)) return;
    const seed = [...name].reduce((hash, letter) => (hash * 31 + letter.charCodeAt(0)) >>> 0, 7);
    const version = versions.get(name) ?? `${1 + (seed % 9)}.${(seed >>> 4) % 20}.${(seed >>> 9) % 10}-1`;
    const bytes = 1048576 * (2 + ((seed >>> 13) % 180));
    rows.set(name, [name, version, bytes, source, String(summary ?? '').replace(/\s+/g, ' ')].join('\t'));
  };
  for (const name of COMMAND_LINE) add(name, 'repo', '');
  for (const app of Object.values(apps)) add(app.package, app.source, app.summary);
  return `${[...rows.values()].join('\n')}\n`;
}

async function save() {
  const state = Buffer.from(await emulator.save_state());
  const packed = zlib.gzipSync(state, { level: 9 });
  fs.writeFileSync(path.join(vm, 'state.bin.gz'), packed);
  console.log(`snapshot: ${(packed.length / 1e6).toFixed(1)} MB`);
  emulator.destroy();
  process.exit(0);
}

let booted = false;
let prompted = false;
let output = '';
emulator.add_listener('virtio-console0-output-bytes', (bytes) => {
  if (!booted && bytes[0] === 'H'.charCodeAt(0)) {
    booted = true;
    for (const [target, source] of SESSION_FILES) writeInside(target, fs.readFileSync(path.join(HERE, source)));
    writeInside('/home/visitor/.mars-packages.gz', zlib.gzipSync(packageList(), { level: 9 }));
    send('O', WARM_SESSION, Buffer.from('80 24'));
    return;
  }
  if (prompted) return;
  output += Buffer.from(bytes).toString();
  if (!output.includes(PROMPT)) return;
  prompted = true;
  clearTimeout(giveUp);
  setTimeout(save, SETTLE_MS);
});
