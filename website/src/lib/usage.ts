import { items, nameOf, type Item } from './api'
import { chapters } from './book'
import { url, type Lang } from './site'

// A short, unique code fragment identifies the example in either language.
// The first example for a type is also used on that type's reference page.
// A type may be inferred in Rust, so keep the associations explicit.
const bindings: [string, string, string][] = [
  ['testing', 'fn reset_updates', 'Signal.new,get,set,update'],
  [
    'start',
    'fn view',
    'Scope.state,button col! window Window.run,size Widget text Element.heading,padding,gap',
  ],
  ['palette', 'fn view', 'card rgb Element.background,flex,radius,code'],
  ['mix', 'fn red_channel', 'Scope.slider'],
  ['mix', 'use islet_ui::*;\n\nfn channel', 'row! Cross Element.align,width'],
  ['preview', 'use islet_ui::*;', 'Signal'],
  ['polish', 'fn swap', 'Scope.button'],
  ['integrate', 'fn view', 'Scope.input'],
  ['model', 'fn view', 'Scope.toggle column Element.child,maybe,secondary'],
  ['model', 'fn chip', 'Phase Signal.read Color'],
  ['state', 'fn task', 'component Scope.checkbox Element.key'],
  ['state', 'fn totals', 'Memo.new,get Scope.remember Signal.with'],
  ['state', 'fn watch', 'Scope.effect'],
  ['layout', 'fn board', 'grid Element.children,span Scope.below'],
  ['layout', 'fn view', 'Element.shrink'],
  ['controls', 'fn title_editor', 'Scope.entry Element.caption'],
  ['controls', 'fn choices', 'Scope.action'],
  ['controls', 'fn help', 'Popup.dialog Handler.click Element.popup,wrap'],
  [
    'themes',
    'fn studio_theme',
    'Theme.light,new,colors,corner_radius,type_scale,style Style.new,radius,min_height,background',
  ],
  ['themes', 'fn publish', 'Element.class'],
  ['themes', 'fn themed', 'Theme.provide,get Scope.theme Element.ink'],
  ['themes', 'fn main', 'Theme.dark Window.bind_theme Signal.toggle'],
  ['lists', 'fn inbox', 'spacer Scope.list'],
  ['lists', 'fn browse', 'Scope.list_at'],
  ['lists', 'fn check_anchor', 'RowHeights.new,visible,top,measure,preserve'],
  ['windows', '"Editor"', 'WindowHandle.open_once Scope.window,selectable'],
  ['windows', 'on_close_requested', 'WindowHandle.close Window.on_close_requested'],
  ['typography', 'fn widths', 'Paragraph.prepare,measure,layout ParagraphLayout.reflow,rows font Font.wrap'],
  ['typography', 'fn inspect', 'Point Rect ParagraphLayout.hit_test,caret_in,selection'],
  [
    'typography',
    'fn print_lines',
    'TextOptions WordBreak WhiteSpace Paragraph.with_options,display_line,lines',
  ],
  [
    'flow',
    'fn chapter',
    'Align RichText.new,text,min_lane,line_height,float,into_element Exclusion.new,ellipse,gap Rect.cx,cy',
  ],
  ['flow', 'fn illustration', 'Image PreparedRich.figure_mut Exclusion.path RichText.prepare Scene.image'],
  ['flow', 'fn page_count', 'InlineLayout.columns InlineCursor.finished rect'],
  ['drawing', 'fn meter', 'canvas Scene.fill Element.height,fill_width'],
  ['drawing', 'fn diamond', 'Scene.interact_path,path Path.svg,fit Role Element.size'],
  ['drawing', 'fn track', 'Path.measure MeasuredPath.sample,pose,nearest,trim'],
  ['motion', 'fn marker', 'Timeline.spring Scope.animation_id Scene.dot'],
  ['motion', 'fn sample_frame', 'Clip.new,to,hold,at Ease pt'],
  ['motion', 'fn entrance', 'Scene.kinetic_text Pose Cue.stagger,progress'],
  ['shaders', 'fn view', 'Shader.new,interactive,uniform,fallback Element.material'],
  ['jobs', 'fn file_preview', 'Scope.resource Cancellation.is_cancelled Resource'],
  ['jobs', 'fn cover', 'Scope.image_resource picture ImageFit Element.image_fit,image_position'],
  ['access', 'fn options', 'Element.tooltip'],
  ['access', 'fn next_page', 'Scope.id Scene.interact,palette,text,outline Font.center Rect.inset'],
  ['performance', 'fn main', 'Window.on_frame,resizable'],
  ['testing', 'fn receipt', 'Window.hardware,theme,snapshot Element.bold'],
]

type Usage = { heading: string; chapter: string; href: string; code: string }
const byName = new Map(items.map((item) => [nameOf(item), item]))

function catalog(lang: Lang) {
  const pages = new Map(chapters(lang).map((chapter) => [chapter.slug, chapter]))
  const usage = new Map<string, Usage>()
  const related = new Map<string, Set<Item>>()

  for (const [slug, marker, targets] of bindings) {
    const chapter = pages.get(slug)
    if (!chapter) throw Error('Unknown example chapter ' + slug)
    const parts = chapter.page
      .rawContent()
      .replaceAll('\r\n', '\n')
      .split(/^## [^\n]*\n/gm)
      .slice(1)
    const headings = chapter.page.getHeadings().filter((h) => h.depth === 2)
    const matches = parts.flatMap((part, i) =>
      Array.from(part.matchAll(/```rust\n([\s\S]*?)```/g))
        .filter((m) => m[1].includes(marker))
        .map((m) => ({ code: m[1].trim(), h: headings[i] })),
    )
    if (matches.length !== 1) throw Error('Check example reference in ' + slug + ' for ' + marker)
    const [{ h, code }] = matches
    const section = {
      heading: h.text,
      chapter: chapter.title,
      href: url(lang, chapter.path) + '#' + encodeURIComponent(h.slug),
      code,
    }
    const symbols = related.get(slug) ?? new Set<Item>()
    for (const spec of targets.split(' ')) {
      const [name, list] = spec.split('.')
      const item = byName.get(name)
      if (!item) throw Error('Check example symbol ' + spec)
      symbols.add(item)
      if (!usage.has(item.key)) usage.set(item.key, section)
      for (const method of list?.split(',') || []) {
        if (
          !item.members.some((m) => m.name === method) ||
          !new RegExp('(?:\\.|::)' + method + '\\b').test(code)
        )
          throw Error('Check example for ' + name + '::' + method + ' in ' + slug)
        const key = item.key + '.' + method
        if (!usage.has(key)) usage.set(key, section)
      }
    }
    related.set(slug, symbols)
  }

  return { usage, related }
}
const cache = new Map<Lang, ReturnType<typeof catalog>>()
function get(lang: Lang) {
  if (!cache.has(lang)) cache.set(lang, catalog(lang))
  return cache.get(lang)!
}
export function example(lang: Lang, item: Item, method?: string) {
  return get(lang).usage.get(item.key + (method ? '.' + method : ''))
}
export function references(lang: Lang, slug: string) {
  return Array.from(get(lang).related.get(slug) ?? [])
}
