// Add alongside connectRoom with canManageServer and supportsReactions.
// The two resources have independent revisions, just like the native bridge.
export function liveSettings() {
  let fields = {
    name: 'Night Shift',
    description: 'A place for friends',
    registrationMode: 'invite',
    serverPasswordRequired: false,
    iconId: null,
    publicIcon: false,
    profileSync: false,
    revision: '1',
  }
  let limits = { emojiPerMessage: 20, perMember: 5 }
  let revision = '1'
  let settingsChange
  let limitsChange
  const editors = new Map()
  function record(values, previous, actorName = 'Mina') {
    const changedAtMs = new Date().setHours(14, actorName === 'Owen' ? 26 : 32, 0, 0)
    for (const [field, value] of Object.entries(values)) {
      if (field !== 'revision' && previous[field] !== value)
        editors.set(field, {
          field,
          actorName,
          actorUsername: actorName.toLowerCase(),
          changedAtMs,
        })
    }
    return { actorName, changedAtMs }
  }
  const fieldChanges = (values) => [...editors.values()].filter(({ field }) => field in values)
  window.changeSettings = (values, actorName) => {
    settingsChange = record(values, fields, actorName)
    fields = { ...fields, ...values, revision: String(Number(fields.revision) + 1) }
    window.emitRoomEvent('serverSettingsChanged')
  }
  window.changeLimits = (values, actorName) => {
    limitsChange = record(values, limits, actorName)
    limits = { ...limits, ...values }
    revision = String(Number(revision) + 1)
    window.emitRoomEvent('reactionLimitsChanged')
  }
  const settingsView = () => ({
    fields,
    version: '0.1.0',
    fingerprint: '9f2c41d07be3a85c16f04e9d2b7a63c8e51f0d94a26b7c3e8d05f19a4c62b7e3',
    icon: null,
    iconWarning: null,
    change: settingsChange,
    fieldChanges: fieldChanges(fields),
  })
  const limitsView = () => ({
    limits,
    ceilings: { emojiPerMessage: 100, perMember: 50 },
    revision,
    change: limitsChange,
    fieldChanges: fieldChanges(limits),
  })
  const conflict = { code: 'conflict', message: 'Settings changed on the server.' }
  // Init scripts can run in either order. Install before the app module runs.
  const install = () => {
    const { invoke } = window.__TAURI_INTERNALS__
    window.__TAURI_INTERNALS__.invoke = async (command, args) => {
      switch (command) {
        case 'get_snapshot': {
          const result = await invoke(command, args)
          result.servers[0].label = fields.name
          return result
        }
        case 'get_server_settings':
          return settingsView()
        case 'get_reaction_limits':
          return limitsView()
        case 'save_server_settings':
          if (args.fields.revision !== fields.revision) throw conflict
          window.changeSettings(args.fields, 'Jules')
          return settingsView()
        case 'set_reaction_limits': {
          const { expectedRevision, serverId, ...values } = args.input
          if (expectedRevision !== revision || serverId !== 'night') throw conflict
          window.changeLimits(values, 'Jules')
          return limitsView()
        }
        default:
          return invoke(command, args)
      }
    }
  }
  if (window.__TAURI_INTERNALS__) install()
  else document.addEventListener('readystatechange', install, { once: true })
}
