import { invokeBridge } from '../../lib/tauri'
import type { WebhookView } from '../../lib/generated/WebhookView'
import type { CreatedWebhook } from '../../lib/generated/CreatedWebhook'
import type { PostPreview } from '../../lib/generated/PostPreview'
import type { TestOutcome } from '../../lib/generated/TestOutcome'
export const webhookPage = (serverId: string, before: string | null = null) =>
  invokeBridge<WebhookView[]>('webhook_page', { serverId, before })
export const createWebhook = (serverId: string, channelId: string, name: string) =>
  invokeBridge<CreatedWebhook>('create_server_webhook', { serverId, channelId, name })
export const revokeWebhook = (serverId: string, webhookId: string) =>
  invokeBridge<void>('revoke_server_webhook', { serverId, webhookId })
/** Posts a waiting group now instead of when it goes quiet. */
export const postWaitingGroup = (serverId: string, webhookId: string, groupId: string) =>
  invokeBridge<void>('post_waiting_group', { serverId, webhookId, groupId })
/** Checks a post the way the webhook would. Nothing is posted. */
export const previewPost = (serverId: string, webhookId: string, post: string) =>
  invokeBridge<PostPreview>('preview_webhook_post', { serverId, webhookId, post })
/** Posts once, marked as a test. A failure means nothing was posted. */
export const testPost = (serverId: string, webhookId: string, post: string) =>
  invokeBridge<TestOutcome>('test_webhook_post', { serverId, webhookId, post })
export function webhookName(value: string) {
  const name = value.trim()
  if (!name || [...name].length > 80) throw new Error('Name must be 1 to 80 characters.')
  return name
}
