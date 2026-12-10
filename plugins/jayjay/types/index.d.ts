export type Workspace = { root: string }

declare module 'claude-code' {
  interface PluginState {
    jayjay: { workspaces: Shaped<Workspace[]> }
  }
}
