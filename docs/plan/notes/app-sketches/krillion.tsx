// A design sketch. The "sideband" SDK does not exist yet. See ../app-platform-sketches.md
import { any, app, Box, every, Form, list, many, number, Person, Picture, roundEnds, Scene, submitted, Table, Tabs, text, useState, wordsIn, type Line } from 'sideband'
// The daily dive. Sideband has no feature made for it.
const dive = { dive: number(), score: number({ min: 0, max: 700 }), rounds: many({ prompt: text(), answer: text(), points: number({ min: 0, max: 100 }) }, { max: 7 }) }
type Dive = ReturnType<typeof readDive>
const color = (points: number) => (points >= 100 ? '#ff7ac6' : points >= 85 ? '#ffd166' : points >= 30 ? '#4ecdc4' : '#8d99ae')

/** Turns the text Sideband found in the two screenshots into a dive. */
function readDive(images: Line[][]) {
  const [result = [], answers = []] = [
    images.find((lines) => lines.some((l) => /DIVE #\d+/.test(l.text))),
    images.find((lines) => lines.some((l) => /other players/.test(l.text))),
  ];
  const prompts = answers.filter((l) => /^NAME /.test(l.text));
  const rounds = prompts.map((prompt, i) => {
    const end = prompts[i + 1]?.y ?? 1;
    const inside = answers.filter((l) => l.y > prompt.y && l.y < end);
    const answer = inside.find(
      (l) => Math.abs(l.x - prompt.x) < 0.03 && !/other players/.test(l.text),
    );
    const points = inside.find((l) => l.x > 0.8 && /^\d+/.test(l.text));
    return {
      prompt: prompt.text,
      answer: answer?.text ?? "",
      points: parseInt(points?.text ?? "0", 10),
    };
  });
  return {
    dive: Number(
      result.map((l) => /DIVE #(\d+)/.exec(l.text)?.[1]).find(Boolean),
    ),
    score: Number(result.find((l) => /^\d{1,3}$/.test(l.text))?.text),
    rounds,
  };
}

export { readDive }

app({
  name: 'Krillion',
  round: every({ day: '00:00' }),
  data: { dives: list(dive, { add: 'anyone', perMember: 1, see: { owner: true, everyone: any(submitted('dives'), roundEnds()) }, shows: 'count', closes: roundEnds(), lasts: 'round' }) },
  line: ({ dives, members }) => `${dives.count} of ${members.length} dived`,
  on: [{ when: roundEnds(), post: 'Today’s dive is open' }],
  room: ({ dives, keep }) => {
    const [found, setFound] = useState<Dive | undefined>(undefined)
    if (dives.mine.length === 0)
      return found ? <Form ask={dive} starts={found} send="Share dive" does={(d) => keep.add('dives', d)} /> : <Form ask={{ pictures: wordsIn() }} send="Read" does={({ pictures }) => setFound(readDive(pictures))} />
    const floor = Math.max(1000, ...dives.all.map((d) => d.score * 10 + 500))
    return (
      <Tabs>
        {{
          Depth: (
            <Scene title="Today" says={dives.all.map((d) => `${d.owner?.name}, ${d.score * 10} metres`).join('. ')} x={[0, 1000]} y={[0, floor]}>
              <Picture src="sea.svg" w={1000} h={floor} />
              {dives.all.map((d, i) => {
                let deep = 0
                return [...d.rounds.map((r, n) => { const y = deep; deep += r.points * 10; return <Box key={`${d.id}${n}`} x={100 + i * 150} y={y} w={6} h={r.points * 10} fill={color(r.points)} says={`${r.answer || 'No answer'}, ${r.points} points`} /> }), d.owner && <Person key={d.id} member={d.owner} name x={100 + i * 150} y={d.score * 10} moves="travel" />]
              })}
            </Scene>
          ),
          Catch: <Table heads={['', ...dives.all.map((d) => d.owner?.name)]} rows={(dives.all[0]?.rounds ?? []).map((r, i) => [r.prompt, ...dives.all.map((d) => `${d.rounds[i]?.answer || 'No answer'} · ${d.rounds[i]?.points}`)])} />,
        }}
      </Tabs>
    )
  },
})
