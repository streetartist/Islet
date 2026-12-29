// Run from the repository root with Node 22 and stable Rust on Windows.
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve, relative, dirname } from 'node:path'
import { spawnSync } from 'node:child_process'

const root = process.cwd()
const work = mkdtempSync(join(tmpdir(), 'islet-docs-'))
const read = file => readFileSync(file, 'utf8').replaceAll('\r', '')
function run(command, args, capture = false) {
  const result = spawnSync(command, args, { stdio: capture ? ['ignore', 'pipe', 'inherit'] : 'inherit', encoding: 'utf8', maxBuffer: 8 * 1024 * 1024 })
  if (result.error) throw result.error
  if (result.status) throw new Error(`${command} exited with ${result.status}`)
  return result.stdout
}
function markdown(dir) {
  if (!existsSync(dir)) return []
  return readdirSync(dir, {recursive: true})
    .filter(name => /\.md$/.test(name)).map(name => join(dir, name))
}
try {
  const pages = ['README.md', 'README.zh-CN.md', 'islet-ui/README.md', 'islet-ui/README.zh-CN.md',
    ...markdown(process.env.ISLET_CONTENT || 'website/src/content')]
  const artifacts = run('cargo', ['build', '--release', '--locked', '-p', 'islet-ui', '--lib', '--message-format=json-render-diagnostics'], true)
    .trim().split('\n').map(line => JSON.parse(line))
    .filter(item => item.reason === 'compiler-artifact')
    .flatMap(item => item.filenames)
  const library = artifacts.find(path => path.endsWith('libislet_ui.rlib'))
  if (!library) throw new Error('No framework library in Cargo output')
  // Let Cargo locate dependencies even with a customized output directory.
  const paths = [...new Set(artifacts.map(path => dirname(path)))].flatMap(dir => ['-L', 'dependency=' + dir])
  let all = '#![allow(dead_code, unused_variables, unused_imports, unused_mut)]\n'
  let count = 0
  for (const file of pages) {
    const contents = read(file)
    for (const match of contents.matchAll(/^```rust[^\n]*\n([\s\S]*?)^```[ \t]*$/gm)) {
      const loc = relative(root, file) + ':' + contents.slice(0, match.index).split('\n').length
      let code = match[1].trim()
      if (code.includes('mod islet_build;')) {
        const module = resolve('islet-ui/support/islet_build.rs').replaceAll('\\', '/')
        code = code.replace('../islet-ui/support/islet_build.rs', module)
      }
      // A whole program or a set of functions gets its own module. A statement
      // fragment is checked in a separate function with the same imports.
      if (!/^(?:pub )?(?:async )?fn \w+/m.test(code))
        code = 'fn example() {\n' + code + '\n}'
      code = code.replace(/^#!\[cfg_attr\(windows, windows_subsystem = "windows"\)\]\n/, '')
      const source = join(work, 'snippet_' + (++count) + '.rs')
      writeFileSync(source, '// ' + loc + '\n' + code + '\n')
      all += 'mod snippet_' + count + ';\n'
    }
  }
  const main = join(work, 'guide.rs')
  writeFileSync(main, all)
  if (!count) throw new Error('No examples found')
  try {
    run('rustc', ['--edition=2021', '--crate-type=lib', '--emit=metadata', ...paths,
      '--extern', 'islet_ui=' + library, '--out-dir', work, main])
  } catch (error) {
    for (const file of readdirSync(work).filter(f => f.startsWith('snippet_')))
      console.error(file, read(join(work, file)).split('\n')[0])
    throw error
  }
  console.log(`Compiled ${count} Rust examples from ${pages.length} Markdown files.`)
} finally {
  rmSync(work, {recursive: true, force: true})
}
