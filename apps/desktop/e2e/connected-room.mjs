// Playwright runs this function inside each fresh page, in place of the native bridge.
export function connectRoom(options) {
  const {
    roomName,
    // Sideband always has a profile once it is past first launch.
    profileName = options?.firstJoin ? null : 'Jules',
    profileFailure = null,
    connectedIdentity = {
      username: 'jules',
      displayName: 'Jules',
      profileId: options?.profileName ? 'primary' : null,
    },
    secondaryProfile = null,
    firstJoin = false,
    talkingMode = 'ptt',
    talkKey = 'Space',
    migratedOpen = false,
    registrationMode = 'open',
    serverPasswordRequired = false,
    extraServers = 0,
    scopedViews = false,
    secondIdentity = null,
    categoryName,
    managedRooms = [],
    privateRooms = [],
    members: initialMembers = [],
    startInVoice = true,
    savedProfile = false,
    canCreateInvites = true,
    roomChat = true,
    roomId = 'voice',
    generalId = 'general',
    permissions = {},
    adminRoles = [],
    port = 443,
    httpsPort = port,
    serverName = firstJoin ? 'Friday Games' : 'Night Shift',
    serverHost = firstJoin ? 'fridaygames.example' : 'nightshift.example',
    selfSigned = false,
    installRevision = null,
    linkPreview = null,
    sendDelay = 0,
    // Extra voice rooms ({ id, name, canJoin }) and other members' seats
    // ({ userId, channelId }), for dragging members between rooms.
    extraRooms = [],
    occupants = [],
    // A server error message the next move fails with.
    refuseMove = null,
    // The start of `activity_snapshot`, and the game that is open.
    ownActivity = {},
    openGame = null,
    // What "Add a game" offers, as { program, name, file }.
    openPrograms = [],
    gameSince = Date.now() - 42 * 60_000,
    // What a damaged settings file reset, as { audio, shortcuts }.
    settingsReset = {},
    // Whether profiles still have to hear that stats are recorded.
    statsNotice = false,
    // The answers of `stats_page` by profile and period, see stats-fixture.mjs.
    statsPages = null,
    // Reviews by profile, and the period that Home offers. As in July.
    statsReviews = {},
    statsOffer = '2027-H1',
    // The ids pinned in #general, newest pin first, and whether Jules may change them.
    pinned = [],
    canManageMessages: mayManageMessages = false,
    // Shown in #general instead of the usual two, as [id, author, text, minutes ago].
    conversationRows = null,
  } = typeof options === 'string' ? { roomName: options } : options
  let profile =
    JSON.parse(localStorage.getItem('test-profile')) ??
    (profileName ? { name: profileName, photo: null } : null)
  let audioPreferences = {
    version: 1,
    mode: talkingMode,
    binding: options.legacyKey ?? '',
    releaseMs: 150,
  }
  const binding = (key) => (key ? { trigger: { key } } : null)
  let shortcuts = {
    ptt: binding(talkKey),
    mute: null,
    deafen: null,
    portal: false,
    allowEvdev: false,
  }
  const snapshot = () =>
    structuredClone({
      preferences: shortcuts,
      running: !!(shortcuts.ptt || shortcuts.mute || shortcuts.deafen || shortcuts.sharing),
      labels: [shortcuts.ptt, shortcuts.mute, shortcuts.deafen].map(
        (b) => b?.trigger.key ?? (b?.trigger.mouse ? 'Mouse 4' : 'Unassigned'),
      ),
      legacyPtt: audioPreferences.binding
        ? { binding: binding(audioPreferences.binding), label: audioPreferences.binding }
        : null,
      mouse: true,
      captureSupported: true,
      suspended: false,
      capturing: false,
      events: [],
      limitations: [],
    })
  const stats = {}
  const statsOf = (id) =>
    (stats[id] ??= {
      recording: true,
      notice: statsNotice,
      empty: !statsNotice && !statsPages,
      synced: false,
    })
  window.statsNotices = []
  window.statsReviewsSeen = []
  let capture
  window.finishCapture = (choice) => {
    capture?.(choice)
    capture = null
  }
  let openMicrophoneRemoved = migratedOpen
  let inVoice = startInVoice
  let voiceRoom = roomId
  let trusted = !selfSigned
  let joined = !firstJoin
  let callbackId = 0
  let ready = true
  let muted = false
  let deafened = false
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
    profileSelection:
      connectedIdentity?.profileId && !firstJoin
        ? {
            defaultId: null,
            revision: 'initial',
            memberships: [
              {
                profileId: connectedIdentity.profileId,
                userId: 'jules',
                name:
                  (connectedIdentity.profileId === 'primary' ? profile : secondaryProfile)?.name ??
                  connectedIdentity.displayName,
              },
            ],
          }
        : undefined,
    connectedProfileId: statsNotice || statsPages ? connectedIdentity.profileId : undefined,
    status: { kind: savedProfile ? 'disconnected' : 'connected' },
    unread: 0,
  }
  let sequence = 1
  let generation = 1
  const changes = new Map()
  const publish = (...keys) => {
    if (!scopedViews) return
    if (keys[0].kind === 'reset') {
      generation++
      sequence = 1
      changes.clear()
    } else sequence++
    for (const key of keys) changes.set(key.kind, sequence)
    emit('ss://view-change', { kind: 'server', stamp: stamp(...keys) })
  }
  const stamp = (...keys) =>
    scopedViews
      ? {
          serverId: server.id,
          accountId: 'jules',
          generation,
          sequence,
          views: keys.map((key) => ({ key, revision: changes.get(key.kind) ?? 1 })),
        }
      : undefined
  const conversation = { kind: 'conversation', channel: generalId }
  const channel = {
    slowModeSeconds: 0,
    parentId: null,
    profile: 'voice',
    unread: false,
    mentions: 0,
    canJoin: true,
    canSpeak: true,
    userLimit: null,
  }
  const channels = [
    { ...channel, id: generalId, name: 'general', kind: 2 },
    { ...channel, id: roomId, name: roomName, kind: 3, roomChat },
    ...extraRooms.map((room) => ({ ...channel, kind: 3, roomChat, ...room })),
  ]
  const orderedChannels = () => {
    const positions = new Map()
    return channels.map((c) => {
      const position = positions.get(c.parentId) ?? 0
      positions.set(c.parentId, position + 1)
      return { ...c, position }
    })
  }
  const seats = occupants.map((seat) => ({ ...seat }))
  let members = initialMembers
  window.replaceMembers = (projection) => {
    members = projection
    publish({ kind: 'members' })
  }
  // What the member shows, as the shell decides it. `openGame` is running.
  const activity = {
    custom: null,
    servers: [],
    findsGames: true,
    shareGames: false,
    game: null,
    hiddenGames: [],
    addedGames: [],
    recent: [],
    ...ownActivity,
  }
  const playing = () => {
    const name = activity.addedGames.at(-1)?.name ?? openGame
    return name && { name, since: gameSince }
  }
  const activityChanged = () => {
    const { shareGames, hiddenGames, custom, servers } = activity
    const open = playing()
    activity.game = shareGames && open && !hiddenGames.includes(open.name) ? open : null
    const shown = servers.includes(server.id)
    const game = shown && !custom ? activity.game : null
    members = members.map((member) =>
      member.id === 'jules'
        ? {
            ...member,
            activity: (shown && custom?.text) || (game?.name ?? ''),
            gameSince: game?.since,
          }
        : member,
    )
    publish({ kind: 'members' })
    emit('ss://event', { serverId: server.id, event: { kind: 'membersChanged' } })
    emit('ss://activity', null)
    return structuredClone(activity)
  }
  let refusal = refuseMove
  window.memberActions = []
  for (const room of channels) room.canManageRoom = managedRooms.includes(room.id)
  for (const room of channels) room.inviteOnly = privateRooms.includes(room.id)
  window.setPermissions = (values) => {
    Object.assign(permissions, values)
    publish({ kind: 'permissions' })
  }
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
      if (id === voiceRoom) inVoice = false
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
    channelId: generalId,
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
    ...(roomChat
      ? [
          {
            ...message,
            channelId: roomId,
            id: '01J123456789ABCDEFGHJKMNPR',
            content: 'Ready for soundcheck?',
          },
        ]
      : []),
    {
      ...message,
      id: '02',
      authorId: 'owen',
      authorName: 'Owen',
      username: 'owen',
      content: linkPreview
        ? 'I can bring the spare batteries. ' + linkPreview.url
        : 'I can bring the spare batteries.',
      previews: linkPreview ? [linkPreview] : [],
    },
  ]
  if (conversationRows)
    messages.splice(
      0,
      messages.length,
      ...conversationRows.map(([id, name, content, minutes, more = {}]) => ({
        ...message,
        id,
        content,
        authorName: name,
        username: name.toLowerCase(),
        authorId: name.toLowerCase(),
        createdAt: Date.now() - minutes * 60_000,
        ...more,
      })),
    )
  let canManageMessages = mayManageMessages
  let pins = pinned.map((id) => ({ id, by: 'Jules' }))
  const pinsChanged = () => {
    for (const row of messages)
      row.pinned = pins.some((pin) => pin.id === row.id && row.channelId === generalId)
    messagesChanged()
    emit('ss://event', {
      serverId: server.id,
      event: { kind: 'pinsChanged', channel: generalId },
    })
  }
  for (const row of messages) if (pinned.includes(row.id)) row.pinned = true
  /** Another member pins or unpins, or Jules loses the permission. */
  window.setPins = (ids, by = 'Mina') => {
    pins = ids.map((id) => pins.find((pin) => pin.id === id) ?? { id, by })
    pinsChanged()
  }
  window.refusePins = null
  window.setManageMessages = (allowed) => {
    canManageMessages = allowed
    changed()
  }
  /** What is said in the chats beside apps, by `channelId`. */
  const appMessages = []
  const inApp = (channel) => channel?.startsWith('answers ')
  window.sayInApp = (channelId, author, content, about, minutesAgo = 0) => {
    const id = `04${String(appMessages.length).padStart(4, '0')}`
    appMessages.push({
      ...message,
      channelId,
      id,
      authorId: author.toLowerCase(),
      authorName: author,
      username: author.toLowerCase(),
      createdAt: Date.now() - minutesAgo * 60_000,
      content,
      about,
    })
    messagesChanged(channelId)
    return id
  }
  /** What an app posts in #general when a round is done. */
  window.postFromApp = (app, round, authorName, content) => {
    messages.push({
      ...message,
      channelId: generalId,
      id: `03${String(messages.length).padStart(4, '0')}`,
      app: true,
      appPost: { app, round },
      authorId: null,
      username: null,
      authorName,
      content,
      createdAt: Date.now(),
    })
    messagesChanged()
  }
  let replyOriginal = 'visible'
  function messagesChanged(channel = generalId) {
    publish({ ...conversation, channel })
    emit('ss://event', {
      serverId: server.id,
      event: { kind: 'messagesChanged', channel },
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
  window.compactCall = { messagesSent: [], leaves: 0, audioTests: 0 }
  window.pttEvents = []
  window.emitAudioLevel = (level) => emit('ss://audio-level', level)
  window.moveVoice = (channelId, { ended, error = null }) => {
    emit('ss://voice-move', { serverId: server.id, channelId, ended, error })
    inVoice = ended && !error
    voiceRoom = channelId
    muted = true
    publish({ kind: 'call' })
  }
  window.emitSpeaking = (userIds) => emit('ss://speaking', { serverId: server.id, userIds })
  window.openAppLink = (url) => emit('deep-link://new-url', [url])
  window.pictureActivity = () => emit('ss://picture-activity', null)
  window.previewRoomMessage = (text) =>
    emit('ss://room-preview', {
      server: server.id,
      channel: roomId,
      user: 'jules',
      author: 'mina',
      text,
    })
  window.pictureScroll = (label, steps) => emit('ss://picture-scroll', [label, steps])
  window.pictureClick = (label, double) => emit('ss://picture-click', [label, double])
  window.emitRoomEvent = (kind, fields = {}) =>
    emit('ss://event', { serverId: server.id, event: { kind, ...fields } })
  window.emitEmojiChange = (change) => emit('ss://emoji', { serverId: server.id, change })
  window.roomConnection = (kind, voice) => {
    ready = voice === 'seated'
    inVoice = voice !== 'ended'
    server.status =
      kind === 'reconnecting'
        ? { kind, attempt: 1, delayMs: 1000 }
        : kind === 'failed'
          ? { kind, message: 'The server did not answer.' }
          : { kind }
    if (kind === 'connected') publish({ kind: 'status' }, { kind: 'call' })
    else publish({ kind: 'reset' })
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
    runCallback: (id, value) => callbacks.get(id)?.(value),
    unregisterCallback: (id) => callbacks.delete(id),
    invoke: async (command, args, extra) => {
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
          server.profileSelection = {
            memberships: [],
            ...server.profileSelection,
            defaultId: args.profileId,
            revision: 'changed',
          }
          server.profileUsername =
            args.profileId === 'primary' ? 'riska' : secondaryProfile?.username
          return
        case 'notification_preferences':
          return {
            preferences: window.savedNotifications ?? {
              desktop: false,
              previews: false,
              dnd: false,
              mutedServers: [],
              channels: {},
            },
            volumeOff: window.silentOutput ?? false,
          }
        case 'save_notification_preferences':
          window.savedNotifications = structuredClone(args.preferences)
          return
        case 'sound_packs':
          return window.soundPacks ?? []
        case 'install_sound_pack':
          if (window.failInstall) throw { message: window.failInstall }
          return window.nextSoundPack ?? null
        case 'remove_sound_pack':
          return
        case 'sound_draft':
          return structuredClone(
            window.soundDraft ?? { name: '', author: '', started: false, sounds: {} },
          )
        case 'sound_file_piece':
          window.soundPiece = { size: args.length, job: extra.headers['x-sound-job'] }
          return
        case 'read_sound_file': {
          if (args.name.endsWith('.wma'))
            throw { message: 'Sideband can’t read this file. Try MP3 or WAV.' }
          args.want.onmessage({ at: 0, length: Math.min(4, args.size) })
          const length = window.soundLengths?.[args.name] ?? 0.8
          const read = window.soundRead ?? 1
          const peaks = Array.from({ length: length * read * 100 }, (_, i) =>
            Math.round(130 + 60 * Math.sin(i / (length * 5)) + 60 * Math.sin(i / 7)),
          )
          args.progress.onmessage({ length, peaks })
          if (read < 1) await new Promise(() => {})
          return length
        }
        case 'cut_sound':
          window.cutSound = { cue: args.cue, start: args.part.start, end: args.part.end }
          return args.part.end - args.part.start
        case 'save_sound_draft': {
          const pack = { id: 'made', name: window.draftName, author: 'Jules', mine: true }
          pack.sounds = ['join']
          window.soundPacks = [...(window.soundPacks ?? []), pack]
          return pack
        }
        case 'name_sound_draft':
          window.draftName = args.name
          return
        case 'share_sound_draft':
          return true
        case 'stop_sound_file':
        case 'clear_sound':
        case 'discard_sound_draft':
          return
        case 'play_draft_sound':
        case 'play_sound_file':
          if (window.holdPreview)
            await new Promise((resolve) => {
              window.finishPreview = resolve
            })
          return
        case 'stop_sound_preview':
          window.finishPreview?.()
          return
        case 'preview_notification_sound':
          window.previewedSound = args.cue
          if (window.failSound) throw { message: 'Output unavailable' }
          if (window.holdPreview)
            await new Promise((resolve) => {
              window.finishPreview = resolve
            })
          return
        case 'create_local_profile':
          if (profile) throw new Error('A profile already exists')
          profile = { name: args.name, photo: null }
          localStorage.setItem('test-profile', JSON.stringify(profile))
          return profile.name
        case 'local_profiles':
          return {
            revision: 'fixture',
            profiles: [profile && { ...profile, id: 'primary' }, secondaryProfile]
              .filter(Boolean)
              .map((p) => ({ memberships: [], unsynced: false, connected: [], devices: [], ...p })),
          }
        case 'get_local_profile':
          if (profileFailure) throw profileFailure
          return profile?.name ?? null
        case 'get_profile_details':
          if (!args?.profileId || args.profileId === 'primary') return profile
          return args.profileId === secondaryProfile?.id ? secondaryProfile : null
        case 'edit_local_profile':
          {
            const other = args.profileId === secondaryProfile?.id && secondaryProfile
            const next = {
              name: args.name,
              photo: args.photo,
              photoRevision:
                args.photoAction === 'keepPrivate'
                  ? 0
                  : args.photoAction
                    ? Date.now()
                    : (other || profile)?.photoRevision,
              delivery: [
                { name: 'Night Shift', status: 'updated' },
                { name: 'Friday Games', status: 'offline' },
              ],
            }
            if (other) return Object.assign(other, next)
            profile = next
          }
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
          window.probeIdentity = args.invitationIdentity
          return {
            name: server.label,
            registrationMode,
            serverPasswordRequired,
            hasPublicIcon: false,
            capabilities: ['profileSignIn'],
            trusted: args.invitationIdentity
              ? args.invitationIdentity === (selfSigned ? 'ab'.repeat(32) : 'public')
              : trusted,
            publicCertificate: !selfSigned,
            fingerprint: 'ab'.repeat(32),
          }
        case 'connect':
          joined = true
          window.signInRequest = args.input
          if (firstJoin && profile) {
            connectedIdentity.profileId = 'primary'
            server.profileSelection = {
              defaultId: null,
              revision: 'joined',
              memberships: [{ userId: 'jules', profileId: 'primary', name: profile.name }],
            }
          }
          server.status = { kind: 'connected' }
          return { serverId: server.id, label: server.label, status: server.status }
        case 'welcome_page':
          return (
            window.welcomeRequest?.(args.update) ?? {
              revision: '0',
              page: {
                accent: 'mint',
                greeting: '',
                cover: null,
                announcement: null,
                shortcuts: [],
                sections: {},
                order: ['introduction', 'announcement', 'shortcuts'],
              },
              coverImage: null,
              author: null,
              change: null,
              fieldChanges: [],
            }
          )
        case 'test_build_identity':
          return options.buildVersion ? { version: options.buildVersion } : null
        case 'get_snapshot':
          if (!joined) return { servers: [] }
          return {
            directoryRevision: scopedViews ? 1 : undefined,
            servers: [
              { ...server, stamp: stamp({ kind: 'status' }, { kind: 'unread' }) },
              ...Array.from({ length: extraServers }, (_, i) => ({
                ...server,
                id: `server-${i}`,
                label: `Server ${i}`,
                status: { kind: i === 0 && secondIdentity ? 'connected' : 'disconnected' },
              })),
            ],
          }
        case 'get_view_updates':
          return {
            stamp: stamp(...args.keys),
            data: args.keys.map(({ kind }) => {
              if (kind === 'status') return { kind, status: server.status }
              if (kind === 'members') return { kind, members, identity: connectedIdentity }
              if (kind !== 'call') throw new Error('Unexpected view ' + kind)
              return {
                kind,
                active: inVoice
                  ? {
                      stamp: stamp({ kind }),
                      serverId: server.id,
                      channelId: voiceRoom,
                      playbackSession: 'test-call',
                      muted,
                      deafened,
                      ready,
                    }
                  : null,
                participants: inVoice
                  ? [
                      {
                        userId: 'jules',
                        connectionId: 'local',
                        channelId: voiceRoom,
                        muted,
                        deafened,
                        serverMuted: false,
                      },
                    ]
                  : [],
              }
            }),
          }
        case 'get_upload_storage':
          return {
            policy: { period: { value: 7, unit: 'days' }, revision: '0', needsChoice: false },
            usage: {
              files: 0,
              bytes: 0,
              storedBytes: 0,
              reclaimableBytes: 0,
              privateFiles: 0,
              privateBytes: 0,
            },
            change: null,
          }
        case 'get_server_view':
          return {
            stamp: stamp(
              ...['channels', 'members', 'unread', 'call', 'permissions'].map((kind) => ({ kind })),
            ),
            ownUserId: 'jules',
            ownIdentity: args.serverId === 'server-0' ? secondIdentity : connectedIdentity,
            channels: orderedChannels().filter((room) => !hidden.has(room.id)),
            directMessages: [...(options.directMessages ?? [])],
            moreDirectMessages: false,
            members,
            participants: [
              ...(inVoice
                ? [
                    {
                      userId: 'jules',
                      connectionId: 'local',
                      channelId: voiceRoom,
                      muted,
                      deafened,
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
              ? {
                  stamp: stamp({ kind: 'call' }),
                  serverId: server.id,
                  channelId: voiceRoom,
                  playbackSession: 'test-call',
                  muted,
                  deafened,
                  ready,
                }
              : null,
          }
        case 'create_channel': {
          const { name, parentId, kind, inviteOnly } = args.input
          if (!permissions.canManageChannels && !permissions.canCreateChannels)
            throw new Error('Permission denied.')
          const id = `created-${channels.length}`
          channels.push({
            ...channel,
            id,
            name,
            parentId,
            kind,
            inviteOnly,
            roomChat: kind === 3,
            canManageRoom: true,
          })
          return id
        }
        case 'dm_action': {
          // Opens the signed-in member's own conversation, as the server does.
          const { kind, userIds } = args.action
          if (kind !== 'create' || userIds.join() !== 'jules')
            throw new Error('Unexpected dm_action')
          options.directMessages ??= []
          if (!options.directMessages.some((dm) => dm.id === 'notes'))
            options.directMessages.push({
              id: 'notes',
              kind: 4,
              name: '',
              memberIds: ['jules'],
              lastActivity: Date.now(),
              unread: false,
              unreadCount: 0,
              mentions: 0,
            })
          return { channelId: 'notes', warning: null }
        }
        case 'get_posting_status':
          return { timeoutUntil: null, slowModeUntil: null, serverTime: Date.now(), reason: '' }
        case 'channel_admin_snapshot': {
          const rows = orderedChannels().map((c) => ({
            ...c,
            topic: '',
            profile: 1,
            bitrate: null,
          }))
          return { channels: rows.filter((c) => !hidden.has(c.id)), profiles: [] }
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
          if (args.action.kind === 'move') {
            window.lastRoleMove = args.action
            return
          }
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
          if (permissions.canManageChannels && kind === 'create') {
            channels.push({
              ...channel,
              id: 'new-category',
              name: fields.name,
              kind: args.action.channelKind,
            })
            changed()
            return
          }
          if (permissions.canManageChannels && kind === 'move') {
            const { parentId, position } = args.action
            const [moved] = channels.splice(index, 1)
            moved.parentId = parentId
            const siblings = channels.filter((c) => c.parentId === parentId)
            siblings.splice(position, 0, moved)
            const roots = parentId === null ? siblings : channels.filter((c) => c.parentId === null)
            const reordered = roots.flatMap((c) => [
              c,
              ...(c.id === parentId ? siblings : channels.filter((r) => r.parentId === c.id)),
            ])
            channels.splice(0, channels.length, ...reordered)
            ;(window.channelMoves ??= []).push(args.action)
            changed()
            return
          }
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
          else {
            Object.assign(channels[index], fields)
            if (args.action.slowModeSeconds !== undefined)
              channels[index].slowModeSeconds = args.action.slowModeSeconds
          }
          changed()
          return
        }
        case 'role_admin_snapshot':
          return {
            roles: adminRoles,
            members: [],
            manageRoles: !!permissions.canManageRoles,
            manageChannels: !!permissions.canManageChannels,
            supportsV2: true,
            createPosition: adminRoles.length || null,
          }
        case 'get_moderation_page':
          return {
            members: options.moderationMembers ?? [],
            bans: [],
            nextCursor: null,
            canBan: !!options.moderationMembers,
          }
        case 'get_member_devices':
          return options.memberDevices[args.userId]
        case 'remove_member_device':
          options.memberDevices[args.userId] = options.memberDevices[args.userId].filter(
            (device) => device.id !== args.deviceId,
          )
          return
        case 'delete_member':
          options.moderationMembers = options.moderationMembers.filter(
            (member) => member.id !== args.userId,
          )
          return
        case 'audit_page':
        case 'invite_page':
          return []
        case 'create_server_invite':
          return {
            id: 'test-invite',
            code: 'Qj5aBXoMRZ0rjx2-D4_Gww',
            endpoint: { host: serverHost, port, httpsPort },
            identity: selfSigned ? 'ab'.repeat(32) : 'public',
            installRevision,
            expiresAt: Date.UTC(2026, 11, 23, 18),
          }
        case 'message_context':
          if (args.messageId === 'gone')
            throw { code: 'not_found', message: 'The message is unavailable.' }
          if (args.messageId === message.id && ['missing', 'deleted'].includes(replyOriginal))
            throw { code: 'not_found', message: 'The message is unavailable.' }
          return
        case 'recent_channels':
          return (options.recent ?? messages.filter((row) => row.channelId === generalId).slice(-1))
            .filter((row) => !hidden.has(row.channelId))
            .map((row) => ({ ...row, createdAt: String(row.createdAt), excerpt: row.content }))
        case 'search_messages':
          return messages
            .filter(
              (row) => row.channelId === args.query.channel && row.content.includes(args.query.q),
            )
            .map((row) => ({ ...row, excerpt: row.content }))
        case 'chat_snapshot':
          return {
            stamp: stamp({ ...conversation, channel: args.channelId }, { kind: 'permissions' }),
            reactions: !!message.reactions,
            canReact: !!message.reactions,
            messages: (inApp(args.channelId) ? appMessages : messages).flatMap((row) => {
              if (inApp(args.channelId)) return row.channelId === args.channelId ? [row] : []
              if (roomChat && row.channelId !== args.channelId) return []
              if (row.id !== message.id || replyOriginal === 'visible') return [row]
              if (replyOriginal === 'deleted') return [{ ...row, content: '', deleted: true }]
              return []
            }),
            ownUserId: 'jules',
            lastRead: '02',
            canSend: true,
            canAttach: true,
            canManage: canManageMessages,
            start: true,
            latest: true,
          }
        case 'pinned_messages':
          if (window.refusePins) throw window.refusePins
          return {
            canManage: canManageMessages,
            pins:
              args.channelId === generalId
                ? pins.map(({ id, by }) => ({
                    message: { ...messages.find((row) => row.id === id) },
                    pinnedBy: by,
                  }))
                : [],
          }
        case 'chat_action': {
          const { kind, message: id } = args.action
          if (kind !== 'pin' && kind !== 'unpin') return null
          if (window.refusePins) throw window.refusePins
          pins = pins.filter((pin) => pin.id !== id)
          if (kind === 'pin') pins.unshift({ id, by: 'Jules' })
          pinsChanged()
          return null
        }
        case 'load_history':
          return []
        case 'screen_snapshot':
          return { canShare: true, tracks: [], share: null, watching: [] }
        case 'input_snapshot':
          return snapshot()
        case 'capture_shortcut':
          return new Promise((resolve) => {
            capture = resolve
          })
        case 'cancel_shortcut_capture':
          window.finishCapture(null)
          return
        case 'save_shortcuts':
          shortcuts = { ...args.preferences, ptt: shortcuts.ptt }
          return snapshot()
        case 'acknowledge_voice_activation':
          openMicrophoneRemoved = false
          return
        case 'stats_settings':
          return { ...statsOf(args.profileId) }
        case 'stats_page': {
          if (window.failStatsPage) throw { code: 'stats', message: 'Disk full' }
          const pages = statsPages[args.profileId]
          const latest = pages['2027-10'] ?? Object.values(pages)[0]
          const page = pages[args.period] ?? latest
          const { recording } = statsOf(args.profileId)
          return structuredClone({ ...page, recording, missed: !!window.statsMissed })
        }
        case 'stats_review': {
          const period = args.period ?? statsOffer
          const known = window.statsReviewsSeen.includes(`${args.profileId} ${period}`)
          const found = [statsReviews[args.profileId] ?? []].flat()
          const review = found.find((review) => review.period === period)
          return !review || (known && !args.period) ? null : structuredClone(review)
        }
        case 'stats_review_seen':
          window.statsReviewsSeen.push(`${args.profileId} ${args.period}`)
          return
        case 'save_stats_picture':
          if (window.failPicture) throw { code: 'stats_picture', message: 'Read-only' }
          window.savedPicture = args.data
          return true
        case 'stats_notice':
          window.statsNotices.push([args.profileId, args.answered])
          if (args.answered) statsOf(args.profileId).notice = false
          return
        case 'set_stats_recording':
          Object.assign(statsOf(args.profileId), { recording: args.recording, notice: false })
          return
        case 'delete_stats':
          if (window.failStatsDeletion) throw { code: 'stats', message: 'Disk full' }
          statsOf(args.profileId).empty = true
          return
        case 'settings_reset':
          return { audio: false, shortcuts: false, ...settingsReset }
        case 'audio_environment':
          return {
            preferences: audioPreferences,
            openMicrophoneRemoved,
            devices: [
              {
                id: 'speakers',
                name: 'Test speakers',
                input: false,
                output: true,
                inputChannels: 0,
              },
              { id: 'mic', name: 'Test microphone', input: true, output: false, inputChannels: 1 },
            ],
            defaultInput: 'mic',
            defaultOutput: 'speakers',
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
          openMicrophoneRemoved = false
          if (args.ptt) shortcuts.ptt = args.ptt.binding
          return snapshot()
        case 'test_audio':
          window.compactCall.audioTests++
          return
        case 'audio_level':
          return [-40, window.activationDbfs ?? -58]
        case 'send_message':
          if (sendDelay) await new Promise((resolve) => setTimeout(resolve, sendDelay))
          window.compactCall.messagesSent.push(args.input)
          if (inApp(args.input.channelId))
            return window.sayInApp(
              args.input.channelId,
              'Jules',
              args.input.content,
              args.input.about,
            )
          messages.push({
            ...message,
            channelId: args.input.channelId,
            id: '03',
            authorId: 'jules',
            authorName: 'Jules',
            username: 'jules',
            content: args.input.content,
            replyTo: args.input.replyTo,
          })
          if (roomChat) messagesChanged(args.input.channelId)
          return '03'
        case 'voice_control':
          if (window.refuseVoiceControl) {
            const error = window.refuseVoiceControl
            window.refuseVoiceControl = null
            throw error
          }
          if (args.action === 'ptt') window.pttEvents.push(args.enabled)
          if (args.action === 'mute') muted = args.enabled
          if (args.action === 'deafen') deafened = args.enabled
          if (args.action !== 'ptt') publish({ kind: 'call' })
          return
        case 'member_action': {
          window.memberActions.push(args.input)
          const { action, userId, volume, enabled } = args.input
          if (action === 'volume' || action === 'localMute') {
            window.replaceMembers(
              members.map((m) =>
                m.id !== userId
                  ? m
                  : action === 'volume'
                    ? { ...m, volume }
                    : { ...m, localMuted: enabled },
              ),
            )
            return null
          }
          if (action !== 'move') return null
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
          if (window.holdJoin) {
            // A switch leaves the old room before the server has answered.
            inVoice = false
            publish({ kind: 'call' })
            await new Promise((resolve, reject) => {
              window.answerJoin = (error) => (error ? reject(error) : resolve())
            })
          }
          voiceRoom = args.channelId
          inVoice = true
          ready = true
          muted = args.startMuted ?? false
          deafened = args.startDeafened ?? false
          publish({ kind: 'call' })
          return
        case 'leave_voice':
          inVoice = false
          window.compactCall.leaves++
          publish({ kind: 'call' })
          if (window.refuseLeave) {
            const error = window.refuseLeave
            window.refuseLeave = null
            throw error
          }
          return
        case 'activity_snapshot':
          return structuredClone(activity)
        case 'set_activity':
          activity.custom = { text: args.text, clears: args.clears, until: args.until }
          activity.servers = args.servers
          activity.recent = [
            { text: args.text, clears: args.clears },
            ...activity.recent.filter((recent) => recent.text !== args.text),
          ].slice(0, 3)
          return activityChanged()
        case 'clear_activity':
          activity.custom = null
          return activityChanged()
        case 'show_activity_on':
          activity.servers = activity.servers.filter((id) => id !== args.server)
          if (args.show) activity.servers.push(args.server)
          return activityChanged()
        case 'find_game':
          return playing()
        case 'open_programs':
          return structuredClone(openPrograms)
        case 'add_game':
          activity.addedGames.push({ name: args.name, program: args.program })
          return activityChanged()
        case 'remove_game':
          activity.addedGames = activity.addedGames.filter((g) => g.program !== args.program)
          return activityChanged()
        case 'share_games':
          activity.shareGames = args.share
          return activityChanged()
        case 'hide_game':
          activity.hiddenGames = activity.hiddenGames.filter((name) => name !== args.name)
          if (args.hide) activity.hiddenGames.push(args.name)
          return activityChanged()
        default:
          return null
      }
    },
  }
}
