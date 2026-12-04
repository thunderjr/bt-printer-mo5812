
const PG = { x: 186, y: 18, w: 368, h: 520 }
return <Frame name="Print Studio — File" w={W} h={H} overflow="hidden" bg="#F2F2F7">
  {wallpaper()}
  {header(400, 102, 'ticket.pdf', 'PDF · page 1 of 1 · A4 210 × 297 mm')}
  <Frame name="Source stage" x={400} y={136} w={740} h={555} rounded={18} bg="#E5E5EA" shadow="0 12 32 #0000001A" overflow="hidden">
    <Rectangle name="Page shadow" x={PG.x} y={PG.y} w={PG.w} h={PG.h} bg="#FFFFFF" shadow="0 6 20 #00000026" />
    <Rectangle name="Page image" x={PG.x} y={PG.y} w={PG.w} h={PG.h} bg="#FFFFFF" />
    <Rectangle name="Trimmed area" x={PG.x} y={PG.y + 340} w={PG.w} h={PG.h - 340} bg="#3C3C431A" />
    <Frame name="Trim label" x={PG.x + 96} y={PG.y + 420} h={24} px={10} rounded={12} bg="#FFFFFFCC" flex="row" items="center" gap={5}><Icon name="lucide:scissors" size={12} color={C.sec} /><Text size={11} color={C.sec}>outside content — skipped</Text></Frame>
    <Rectangle name="Content bounds" x={PG.x + 21} y={PG.y + 21} w={326} h={311} stroke={C.blue} strokeWidth={1.5} strokeDash={[6, 4]} />
    <Frame name="Bounds label" x={PG.x + 21} y={PG.y - 12} h={22} px={9} rounded={11} bg={C.blue} flex="row" items="center" gap={5}><Icon name="lucide:scan" size={11} color="#FFFFFF" /><Text size={11} font={MONO} weight={500} color="#FFFFFF">content 186 × 177 mm → 48 mm</Text></Frame>
    <Frame name="Small text marker 1" x={PG.x + 37} y={PG.y + 115} w={34} h={17} rounded={4} stroke={C.orange} strokeWidth={1.5} />
    <Frame name="Small text marker 2" x={PG.x + 186} y={PG.y + 166} w={30} h={17} rounded={4} stroke={C.orange} strokeWidth={1.5} />
  </Frame>
  <Frame name="Stage tools" x={540} y={708} h={48} flex="row" items="center" gap={2} px={8} rounded={24} effects={GL} bg="#FFFFFF59">
    {ibtn('chevron-left', 'Prev page')}<Text size={13} font={MONO} color={C.ink}>1 / 1</Text>{ibtn('chevron-right', 'Next page')}
    <Rectangle name="Divider" w={1} h={22} bg={C.line} />
    {ibtn('rotate-cw', 'Rotate')}
    <Frame name="Trim" h={36} px={12} rounded={18} bg="#0A84FF1F" flex="row" items="center" gap={6}><Icon name="lucide:scan" size={16} color={C.blue} /><Text size={13} weight={500} color={C.blue}>Auto-trim</Text></Frame>
    <Rectangle name="Divider" w={1} h={22} bg={C.line} />
    {ibtn('zoom-out', 'Zoom out')}<Text size={13} font={MONO} color={C.ink}>30%</Text>{ibtn('zoom-in', 'Zoom in')}
  </Frame>
  <Frame name="Drop zone" x={400} y={800} w={740} h={196} flex="col" gap={12} justify="center" items="center" rounded={18} stroke="#3C3C4340" strokeWidth={1.5} strokeDash={[7, 6]} bg="#FFFFFF4D">
    <Frame name="Drop row" flex="row" gap={10} items="center"><Icon name="lucide:upload" size={18} color={C.ink} /><Text size={15} weight={600} color={C.ink}>Drop a file, paste with ⌘V, or browse</Text></Frame>
    <Frame name="Formats" flex="row" gap={6}>{['PDF', 'PNG', 'JPG', 'HEIC', 'WEBP', 'SVG', 'TXT', 'MD', 'ESC/POS .bin'].map((f, i) => chip(f, i === 0))}</Frame>
    <Frame name="CLI hint" h={32} px={12} rounded={10} bg="#1D1D1F" flex="row" items="center" gap={8}><Icon name="lucide:terminal" size={13} color="#FFFFFF99" /><Text size={12} font={MONO} color="#FFFFFF">curl -F file=@ticket.pdf -F fit=content print.tail0c1e.ts.net/api/print</Text></Frame>
  </Frame>
  {previewColumn(367, 'pFile', [['Size', '384 × 367'], ['Length', '45.9 mm'], ['Print time', '≈ 2.1 s'], ['Data', '17.6 KB']])}
  {topbar(2)}
  {inspector([
    sec('File', [row('File', [<Frame name="File icon" w={42} h={42} rounded={10} bg="#FF453A1F" flex="row" justify="center" items="center"><Icon name="lucide:file-text" size={20} color={C.red} /></Frame>,
        <Frame name="Meta" grow={1} flex="col" gap={2}><Text size={14} weight={600} color={C.ink}>ticket.pdf</Text><Text size={11} font={MONO} color={C.sec}>PDF 1.7 · 1 page · 184 KB</Text></Frame>,
        <Frame name="Replace" h={28} px={12} rounded={14} bg={C.fill} flex="row" items="center"><Text size={12} weight={500} color={C.ink}>Replace</Text></Frame>], 10),
      <Frame name="Detected" w="fill" flex="col" gap={7} p={12} rounded={12} bg="#FFFFFF8C" stroke="#0000000D" strokeWidth={0.5}>
        {kv('Detected', 'document · text + QR', true)}{kv('Page', 'A4 · 210 × 297 mm')}{kv('Content', '186 × 177 mm')}{kv('Scale to paper', '26 %')}
      </Frame>]),
    sec('Fit', [seg('Fit', ['Content width', 'Full page', 'Strips'], 0), toggle('Rotate 90°', false, '2.1× larger text, prints 4× longer')]),
    sec('Render', [seg('Render', ['Threshold', 'Dither', 'Auto'], 0), slider('Threshold', '150', 0.59), toggle('Boost small text', true, 'Thickens strokes under 8 dots')]),
    note('alert-triangle', C.orange, '#FF9F0A1F', '2 labels end up 6 dots tall and may fade (DATA, FILA). Strips or Rotate 90° make them readable.')
  ])}
  {printBar('Feed 3 lines')}
</Frame>
