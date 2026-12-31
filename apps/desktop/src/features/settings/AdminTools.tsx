import { MemberManager } from '../admin/MemberManager'
import { WelcomeEditor } from '../welcome/WelcomeEditor'
import { ServerSettings } from '../admin/ServerSettings'
import { StorageDialog } from '../storage/StorageDialog'
import { RoleManager } from '../admin/RoleManager'
import { ChannelManager } from '../admin/ChannelManager'
import { WebhookManager } from '../admin/WebhookManager'
import { AppManager } from '../admin/apps/AppManager'
import { AuditLog } from '../admin/AuditLog'
import { InviteManager } from '../admin/InviteManager'
import type { ServerView } from '../../lib/generated/ServerView'
import type { ServerSummary } from '../../lib/generated/ServerSummary'

import { serverName } from '../../lib/serverName'
import type { AdminTool } from './adminPermissions'
import { EmojiAdmin } from '../admin/emoji/EmojiAdmin'

export function AdminToolBody({
  tool,
  summary,
  view,
  connected,
  open,
  close,
}: {
  tool: AdminTool
  summary: ServerSummary
  view: ServerView
  connected: boolean
  open: (tool: AdminTool) => void
  close: () => void
}) {
  const server = summary.id
  return (
    <>
      {tool === 'invites' && (
        <InviteManager
          key={`${server}:${view.ownUserId}:${view.canManageInvites}:${view.canCreateInvites}`}
          server={summary}
          view={view}
          connected={connected}
          close={close}
        />
      )}
      {tool === 'emoji' && <EmojiAdmin server={summary} view={view} connected={connected} />}
      {tool === 'members' && (
        <MemberManager
          key={`${server}:${view.ownUserId}`}
          server={server}
          connected={connected}
          permitted={view.canModerateMembers}
          serverName={serverName(summary)}
          openRoles={() => open('roles')}
          close={close}
        />
      )}
      {tool === 'welcome' && (
        <WelcomeEditor
          key={server + ':' + view.ownUserId}
          server={summary}
          view={view}
          connected={connected}
          close={close}
        />
      )}
      {tool === 'server' && (
        <ServerSettings
          key={`${server}:${view.ownUserId}`}
          server={server}
          connected={connected}
          permitted={view.canManageServer}
          reactions={!!view.supportsReactions}
          close={close}
        />
      )}
      {tool === 'storage' && (
        <StorageDialog
          key={server + ':' + view.ownUserId}
          server={summary}
          view={view}
          connected={connected}
          close={close}
        />
      )}
      {tool === 'roles' && (
        <RoleManager server={server} view={view} connected={connected} close={close} />
      )}
      {tool === 'channels' && (
        <ChannelManager server={server} view={view} connected={connected} close={close} />
      )}
      {tool === 'apps' && (
        <AppManager
          key={`${server}:${view.ownUserId}`}
          server={server}
          view={view}
          connected={connected}
          close={close}
        />
      )}
      {tool === 'webhooks' && (
        <WebhookManager server={server} view={view} connected={connected} close={close} />
      )}
      {tool === 'audit' && (
        <AuditLog
          key={`${server}:${view.ownUserId}`}
          server={server}
          view={view}
          connected={connected}
          close={close}
        />
      )}
    </>
  )
}
