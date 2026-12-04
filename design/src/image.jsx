
const thumb = (name, t, k) => <Frame name={name} flex="col" gap={6}><Frame name="Card" w={112} h={92} rounded={10} bg="#FFFFFF" shadow="0 4 12 #00000014" p={6}><Rectangle name={'Thumb ' + name} w={100} h={80} fills={img(k, 'FIT')} /></Frame><Text size={11} color={C.sec}>{t}</Text></Frame>
return <Frame name="Print Studio — Image" w={W} h={H} rounded={0} overflow="hidden" bg="#F2F2F7">
  {wallpaper()}
  {/* ----- content layer ----- */}
  {header(400, 102, 'sunset.jpg', 'Crop 1064 × 861 px  →  384 × 311 dots')}
  <Frame name="Source stage" x={400} y={136} w={740} h={555} rounded={18} overflow="hidden" shadow="0 12 32 #00000024">
    <Rectangle name="Source image" x={0} y={0} w={740} h={555} fills={img("source")} />
    <Rectangle name="Dim top" x={0} y={0} w={740} h={56} bg="#00000073" />
    <Rectangle name="Dim bottom" x={0} y={511} w={740} h={44} bg="#00000073" />
    <Rectangle name="Dim left" x={0} y={56} w={89} h={455} bg="#00000073" />
    <Rectangle name="Dim right" x={651} y={56} w={89} h={455} bg="#00000073" />
    <Frame name="Crop box" x={89} y={56} w={562} h={455} stroke="#FFFFFF" strokeWidth={1.5}>
      <Rectangle name="Third v1" x={187} y={0} w={1} h={455} bg="#FFFFFF66" /><Rectangle name="Third v2" x={374} y={0} w={1} h={455} bg="#FFFFFF66" />
      <Rectangle name="Third h1" x={0} y={151} w={562} h={1} bg="#FFFFFF66" /><Rectangle name="Third h2" x={0} y={303} w={562} h={1} bg="#FFFFFF66" />
      <Rectangle name="TL h" x={-3} y={-3} w={26} h={5} bg="#FFFFFF" /><Rectangle name="TL v" x={-3} y={-3} w={5} h={26} bg="#FFFFFF" />
      <Rectangle name="TR h" x={539} y={-3} w={26} h={5} bg="#FFFFFF" /><Rectangle name="TR v" x={560} y={-3} w={5} h={26} bg="#FFFFFF" />
      <Rectangle name="BL h" x={-3} y={453} w={26} h={5} bg="#FFFFFF" /><Rectangle name="BL v" x={-3} y={432} w={5} h={26} bg="#FFFFFF" />
      <Rectangle name="BR h" x={539} y={453} w={26} h={5} bg="#FFFFFF" /><Rectangle name="BR v" x={560} y={432} w={5} h={26} bg="#FFFFFF" />
      <Frame name="Width lock" x={196} y={-34} h={24} px={10} rounded={12} bg="#0A84FF" flex="row" items="center" gap={5}><Icon name="lucide:lock" size={11} color="#FFFFFF" /><Text size={11} font={MONO} weight={500} color="#FFFFFF">384 dots wide</Text></Frame>
    </Frame>
  </Frame>
  <Frame name="Stage tools" x={555} y={708} h={48} flex="row" items="center" gap={2} px={8} rounded={24} effects={GL} bg="#FFFFFF59">
    {ibtn('rotate-ccw', 'Rotate left')}{ibtn('rotate-cw', 'Rotate right')}{ibtn('flip-horizontal-2', 'Flip')}{ibtn('crop', 'Crop')}
    <Rectangle name="Divider" w={1} h={22} bg={C.line} />
    {ibtn('zoom-out', 'Zoom out')}<Text size={13} font={MONO} color={C.ink}>53%</Text>{ibtn('zoom-in', 'Zoom in')}
    <Rectangle name="Divider" w={1} h={22} bg={C.line} />
    <Frame name="Compare" h={36} px={12} rounded={18} flex="row" items="center" gap={6}><Icon name="lucide:split-square-horizontal" size={16} color={C.ink} /><Text size={13} color={C.ink}>Compare</Text></Frame>
  </Frame>
  <Frame name="Recent" x={400} y={800} w={740} flex="col" gap={12}>
    <Frame w="fill" flex="row" justify="between" items="baseline"><Text size={15} weight={600} color={C.ink}>Recent prints</Text><Text size={12} weight={500} color={C.blue}>Show all</Text></Frame>
    <Frame name="Strip" w="fill" flex="row" gap={14}>{thumb('r1', 'Today 21:40', 'pImage')}{thumb('r2', 'Today 21:12', 'pText')}{thumb('r3', 'Today 20:57', 'pFile')}{thumb('r4', 'Yesterday', 'pText')}{thumb('r5', 'Yesterday', 'pImage')}</Frame>
  </Frame>
  {previewColumn(311, 'pImage', [['Size', '384 × 311'], ['Length', '38.9 mm'], ['Print time', '≈ 1.8 s'], ['Data', '15.0 KB']])}
  {/* ----- glass layer ----- */}
  {topbar(0)}
  {inspector([
    sec('Source', [
      row('File', [<Rectangle name="Source thumb" w={56} h={42} rounded={8} fills={img("source")} />,
        <Frame name="Meta" grow={1} flex="col" gap={2}><Text size={14} weight={600} color={C.ink}>sunset.jpg</Text><Text size={11} font={MONO} color={C.sec}>JPEG · 1400×1050 · 412 KB</Text></Frame>,
        <Frame name="Replace" h={28} px={12} rounded={14} bg={C.fill} flex="row" items="center"><Text size={12} weight={500} color={C.ink}>Replace</Text></Frame>], 10),
      note('sparkles', C.blue, '#0A84FF14', 'Photo detected — fitted to the 384-dot line and dithered. Drop a new image anywhere to replace.')
    ]),
    sec('Crop', [seg('Aspect', ['Free', '1:1', '4:3', '3:2', 'Strip'], 0),
      row('XY', [field('X', '168', 'px'), field('Y', '105', 'px')]), row('WH', [field('W', '1064', 'px'), field('H', '861', 'px')])], 'Reset'),
    sec('Size on paper', [seg('Fit', ['Fit width', 'Original', 'Custom'], 0),
      row('Size', [field('Width', '48', 'mm'), field('Height', '38.9', 'mm')])]),
    sec('Adjust', [slider('Brightness', '+5', 0.52), slider('Contrast', '+25', 0.62), slider('Gamma', '1.00', 0.5), slider('Sharpen', '0.3', 0.3)], 'Auto'),
    sec('Dithering', [seg('Dither', ['Floyd–S.', 'Atkinson', 'Threshold', 'Halftone'], 0),
      toggle('Invert', false), toggle('Rotate 90°', false, 'Print wide images as a long banner')])
  ])}
  {printBar('Feed 3 lines')}
</Frame>
