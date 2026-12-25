import type {
  BodyKind,
  MultipartField,
  MultipartFieldKind,
  RequestDraft,
} from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import { CloseIcon } from '../../icons';
import { readFileAsBase64, newMultipartField } from '../../workbench';
import { KeyValueEditor } from '../../components/KeyValueEditor';

interface Props {
  draft: RequestDraft;
  disabled: boolean;
  t: (key: MessageKey) => string;
  onChange: (draft: RequestDraft) => void;
}

/** Endpoint operation body editor mirroring the v1 request body field layout. */
export function EndpointBodyEditor({ draft, disabled, t, onChange }: Props) {
  const patch = (next: Partial<RequestDraft>) => onChange({ ...draft, ...next });
  const updateMultipart = (index: number, nextPatch: Partial<MultipartField>) => {
    patch({
      multipartFields: draft.multipartFields.map((field, rowIndex) =>
        rowIndex === index ? { ...field, ...nextPatch } : field,
      ),
    });
  };
  const addMultipart = (kind: MultipartFieldKind) => {
    patch({ multipartFields: [...draft.multipartFields, newMultipartField(kind)] });
  };
  const removeMultipart = (index: number) => {
    patch({ multipartFields: draft.multipartFields.filter((_, rowIndex) => rowIndex !== index) });
  };
  const selectMultipartFile = async (index: number, file: File | undefined) => {
    if (file === undefined) return;
    try {
      const value = await readFileAsBase64(file);
      updateMultipart(index, {
        value,
        fileName: file.name,
        contentType: file.type === '' ? null : file.type,
      });
    } catch {
      // Unreadable local files leave the previous field state untouched.
    }
  };
  const selectBinaryFile = async (file: File | undefined) => {
    if (file === undefined) return;
    try {
      const value = await readFileAsBase64(file);
      patch({ body: value, bodyFileName: file.name });
    } catch {
      // Unreadable local files leave the previous body state untouched.
    }
  };

  return (
    <div className="body-editor endpoint-body-editor">
      <label className="body-kind-control">
        <span>{t('bodyType')}</span>
        <select
          aria-label={t('bodyType')}
          value={draft.bodyKind}
          disabled={disabled}
          onChange={(event) => patch({ bodyKind: event.target.value as BodyKind })}
        >
          <option value="none">{t('bodyNone')}</option>
          <option value="json">{t('bodyJson')}</option>
          <option value="raw">{t('bodyRaw')}</option>
          <option value="xml">{t('bodyXml')}</option>
          <option value="graphql">{t('bodyGraphql')}</option>
          <option value="formData">{t('bodyFormData')}</option>
          <option value="formUrlEncoded">{t('bodyForm')}</option>
          <option value="binary">{t('bodyBinary')}</option>
        </select>
      </label>
      {draft.bodyKind === 'formUrlEncoded' ? (
        <div className="body-form-fields">
          <KeyValueEditor
            rows={draft.formFields}
            onChange={(rows) => patch({ formFields: rows })}
            kind="formFields"
            nameLabel={t('formFieldName')}
            valueLabel={t('formFieldValue')}
            addLabel={t('addFormField')}
            removeLabel={t('removeRow')}
            enabledLabel={t('enabled')}
          />
        </div>
      ) : draft.bodyKind === 'binary' ? (
        <div className="body-binary">
          <div className="body-binary-controls">
            <input
              type="file"
              aria-label={t('bodyBinaryFile')}
              disabled={disabled}
              onChange={(event) => {
                const file = event.target.files?.[0];
                try {
                  event.target.value = '';
                } catch {
                  // Some environments disallow resetting file inputs directly.
                }
                void selectBinaryFile(file);
              }}
            />
            {draft.bodyFileName !== null ? (
              <button
                type="button"
                className="outline-button small-button body-binary-clear"
                disabled={disabled}
                onClick={() => patch({ body: '', bodyFileName: null })}
              >
                {t('bodyBinaryClear')}
              </button>
            ) : null}
          </div>
          <div className="body-binary-meta" title={draft.bodyFileName ?? undefined}>
            {draft.bodyFileName !== null
              ? `${t('selectedFileLabel')}: ${draft.bodyFileName}`
              : t('bodyBinaryEmpty')}
          </div>
        </div>
      ) : draft.bodyKind === 'graphql' ? (
        <div className="body-graphql">
          <label className="body-graphql-field">
            <span>{t('bodyGraphqlQuery')}</span>
            <textarea
              data-field="body"
              aria-label={t('bodyGraphqlQuery')}
              className="body-textarea graphql-query"
              value={draft.body}
              disabled={disabled}
              spellCheck={false}
              onChange={(event) => patch({ body: event.target.value })}
            />
          </label>
          <label className="body-graphql-field">
            <span>{t('bodyGraphqlVariables')}</span>
            <textarea
              data-field="graphqlVariables"
              aria-label={t('bodyGraphqlVariables')}
              className="body-textarea graphql-variables"
              value={draft.graphqlVariables}
              disabled={disabled}
              spellCheck={false}
              onChange={(event) => patch({ graphqlVariables: event.target.value })}
            />
          </label>
          <label className="body-graphql-field">
            <span>{t('bodyGraphqlOperationName')}</span>
            <input
              type="text"
              data-field="graphqlOperationName"
              aria-label={t('bodyGraphqlOperationName')}
              value={draft.graphqlOperationName ?? ''}
              disabled={disabled}
              onChange={(event) =>
                patch({
                  graphqlOperationName: event.target.value === '' ? null : event.target.value,
                })
              }
            />
          </label>
        </div>
      ) : draft.bodyKind === 'formData' ? (
        <div className="body-multipart">
          {draft.multipartFields.map((field, index) => (
            <div
              className="multipart-row"
              key={`${index}-${field.kind}`}
              data-multipart-row={index}
            >
              <input
                type="checkbox"
                checked={field.enabled}
                aria-label={`${t('enabled')} ${index + 1}`}
                disabled={disabled}
                onChange={(event) => updateMultipart(index, { enabled: event.target.checked })}
              />
              <input
                type="text"
                className="multipart-key"
                value={field.key}
                aria-label={`${t('multipartKey')} ${index + 1}`}
                placeholder={t('multipartKey')}
                disabled={disabled}
                onChange={(event) => updateMultipart(index, { key: event.target.value })}
              />
              <select
                className="multipart-kind"
                aria-label={`${t('multipartKind')} ${index + 1}`}
                value={field.kind}
                disabled={disabled}
                onChange={(event) =>
                  updateMultipart(index, {
                    kind: event.target.value as MultipartFieldKind,
                    value: '',
                    fileName: null,
                    contentType: null,
                  })
                }
              >
                <option value="text">{t('multipartKindText')}</option>
                <option value="file">{t('multipartKindFile')}</option>
              </select>
              {field.kind === 'text' ? (
                <input
                  type="text"
                  className="multipart-value"
                  value={field.value}
                  aria-label={`${t('multipartValue')} ${index + 1}`}
                  placeholder={t('multipartValue')}
                  disabled={disabled}
                  onChange={(event) => updateMultipart(index, { value: event.target.value })}
                />
              ) : (
                <div className="multipart-file">
                  <input
                    type="file"
                    aria-label={`${t('multipartChooseFile')} ${index + 1}`}
                    disabled={disabled}
                    onChange={(event) => {
                      const file = event.target.files?.[0];
                      try {
                        event.target.value = '';
                      } catch {
                        // Some environments disallow resetting file inputs directly.
                      }
                      void selectMultipartFile(index, file);
                    }}
                  />
                  {field.fileName !== null ? (
                    <>
                      <span className="multipart-file-meta" title={field.fileName}>
                        {field.fileName}
                      </span>
                      <button
                        type="button"
                        className="outline-button small-button multipart-clear-file"
                        aria-label={`${t('multipartClearFile')} ${index + 1}`}
                        disabled={disabled}
                        onClick={() =>
                          updateMultipart(index, {
                            value: '',
                            fileName: null,
                            contentType: null,
                          })
                        }
                      >
                        {t('multipartClearFile')}
                      </button>
                    </>
                  ) : (
                    <span className="multipart-file-meta">{t('multipartNoFile')}</span>
                  )}
                </div>
              )}
              <button
                type="button"
                className="icon-button multipart-remove"
                aria-label={`${t('multipartRemove')} ${index + 1}`}
                disabled={disabled}
                onClick={() => removeMultipart(index)}
              >
                <CloseIcon className="icon-sm" />
              </button>
            </div>
          ))}
          <div className="body-multipart-actions">
            <button
              type="button"
              className="outline-button small-button multipart-add-text"
              disabled={disabled}
              onClick={() => addMultipart('text')}
            >
              + {t('multipartAddText')}
            </button>
            <button
              type="button"
              className="outline-button small-button multipart-add-file"
              disabled={disabled}
              onClick={() => addMultipart('file')}
            >
              + {t('multipartAddFile')}
            </button>
          </div>
        </div>
      ) : (
        <textarea
          data-field="body"
          aria-label={t('bodyContent')}
          className="body-textarea"
          value={draft.body}
          disabled={disabled || draft.bodyKind === 'none'}
          placeholder={t('bodyPlaceholder')}
          spellCheck={false}
          onChange={(event) => patch({ body: event.target.value })}
        />
      )}
    </div>
  );
}
