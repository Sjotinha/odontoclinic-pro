import { useCallback, useEffect, useRef, useState } from "react";
import {
  ChevronLeft,
  ChevronRight,
  Download,
  FileCheck2,
  Printer,
  ZoomIn,
  ZoomOut,
} from "lucide-react";
import { Button, Callout, LoadingBlock, Modal } from "../../components/ui";
import { useToast } from "../../components/Toast";
import { api, errorMessage } from "../../lib/ipc";
import { formatBytes } from "../../lib/format";
import {
  clampPage,
  clampZoom,
  documentCategoryLabel,
  pdfViewerSrc,
  PDF_MAX_ZOOM,
  PDF_MIN_ZOOM,
  PDF_ZOOM_STEP,
} from "../../lib/documents";
import type { IssuedDocumentPdf } from "../../lib/types";
import { SaveCopyModal } from "./SaveCopyModal";

/** Referência mínima do documento emitido exibido no visualizador. */
export interface ViewerDocumentRef {
  id: string;
  title?: string | null;
  patient_name?: string | null;
  category?: string | null;
}

/**
 * Visualizador interno de PDF (Fase 5): carrega o PDF diretamente do banco (imutável)
 * via IPC e o exibe em iframe data URL com paginação/zoom, cópia em data/documents e impressão.
 */
export function DocumentViewerModal({
  doc,
  onClose,
}: {
  doc: ViewerDocumentRef | null;
  onClose: () => void;
}) {
  const toast = useToast();
  const docId = doc?.id ?? null;
  const [pdf, setPdf] = useState<IssuedDocumentPdf | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [page, setPage] = useState(1);
  const [zoom, setZoom] = useState(100);
  const [busy, setBusy] = useState<"save" | "print" | null>(null);
  const [copyOpen, setCopyOpen] = useState(false);
  const [savedPath, setSavedPath] = useState<string | null>(null);
  const requestRef = useRef(0);

  useEffect(() => {
    if (!docId) {
      setPdf(null);
      setError(null);
      setLoading(false);
      return;
    }
    const reqId = ++requestRef.current;
    setPdf(null);
    setError(null);
    setLoading(true);
    setPage(1);
    setZoom(100);
    setSavedPath(null);
    setBusy(null);
    setCopyOpen(false);
    api
      .documentPdf(docId)
      .then((result) => {
        if (reqId === requestRef.current) setPdf(result);
      })
      .catch((err) => {
        if (reqId === requestRef.current) setError(errorMessage(err));
      })
      .finally(() => {
        if (reqId === requestRef.current) setLoading(false);
      });
  }, [docId]);

  const handleSave = useCallback(
    async (reason: string) => {
      if (!docId || busy) return;
      setBusy("save");
      try {
        const saved = await api.documentSaveCopy(docId, reason);
        setCopyOpen(false);
        setSavedPath(saved.path);
        toast.success(`Cópia salva em ${saved.path}`);
      } catch (err) {
        toast.error(errorMessage(err));
      } finally {
        setBusy(null);
      }
    },
    [docId, busy, toast],
  );

  const handlePrint = useCallback(async () => {
    if (!docId || busy) return;
    setBusy("print");
    try {
      const saved = await api.documentPrint(docId);
      setSavedPath(saved.path);
      toast.success("Documento enviado para a impressora padrão. Confira a caixa de diálogo do Windows.");
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setBusy(null);
    }
  }, [docId, busy, toast]);

  const totalPages = pdf?.page_count ?? 1;
  const viewerSrc = pdf ? pdfViewerSrc(pdf.pdf_base64, page, zoom, totalPages) : "";

  const footer = (
    <>
      <Button variant="secondary" onClick={onClose} disabled={busy !== null}>
        Fechar
      </Button>
      <Button
        variant="secondary"
        loading={busy === "save"}
        disabled={!pdf || busy !== null}
        onClick={() => setCopyOpen(true)}
      >
        {busy !== "save" ? <Download className="size-3.5" aria-hidden="true" /> : null}
        Salvar cópia
      </Button>
      <Button loading={busy === "print"} disabled={!pdf || busy !== null} onClick={() => void handlePrint()}>
        {busy !== "print" ? <Printer className="size-3.5" aria-hidden="true" /> : null}
        Imprimir
      </Button>
    </>
  );

  return (
    <Modal
      open={doc !== null}
      onClose={busy ? () => undefined : onClose}
      title={doc?.title ?? "Documento PDF"}
      description={
        doc
          ? [doc.patient_name, doc.category ? documentCategoryLabel(doc.category) : null].filter(Boolean).join(" · ") || undefined
          : undefined
      }
      size="xl"
      footer={footer}
      bodyClassName="px-5 py-4"
    >
      {doc ? (
        <div className="space-y-3">
          {error ? (
            <Callout tone="danger" title="Não foi possível carregar o PDF">
              {error}
            </Callout>
          ) : loading || !pdf ? (
            <LoadingBlock label="Carregando PDF..." />
          ) : (
            <>
              <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-border bg-surface-2/60 px-3 py-2">
                <div className="flex items-center gap-1.5">
                  <Button
                    variant="secondary"
                    size="sm"
                    aria-label="Página anterior"
                    title="Página anterior"
                    disabled={page <= 1}
                    onClick={() => setPage((p) => clampPage(p - 1, totalPages))}
                  >
                    <ChevronLeft className="size-4" aria-hidden="true" />
                  </Button>
                  <span className="min-w-[92px] text-center text-[12.5px] font-medium text-ink" aria-live="polite">
                    Página {clampPage(page, totalPages)} de {totalPages}
                  </span>
                  <Button
                    variant="secondary"
                    size="sm"
                    aria-label="Próxima página"
                    title="Próxima página"
                    disabled={page >= totalPages}
                    onClick={() => setPage((p) => clampPage(p + 1, totalPages))}
                  >
                    <ChevronRight className="size-4" aria-hidden="true" />
                  </Button>
                </div>
                <div className="flex items-center gap-1.5">
                  <Button
                    variant="secondary"
                    size="sm"
                    aria-label="Diminuir zoom"
                    title="Diminuir zoom"
                    disabled={zoom <= PDF_MIN_ZOOM}
                    onClick={() => setZoom((z) => clampZoom(z - PDF_ZOOM_STEP))}
                  >
                    <ZoomOut className="size-4" aria-hidden="true" />
                  </Button>
                  <span className="min-w-[54px] text-center text-[12.5px] font-medium text-ink tnum" aria-live="polite">
                    {clampZoom(zoom)}%
                  </span>
                  <Button
                    variant="secondary"
                    size="sm"
                    aria-label="Aumentar zoom"
                    title="Aumentar zoom"
                    disabled={zoom >= PDF_MAX_ZOOM}
                    onClick={() => setZoom((z) => clampZoom(z + PDF_ZOOM_STEP))}
                  >
                    <ZoomIn className="size-4" aria-hidden="true" />
                  </Button>
                </div>
              </div>

              <iframe
                key={`${pdf.id}-${clampPage(page, totalPages)}-${zoom}`}
                title={`Visualização do PDF — ${doc.title ?? "documento"}`}
                src={viewerSrc}
                className="h-[64vh] min-h-[420px] w-full rounded-xl border border-border bg-white"
              />

              <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-[11.5px] text-muted">
                <span className="font-medium text-ink-soft">{pdf.file_name}</span>
                <span>{formatBytes(pdf.size_bytes)}</span>
                <span className="inline-flex items-center gap-1" title={`SHA-256 do PDF: ${pdf.pdf_sha256}`}>
                  <FileCheck2 className="size-3.5 text-success" aria-hidden="true" />
                  SHA-256: <code className="rounded bg-surface-2 px-1.5 py-0.5 font-mono text-[10.5px]">{pdf.pdf_sha256.slice(0, 16)}…</code>
                </span>
                {savedPath ? <span className="break-all">Cópia salva: {savedPath}</span> : null}
              </div>
            </>
          )}
        </div>
      ) : null}
      <SaveCopyModal
        open={copyOpen}
        documentLabel={doc ? [doc.title, doc.patient_name].filter(Boolean).join(" · ") : undefined}
        busy={busy === "save"}
        onClose={() => setCopyOpen(false)}
        onConfirm={handleSave}
      />
    </Modal>
  );
}
