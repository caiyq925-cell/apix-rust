import type { RequestDefinition, WorkspaceOpenResponse } from '../../contract/generated';

/** Keeps the sidebar request summary in sync after a request load without touching other rows. */
export function updateWorkspaceRequestSummary(
  workspace: WorkspaceOpenResponse,
  definition: RequestDefinition,
): WorkspaceOpenResponse {
  return {
    ...workspace,
    requests: workspace.requests.map((request) =>
      request.id === definition.id
        ? {
            ...request,
            name: definition.name ?? undefined,
            method: definition.method,
            url: definition.url,
            revision: definition.revision,
          }
        : request,
    ),
  };
}
