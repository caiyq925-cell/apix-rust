import { Channel, invoke } from '@tauri-apps/api/core';
import {
  AUTH_CLEAR_SECRET_COMMAND,
  AUTH_CREATE_COMMAND,
  AUTH_DELETE_COMMAND,
  AUTH_LIST_COMMAND,
  AUTH_OAUTH2_ACQUIRE_COMMAND,
  AUTH_OAUTH2_BEGIN_COMMAND,
  AUTH_OAUTH2_CLEAR_COMMAND,
  AUTH_OAUTH2_COMPLETE_COMMAND,
  AUTH_OAUTH2_REFRESH_COMMAND,
  AUTH_SET_SECRET_COMMAND,
  AUTH_UPDATE_COMMAND,
  TREE_AUTH_UPDATE_COMMAND,
  type AuthClearSecretParams,
  type AuthCreateParams,
  type AuthDeleteParams,
  type AuthListResponse,
  type AuthOAuth2BeginResponse,
  type AuthOAuth2CompleteParams,
  type AuthOAuth2Params,
  type AuthSetSecretParams,
  type AuthUpdateParams,
  type TreeAuthUpdateParams,
  type BodySlice,
  type CancelResponse,
  COLLECTION_CREATE_COMMAND,
  COLLECTION_DELETE_COMMAND,
  COLLECTION_UPDATE_COMMAND,
  COLLECTION_VARIABLES_LOAD_COMMAND,
  COLLECTION_VARIABLES_UPDATE_COMMAND,
  type CollectionCreateParams,
  type CollectionDeleteParams,
  type CollectionUpdateParams,
  type CollectionVariablesLoadParams,
  type CollectionVariablesUpdateParams,
  type CookieJarClearParams,
  type CookieJarListResponse,
  COOKIE_JAR_CLEAR_COMMAND,
  COOKIE_JAR_LIST_COMMAND,
  type EnvironmentClearSecretParams,
  type EnvironmentCreateParams,
  type EnvironmentDeleteParams,
  type EnvironmentListResponse,
  type EnvironmentSetActiveParams,
  type EnvironmentSetSecretParams,
  type EnvironmentUpdateParams,
  ENVIRONMENT_CLEAR_SECRET_COMMAND,
  ENVIRONMENT_CREATE_COMMAND,
  ENVIRONMENT_DELETE_COMMAND,
  ENVIRONMENT_LIST_COMMAND,
  ENVIRONMENT_SET_ACTIVE_COMMAND,
  ENVIRONMENT_SET_SECRET_COMMAND,
  ENVIRONMENT_UPDATE_COMMAND,
  ENDPOINT_CREATE_COMMAND,
  ENDPOINT_DELETE_COMMAND,
  ENDPOINT_FOLDER_CREATE_COMMAND,
  ENDPOINT_FOLDER_DELETE_COMMAND,
  ENDPOINT_FOLDER_LOAD_COMMAND,
  ENDPOINT_FOLDER_UPDATE_COMMAND,
  ENDPOINT_LIST_COMMAND,
  ENDPOINT_LOAD_COMMAND,
  ENDPOINT_UPDATE_COMMAND,
  DATAMODEL_LIST_COMMAND,
  DATAMODEL_LOAD_COMMAND,
  DATAMODEL_CREATE_COMMAND,
  DATAMODEL_UPDATE_COMMAND,
  DATAMODEL_DELETE_COMMAND,
  RESPONSE_MAP_LOAD_COMMAND,
  RESPONSE_MAP_CREATE_COMMAND,
  RESPONSE_MAP_UPDATE_COMMAND,
  RESPONSE_MAP_DELETE_COMMAND,
  RESPONSE_MAP_VALIDATE_COMMAND,
  type DataModelCreateParams,
  type DataModelDeleteParams,
  type DataModelDeleteResponse,
  type DataModelDto,
  type DataModelListParams,
  type DataModelListResponse,
  type DataModelLoadParams,
  type DataModelUpdateParams,
  type EndpointResponseMapDto,
  type ResponseMapCreateParams,
  type ResponseMapDeleteParams,
  type ResponseMapDeleteResponse,
  type ResponseMapLoadParams,
  type ResponseMapUpdateParams,
  type ResponseMapValidateParams,
  type ResponseMapValidateResponse,
  type EndpointCreateParams,
  type EndpointDeleteParams,
  type EndpointDto,
  type EndpointFolderCreateParams,
  type EndpointFolderDeleteParams,
  type EndpointFolderDto,
  type EndpointFolderLoadParams,
  type EndpointFolderUpdateParams,
  type EndpointListParams,
  type EndpointListResponse,
  type EndpointLoadParams,
  type EndpointLoadResponse,
  type EndpointTreeSummary,
  type EndpointUpdateParams,
  EXAMPLE_DELETE_COMMAND,
  EXAMPLE_LIST_COMMAND,
  EXAMPLE_LOAD_COMMAND,
  EXAMPLE_SAVE_COMMAND,
  type ExampleDeleteParams,
  type ExampleListParams,
  type ExampleLoadParams,
  type ExampleSaveParams,
  type ExecuteResponse,
  type ExecutionEvent,
  EXECUTION_READ_BODY_COMMAND,
  FOLDER_CREATE_COMMAND,
  FOLDER_DELETE_COMMAND,
  FOLDER_UPDATE_COMMAND,
  GLOBALS_LOAD_COMMAND,
  GLOBALS_UPDATE_COMMAND,
  type GlobalsUpdateParams,
  type FolderCreateParams,
  type FolderDeleteParams,
  type FolderUpdateParams,
  type HealthResponse,
  HEALTH_CHECK_COMMAND,
  HISTORY_LIST_COMMAND,
  type HistoryListParams,
  IMPORT_APPLY_COMMAND,
  type ImportApplyParams,
  type ImportApplyResponse,
  IMPORT_PLAN_CREATE_COMMAND,
  type ImportPlanCreateParams,
  IMPORT_PLAN_DISCARD_COMMAND,
  type ImportPlanDiscardParams,
  type ImportPlanDiscardResponse,
  type ImportPlanResponse,
  type HistoryPage,
  IPC_CONTRACT_VERSION,
  NETWORK_CERTIFICATE_CLEAR_COMMAND,
  NETWORK_CERTIFICATE_SET_COMMAND,
  NETWORK_LOAD_COMMAND,
  NETWORK_UPDATE_COMMAND,
  type NetworkCertificateKindParams,
  type NetworkCertificateSetParams,
  type NetworkCertificateStatus,
  type NetworkLoadResponse,
  type NetworkUpdateParams,
  type PlainVariableScope,
  type ReadBodyParams,
  REQUEST_CANCEL_COMMAND,
  type RequestCancelParams,
  REQUEST_DELETE_COMMAND,
  type RequestDeleteParams,
  REQUEST_EXPORT_CURL_COMMAND,
  type RequestExportCurlParams,
  type RequestExportCurlResponse,
  REQUEST_EXECUTE_COMMAND,
  type RequestExecuteParams,
  REQUEST_LOAD_COMMAND,
  type RequestLoadParams,
  REQUEST_SAVE_COMMAND,
  type RequestSaveParams,
  type RequestDefinition,
  type SavedExample,
  type SavedExampleListResponse,
  TREE_MOVE_COMMAND,
  type TreeMoveParams,
  WORKSPACE_FORMAT_VERSION,
  WORKSPACE_FORMAT_VERSION_V2,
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
  environmentList(): Promise<EnvironmentListResponse> {
    return invoke<EnvironmentListResponse>(ENVIRONMENT_LIST_COMMAND);
  },
  environmentCreate(params: EnvironmentCreateParams): Promise<EnvironmentListResponse> {
    return invoke<EnvironmentListResponse>(ENVIRONMENT_CREATE_COMMAND, { params });
  },
  environmentUpdate(params: EnvironmentUpdateParams): Promise<EnvironmentListResponse> {
    return invoke<EnvironmentListResponse>(ENVIRONMENT_UPDATE_COMMAND, { params });
  },
  environmentDelete(params: EnvironmentDeleteParams): Promise<EnvironmentListResponse> {
    return invoke<EnvironmentListResponse>(ENVIRONMENT_DELETE_COMMAND, { params });
  },
  environmentSetActive(params: EnvironmentSetActiveParams): Promise<EnvironmentListResponse> {
    return invoke<EnvironmentListResponse>(ENVIRONMENT_SET_ACTIVE_COMMAND, { params });
  },
  environmentSetSecret(params: EnvironmentSetSecretParams): Promise<EnvironmentListResponse> {
    return invoke<EnvironmentListResponse>(ENVIRONMENT_SET_SECRET_COMMAND, { params });
  },
  environmentClearSecret(params: EnvironmentClearSecretParams): Promise<EnvironmentListResponse> {
    return invoke<EnvironmentListResponse>(ENVIRONMENT_CLEAR_SECRET_COMMAND, { params });
  },
  authList(): Promise<AuthListResponse> {
    return invoke<AuthListResponse>(AUTH_LIST_COMMAND);
  },
  authCreate(params: AuthCreateParams): Promise<AuthListResponse> {
    return invoke<AuthListResponse>(AUTH_CREATE_COMMAND, { params });
  },
  authUpdate(params: AuthUpdateParams): Promise<AuthListResponse> {
    return invoke<AuthListResponse>(AUTH_UPDATE_COMMAND, { params });
  },
  authDelete(params: AuthDeleteParams): Promise<AuthListResponse> {
    return invoke<AuthListResponse>(AUTH_DELETE_COMMAND, { params });
  },
  authSetSecret(params: AuthSetSecretParams): Promise<AuthListResponse> {
    return invoke<AuthListResponse>(AUTH_SET_SECRET_COMMAND, { params });
  },
  authClearSecret(params: AuthClearSecretParams): Promise<AuthListResponse> {
    return invoke<AuthListResponse>(AUTH_CLEAR_SECRET_COMMAND, { params });
  },
  treeAuthUpdate(params: TreeAuthUpdateParams): Promise<WorkspaceOpenResponse> {
    return invoke<WorkspaceOpenResponse>(TREE_AUTH_UPDATE_COMMAND, { params });
  },
  authOAuth2Begin(params: AuthOAuth2Params): Promise<AuthOAuth2BeginResponse> {
    return invoke<AuthOAuth2BeginResponse>(AUTH_OAUTH2_BEGIN_COMMAND, { params });
  },
  authOAuth2Complete(params: AuthOAuth2CompleteParams): Promise<AuthListResponse> {
    return invoke<AuthListResponse>(AUTH_OAUTH2_COMPLETE_COMMAND, { params });
  },
  authOAuth2Acquire(params: AuthOAuth2Params): Promise<AuthListResponse> {
    return invoke<AuthListResponse>(AUTH_OAUTH2_ACQUIRE_COMMAND, { params });
  },
  authOAuth2Refresh(params: AuthOAuth2Params): Promise<AuthListResponse> {
    return invoke<AuthListResponse>(AUTH_OAUTH2_REFRESH_COMMAND, { params });
  },
  authOAuth2Clear(params: AuthOAuth2Params): Promise<AuthListResponse> {
    return invoke<AuthListResponse>(AUTH_OAUTH2_CLEAR_COMMAND, { params });
  },
  collectionCreate(params: CollectionCreateParams): Promise<WorkspaceOpenResponse> {
    return invoke<WorkspaceOpenResponse>(COLLECTION_CREATE_COMMAND, { params });
  },
  collectionUpdate(params: CollectionUpdateParams): Promise<WorkspaceOpenResponse> {
    return invoke<WorkspaceOpenResponse>(COLLECTION_UPDATE_COMMAND, { params });
  },
  collectionDelete(params: CollectionDeleteParams): Promise<WorkspaceOpenResponse> {
    return invoke<WorkspaceOpenResponse>(COLLECTION_DELETE_COMMAND, { params });
  },
  folderCreate(params: FolderCreateParams): Promise<WorkspaceOpenResponse> {
    return invoke<WorkspaceOpenResponse>(FOLDER_CREATE_COMMAND, { params });
  },
  folderUpdate(params: FolderUpdateParams): Promise<WorkspaceOpenResponse> {
    return invoke<WorkspaceOpenResponse>(FOLDER_UPDATE_COMMAND, { params });
  },
  folderDelete(params: FolderDeleteParams): Promise<WorkspaceOpenResponse> {
    return invoke<WorkspaceOpenResponse>(FOLDER_DELETE_COMMAND, { params });
  },
  treeMove(params: TreeMoveParams): Promise<WorkspaceOpenResponse> {
    return invoke<WorkspaceOpenResponse>(TREE_MOVE_COMMAND, { params });
  },
  requestDelete(params: RequestDeleteParams): Promise<WorkspaceOpenResponse> {
    return invoke<WorkspaceOpenResponse>(REQUEST_DELETE_COMMAND, { params });
  },
  exampleList(params: ExampleListParams): Promise<SavedExampleListResponse> {
    return invoke<SavedExampleListResponse>(EXAMPLE_LIST_COMMAND, { params });
  },
  exampleLoad(params: ExampleLoadParams): Promise<SavedExample> {
    return invoke<SavedExample>(EXAMPLE_LOAD_COMMAND, { params });
  },
  exampleSave(params: ExampleSaveParams): Promise<SavedExample> {
    return invoke<SavedExample>(EXAMPLE_SAVE_COMMAND, { params });
  },
  exampleDelete(params: ExampleDeleteParams): Promise<SavedExampleListResponse> {
    return invoke<SavedExampleListResponse>(EXAMPLE_DELETE_COMMAND, { params });
  },
  globalsLoad(): Promise<PlainVariableScope> {
    return invoke<PlainVariableScope>(GLOBALS_LOAD_COMMAND);
  },
  globalsUpdate(params: GlobalsUpdateParams): Promise<PlainVariableScope> {
    return invoke<PlainVariableScope>(GLOBALS_UPDATE_COMMAND, { params });
  },
  collectionVariablesLoad(params: CollectionVariablesLoadParams): Promise<PlainVariableScope> {
    return invoke<PlainVariableScope>(COLLECTION_VARIABLES_LOAD_COMMAND, { params });
  },
  collectionVariablesUpdate(params: CollectionVariablesUpdateParams): Promise<PlainVariableScope> {
    return invoke<PlainVariableScope>(COLLECTION_VARIABLES_UPDATE_COMMAND, { params });
  },
  networkLoad(): Promise<NetworkLoadResponse> {
    return invoke<NetworkLoadResponse>(NETWORK_LOAD_COMMAND);
  },
  networkUpdate(params: NetworkUpdateParams): Promise<NetworkLoadResponse> {
    return invoke<NetworkLoadResponse>(NETWORK_UPDATE_COMMAND, { params });
  },
  networkCertificateSet(params: NetworkCertificateSetParams): Promise<NetworkCertificateStatus> {
    return invoke<NetworkCertificateStatus>(NETWORK_CERTIFICATE_SET_COMMAND, { params });
  },
  networkCertificateClear(params: NetworkCertificateKindParams): Promise<NetworkCertificateStatus> {
    return invoke<NetworkCertificateStatus>(NETWORK_CERTIFICATE_CLEAR_COMMAND, { params });
  },
  cookieJarList(): Promise<CookieJarListResponse> {
    return invoke<CookieJarListResponse>(COOKIE_JAR_LIST_COMMAND);
  },
  cookieJarClear(params: CookieJarClearParams): Promise<CookieJarListResponse> {
    return invoke<CookieJarListResponse>(COOKIE_JAR_CLEAR_COMMAND, { params });
  },
  importPlanCreate(params: ImportPlanCreateParams): Promise<ImportPlanResponse> {
    return invoke<ImportPlanResponse>(IMPORT_PLAN_CREATE_COMMAND, { params });
  },
  importPlanDiscard(params: ImportPlanDiscardParams): Promise<ImportPlanDiscardResponse> {
    return invoke<ImportPlanDiscardResponse>(IMPORT_PLAN_DISCARD_COMMAND, { params });
  },
  importApply(params: ImportApplyParams): Promise<ImportApplyResponse> {
    return invoke<ImportApplyResponse>(IMPORT_APPLY_COMMAND, { params });
  },
  requestExportCurl(params: RequestExportCurlParams): Promise<RequestExportCurlResponse> {
    return invoke<RequestExportCurlResponse>(REQUEST_EXPORT_CURL_COMMAND, { params });
  },
  endpointList(params: EndpointListParams): Promise<EndpointListResponse> {
    return invoke<EndpointListResponse>(ENDPOINT_LIST_COMMAND, { params });
  },
  endpointLoad(params: EndpointLoadParams): Promise<EndpointLoadResponse> {
    return invoke<EndpointLoadResponse>(ENDPOINT_LOAD_COMMAND, { params });
  },
  endpointCreate(params: EndpointCreateParams): Promise<EndpointDto> {
    return invoke<EndpointDto>(ENDPOINT_CREATE_COMMAND, { params });
  },
  endpointUpdate(params: EndpointUpdateParams): Promise<EndpointDto> {
    return invoke<EndpointDto>(ENDPOINT_UPDATE_COMMAND, { params });
  },
  endpointDelete(params: EndpointDeleteParams): Promise<EndpointTreeSummary> {
    return invoke<EndpointTreeSummary>(ENDPOINT_DELETE_COMMAND, { params });
  },
  endpointFolderCreate(params: EndpointFolderCreateParams): Promise<EndpointTreeSummary> {
    return invoke<EndpointTreeSummary>(ENDPOINT_FOLDER_CREATE_COMMAND, { params });
  },
  endpointFolderUpdate(params: EndpointFolderUpdateParams): Promise<EndpointTreeSummary> {
    return invoke<EndpointTreeSummary>(ENDPOINT_FOLDER_UPDATE_COMMAND, { params });
  },
  endpointFolderDelete(params: EndpointFolderDeleteParams): Promise<EndpointTreeSummary> {
    return invoke<EndpointTreeSummary>(ENDPOINT_FOLDER_DELETE_COMMAND, { params });
  },
  endpointFolderLoad(params: EndpointFolderLoadParams): Promise<EndpointFolderDto> {
    return invoke<EndpointFolderDto>(ENDPOINT_FOLDER_LOAD_COMMAND, { params });
  },
  datamodelList(params: DataModelListParams): Promise<DataModelListResponse> {
    return invoke<DataModelListResponse>(DATAMODEL_LIST_COMMAND, { params });
  },
  datamodelLoad(params: DataModelLoadParams): Promise<DataModelDto> {
    return invoke<DataModelDto>(DATAMODEL_LOAD_COMMAND, { params });
  },
  datamodelCreate(params: DataModelCreateParams): Promise<DataModelDto> {
    return invoke<DataModelDto>(DATAMODEL_CREATE_COMMAND, { params });
  },
  datamodelUpdate(params: DataModelUpdateParams): Promise<DataModelDto> {
    return invoke<DataModelDto>(DATAMODEL_UPDATE_COMMAND, { params });
  },
  datamodelDelete(params: DataModelDeleteParams): Promise<DataModelDeleteResponse> {
    return invoke<DataModelDeleteResponse>(DATAMODEL_DELETE_COMMAND, { params });
  },
  responseMapLoad(params: ResponseMapLoadParams): Promise<EndpointResponseMapDto> {
    return invoke<EndpointResponseMapDto>(RESPONSE_MAP_LOAD_COMMAND, { params });
  },
  responseMapCreate(params: ResponseMapCreateParams): Promise<EndpointResponseMapDto> {
    return invoke<EndpointResponseMapDto>(RESPONSE_MAP_CREATE_COMMAND, { params });
  },
  responseMapUpdate(params: ResponseMapUpdateParams): Promise<EndpointResponseMapDto> {
    return invoke<EndpointResponseMapDto>(RESPONSE_MAP_UPDATE_COMMAND, { params });
  },
  responseMapDelete(params: ResponseMapDeleteParams): Promise<ResponseMapDeleteResponse> {
    return invoke<ResponseMapDeleteResponse>(RESPONSE_MAP_DELETE_COMMAND, { params });
  },
  responseMapValidate(params: ResponseMapValidateParams): Promise<ResponseMapValidateResponse> {
    return invoke<ResponseMapValidateResponse>(RESPONSE_MAP_VALIDATE_COMMAND, { params });
  },
};

export { IPC_CONTRACT_VERSION, WORKSPACE_FORMAT_VERSION, WORKSPACE_FORMAT_VERSION_V2 };
