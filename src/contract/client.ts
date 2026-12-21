import { Channel, invoke } from '@tauri-apps/api/core';
import {
  type BodySlice,
  type CancelResponse,
  type ExecuteResponse,
  type ExecutionEvent,
  EXECUTION_READ_BODY_COMMAND,
  type HealthResponse,
  HEALTH_CHECK_COMMAND,
  HISTORY_LIST_COMMAND,
  type HistoryListParams,
  type HistoryPage,
  IPC_CONTRACT_VERSION,
  type ReadBodyParams,
  REQUEST_CANCEL_COMMAND,
  type RequestCancelParams,
  REQUEST_EXECUTE_COMMAND,
  type RequestExecuteParams,
  REQUEST_LOAD_COMMAND,
  type RequestLoadParams,
  REQUEST_SAVE_COMMAND,
  type RequestSaveParams,
  type RequestDefinition,
  WORKSPACE_FORMAT_VERSION,
  WORKSPACE_OPEN_COMMAND,
  type WorkspaceOpenResponse,
} from './generated';

export function createEventChannel(
  onEvent: (event: ExecutionEvent) => void,
): Channel<ExecutionEvent> {
  const channel = new Channel<ExecutionEvent>();
  channel.onmessage = onEvent;
  return channel;
}

/** The only desktop access point for the React shell. Not an HTTP/FS/SQL proxy. */
export const desktopClient = {
  healthCheck(): Promise<HealthResponse> {
    return invoke<HealthResponse>(HEALTH_CHECK_COMMAND);
  },
  workspaceOpen(): Promise<WorkspaceOpenResponse> {
    return invoke<WorkspaceOpenResponse>(WORKSPACE_OPEN_COMMAND);
  },
  requestLoad(params: RequestLoadParams): Promise<RequestDefinition> {
    return invoke<RequestDefinition>(REQUEST_LOAD_COMMAND, { params });
  },
  requestSave(params: RequestSaveParams): Promise<RequestDefinition> {
    return invoke<RequestDefinition>(REQUEST_SAVE_COMMAND, { params });
  },
  requestExecute(
    params: RequestExecuteParams,
    onEvent: (event: ExecutionEvent) => void,
  ): Promise<ExecuteResponse> {
    const channel = createEventChannel(onEvent);
    return invoke<ExecuteResponse>(REQUEST_EXECUTE_COMMAND, { params, onEvent: channel });
  },
  requestCancel(params: RequestCancelParams): Promise<CancelResponse> {
    return invoke<CancelResponse>(REQUEST_CANCEL_COMMAND, { params });
  },
  historyList(params: HistoryListParams): Promise<HistoryPage> {
    return invoke<HistoryPage>(HISTORY_LIST_COMMAND, { params });
  },
  executionReadBody(params: ReadBodyParams): Promise<BodySlice> {
    return invoke<BodySlice>(EXECUTION_READ_BODY_COMMAND, { params });
  },
};

export { IPC_CONTRACT_VERSION, WORKSPACE_FORMAT_VERSION };
