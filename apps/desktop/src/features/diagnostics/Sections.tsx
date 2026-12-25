import { useState, type ReactNode } from 'react'
import { openDiagnosticsFolder } from './api'
import { graphPaths, metrics, type Sample, type Snapshot, type LocalInfo } from './model'
import type { SystemInfo } from './useDiagnostics'

type Row = readonly [string, ReactNode]
type Props = { current: Snapshot; local: LocalInfo }
const fmt = new Intl.NumberFormat('en', { maximumFractionDigits: 2 })
const number = (n: number) => fmt.format(n)
const enabled = (b: boolean | null) => (b === null ? 'unknown' : b ? 'on' : 'off')
function rate(n: number | null) {
  if (n === null) return 'Waiting for samples'
  return n >= 1e6 ? number(n / 1e6) + ' Mbps' : number(n / 1000) + ' kbps'
}
function bytes(n: number | null) {
  if (n === null) return 'Unavailable · Size could not be read'
  const i = n === 0 ? 0 : Math.min(4, Math.floor(Math.log(n) / Math.log(1024)))
  return number(n / 1024 ** i) + ' ' + ['B', 'KiB', 'MiB', 'GiB', 'TiB'][i]
}
export function Group({
  title,
  rows,
  action,
}: {
  title: string
  rows: readonly Row[]
  action?: ReactNode
}) {
  return (
    <section className="diagnostic-group">
      <header>
        <h3>{title}</h3>
        {action}
      </header>
      <dl>
        {rows.map(([k, v], i) => (
          <div key={k + i}>
            <dt>{k}</dt>
            <dd>{v}</dd>
          </div>
        ))}
      </dl>
    </section>
  )
}

export function Overview({ samples, build }: { samples: Sample[]; build: SystemInfo['build'] }) {
  const { snapshot: s, at } = samples[samples.length - 1]!
  const seconds = s.app.uptimeSeconds
  return (
    <>
      <div className="diagnostic-graphs">
        {metrics.map(({ name, unit, read }, i) => {
          const value = read(s)
          const { paths } = graphPaths(samples, read, at)
          return (
            <figure key={name}>
              <figcaption>{name}</figcaption>
              <strong>{value === null ? 'Unavailable' : number(value) + ' ' + unit}</strong>
              {value === null ? (
                <p>
                  {i === 0
                    ? s.connection
                      ? 'Waiting for transport'
                      : 'No server connected'
                    : s.voice
                      ? 'No speaker samples'
                      : 'Outside voice'}
                </p>
              ) : (
                <svg aria-hidden="true" preserveAspectRatio="none" viewBox="0 0 600 100">
                  {paths.map((d, j) => (
                    <path key={j} d={d} vectorEffect="non-scaling-stroke" />
                  ))}
                </svg>
              )}
            </figure>
          )
        })}
      </div>
      <Group
        title="Application"
        rows={[
          [
            'Sideband',
            build
              ? [build.version, build.channel, build.commit, build.dirty ? 'Modified' : '']
                  .filter(Boolean)
                  .join(' · ')
              : 'Build identity unavailable',
          ],
          ['System', s.app.os + ' · ' + s.app.arch],
          [
            'Uptime',
            [
              Math.floor(seconds / 3600) + ' h',
              (Math.floor(seconds / 60) % 60) + ' min',
              (seconds % 60) + ' s',
            ].join(' '),
          ],
        ]}
      />
      <Group
        title="Session"
        rows={[
          [
            'Connection',
            s.connection ? s.connection.status + ' · Last 60 seconds' : 'No server connected',
          ],
          [
            'Screen sharing',
            s.sending || s.watching.length
              ? 'Sending ' + Number(!!s.sending) + ' · Watching ' + s.watching.length
              : 'No active streams',
          ],
        ]}
      />
    </>
  )
}

export function Connection({ current: s, local }: Props) {
  const { connection: c, transport: t } = s
  if (!c) return <p>Unavailable · No server connected</p>
  return (
    <>
      <Group
        title={local.serverName || c.status}
        rows={[
          ['Host', local.host || 'Unavailable · Address unknown'],
          [
            'Transport',
            'QUIC · Protocol ' +
              c.protocolVersion +
              (t
                ? ' · RTT ' + number(t.rttMs) + ' ms · MTU ' + number(t.pathMtuBytes) + ' B'
                : ' · ' + c.status),
          ],
          [
            'Congestion window',
            t
              ? number(t.congestionWindowBytes) +
                ' B · ' +
                (t.maxDatagramBytes === null
                  ? 'Datagrams disabled'
                  : 'Max datagram ' + number(t.maxDatagramBytes) + ' B')
              : 'Waiting for transport',
          ],
          [
            'Reconnects',
            number(c.reconnects) + ' · ' + (c.lastDisconnect ?? 'No previous disconnect'),
          ],
        ]}
      />
      {t ? (
        <Group
          title="Traffic"
          rows={[
            [
              'Sent',
              number(t.sentDatagrams) +
                ' datagrams · ' +
                bytes(t.sentBytes) +
                ' · ' +
                rate(t.sendBps),
            ],
            [
              'Received',
              number(t.receivedDatagrams) +
                ' datagrams · ' +
                bytes(t.receivedBytes) +
                ' · ' +
                rate(t.receiveBps),
            ],
            [
              'Packet loss',
              number(t.lostPackets) +
                ' of ' +
                number(t.sentPackets) +
                ' outbound · ' +
                (t.peerLostPackets === null || t.peerSentPackets === null
                  ? s.unavailable.peerLoss
                  : number(t.peerLostPackets) + ' of ' + number(t.peerSentPackets) + ' inbound'),
            ],
            ['Migrations', 'Unavailable · ' + s.unavailable.migrations],
          ]}
        />
      ) : (
        <p>Traffic unavailable · Waiting for the network connection</p>
      )}
    </>
  )
}

export function Voice({ current: s, info }: { current: Snapshot; info: SystemInfo }) {
  const { voice: v, details: d } = s
  const { audio, input } = info
  function device(kind: 'input' | 'output') {
    if (!audio) return 'Device list unavailable'
    const id = audio.preferences[kind]
    return id
      ? (audio.devices.find((device) => device.id === id)?.name ?? 'Selected device unavailable')
      : 'System default'
  }
  const hz = (n: number | null) => (n === null ? 'rate unavailable' : number(n / 1000) + ' kHz')
  return (
    <>
      {v && d ? (
        <>
          <Group
            title={d.talkMode}
            rows={[
              [
                'Codec',
                [
                  d.codec,
                  rate(v.encoderBitrate),
                  d.frameMs === null ? 'Frame size unavailable' : d.frameMs + ' ms',
                  'FEC ' + enabled(d.encoderFec),
                ].join(' · '),
              ],
              [
                'Devices',
                [
                  d.backend || 'No backend reported',
                  'Input ' + hz(d.inputRateHz),
                  'Output ' + hz(d.outputRateHz),
                ].join(' · '),
              ],
              [
                'Input',
                [
                  number(d.inputDbfs) + ' dBFS',
                  d.deafened
                    ? 'Deafened'
                    : d.muted
                      ? 'Muted'
                      : d.transmitting
                        ? 'Transmitting'
                        : 'Silent',
                  input?.running && !input.suspended ? 'Global input listening' : '',
                ]
                  .filter(Boolean)
                  .join(' · '),
              ],
              [
                'Processing',
                'Echo cancellation ' +
                  enabled(d.echoCancellation) +
                  ' · Noise suppression ' +
                  d.noiseSuppression +
                  ' · Gain ' +
                  enabled(d.gainControl),
              ],
              ['Audio buffers', v.underruns + ' underruns · ' + v.overruns + ' overruns'],
            ]}
          />
          <Group
            title="Speakers"
            rows={
              d.speakers.length
                ? d.speakers.map(
                    (p) =>
                      [
                        'Track ' + p.track,
                        p.jitterDelayMs +
                          ' ms buffer · ' +
                          p.lost +
                          ' lost · ' +
                          p.late +
                          ' late · ' +
                          p.plc +
                          ' concealed',
                      ] as const,
                  )
                : [['Tracks', 'No remote speaker samples']]
            }
          />
          <Group
            title="Processing"
            rows={[
              [
                'Software latency',
                number(v.processingLatencyMs) + ' ms · ' + v.processingOverBudget + ' over budget',
              ],
              ['Acoustic latency', s.unavailable.acousticLatency],
              ['Hardware buffer', s.unavailable.bufferSizes],
              ...d.processingStages.map(
                (p) =>
                  [
                    p.stage + ' · ' + p.backend,
                    number(p.lastMs) +
                      ' ms last · ' +
                      number(p.meanMs) +
                      ' ms mean · ' +
                      number(p.maxMs) +
                      ' ms peak · ' +
                      number(p.frames) +
                      ' frames',
                  ] as const,
              ),
            ]}
          />
        </>
      ) : (
        <p>
          Voice measurements unavailable · {v ? 'Waiting for the audio worker' : 'Outside voice'}
        </p>
      )}
      <Group
        title="Device selections and global input"
        rows={[
          ['Microphone', device('input')],
          ['Output', device('output')],
          [
            'Global input',
            input
              ? [
                  input.suspended ? 'Suspended' : input.running ? 'Listening' : 'Not listening',
                  input.backend,
                  input.permission,
                ]
                  .filter(Boolean)
                  .join(' · ')
              : 'Input status unavailable',
          ],
          ...(input?.events ?? []).map((event) => ['Input event', event] as const),
        ]}
      />
    </>
  )
}

export function Sharing({ current: s }: { current: Snapshot }) {
  const { sending: p, watching } = s
  return (
    <>
      {p ? (
        <Group
          title={'Sending · ' + p.source}
          rows={[
            [
              'Capture',
              p.width +
                ' × ' +
                p.height +
                ' · ' +
                number(p.fps) +
                ' FPS · ' +
                (p.encoder || 'Waiting for encoder'),
            ],
            [
              'Bitrate',
              rate(p.bitrate) +
                ' · Target ' +
                rate(p.targetBitrate) +
                ' · ' +
                p.viewers +
                ' viewers',
            ],
            ['Renditions', p.renditions || 'Waiting for encoder'],
          ]}
        />
      ) : (
        <p>Sending unavailable · No active share</p>
      )}
      {watching.length ? (
        <Group
          title="Watching"
          rows={watching.flatMap((v): Row[] => [
            [
              'Stream ' + v.track + ' / ' + (v.popped ? 'Pop-out' : 'Room'),
              [
                v.rendition === 0 ? 'Full' : 'Low',
                v.state,
                number(v.fps) + ' FPS',
                rate(v.bitrate),
              ].join(' · '),
            ],
            [
              'Playback',
              v.dropped +
                ' dropped · ' +
                v.decodeErrors +
                ' decode errors · ' +
                (v.skewMs === null
                  ? 'No audio clock'
                  : 'Audio skew ' + (v.skewMs > 0 ? '+' : '') + v.skewMs + ' ms'),
            ],
          ])}
        />
      ) : (
        <p>Watching unavailable · No streams open</p>
      )}
    </>
  )
}

export function Storage({ current: s, local }: Props) {
  const [error, setError] = useState('')
  const { storage: data } = s
  function folder(key: 'cache' | 'data' | 'logs') {
    return (
      local[key] && (
        <button
          onClick={() => {
            setError('')
            void openDiagnosticsFolder(key).catch(() =>
              setError('The ' + key + ' folder is unavailable.'),
            )
          }}
        >
          Open folder
        </button>
      )
    )
  }
  if (!data.ready) return <p>Measuring storage…</p>
  return (
    <>
      {error && <p role="alert">{error}</p>}
      <Group
        title="Device data"
        action={folder('data')}
        rows={[
          ['App data', [bytes(data.dataBytes), local.data].filter(Boolean).join(' · ')],
          [
            'Database',
            data.databaseBytes === null
              ? 'Unavailable · ' + s.unavailable.database
              : bytes(data.databaseBytes),
          ],
        ]}
      />
      <Group
        title="Cache"
        action={folder('cache')}
        rows={[
          ['Total', [bytes(data.cacheBytes), local.cache].filter(Boolean).join(' · ')],
          ...data.serverBytes.map(
            (size, i) =>
              [
                local.serverNames[i] ?? 'Server ' + (i + 1),
                bytes(size) + ' · Emoji cache',
              ] as const,
          ),
          [
            'Attachments',
            data.attachmentBytes === null
              ? 'Unavailable · ' + s.unavailable.attachments
              : bytes(data.attachmentBytes),
          ],
        ]}
      />
      <Group
        title="Logs"
        action={data.logBytes !== null && folder('logs')}
        rows={[
          [
            'Location',
            [
              data.logBytes === null ? 'Unavailable · ' + s.unavailable.logs : bytes(data.logBytes),
              local.logs,
            ]
              .filter(Boolean)
              .join(' · '),
          ],
          ...(data.logBytes === null
            ? []
            : [
                [
                  'History',
                  'Events and readings from the last 12 hours. Stays on this computer.',
                ] as const,
              ]),
        ]}
      />
    </>
  )
}
