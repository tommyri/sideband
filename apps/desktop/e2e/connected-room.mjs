// Playwright runs this function inside each fresh page, in place of the native bridge.
export function connectRoom(options) {
  const {
    roomName,
    // Sideband always has a profile once it is past first launch.
    profileName = options?.firstJoin ? null : 'Jules',
    connectedIdentity = {
      username: 'jules',
      displayName: 'Jules',
      profileId: options?.profileName ? 'primary' : null,
    },
    secondaryProfile = null,
    firstJoin = false,
    talkingMode = 'ptt',
    registrationMode = 'open',
    extraServers = 0,
    secondIdentity = null,
    categoryName,
    managedRooms = [],
    privateRooms = [],
    members = [],
    startInVoice = true,
    savedProfile = false,
    canCreateInvites = true,
    permissions = {},
    port = 443,
    httpsPort = port,
    serverName = firstJoin ? 'Friday Games' : 'Night Shift',
    serverHost = firstJoin ? 'fridaygames.example' : 'nightshift.example',
    selfSigned = false,
    linkPreview = null,
    sendDelay = 0,
    // Extra voice rooms ({ id, name, canJoin }) and other members' seats
    // ({ userId, channelId }), for dragging members between rooms.
    extraRooms = [],
    occupants = [],
    // A server error message the next move fails with.
    refuseMove = null,
  } = typeof options === 'string' ? { roomName: options } : options
  let profile =
    JSON.parse(localStorage.getItem('test-profile')) ??
    (profileName ? { name: profileName, photo: null } : null)
  let audioPreferences = { version: 1, mode: talkingMode, binding: 'Space' }
  let inVoice = startInVoice
  let voiceRoom = 'voice'
  let trusted = !selfSigned
  let joined = !firstJoin
  let callbackId = 0
  let ready = true
  let muted = false
  const callbacks = new Map()
  const listeners = new Map()
  const emit = (event, payload) => {
    for (const [id, name] of listeners) {
      if (name === event) callbacks.get(id)?.({ event, id, payload })
    }
  }
  const server = {
    id: 'night',
    label: serverName,
    host: serverHost,
    port,
    httpsPort,
    profileUsername: savedProfile ? 'jules' : undefined,
    status: { kind: savedProfile ? 'disconnected' : 'connected' },
    unread: 0,
  }
  const channel = {
    parentId: null,
    profile: 'voice',
    unread: false,
    mentions: 0,
    canJoin: true,
    canSpeak: true,
    userLimit: null,
  }
  const channels = [
    { ...channel, id: 'general', name: 'general', kind: 2 },
    { ...channel, id: 'voice', name: roomName, kind: 3 },
    ...extraRooms.map((room) => ({ ...channel, kind: 3, ...room })),
  ]
  const seats = occupants.map((seat) => ({ ...seat }))
  let refusal = refuseMove
  window.memberActions = []
  for (const room of channels) room.canManageRoom = managedRooms.includes(room.id)
  for (const room of channels) room.inviteOnly = privateRooms.includes(room.id)
  const roomInvites = new Map()
  const roomGrants = new Map()
  const roomRules = new Map()
  const changed = () =>
    emit('ss://event', { serverId: server.id, event: { kind: 'channelsChanged' } })
  const hidden = new Set()
  window.setRoomAccess = (id, granted) => {
    if (granted) hidden.delete(id)
    else {
      hidden.add(id)
      if (id === 'voice') inVoice = false
    }
    changed()
  }
  window.revokeRoom = (id) => {
    channels.find((room) => room.id === id).canManageRoom = false
    changed()
  }
  if (categoryName) {
    for (const row of channels) row.parentId = 'category'
    channels.unshift({ ...channel, id: 'category', name: categoryName, kind: 1 })
  }
  const message = {
    id: '01',
    content: 'Who can bring a recorder?',
    channelId: 'general',
    authorId: 'mina',
    username: 'mina',
    authorName: 'Mina',
    createdAt: Date.now(),
    editedAt: null,
    deleted: false,
    replyTo: null,
    attachmentCount: 0,
    attachments: [],
    previews: [],
  }
  const messages = [
    message,
    {
      ...message,
      id: '02',
      authorId: 'owen',
      authorName: 'Owen',
      username: 'owen',
      content: 'I can bring the spare batteries.',
      previews: linkPreview ? [linkPreview] : [],
    },
  ]
  let replyOriginal = 'visible'
  function messagesChanged() {
    emit('ss://event', {
      serverId: server.id,
      event: { kind: 'messagesChanged', channel: 'general' },
    })
  }
  window.setReplyOriginal = (state) => {
    replyOriginal = state
    messagesChanged()
  }
  window.setFireCount = (count) => {
    message.reactions = count ? [{ emoji: '🔥', key: '🔥', count, me: count === 2 }] : []
    message.reactionsRevision = (message.reactionsRevision ?? 0) + 1
    messagesChanged()
  }
  window.compactCall = { messagesSent: [], leaves: 0 }
  window.roomConnection = (kind, voice) => {
    ready = voice === 'seated'
    inVoice = voice !== 'ended'
    server.status = kind === 'reconnecting' ? { kind, attempt: 1, delayMs: 1000 } : { kind }
    emit('ss://event', {
      serverId: server.id,
      event: { kind: 'connection', status: server.status },
    })
  }
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
    unregisterListener(_event, id) {
      listeners.delete(id)
    },
  }
  window.__TAURI_INTERNALS__ = {
    transformCallback: (callback) => {
      callbacks.set(++callbackId, callback)
      return callbackId
    },
    invoke: async (command, args) => {
      switch (command) {
        case 'server_profile_choices':
          return {
            profiles: [
              ...(profile
                ? [{ ...profile, id: 'primary', username: secondaryProfile ? 'riska' : null }]
                : []),
              ...(secondaryProfile ? [secondaryProfile] : []),
            ],
            defaultId: server.profileSelection?.defaultId ?? null,
            revision: 'initial',
            conflict: false,
            unavailable: false,
            unavailableName: null,
          }
        case 'set_server_default':
          server.profileSelection = { defaultId: args.profileId, revision: 'changed' }
          server.profileUsername =
            args.profileId === 'primary' ? 'riska' : secondaryProfile?.username
          return
        case 'notification_preferences':
          return { desktop: false, previews: false, dnd: false, mutedServers: [], channels: {} }
        case 'get_local_profile':
          return profile?.name ?? null
        case 'get_profile_details':
          if (!args?.profileId || args.profileId === 'primary') return profile
          return args.profileId === secondaryProfile?.id ? secondaryProfile : null
        case 'edit_local_profile':
          profile = { name: args.name, photo: args.photo }
          localStorage.setItem('test-profile', JSON.stringify(profile))
          return profile
        case 'plugin:event|listen':
          listeners.set(args.handler, args.event)
          return args.handler
        case 'approve_fingerprint':
          trusted = true
          return
        case 'probe_server':
          window.probeRequest = args.input
          return {
            name: server.label,
            registrationMode,
            hasPublicIcon: false,
            capabilities: ['profileSignIn'],
            trusted,
            publicCertificate: !selfSigned,
            fingerprint: 'ab'.repeat(32),
          }
        case 'connect':
          joined = true
          window.signInRequest = args.input
          server.status = { kind: 'connected' }
          return { serverId: server.id, label: server.label, status: server.status }
        case 'get_snapshot':
          if (!joined) return { servers: [] }
          return {
            servers: [
              server,
              ...Array.from({ length: extraServers }, (_, i) => ({
                ...server,
                id: `server-${i}`,
                label: `Server ${i}`,
                status: { kind: i === 0 && secondIdentity ? 'connected' : 'disconnected' },
              })),
            ],
          }
        case 'get_server_view':
          return {
            ownUserId: 'jules',
            ownIdentity: args.serverId === 'server-0' ? secondIdentity : connectedIdentity,
            channels: channels.filter((room) => !hidden.has(room.id)),
            directMessages: [],
            moreDirectMessages: false,
            members,
            participants: [
              ...(inVoice
                ? [
                    {
                      userId: 'jules',
                      connectionId: 'local',
                      channelId: voiceRoom,
                      muted: false,
                      deafened: false,
                      serverMuted: false,
                    },
                  ]
                : []),
              ...seats.map((seat) => ({
                connectionId: `seat-${seat.userId}`,
                muted: false,
                deafened: false,
                serverMuted: false,
                ...seat,
              })),
            ],
            canModerateMembers: false,
            canManageServer: false,
            canManageChannels: false,
            canManageRoles: false,
            canManageWebhooks: false,
            canViewAuditLog: false,
            canCreateInvites,
            canManageInvites: false,
            ...permissions,
            activeVoice: inVoice
              ? { serverId: server.id, channelId: voiceRoom, muted, deafened: false, ready }
              : null,
          }
        case 'create_channel': {
          const { name, parentId, kind, inviteOnly } = args.input
          if (!permissions.canManageChannels && !permissions.canCreateChannels)
            throw new Error('Permission denied.')
          const id = `created-${channels.length}`
          channels.push({ ...channel, id, name, parentId, kind, inviteOnly, canManageRoom: true })
          return id
        }
        case 'room_settings_snapshot': {
          const room = channels.find((room) => room.id === args.channel)
          if (!room?.canManageRoom) throw new Error('You no longer manage this room.')
          return {
            channel: { ...room, topic: room.topic ?? '', profile: 1, bitrate: null },
            roles: [['all', '@everyone']],
            profiles: [
              { id: 1, name: 'Voice', minBitrate: 16000, maxBitrate: 96000, defaultBitrate: 32000 },
            ],
          }
        }
        case 'role_overrides':
          return roomRules.get(args.channel) ?? []
        case 'role_admin_action':
          roomRules.set(args.action.channel, [
            { roleId: args.action.role, allow: args.action.allow, deny: args.action.deny },
          ])
          return
        case 'room_access':
          return { invited: roomInvites.get(args.channel) ?? [], administrators: ['jules'] }
        case 'room_admins':
          return roomGrants.get(args.channel) ?? []
        case 'channel_admin_action': {
          const { channel: id, kind, user, appointed, fields } = args.action
          const index = channels.findIndex((room) => room.id === id)
          if (!channels[index]?.canManageRoom) throw new Error('Permission denied.')
          if (kind === 'setInvitation') {
            const next = new Set(roomInvites.get(id))
            if (args.action.invited) next.add(user)
            else next.delete(user)
            roomInvites.set(id, [...next])
          } else if (kind === 'setAdmin') {
            const next = new Set(roomGrants.get(id))
            if (appointed) next.add(user)
            else next.delete(user)
            roomGrants.set(id, [...next])
          } else if (kind === 'delete') channels.splice(index, 1)
          else Object.assign(channels[index], fields)
          changed()
          return
        }
        case 'role_admin_snapshot':
          return {
            roles: [],
            members: [],
            manageRoles: !!permissions.canManageRoles,
            manageChannels: !!permissions.canManageChannels,
            supportsV2: true,
            createPosition: null,
          }
        case 'get_moderation_page':
          return { members: [], bans: [], nextCursor: null, canBan: false }
        case 'audit_page':
        case 'invite_page':
          return []
        case 'create_server_invite':
          return {
            id: 'test-invite',
            code: 'night-shift-test',
            expiresAt: Date.UTC(2026, 10, 26, 18),
          }
        case 'message_context':
          if (args.messageId === message.id && ['missing', 'deleted'].includes(replyOriginal))
            throw { code: 'not_found', message: 'The message is unavailable.' }
          return
        case 'chat_snapshot':
          return {
            reactions: !!message.reactions,
            canReact: !!message.reactions,
            messages: messages.flatMap((row) => {
              if (row.id !== message.id || replyOriginal === 'visible') return [row]
              if (replyOriginal === 'deleted') return [{ ...row, content: '', deleted: true }]
              return []
            }),
            ownUserId: 'jules',
            lastRead: '02',
            canSend: true,
            canAttach: true,
            canManage: false,
            start: true,
            latest: true,
          }
        case 'load_history':
          return []
        case 'screen_snapshot':
          return { canShare: true, tracks: [], share: null, watching: [] }
        case 'audio_environment':
          return {
            preferences: audioPreferences,
            devices: [
              { id: 'mic', name: 'Test microphone', input: true, output: false, inputChannels: 1 },
            ],
            defaultInput: 'mic',
            apple: false,
            mouse: false,
            systemBinding: false,
            permission: null,
            microphone: 'Granted',
            limitations: [],
            rnnoise: true,
            sonora: false,
          }
        case 'save_audio':
          audioPreferences = args.preferences
          return
        case 'audio_level':
          return -40
        case 'send_message':
          if (sendDelay) await new Promise((resolve) => setTimeout(resolve, sendDelay))
          window.compactCall.messagesSent.push(args.input)
          messages.push({
            ...message,
            id: '03',
            authorId: 'jules',
            authorName: 'Jules',
            username: 'jules',
            content: args.input.content,
            replyTo: args.input.replyTo,
          })
          return '03'
        case 'voice_control':
          if (args.action === 'mute') muted = args.enabled
          return
        case 'member_action': {
          window.memberActions.push(args.input)
          if (args.input.action !== 'move') return null
          if (refusal) {
            const message = refusal
            refusal = null
            throw { code: 'server_2', message, detail: null, fingerprint: null }
          }
          const seat = seats.find((s) => s.userId === args.input.userId)
          if (seat) seat.channelId = args.input.channelId
          return null
        }
        case 'join_voice':
          window.rejoinRequest = args
          voiceRoom = args.channelId
          inVoice = true
          ready = true
          muted = args.startMuted ?? false
          return
        case 'leave_voice':
          inVoice = false
          window.compactCall.leaves++
          return
        default:
          return null
      }
    },
  }
}
