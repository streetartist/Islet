import { asset, github, type Lang, t } from './site'

export function exampleList(lang: Lang) {
  const tr = t(lang)
  const shot = (id: string, width: number, height: number, zh: string, en: string) => ({
    id,
    width,
    height,
    alt: tr(zh, en),
    url: asset('examples/' + id + '.webp'),
  })
  const entries = [
    {
      id: 'gallery',
      icon: 'shader',
      title: 'Gallery',
      area: 'graphics',
      label: tr('实时材质与控件', 'Live materials and controls'),
      description: tr(
        '拖动太阳，水面的倒影会跟着移动。换个主题，调节动画，再跳到十万组色板的末尾。把窗口缩窄，画面和设置会从并排变成上下排列。',
        'Drag the sun and watch its reflection move. Change the theme, adjust motion and jump to the end of 100,000 palettes. Narrow the window to stack the controls below the scene.',
      ),
      guide: 'guide/shaders',
      read: tr('给控件添加着色器', 'Style a control with a shader'),
      source: 'islet-ui/examples/gallery/view.rs',
      images: [
        shot(
          'gallery-palettes',
          1220,
          859,
          '落日和十万组配色的色板列表',
          'A sunset preview and a long palette list',
        ),
        shot('gallery', 1220, 859, '暮色湖面与外观选项', 'Twilight lake with appearance options'),
        shot('motioncontrols', 1220, 859, '深色主题下的动效控制面板', 'Motion controls in the dark theme'),
        shot('narrow', 581, 1061, '窄窗口中的纵向布局', 'A stacked layout in a narrow window'),
      ],
    },
    {
      id: 'studio',
      icon: 'type',
      title: 'Studio',
      area: 'graphics',
      label: tr('图文绕排与动画', 'Typography and motion'),
      description: tr(
        '让文字沿着蝶翼重排，切换到双栏图文和动态材质，观察文字、路径与时间轴如何在同一个场景里协作。',
        'Watch lines follow a butterfly’s wings. Switch to a two-column spread or a motion study and see how text, paths and a timeline share a scene.',
      ),
      guide: 'guide/flow',
      read: tr('图文绕排与分页', 'Wrap shapes and paginate'),
      source: 'islet-ui/examples/studio/mod.rs',
      images: [
        shot('motion-330', 1280, 720, '光带环绕「Light.」标题', 'A luminous ribbon circling the word Light'),
        shot('contour-148', 1280, 720, '文章沿蓝闪蝶的轮廓排版', 'An article flowing around a Blue Morpho'),
        shot(
          'flow-224',
          1280,
          720,
          '黄色的双栏版面与行内插图',
          'A yellow spread with two columns and illustrations',
        ),
      ],
    },
    {
      id: 'desk',
      icon: 'window',
      title: 'Desk',
      area: 'windows',
      label: tr('多窗口与主题', 'Multiple windows and themes'),
      description: tr(
        '新建几份校样，在字形设置中拖动字号。所有窗口共享同一份内容和主题，却能单独关闭。把圆角切换成直角，比较窗口和控件的变化。',
        'Open several proofs and drag the type-size slider. Each window closes independently while sharing the same document and theme. Switch to square corners to compare the frames and controls.',
      ),
      guide: 'guide/windows',
      read: tr('窗口与生命周期', 'Manage window lifetimes'),
      source: 'islet-ui/examples/desk.rs',
      images: [
        shot('desk-round', 1037, 675, '米白色的排版工作台主窗口', 'A cream-colored typography workspace'),
        shot('desk-round-settings', 564, 709, '独立的字形设置窗口', 'A separate type inspector'),
        shot('desk-square', 1037, 675, '切换成直角的工作台', 'The workspace with square corners'),
        shot('desk-square-settings', 564, 709, '切换成直角的设置窗口', 'The inspector with square corners'),
      ],
    },
    {
      id: 'polish',
      icon: 'control',
      title: tr('调色台', 'Palette editor'),
      area: 'windows',
      label: tr('四课完整项目', 'Four-part tutorial'),
      description: tr(
        '从一块色卡开始，给它加上 RGB 滑杆、十六进制颜色值、预览窗口和复制按钮。每一步都有一份可以独立运行的程序。',
        'Start with a swatch. Add RGB sliders, a hex value, a preview window and a copy button. Each lesson has its own runnable program.',
      ),
      source: 'starter/examples/polish.rs',
      guide: 'tutorial/palette',
      read: tr('从第一课开始', 'Start with lesson one'),
      images: [
        shot(
          'polish',
          681,
          720,
          '带复制、重置和预览的调色台',
          'A color editor with copy, reset and preview actions',
        ),
        shot('palette', 600, 420, '第一课的静态色卡', 'A static swatch in lesson one'),
        shot('mix', 630, 612, '第二课的三个颜色滑杆', 'The three sliders from lesson two'),
        shot('preview', 630, 684, '第三课增加的预览按钮', 'The preview action added in lesson three'),
      ],
    },
    {
      id: 'lab',
      icon: 'code',
      title: 'Islet Lab',
      area: 'graphics',
      label: tr('首页演示的原生版', 'Homepage views in Rust'),
      description: tr(
        '在一个原生窗口里运行首页展示的三个视图。用滑杆调整太阳位置和文字间距，再跳到第十万行。缩窄窗口，蝴蝶会移到段落右侧。',
        'Run all three homepage views in one native window. Adjust the sun and the text gap, then jump to row 100,000. Narrow the window and the butterfly moves to the side.',
      ),
      source: 'web-demo/examples/lab.rs',
      guide: 'guide/browser',
      read: tr('对照网页和原生代码', 'Compare browser and native code'),
      images: [
        shot('lab-' + lang + '-flow', 684, 514, '文字环绕玻璃蝴蝶', 'Text wrapping around a glass butterfly'),
        shot(
          'lab-' + lang + '-shaders',
          684,
          514,
          '用滑杆调节落日位置',
          'A slider controls the sun over the lake',
        ),
        shot('lab-' + lang + '-rows', 684, 514, '十万组色板的虚拟列表', 'A virtual list of 100,000 palettes'),
      ],
    },
    {
      id: 'starter',
      icon: 'window',
      title: tr('启动工程', 'Starter'),
      area: 'windows',
      label: tr('双窗口预览', 'Live title preview'),
      description: tr(
        '首次打开仓库可以先跑这个例子。点「打开预览」，回到主窗口编辑标题，观察两个窗口里的文字如何一起变化。',
        'Start here after cloning the repository. Select 打开预览 (Open preview), then edit the title in the main window and watch both windows update.',
      ),
      source: 'starter/src/main.rs',
      guide: 'guide/start',
      read: tr('配置开发环境', 'Set up the toolchain'),
      images: [
        shot(
          'starter',
          690,
          465,
          '启动工程的主窗口，可输入标题并打开预览',
          'The starter window with a title field and preview button',
        ),
      ],
    },
    {
      id: 'highlight',
      icon: 'pointer',
      title: tr('指针高光', 'Pointer highlight'),
      area: 'controls',
      label: tr('自定义按钮材质', 'Custom button material'),
      description: tr(
        '让一束高光跟随指针。点击按钮可以切换关注状态，也可以用 Tab 和空格完成同样的操作。对照七行 HLSL，试着改变高光的宽度。',
        'A highlight follows the pointer. Click to follow, or use Tab and Space to do the same thing. Experiment with the width of the highlight in the seven-line HLSL file.',
      ),
      source: 'starter/examples/highlight.rs',
      guide: 'guide/shaders',
      read: tr('编写指针高光', 'Build the highlight'),
      images: [
        shot('highlight', 600, 368, 'Islet Studio 的蓝色关注按钮', 'The blue Follow button in Islet Studio'),
      ],
    },
    {
      id: 'notes',
      icon: 'plus',
      title: tr('计数器', 'Counter'),
      area: 'controls',
      label: tr('第一个视图', 'First view'),
      description: tr(
        '点击一次，计数增加一次。读完这个视图，就能看懂信号、局部状态、点击回调和一次更新的关系。接下来试着加上清零按钮。',
        'Click to increment the count. Trace the signal from local state through the callback and back to the label. Then add a reset button.',
      ),
      source: 'starter/examples/notes.rs',
      guide: 'guide/start',
      read: tr('快速开始', 'Quick start'),
      images: [shot('counter', 540, 330, '初始为 0 的计数器', 'A counter starting at zero')],
    },
  ]
  const packages: Record<string, string> = {
    starter: 'islet-starter',
    'web-demo': 'islet-web-demo',
    'islet-ui': 'islet-ui',
  }
  return entries.map((item) => {
    const crate = packages[item.source.split('/')[0]]
    if (!crate) throw Error('No package for ' + item.source)
    const example = item.id === 'starter' ? '' : ' --example ' + item.id
    const flags = item.id === 'lab' && lang === 'zh' ? ' -- --zh' : ''
    return {
      ...item,
      sourceUrl: github(item.source),
      command: 'cargo run --locked --release -p ' + crate + example + flags,
    }
  })
}
