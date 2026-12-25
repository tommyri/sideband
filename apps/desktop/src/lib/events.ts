import { refreshProfileDetails } from '../features/profile/details'
import { receiveRoomMessage, type RoomMessage } from '../features/channels/roomMessages'
import { locateViewer, updateWatching, useStreams } from '../features/stream/store'
import { navigateMessage } from '../features/chat/navigation'
import { messageLink } from '../features/chat/rich-model'
import { receiveChatEvent } from '../features/chat/api'
import { receiveNotice } from './notices'
import { observe, record } from '../features/testing/report'
import { refreshShortcuts } from '../features/settings/shortcuts/store'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import type { AppEvent } from './bindings'
import { serversChanged, useAppStore } from '../store/app-store'
import { isTauri } from './tauri'
import {
  deviceRouteChanged,
  showDeviceNotice,
  voiceConnectionChanged,
  voiceMoved,
  scheduleVoiceRefresh,
  useVoiceStore,
} from '../features/voice/store'
import { deviceRouteText } from '../features/voice/api'
import type { SpeakingView } from './generated/SpeakingView'
import type { VoiceMove } from './generated/VoiceMove'
import type { ViewEvent } from './generated/ViewEvent'
import { revisions } from './view-revisions'
import { receiveViewEvent, recoverViews, watchSessions } from '../store/view-sync'

const handsFree = 'The microphone opened in low-quality hands-free mode.'

let subscription: Promise<UnlistenFn> | undefined

export function subscribeToClientEvents(): Promise<UnlistenFn> {
  if (!subscription) {
    subscription = isTauri()
      ? Promise.all([
          listen<{ server: string; channel: string; message: string }>(
            'ss://notification-activate',
            ({ payload }) => {
              try {
                navigateMessage(messageLink(payload.server, payload.channel, payload.message))
              } catch {
                /* Server was disconnected while activating. */
              }
            },
          ),
          watchSessions(),
          listen<RoomMessage>('ss://room-preview', ({ payload }) => receiveRoomMessage(payload)),
          listen('ss://picture-activity', () => {
            window.dispatchEvent(new Event('sideband-picture-activity'))
          }),
          listen<[string, number]>('ss://picture-scroll', ({ payload: [label, steps] }) => {
            const strip = document.querySelector<HTMLElement>(
              '.viewer-strip:has([data-picture="' + CSS.escape(label) + '"])',
            )
            if (strip) strip.scrollBy(0, (steps * strip.clientHeight) / 2)
          }),
          listen<[string, boolean]>('ss://picture-click', ({ payload: [label, double] }) => {
            const picture = document.querySelector<HTMLElement>(
              '[data-picture="' + CSS.escape(label) + '"]',
            )
            if (picture?.closest('.viewer-strip')) picture.click()
            else if (double) picture?.dispatchEvent(new MouseEvent('dblclick', { bubbles: true }))
          }),
          listen<[string, number]>('ss://viewer-return', ({ payload: [server, track] }) => {
            updateWatching(server, (views) =>
              views.map((v) => (v.track === track ? { ...v, popped: false } : v)),
            )
            useAppStore.getState().selectServer(server)
            locateViewer(server, track)
          }),
          listen<[string, string]>('ss://viewer-error', ({ payload: [label, message] }) => {
            useStreams.setState({ failure: { label, message } })
          }),
          listen<ViewEvent>('ss://view-change', ({ payload }) => receiveViewEvent(payload)),
          listen('ss://profile-defaults', () => {
            void refreshProfileDetails().catch(() => {})
            if (!useAppStore.getState().servers.some((server) => server.stamp)) serversChanged()
          }),
          listen<AppEvent>('ss://event', ({ payload }) => {
            const scoped = revisions.scoped(payload.serverId)
            if (!scoped && payload.event.kind === 'connection')
              voiceConnectionChanged(payload.serverId, payload.event.status.kind)
            receiveChatEvent(payload)
            receiveNotice(payload)
            observe(payload, useVoiceStore.getState().active?.serverId)
            useAppStore.getState().receiveEvent(payload)
            if (scoped && payload.event.kind === 'resynced') recoverViews(payload.serverId)
            if (payload.event.kind === 'voiceStats') {
              const stats = payload.event.stats
              useVoiceStore.setState((s) => ({ stats: { ...s.stats, [payload.serverId]: stats } }))
            }
            if (payload.event.kind === 'voiceDevice') {
              const device = payload.event.state
              if (device.kind === 'routes') {
                const open = device.capture !== 'missing' && device.playback !== 'missing'
                deviceRouteChanged(deviceRouteText(device.capture, device.playback))
                if (open && useVoiceStore.getState().deviceProblem === 'failed') showDeviceNotice()
              }
              if (device.kind === 'permissionDenied')
                showDeviceNotice(
                  'failed',
                  'Microphone access was denied. Allow it in system settings and rejoin voice.',
                )
              if (device.kind === 'unavailable') showDeviceNotice('failed', device.message)
              if (device.kind === 'silentInput')
                showDeviceNotice(
                  'silent',
                  'The microphone is sending silence. Check permission and your input device.',
                )
              if (device.kind === 'lowQualityInput') showDeviceNotice('handsFree', handsFree)
              if (device.kind === 'inputHeard' || device.kind === 'appleVoiceProcessing') {
                const { deviceProblem } = useVoiceStore.getState()
                const poor = device.kind === 'inputHeard' && device.low_quality
                if (poor && deviceProblem === 'silent') showDeviceNotice('handsFree', handsFree)
                else if (!poor && deviceProblem && deviceProblem !== 'failed') showDeviceNotice()
              }
            }
            if (
              !scoped &&
              [
                'connection',
                'channelsChanged',
                'membersChanged',
                'voiceChanged',
                'resynced',
                'readStatesChanged',
                'messagesChanged',
              ].includes(payload.event.kind)
            )
              scheduleVoiceRefresh(payload.serverId)
          }),
          listen('ss://shortcuts', () => {
            void refreshShortcuts().catch(() => {})
          }),
          listen<string>('ss://test-shortcut', ({ payload }) =>
            record('configured-shortcut', { action: payload }),
          ),
          listen<SpeakingView>('ss://speaking', ({ payload }) => {
            const voice = useVoiceStore.getState()
            const own = voice.views[payload.serverId]?.ownUserId
            if (voice.active?.serverId === payload.serverId && own) {
              const before = voice.speaking[payload.serverId]?.includes(own) ?? false
              const after = payload.userIds.includes(own)
              if (before !== after) record('local-transmit-indicator', { active: after })
            }
            useVoiceStore.setState((s) => ({
              speaking: { ...s.speaking, [payload.serverId]: payload.userIds },
            }))
          }),
          listen<string>('ss://toggle-sharing', ({ payload }) =>
            window.dispatchEvent(new CustomEvent('sideband-toggle-sharing', { detail: payload })),
          ),
          listen('ss://voice-session', () => {
            for (const server of useAppStore.getState().servers)
              if (!server.stamp && server.status.kind === 'connected')
                scheduleVoiceRefresh(server.id)
          }),
          listen<VoiceMove>('ss://voice-move', ({ payload }) => voiceMoved(payload)),
        ]).then((listeners) => () => listeners.forEach((stop) => stop()))
      : Promise.resolve(() => undefined)
  }
  return subscription
}
