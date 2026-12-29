// Run at the root after installing the wasm32-unknown-unknown Rust target.
import { execFileSync } from 'node:child_process'
import { mkdirSync, writeFileSync, readFileSync } from 'node:fs'
import { homedir } from 'node:os'
import { join, resolve } from 'node:path'

const root = process.cwd()
const output = resolve(process.argv[2] ?? 'website/public')
const target = 'wasm32-unknown-unknown'
const get = (cmd,args) => execFileSync(cmd,args,{encoding:'utf8'}).trim()
const sysroot = get('rustc', ['--print','sysroot'])
const cargo = process.env.CARGO_HOME || join(homedir(),'.cargo')
const paths = [[homedir(),'~'],[sysroot,'/rust'],[cargo,'/cargo'],[root,'/islet']]
const flags = paths.map(([dir,alias]) => '--remap-path-prefix=' + dir + '=' + alias)
const env = { ...process.env, CARGO_ENCODED_RUSTFLAGS: flags.join('\x1f') }
execFileSync('cargo', ['build','--release','--locked','-p','islet-web-demo','--target',target], {
  env, stdio:'inherit'
})
const { target_directory } = JSON.parse(get('cargo',['metadata','--format-version=1','--no-deps']))
const bytes = readFileSync(join(target_directory,target,'release','islet_web_demo.wasm'))
if (paths.some(([path])=>bytes.includes(path))) throw Error('Unmapped local paths in module')
const module = new WebAssembly.Module(bytes)
if (WebAssembly.Module.imports(module).length) throw Error('The browser lab must be self-contained')
const demo = new WebAssembly.Instance(module).exports
if (demo.end_row(4999750,250) !== 100000) throw Error('List check failed')
demo.start_article()
for(let i=0;i<200;i++) demo.add_word(16)
demo.prepare_article(26)
if (!demo.reflow(300,200,70,40,120,100)) throw Error('Layout check failed')
mkdirSync(output,{recursive:true})
writeFileSync(join(output,'islet.wasm'),bytes)
console.log('Verified islet.wasm (' + bytes.length + ' bytes)')
