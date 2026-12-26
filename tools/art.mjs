// Packs all pictures into app/ui/art.pack and writes app/ui/files.js, which says what picture a file has.
//   node tools/art.mjs <folder of material-icon-theme> <folder of flag-icons 4x3 svg> <folder of png logos> <msedge.exe>
// The pack: one line of JSON {name: [start, length]}, then the bytes.
import {readFileSync, writeFileSync, existsSync, readdirSync, mkdtempSync, rmSync} from 'node:fs';
import {join, dirname} from 'node:path';
import {tmpdir} from 'node:os';
import {spawn} from 'node:child_process';
const [icons, flags, logos, edge] = process.argv.slice(2), ui = join(import.meta.dirname, '../app/ui');
const theme = JSON.parse(readFileSync(join(icons, 'dist/material-icons.json'), 'utf8')), pack = {}, parts = []; let at = 0;
const add = (name, data) => { if(!pack[name]){ pack[name] = [at, data.length]; parts.push(data); at += data.length; } };
const file = id => theme.iconDefinitions[id] && join(icons, 'dist', theme.iconDefinitions[id].iconPath);
const use = id => { const f = id && file(id); if(!f || !existsSync(f)) return null; const n = id.replace(/_light$/, ''); add('f/' + n + '.svg', Buffer.from(readFileSync(f, 'utf8').replace(/\s*\n\s*/g, ''))); return n; };

// What people have on their drives. Those that share a picture stand together; the first word is the picture.
const EXT = `video: mp4 mkv avi mov wmv webm flv m4v mpg mpeg m2ts 3gp|audio: mp3 flac wav ogg m4a aac opus wma mid|image: jpg jpeg png gif bmp webp tif tiff ico heic avif raw cr2 nef dng tga dds hdr exr|svg: svg|adobe-photoshop: psd psb|adobe-illustrator: ai eps|figma: fig|blender: blend blend1|3d: obj fbx stl gltf glb 3ds usd usdz|zip: zip rar 7z gz tar xz bz2 zst tgz cab lz4 br|disc: iso img vhd vhdx vmdk vdi qcow2|exe: exe msi msix appx|dll: dll sys ocx drv so dylib|lib: lib a pdb rlib rmeta o obj2|database: db sqlite sqlite3 mdb accdb mdf ldf|table: csv tsv xls xlsx ods|word: doc docx odt rtf|powerpoint: ppt pptx odp|pdf: pdf|epub: epub mobi azw3|document: txt nfo|log: log etl|markdown: md mdx|json: json jsonl|yaml: yml yaml|xml: xml xsd xsl plist|toml: toml|settings: ini cfg conf inf properties reg|font: ttf otf woff woff2 eot fon|javascript: js mjs cjs|typescript: ts mts cts|react: jsx|react_ts: tsx|vue: vue|svelte: svelte|astro: astro|html: html htm|css: css|sass: scss sass|python: py pyc pyd whl ipynb|rust: rs|go: go|java: java class|jar: jar|kotlin: kt kts|swift: swift|dart: dart|c: c|cpp: cpp cc cxx|h: h|hpp: hpp|csharp: cs|visualstudio: sln vcxproj csproj|php: php|ruby: rb|lua: lua|perl: pl|r: r|zig: zig|console: sh bash|powershell: ps1 psm1|command: bat cmd|docker: dockerfile|android: apk aab|certificate: pem crt cer pfx p12|key: key pub|lock: lock|email: eml msg pst ost|url: url webloc|torrent: torrent|git: gitignore pack idx|webassembly: wasm|graphql: graphql|proto: proto|shader: glsl hlsl wgsl cso|unity: unity unitypackage|unreal: uasset umap pak2|godot: tscn godot|minecraft: mca mcworld|drawio: drawio|lottie: lottie|subtitles: srt vtt ass|jupyter: ipynb2|test-js: snap|hex: bin dat|tex: tex|nodejs: node|sketch: sketch|matlab: mat|dmg: dmg|crash: dmp|virtual: gguf safetensors onnx pt pth ckpt|macro: map`;
const special = {word: 'word', disc: 'disc', dll: 'dll'}, ext = {}, missing = [];
for(const g of EXT.split('|')){
  const [id, l] = g.split(': '); let n = use(id) || l.split(' ').map(e => use(theme.fileExtensions[e] || theme.languageIds[e])).find(Boolean); if(!n) missing.push(id);
  for(const e of l.split(' ')) if(n) ext[e] = n;
}
const FOLD = 'src node_modules .git .vscode .github docs dist build public images img assets fonts videos video audio music downloads desktop documents pictures test tests lib scripts config database db backup temp tmp cache log logs docker android ios python packages target vendor api app apps core server client utils tools resources download users user windows games mods media .cargo .rustup .gradle bin include plugin plugins themes theme icons i18n data private secure shared examples export import project projects archive content'.split(' '), fold = {};
for(const f of FOLD){ const n = use(theme.folderNames[f]); if(n) fold[f] = n; }
const plain = [use(theme.file), use(theme.folder)];

for(const f of readdirSync(logos)) if(f.endsWith('.png') || f.endsWith('.svg')) add('logo/' + f, readFileSync(join(logos, f)));

// Flags are drawn once by a browser: some have hundreds of small lines nobody sees at this size.
const dir = mkdtempSync(join(tmpdir(), 'art-')), kid = spawn(edge, ['--headless=new', '--disable-gpu', '--remote-debugging-port=9377', '--user-data-dir=' + dir, 'about:blank'], {stdio: 'ignore'});
try {
  let tab; for(let i = 0; i < 60 && !tab; i++){ await new Promise(r => setTimeout(r, 250)); tab = await fetch('http://127.0.0.1:9377/json').then(r => r.json()).then(l => l.find(t => t.type === 'page'), () => null); }
  const ws = new WebSocket(tab.webSocketDebuggerUrl); await new Promise(r => ws.onopen = r); let id = 0;
  const run = code => new Promise((ok, no) => { const me = ++id, on = e => { const m = JSON.parse(e.data); if(m.id !== me) return; ws.removeEventListener('message', on); m.result?.exceptionDetails || m.error ? no(new Error(e.data)) : ok(m.result.result.value); }; ws.addEventListener('message', on); ws.send(JSON.stringify({id: me, method: 'Runtime.evaluate', params: {expression: code, awaitPromise: true, returnByValue: true}})); });
  await run(`window.go = async (s, w, h) => { const i = new Image(); i.src = 'data:image/svg+xml;base64,' + s; await i.decode(); const c = new OffscreenCanvas(w, h), x = c.getContext('2d'); x.imageSmoothingQuality = 'high'; x.drawImage(i, 0, 0, w, h); const b = new Uint8Array(await (await c.convertToBlob({type: 'image/png'})).arrayBuffer()); let t = ''; for(const v of b) t += String.fromCharCode(v); return btoa(t); }; 1`);
  const png = async (svg, w, h) => Buffer.from(await run(`go('${svg.toString('base64')}', ${w}, ${h})`), 'base64');
  for(const f of readdirSync(flags).filter(f => /^[a-z]{2}\.svg$/.test(f))) add('flag/' + f.slice(0, 2) + '.png', await png(readFileSync(join(flags, f)), 44, 33));
  // The picture of this program, for Windows.
  const own = readFileSync(join(logos, 'own.svg')), sizes = [16, 24, 32, 48, 256], pics = []; for(const s of sizes) pics.push(await png(own, s, s));
  const head = Buffer.alloc(6 + 16 * sizes.length); head.writeUInt16LE(1, 2); head.writeUInt16LE(sizes.length, 4); let off = head.length;
  sizes.forEach((s, i) => { const o = 6 + 16 * i; head[o] = head[o + 1] = s % 256; head.writeUInt16LE(1, o + 4); head.writeUInt16LE(32, o + 6); head.writeUInt32LE(pics[i].length, o + 8); head.writeUInt32LE(off, o + 12); off += pics[i].length; });
  writeFileSync(join(ui, '../icon.ico'), Buffer.concat([head, ...pics])); await run('window.close()').catch(() => {}); ws.close();
} finally { kid.kill(); await new Promise(r => setTimeout(r, 800)); try { rmSync(dir, {recursive: true, force: true, maxRetries: 5}); } catch {} }
writeFileSync(join(ui, 'art.pack'), Buffer.concat([Buffer.from(JSON.stringify(pack) + '\n'), ...parts]));
writeFileSync(join(ui, 'files.js'), `// Made by tools/art.mjs: which picture a file or folder has.\nexport const EXT = ${JSON.stringify(ext)};\nexport const FOLD = ${JSON.stringify(fold)};\nexport const PLAIN = ${JSON.stringify(plain)};\n`);
console.log(Object.keys(pack).length, 'pictures,', at, 'bytes; no picture for', missing.join(' ') || 'none');
