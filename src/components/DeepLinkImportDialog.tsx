import { listen } from "@tauri-apps/api/event";
import { Alert, Button, Modal, Switch } from "antd";
import { useEffect, useRef, useState } from "react";
import { ackPendingDeeplink, importPendingDeeplink, peekPendingDeeplink } from "../api/deeplink";
import { logAppError } from "../api/appLog";
import type { I18n } from "../i18n";
import type { DeepLinkPreview, PendingDeepLinkView, StoreView } from "../types";

type DeepLinkImportDialogProps = {
  t: I18n;
  enabled: boolean;
  onImported: (store: StoreView) => void;
  onError: (message: string) => void;
};

function protocolLabel(protocol: string, t: I18n) {
  return protocol === "ccswitch" ? t.deeplinkProtocolCcSwitch : t.deeplinkProtocolNative;
}

function wireApiLabel(wireApi: string, t: I18n) {
  if (wireApi === "chat_completions") return t.apiProtocolChat;
  if (wireApi === "anthropic_messages") return t.apiProtocolAnthropic;
  return t.apiProtocolResponses;
}

function warningText(code: string, t: I18n) {
  if (code === "httpEndpoint") return t.deeplinkWarningHttp;
  if (code === "localhost") return t.deeplinkWarningLocalhost;
  if (code === "privateNetwork") return t.deeplinkWarningPrivate;
  return code;
}

export function DeepLinkImportDialog({ t, enabled, onImported, onError }: DeepLinkImportDialogProps) {
  const [pending, setPending] = useState<PendingDeepLinkView | null>(null);
  const [switchAfterImport, setSwitchAfterImport] = useState(false);
  const [importing, setImporting] = useState(false);
  const shownIdRef = useRef<number | null>(null);
  const runningRef = useRef(false);
  const rerunRef = useRef(false);

  useEffect(() => {
    if (!enabled) return;
    let disposed = false;

    const showPending = (entry: PendingDeepLinkView) => {
      shownIdRef.current = entry.id;
      setPending(entry);
      setSwitchAfterImport(entry.link.kind === "import" ? entry.link.preview.enabled : false);
    };

    const processOnce = async () => {
      try {
        const entry = await peekPendingDeeplink();
        if (!entry || disposed) return;
        if (entry.id === shownIdRef.current) return;
        showPending(entry);
      } catch (error) {
        void logAppError("peek_pending_deeplink", error);
      }
    };

    const processPending = async () => {
      if (disposed) return;
      if (runningRef.current) {
        rerunRef.current = true;
        return;
      }
      runningRef.current = true;
      try {
        do {
          rerunRef.current = false;
          await processOnce();
        } while (rerunRef.current && !disposed);
      } finally {
        runningRef.current = false;
      }
    };

    const unlisten = listen("deeplink-pending", () => {
      void processPending();
    });
    void unlisten.then(() => processPending());

    return () => {
      disposed = true;
      void unlisten.then((fn) => fn());
    };
  }, [enabled]);

  const preview: DeepLinkPreview | null = pending?.link.kind === "import" ? pending.link.preview : null;
  const parseError = pending?.link.kind === "error" ? pending.link.error : "";

  async function closeDialog() {
    if (!pending || importing) return;
    try {
      await ackPendingDeeplink(pending.id);
    } catch (error) {
      void logAppError("ack_pending_deeplink", error);
    }
    shownIdRef.current = pending.id;
    setPending(null);
  }

  async function confirmImport() {
    if (!pending || pending.link.kind !== "import" || importing) return;
    setImporting(true);
    try {
      const store = await importPendingDeeplink(pending.id, switchAfterImport);
      shownIdRef.current = pending.id;
      setPending(null);
      onImported(store);
    } catch (error) {
      const message = String(error);
      onError(message);
      void logAppError("import_pending_deeplink", error);
    } finally {
      setImporting(false);
    }
  }

  return (
    <Modal
      title={t.deeplinkImportTitle}
      open={Boolean(pending)}
      onCancel={() => void closeDialog()}
      footer={null}
      width={560}
      closable={!importing}
      maskClosable={!importing}
    >
      {parseError ? (
        <Alert type="error" showIcon message={t.deeplinkParseError} description={parseError} />
      ) : preview ? (
        <div className="deeplink-import-preview">
          <p className="deeplink-import-hint">{t.deeplinkImportHint}</p>
          <dl>
            <div>
              <dt>{t.deeplinkSource}</dt>
              <dd>{protocolLabel(preview.protocol, t)}</dd>
            </div>
            <div>
              <dt>{t.deeplinkName}</dt>
              <dd>{preview.name}</dd>
            </div>
            <div>
              <dt>{t.apiBaseUrl}</dt>
              <dd>{preview.endpoint}</dd>
            </div>
            <div>
              <dt>{t.apiModel}</dt>
              <dd>{preview.model}</dd>
            </div>
            <div>
              <dt>{t.apiProtocol}</dt>
              <dd>{wireApiLabel(preview.wireApi, t)}</dd>
            </div>
            <div>
              <dt>{t.apiKey}</dt>
              <dd>{preview.apiKeyMasked}</dd>
            </div>
            {preview.notes ? (
              <div>
                <dt>{t.deeplinkNotes}</dt>
                <dd>{preview.notes}</dd>
              </div>
            ) : null}
          </dl>
          {preview.warnings.map((code) => (
            <Alert key={code} type="warning" showIcon message={warningText(code, t)} />
          ))}
          <label className="deeplink-import-switch">
            <Switch checked={switchAfterImport} onChange={setSwitchAfterImport} disabled={importing} />
            <span>
              <strong>{t.deeplinkSwitchAfterImport}</strong>
              <small>{t.deeplinkSwitchAfterImportHint}</small>
            </span>
          </label>
        </div>
      ) : null}
      <div className="deeplink-import-actions">
        <Button onClick={() => void closeDialog()} disabled={importing} title={t.deeplinkCancelHint}>
          {t.deeplinkCancel}
        </Button>
        {preview ? (
          <Button
            type="primary"
            onClick={() => void confirmImport()}
            loading={importing}
            title={t.deeplinkImportHintAction}
          >
            {t.deeplinkImport}
          </Button>
        ) : null}
      </div>
    </Modal>
  );
}
