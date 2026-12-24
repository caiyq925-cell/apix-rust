export const tabMessages = {
  zh: {
    tabRunning: '运行中',
    requestTabsLabel: '请求标签',
    tabCloseKeep: '保留标签',
    tabCloseConfirm: '确认关闭标签',
    tabCloseDirtyPrompt: '关闭此标签会丢弃未保存的草稿，是否继续？',
    tabCloseRunningPrompt: '关闭此标签会先取消正在运行的请求，是否继续？',
    tabCloseDirtyRunningPrompt: '关闭此标签会取消正在运行的请求并丢弃未保存草稿，是否继续？',
    tabRefreshKeep: '取消刷新',
    tabRefreshConfirm: '确认刷新',
    tabRefreshDiscardPrompt: '刷新工作区会丢弃未保存的改动和运行中的请求，是否继续？',
    tabDeleteBlockedRunning: '该请求正在运行中，请先取消或等待结束后再删除。',
  },
  en: {
    tabRunning: 'Running',
    requestTabsLabel: 'Request tabs',
    tabCloseKeep: 'Keep tab',
    tabCloseConfirm: 'Close tab',
    tabCloseDirtyPrompt: 'Closing this tab discards its unsaved draft. Continue?',
    tabCloseRunningPrompt: 'Closing this tab cancels the running request first. Continue?',
    tabCloseDirtyRunningPrompt:
      'Closing this tab cancels the running request and discards its unsaved draft. Continue?',
    tabRefreshKeep: 'Cancel refresh',
    tabRefreshConfirm: 'Refresh workspace',
    tabRefreshDiscardPrompt:
      'Refreshing the workspace discards unsaved changes and running requests. Continue?',
    tabDeleteBlockedRunning:
      'This request is running. Cancel it or wait until it finishes before deleting.',
  },
} as const;
