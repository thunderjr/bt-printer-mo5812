const C = { ink: '#1D1D1F', sec: '#6E6E73', ter: '#8E8E93', blue: '#0A84FF', green: '#28C840', orange: '#FF9F0A', red: '#FF453A', fill: '#7676801F', line: '#3C3C431A' }
const MONO = 'Geist Mono'
const IMG = { source: 'ab46f8481958d18d6111a2e0407538ac6c707458', pImage: '9d19157ef5af8f10721a23ca0c8be5fcf5efa21c', pText: '2bfa10239d5059244e6014148b5deea43c18ea9c', pFile: '622a8f354fdd470ef8e2c99e1d36897b11a597e9' }
const img = (k, mode) => [{ type: 'IMAGE', imageHash: IMG[k], scaleMode: mode || 'FILL' }]
const GL = [glass({})]
const lab = (t) => <Text size={11} weight={600} color={C.ter} letterSpacing={0.6} textCase="upper">{t}</Text>
const sec = (t, kids, right) => <Frame name={t} w="fill" flex="col" gap={10}><Frame name="Header" w="fill" flex="row" justify="between" items="center">{lab(t)}{right ? <Text size={12} weight={500} color={C.blue}>{right}</Text> : null}</Frame>{kids}</Frame>
const segItem = (it, on) => on
  ? <Frame name={it} grow={1} h="fill" flex="row" justify="center" items="center" rounded={7} bg="#FFFFFF" shadow="0 1 3 #0000001F"><Text size={12} weight={600} color={C.ink}>{it}</Text></Frame>
  : <Frame name={it} grow={1} h="fill" flex="row" justify="center" items="center" rounded={7}><Text size={12} weight={500} color={C.sec}>{it}</Text></Frame>
const seg = (name, items, sel) => <Frame name={name} w="fill" h={30} flex="row" p={2} gap={2} rounded={9} bg={C.fill}>{items.map((it, i) => segItem(it, i === sel))}</Frame>
const slider = (name, val, pct, tw) => { const T = tw || 300; return <Frame name={name} w="fill" flex="col" gap={6}>
  <Frame name="Row" w="fill" flex="row" justify="between"><Text size={13} color={C.ink}>{name}</Text><Text size={12} font={MONO} color={C.sec}>{val}</Text></Frame>
  <Frame name="Track" w={T} h={20}><Rectangle name="Rail" x={0} y={8} w={T} h={4} rounded={2} bg="#78788033" /><Rectangle name="Value" x={0} y={8} w={Math.round(T * pct)} h={4} rounded={2} bg={C.blue} /><Ellipse name="Knob" x={Math.round(T * pct) - 10} y={0} w={20} h={20} bg="#FFFFFF" shadow="0 1 4 #00000038" stroke="#0000000F" strokeWidth={0.5} /></Frame>
</Frame> }
const toggle = (name, on, hint) => <Frame name={name} w="fill" flex="row" justify="between" items="center">
  <Frame name="Label" flex="col" gap={2}><Text size={13} color={C.ink}>{name}</Text>{hint ? <Text size={11} color={C.ter}>{hint}</Text> : null}</Frame>
  <Frame name="Switch" w={40} h={24} rounded={12} bg={on ? C.green : '#78788052'}><Ellipse x={on ? 18 : 2} y={2} w={20} h={20} bg="#FFFFFF" shadow="0 1 3 #00000033" /></Frame>
</Frame>
const field = (k, v, unit) => <Frame name={k} grow={1} h={34} flex="row" items="center" justify="between" px={10} rounded={8} bg="#FFFFFF8C" stroke="#0000000D" strokeWidth={0.5}>
  <Text size={11} weight={500} color={C.ter}>{k}</Text>
  <Frame flex="row" gap={3} items="baseline"><Text size={13} font={MONO} color={C.ink}>{v}</Text>{unit ? <Text size={10} color={C.ter}>{unit}</Text> : null}</Frame>
</Frame>
const row = (name, kids, gap) => <Frame name={name} w="fill" flex="row" gap={gap || 8} items="center">{kids}</Frame>
const ibtn = (icon, name, badge) => <Frame name={name} w={36} h={36} rounded={18} flex="row" justify="center" items="center">
  <Icon name={'lucide:' + icon} size={18} color={C.ink} />
  {badge ? <Frame name="Badge" position="absolute" x={22} y={2} w={16} h={16} rounded={8} bg={C.blue} flex="row" justify="center" items="center"><Text size={10} weight={700} color="#FFFFFF">{badge}</Text></Frame> : null}
</Frame>
const note = (icon, color, tint, text) => <Frame name="Note" w="fill" flex="row" gap={8} p={10} rounded={10} bg={tint} items="start">
  <Icon name={'lucide:' + icon} size={16} color={color} /><Text w="fill" size={12} lineHeight="140%" color={C.ink}>{text}</Text></Frame>

// ---------- shared chrome ----------
const W = 1680, H = 1050
const wallpaper = () => <Frame name="Wallpaper" x={0} y={0} w={W} h={H} bg="#F2F2F7">
  <Ellipse name="Blob blue" x={-160} y={-120} w={760} h={680} bg="#8EC5FF" blur={140} opacity={0.75} />
  <Ellipse name="Blob lilac" x={620} y={520} w={720} h={620} bg="#D7C2FF" blur={160} opacity={0.6} />
  <Ellipse name="Blob peach" x={1180} y={-80} w={640} h={620} bg="#FFC9A8" blur={150} opacity={0.7} />
</Frame>
const tab = (icon, t, on) => on
  ? <Frame name={t} w={118} h={40} rounded={20} flex="row" gap={7} justify="center" items="center" bg="#FFFFFF" shadow="0 2 8 #0000001A"><Icon name={'lucide:' + icon} size={17} color={C.blue} /><Text size={14} weight={600} color={C.ink}>{t}</Text></Frame>
  : <Frame name={t} w={118} h={40} rounded={20} flex="row" gap={7} justify="center" items="center"><Icon name={'lucide:' + icon} size={17} color={C.sec} /><Text size={14} weight={500} color={C.sec}>{t}</Text></Frame>
const topbar = (sel) => <Frame name="Toolbar" x={0} y={0} w={W} h={92}>
  <Frame name="App" x={20} y={20} h={52} flex="row" items="center" gap={10} pl={6} pr={18} rounded={26} effects={GL} bg="#FFFFFF59">
    <Frame name="App icon" w={40} h={40} rounded={20} bg={C.ink} flex="row" justify="center" items="center"><Icon name="lucide:printer" size={19} color="#FFFFFF" /></Frame>
    <Frame name="Title" flex="col" gap={1}><Text size={14} weight={600} color={C.ink}>Print Studio</Text><Text size={11} color={C.sec}>m4 · print.tail0c1e.ts.net</Text></Frame>
  </Frame>
  <Frame name="Mode tabs" x={W / 2 - 187} y={20} h={52} flex="row" items="center" gap={4} p={6} rounded={26} effects={GL} bg="#FFFFFF59">
    {tab('image', 'Image', sel === 0)}{tab('type', 'Text', sel === 1)}{tab('file-up', 'File', sel === 2)}
  </Frame>
  <Frame name="Printer" x={1262} y={20} w={398} h={52} flex="row" items="center" gap={6} pl={16} pr={8} rounded={26} effects={GL} bg="#FFFFFF59">
    <Frame name="Status" grow={1} flex="row" items="center" gap={9}>
      <Frame name="Dot" w={10} h={10} rounded={5} bg={C.green} shadow="0 0 0 3 #28C84033" />
      <Frame name="Printer text" flex="col" gap={1}><Text size={13} weight={600} color={C.ink}>MO-5812 · Ready</Text><Text size={11} font={MONO} color={C.sec}>BT · 0.7 s · paper ok</Text></Frame>
    </Frame>
    {ibtn('list-ordered', 'Queue', '2')}{ibtn('clock', 'History')}{ibtn('settings-2', 'Settings')}
  </Frame>
</Frame>

// ---------- paper preview (content layer) ----------
const PX = 1183, PW = 464
const tornPath = (w) => { let d = 'M0 0 L' + w + ' 0'; for (let x = w; x > 0; x -= 8) d += ' L' + (x - 4) + ' 7 L' + (x - 8) + ' 0'; return d + ' Z' }
const ruler = () => <Frame name="Ruler" x={PX} y={132} w={PW} h={26}>
  <Rectangle name="Margin L" x={0} y={12} w={40} h={14} bg="#0000000D" />
  <Rectangle name="Margin R" x={424} y={12} w={40} h={14} bg="#0000000D" />
  {Array.from({ length: 49 }, (_, i) => <Rectangle name="Tick" x={40 + i * 8} y={i % 6 === 0 ? 14 : 20} w={1} h={i % 6 === 0 ? 12 : 6} bg={i % 6 === 0 ? '#3C3C4399' : '#3C3C4347'} />)}
  <Text name="0" x={37} y={0} size={10} font={MONO} color={C.sec}>0</Text>
  <Text name="24mm" x={221} y={0} size={10} font={MONO} color={C.ter}>24</Text>
  <Text name="48mm" x={404} y={0} size={10} font={MONO} color={C.sec}>48 mm</Text>
</Frame>
const paper = (imgH, pimg, after) => { const h = 18 + imgH + 46; return <Frame name="Paper" x={PX} y={164} w={PW} h={h + 7}>
  <Frame name="Sheet" x={0} y={0} w={PW} h={h} bg="#FFFFFF" shadow="0 10 30 #0000001F, 0 1 2 #00000014">
    <Rectangle name="Print area guide" x={40} y={0} w={384} h={h} strokeDash={[3, 3]} stroke="#0A84FF40" strokeWidth={1} />
    <Rectangle name="Print image" x={37} y={18} w={384} h={imgH} fills={img(pimg)} />
    {after || null}
  </Frame>
  <Vector name="Torn edge" x={0} y={h} w={PW} h={7} d={tornPath(PW)} bg="#FFFFFF" />
</Frame> }
const stat = (k, v) => <Frame name={k} flex="col" gap={2}><Text size={11} color={C.ter}>{k}</Text><Text size={14} font={MONO} weight={500} color={C.ink}>{v}</Text></Frame>
const previewInfo = (y, items) => <Frame name="Preview info" x={PX} y={y} w={PW} flex="col" gap={14}>
  <Frame name="Stats" w="fill" flex="row" justify="between">{items.map(([k, v]) => stat(k, v))}</Frame>
  <Frame name="Calibration" w="fill" flex="row" items="center" justify="between" py={10} px={14} rounded={12} bg="#FFFFFF80" stroke="#0000000D" strokeWidth={0.5}>
    <Frame flex="row" gap={8} items="center"><Icon name="lucide:move-horizontal" size={16} color={C.sec} /><Text size={13} color={C.ink}>X offset</Text><Text size={11} color={C.ter}>calibrated for this printer</Text></Frame>
    <Frame name="Stepper" flex="row" items="center" gap={10}><Icon name="lucide:minus" size={14} color={C.sec} /><Text size={13} font={MONO} color={C.ink}>−3</Text><Icon name="lucide:plus" size={14} color={C.sec} /></Frame>
  </Frame>
</Frame>
const kv = (k, v, ok) => <Frame name={k} w="fill" flex="row" justify="between" items="center"><Text size={12} color={C.sec}>{k}</Text><Frame flex="row" gap={6} items="center">{ok ? <Icon name="lucide:check-circle-2" size={13} color={C.green} /> : null}<Text size={12} font={MONO} color={C.ink}>{v}</Text></Frame></Frame>
const printerCard = (y) => <Frame name="Printer card" x={PX} y={y} w={PW} flex="col" gap={9} p={16} rounded={14} bg="#FFFFFF80" stroke="#0000000D" strokeWidth={0.5}>
  <Frame w="fill" flex="row" justify="between" items="center"><Text size={13} weight={600} color={C.ink}>Printer</Text><Text size={12} weight={500} color={C.blue}>Test page</Text></Frame>
  {kv('Status', 'ready · paper ok', true)}{kv('Link', 'Bluetooth RFCOMM ch 1 · m4')}{kv('Model', 'HAOYIN fw 2.38 · 58 mm')}{kv('Text encoding', 'CP1252')}{kv('Queue', '2 jobs · next ≈ 4 s')}
</Frame>
const header = (x, y, title, sub, extra) => <Frame name={title} x={x} y={y} flex="row" items="baseline" gap={10}><Text size={17} weight={600} color={C.ink}>{title}</Text><Text size={12} color={C.sec}>{sub}</Text>{extra || null}</Frame>
const printBar = (feed) => <Frame name="Print bar" x={PX - 6} y={962} w={PW + 12} h={64} flex="row" items="center" gap={8} p={8} pl={18} rounded={32} effects={GL} bg="#FFFFFF59">
  <Frame name="Copies" flex="row" items="center" gap={12}><Text size={12} color={C.sec}>Copies</Text><Icon name="lucide:minus" size={15} color={C.ink} /><Text size={15} font={MONO} weight={500} color={C.ink}>1</Text><Icon name="lucide:plus" size={15} color={C.ink} /></Frame>
  <Rectangle name="Divider" w={1} h={24} bg={C.line} />
  <Frame name="Feed" grow={1} flex="row" items="center" gap={6} px={6}><Icon name="lucide:arrow-down-to-line" size={15} color={C.ink} /><Text size={13} color={C.ink}>{feed}</Text><Icon name="lucide:chevron-down" size={13} color={C.ter} /></Frame>
  <Frame name="Print button" w={152} h={48} rounded={24} bg={C.blue} flex="row" justify="center" items="center" gap={8} shadow="0 6 16 #0A84FF55, inset 0 1 0 #FFFFFF4D">
    <Icon name="lucide:printer" size={18} color="#FFFFFF" /><Text size={16} weight={600} color="#FFFFFF">Print</Text><Text size={12} color="#FFFFFFAA">⌘P</Text>
  </Frame>
</Frame>
const inspector = (kids) => <Frame name="Inspector" x={20} y={92} w={340} h={938} flex="col" gap={22} p={20} rounded={32} effects={GL} bg="#FFFFFF66">{kids}</Frame>

const previewColumn = (imgH, k, stats) => { const y = 164 + 18 + imgH + 46 + 7 + 24; return [
  header(PX, 102, 'Paper', '58 mm roll · 1 dot = 1 px'), ruler(), paper(imgH, k), previewInfo(y, stats), printerCard(y + 122)] }
const iconSeg = (name, icons, sel) => <Frame name={name} grow={1} h={30} flex="row" p={2} gap={2} rounded={9} bg={C.fill}>{icons.map((ic, i) => i === sel
  ? <Frame name={ic} grow={1} h="fill" flex="row" justify="center" items="center" rounded={7} bg="#FFFFFF" shadow="0 1 3 #0000001F"><Icon name={'lucide:' + ic} size={15} color={C.ink} /></Frame>
  : <Frame name={ic} grow={1} h="fill" flex="row" justify="center" items="center" rounded={7}><Icon name={'lucide:' + ic} size={15} color={C.sec} /></Frame>)}</Frame>
const tile = (icon, t) => <Frame name={t} grow={1} h={58} flex="col" gap={5} justify="center" items="center" rounded={12} bg="#FFFFFF8C" stroke="#0000000D" strokeWidth={0.5}><Icon name={'lucide:' + icon} size={18} color={C.ink} /><Text size={11} weight={500} color={C.ink}>{t}</Text></Frame>
const chip = (t, on) => <Frame name={t} h={30} px={12} rounded={15} flex="row" items="center" bg={on ? '#1D1D1F' : '#FFFFFF8C'} stroke="#0000000D" strokeWidth={0.5}><Text size={12} weight={500} color={on ? '#FFFFFF' : C.ink}>{t}</Text></Frame>
