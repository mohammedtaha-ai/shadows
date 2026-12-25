// Public lazy route modules: conversation.tsx, draft.tsx.
export { offerToComposer, sendComposer } from './composer-inbox'
export { offerDraft } from './kept-drafts'
export { ReplyText } from './reply-text'
export { type NumberedLine, numberedLines } from './numbered-lines'
export { type DrawnLine, ToolDiff } from './tool-diff'
// The read-only executor Run tab shares the conversation view and its thread state.
export { Messages } from './messages'
export { useConversation } from './use-conversation'
export { RunTab } from './executor-run'
export { PermissionAnswer } from './permission-answer'
export { ComposerFrame, ComposerInput, ComposerSendButton } from './composer-surface'
export { initialTurnState, runningTurn, turnReducer } from './turn-state'

export { StopExecutor } from './stop-executor'
export { StopNote, type StoppedBy } from './stop-note'
export { TaskWaits } from './waits-for-you'
