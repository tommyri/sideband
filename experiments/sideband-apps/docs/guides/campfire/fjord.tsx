import { Box, Circle, Path } from 'sideband'

const pine = (x: number, y: number, s: number) =>
  [0, 1, 2].map((i) => {
    const top = y - s * (2.6 - i * 0.7), low = y - s * (1.5 - i * 0.7), wide = s * (0.42 + i * 0.16)
    return `M${x} ${top} L${x + wide} ${low} L${x - wide} ${low}Z`
  }).join('')

const MOUNTAINS = 'M0 440 L86 350 L150 392 L262 296 L352 388 L430 342 L540 410 L646 318 L760 420 L760 480 L0 480Z'
const SNOW = 'M262 296 L304 339 L280 334 L262 350 L240 330 L222 332Z M646 318 L690 357 L664 350 L648 366 L624 346 L606 352Z M86 350 L112 367 L92 372 L72 366Z'

/**
 * The sky, the mountains and the shore, for a scene that is 760 by 860. It goes on
 * far past both sides, because a window can be much wider than the scene.
 */
export const Fjord = () => [
  Array.from({ length: 120 }, (_, i) => <Circle key={`star${i}`} x={((i * 211 + 37) % 2280) - 760} y={(i * 97 + 11) % 330} r={1 + (i % 3) * 0.6} fill="#fff" fade={0.6} />),
  <Path key="aurora" d="M-1000 130 C-640 210 -200 110 -10 150 C150 60 290 230 450 160 C590 100 680 170 770 70 C940 0 1320 130 1760 50 L1760 120 C1320 210 940 80 770 150 C690 250 590 180 470 236 C310 306 160 150 -10 250 C-200 220 -640 300 -1000 210Z" fill="#00b79c" fade={0.5} />,
  <Path key="aurora2" d="M-1000 40 C-640 -30 -200 100 -10 60 C170 -10 330 130 500 60 C620 12 700 60 770 0 C1000 -60 1400 60 1760 10 L1760 60 C1400 110 1000 10 770 40 C700 112 620 60 510 108 C330 182 160 40 -10 120 C-200 150 -640 20 -1000 90Z" fill="#86dac3" fade={0.36} />,
  [-760, 0, 760].map((x) => [
    <Path key={`mountains${x}`} x={x} d={MOUNTAINS} fill="#1d4557" />,
    <Path key={`snow${x}`} x={x} d={SNOW} fill="#dde3da" fade={0.9} />,
  ]),
  <Path key="shore" d="M-1000 446 C-600 430 -300 460 0 452 C120 430 220 446 330 440 C480 432 620 446 760 430 C1000 424 1400 450 1760 440 V490 H-1000Z" fill="#0e2c39" />,
  <Box key="water" x={-1000} y={470} w={2760} h={170} fill="#12424f" />,
  <Path key="cabins" d="M148 446 L148 424 L168 410 L188 424 L188 446Z M560 440 L560 414 L584 398 L608 414 L608 440Z" fill="#9b3a34" />,
  <Path key="windows" d="M160 440 L160 428 L176 428 L176 440Z M574 433 L574 419 L594 419 L594 433Z" fill="#ffcf70" />,
  <Path key="rock" d="M-1000 620 C-600 640 -200 650 0 610 C110 552 250 572 380 566 C520 560 650 540 760 596 C960 650 1400 620 1760 630 V1400 H-1000Z" fill="#0a1a23" />,
  <Path key="pines" d={pine(46, 640, 92) + pine(112, 632, 64) + pine(716, 632, 96) + pine(654, 616, 58)} fill="#06121a" />,
]
