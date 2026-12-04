
const MW = 393, MH = 852, PPW = 345, PS = 0.75
const mtab = (icon, t, on) => <Frame name={t} grow={1} h={54} rounded={27} flex="col" gap={2} justify="center" items="center" bg={on ? '#FFFFFFB3' : undefined}><Icon name={'lucide:' + icon} size={21} color={on ? C.blue : C.ink} /><Text size={10} weight={on ? 600 : 500} color={on ? C.blue : C.ink}>{t}</Text></Frame>
return <Frame name="Print Studio — Phone" w={MW} h={MH} rounded={48} overflow="hidden" bg="#F2F2F7">
  <Ellipse name="Blob blue" x={-140} y={-90} w={420} h={420} bg="#8EC5FF" blur={110} opacity={0.75} />
  <Ellipse name="Blob peach" x={180} y={260} w={360} h={380} bg="#FFC9A8" blur={110} opacity={0.65} />
  <Ellipse name="Blob lilac" x={-80} y={560} w={420} h={360} bg="#D7C2FF" blur={120} opacity={0.6} />
  <Frame name="Status bar" x={0} y={0} w={MW} h={54} flex="row" justify="between" items="center" px={34} pt={8}><Text size={16} weight={600} color={C.ink}>21:41</Text><Frame flex="row" gap={6} items="center"><Icon name="lucide:wifi" size={16} color={C.ink} /><Icon name="lucide:battery-full" size={20} color={C.ink} /></Frame></Frame>
  {/* content */}
  <Frame name="Paper" x={(MW - PPW) / 2} y={124} w={PPW} h={330}>
    <Frame name="Sheet" x={0} y={0} w={PPW} h={323} bg="#FFFFFF" shadow="0 10 30 #0000001F">
      <Rectangle name="Print image" x={(PPW - 384 * PS) / 2 - 2} y={14} w={384 * PS} h={Math.round(311 * PS)} bg="#DDD" />
      <Frame name="Dims" x={0} y={270} w={PPW} flex="row" justify="center"><Text size={11} font={MONO} color={C.ter}>384 × 311 dots · 38.9 mm · ≈ 1.8 s</Text></Frame>
    </Frame>
    <Vector name="Torn edge" x={0} y={323} w={PPW} h={7} d={tornPath(PPW)} bg="#FFFFFF" />
  </Frame>
  {/* glass layer */}
  <Frame name="Top" x={16} y={60} w={MW - 32} h={48} flex="row" justify="between" items="center">
    <Frame name="Source" w={48} h={48} rounded={24} effects={GL} bg="#FFFFFF59" p={6}><Rectangle name="Source thumb" w={36} h={36} rounded={18} bg="#667" /></Frame>
    <Frame name="Printer" h={48} px={16} rounded={24} effects={GL} bg="#FFFFFF59" flex="row" items="center" gap={8}><Frame w={9} h={9} rounded={5} bg={C.green} /><Text size={14} weight={600} color={C.ink}>MO-5812</Text><Text size={12} color={C.sec}>Ready</Text></Frame>
    <Frame name="More" w={48} h={48} rounded={24} effects={GL} bg="#FFFFFF59" flex="row" justify="center" items="center"><Icon name="lucide:sliders-horizontal" size={19} color={C.ink} /></Frame>
  </Frame>
  <Frame name="Adjust sheet" x={10} y={478} w={MW - 20} flex="col" gap={14} p={18} rounded={34} effects={GL} bg="#FFFFFF73">
    <Frame name="Grabber" w="fill" flex="row" justify="center"><Rectangle w={36} h={5} rounded={3} bg="#3C3C434D" /></Frame>
    {seg('Panel', ['Crop', 'Adjust', 'Dither'], 1)}
    {slider('Brightness', '+5', 0.52, 337)}{slider('Contrast', '+25', 0.62, 337)}
    {seg('Dither', ['Floyd–S.', 'Atkinson', 'Threshold'], 0)}
  </Frame>
  <Frame name="Tab bar" x={16} y={MH - 92} w={MW - 32 - 72} h={62} flex="row" items="center" p={4} gap={2} rounded={31} effects={GL} bg="#FFFFFF59">
    {mtab('image', 'Image', true)}{mtab('type', 'Text', false)}{mtab('file-up', 'File', false)}
  </Frame>
  <Frame name="Print button" x={MW - 16 - 62} y={MH - 92} w={62} h={62} rounded={31} bg={C.blue} flex="row" justify="center" items="center" shadow="0 8 20 #0A84FF66, inset 0 1 0 #FFFFFF4D"><Icon name="lucide:printer" size={24} color="#FFFFFF" /></Frame>
  <Rectangle name="Home indicator" x={(MW - 134) / 2} y={MH - 13} w={134} h={5} rounded={3} bg={C.ink} />
</Frame>
