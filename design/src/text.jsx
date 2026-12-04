
const S = 1.25, CX = 130
const ln = (t, size, wgt, align, y, extra) => <Text name={t || 'blank'} x={align === 'center' ? CX : CX + 10} y={y} w={align === 'center' ? 480 : 470} size={size * S} weight={wgt} textAlign={align === 'center' ? 'center' : 'left'} color={C.ink}>{t}</Text>
const tpl = (icon, t, sub) => <Frame name={t} grow={1} flex="col" gap={4} p={12} rounded={14} bg="#FFFFFFA6" stroke="#0000000D" strokeWidth={0.5} shadow="0 4 12 #0000000D"><Icon name={'lucide:' + icon} size={18} color={C.blue} /><Text size={13} weight={600} color={C.ink}>{t}</Text><Text size={11} color={C.sec}>{sub}</Text></Frame>
return <Frame name="Print Studio — Text" w={W} h={H} overflow="hidden" bg="#F2F2F7">
  {wallpaper()}
  {header(400, 102, 'Untitled note', 'Rendered · Inter 26 dots · 29 chars per line')}
  <Frame name="Editor" x={400} y={136} w={740} h={555} rounded={18} bg="#FFFFFF" shadow="0 12 32 #0000001A">
    <Rectangle name="Column guide" x={CX} y={0} w={480} h={555} bg="#0A84FF08" />
    <Rectangle name="Guide L" x={CX} y={0} w={1} h={555} bg="#0A84FF59" /><Rectangle name="Guide R" x={CX + 480} y={0} w={1} h={555} bg="#0A84FF59" />
    <Frame name="Guide label" x={CX + 480 + 8} y={14} h={22} px={8} rounded={11} bg="#0A84FF1A" flex="row" items="center"><Text size={10} font={MONO} weight={500} color={C.blue}>384 dots</Text></Frame>
    <Frame name="Guide label L" x={CX - 76} y={14} h={22} px={8} rounded={11} bg="#0000000A" flex="row" items="center"><Text size={10} font={MONO} color={C.sec}>margin 8</Text></Frame>
    {ln('Lista do mercado', 40, 700, 'center', 30)}
    {ln('qui, 03 dez · 21:40', 20, 400, 'center', 98)}
    <Rectangle name="Selection" x={CX + 6} y={146} w={212} h={44} rounded={4} bg="#0A84FF26" />
    {ln('[ ] pão francês ×6', 26, 400, 'left', 150)}
    {ln('[ ] café em grão', 26, 400, 'left', 194)}
    {ln('[ ] maçã, limão, açaí', 26, 400, 'left', 238)}
    {ln('[x] feijão + arroz', 26, 400, 'left', 282)}
    {ln('[ ] pilhas AA', 26, 400, 'left', 326)}
    <Rectangle name="Caret" x={CX + 186} y={330} w={2} h={36} bg={C.blue} />
    {ln('— não esquecer a sacola —', 22, 400, 'center', 386)}
    <Rectangle name="Divider" x={CX + 10} y={436} w={460} h={2} bg={C.ink} />
    <Frame name="Footer" x={24} y={515} w={692} flex="row" justify="between"><Text size={11} font={MONO} color={C.ter}>142 chars · 8 lines · ¶ wraps at 384 dots</Text><Text size={11} font={MONO} color={C.ter}>autosaved 21:40</Text></Frame>
  </Frame>
  <Frame name="Format tools" x={498} y={708} h={48} flex="row" items="center" gap={2} px={8} rounded={24} effects={GL} bg="#FFFFFF59">
    {ibtn('bold', 'Bold')}{ibtn('italic', 'Italic')}{ibtn('underline', 'Underline')}{ibtn('strikethrough', 'Strike')}
    <Rectangle name="Divider" w={1} h={22} bg={C.line} />
    {ibtn('heading-1', 'Heading')}{ibtn('list-checks', 'Checklist')}{ibtn('minus', 'Rule')}
    <Rectangle name="Divider" w={1} h={22} bg={C.line} />
    {ibtn('qr-code', 'QR')}{ibtn('barcode', 'Barcode')}{ibtn('calendar-clock', 'Date')}{ibtn('smile', 'Emoji')}
  </Frame>
  <Frame name="Templates" x={400} y={800} w={740} flex="col" gap={12}>
    <Frame w="fill" flex="row" justify="between" items="baseline"><Text size={15} weight={600} color={C.ink}>Start from a template</Text><Text size={12} weight={500} color={C.blue}>Manage</Text></Frame>
    <Frame name="Grid" w="fill" flex="row" gap={12}>
      {tpl('list-checks', 'Checklist', 'Title, date, boxes')}{tpl('tag', 'Label', '40 × 30 mm, large')}{tpl('wifi', 'Wi-Fi QR', 'SSID + password')}{tpl('sticky-note', 'Sticky note', 'Big text, centered')}{tpl('receipt', 'Receipt', 'Items + total')}
    </Frame>
  </Frame>
  {previewColumn(339, 'pText', [['Size', '384 × 339'], ['Length', '42.4 mm'], ['Print time', '≈ 2.0 s'], ['Data', '16.3 KB']])}
  {topbar(1)}
  {inspector([
    sec('Mode', [seg('Mode', ['Rendered', 'Printer font'], 0),
      note('info', C.sec, '#7676801A', 'Rendered draws the text as an image: any font and size, exactly as previewed. Printer font is faster but limited to 32 or 42 columns.')]),
    sec('Font', [row('Family', [<Frame name="Family" grow={1} h={34} px={10} rounded={8} bg="#FFFFFF8C" stroke="#0000000D" strokeWidth={0.5} flex="row" items="center" justify="between"><Text size={13} color={C.ink}>Inter</Text><Icon name="lucide:chevrons-up-down" size={14} color={C.ter} /></Frame>, <Frame name="Size" w={96} h={34} px={10} rounded={8} bg="#FFFFFF8C" stroke="#0000000D" strokeWidth={0.5} flex="row" items="center" justify="between"><Text size={13} font={MONO} color={C.ink}>26</Text><Text size={10} color={C.ter}>dots</Text></Frame>]),
      row('Style', [iconSeg('Weight', ['bold', 'italic', 'underline'], 0), iconSeg('Align', ['align-left', 'align-center', 'align-right'], 0)])]),
    sec('Layout', [slider('Line spacing', '1.35', 0.45), slider('Side margin', '8 dots', 0.2), toggle('Wrap long words', true, 'Breaks words wider than 384 dots')]),
    sec('Encoding', [note('check-circle-2', C.green, '#28C8401A', 'All 142 characters fit CP1252 (ç ã é í ×), so Printer font mode works too. Emoji would be drawn as images.')]),
    sec('Insert', [row('Insert 1', [tile('qr-code', 'QR code'), tile('barcode', 'Barcode'), tile('image', 'Image')], 8), row('Insert 2', [tile('minus', 'Divider'), tile('calendar', 'Date'), tile('square-check', 'Checkbox')], 8)])
  ])}
  {printBar('Feed 3 lines')}
</Frame>
