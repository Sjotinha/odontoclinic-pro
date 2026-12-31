import { useCallback, useEffect, useRef, useState } from "react";
import { ChevronLeft, ChevronRight, Download, FileCheck2, Printer, ZoomIn, ZoomOut } from "lucide-react";
import { Button, Callout, LoadingBlock, Modal } from "./ui";
import { useToast } from "./Toast";
import { api, errorMessage } from "../lib/ipc";
import { clampPage, clampZoom, pdfViewerSrc, PDF_MAX_ZOOM, PDF_MIN_ZOOM, PDF_ZOOM_STEP } from "../lib/documents";
import type { PdfArtifact } from "../lib/types";

/**
 * Visualizador genérico de PDFs gerados pelo backend (recibo, fechamento de caixa,
 * extrato de comissões). Exibe por data URL, salva cópia em data/documents e imprime.
 */
export function PdfArtifactModal({
  artifact,
  title = "Documento PDF",
  description,
  onClose,
}: {
  artifact: PdfArtifact | null;
  title?: string;
  description?: string;
  onClose: () => void;
}) {
  const toast = useToast();
  const [page, setPage] = useState(1);
  const [zoom, setZoom] = useState(100);
  const [busy, setBusy] = useState<"save" | "print" | null>(null);
  const [savedPath, setSavedPath] = useState<string | null>(null);
  const requestRef = useRef(0);

  useEffect(() => {
    requestRef.current += 1;
    setPage(1);
    setZoom(100);
    setBusy(null);
    setSavedPath(null);
  }, [artifact]);

  const handleSave = useCallback(async () => {
    if (!artifact) return;
    setBusy("save");
    try {
      const saved = await api.pdfArtifactSave({
        file_name: artifact.file_name,
        pdf_base64: artifact.pdf_base64,
      });
      setSavedPath(saved.path);
      toast.success(`Cópia salva em ${saved.path}`);
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setBusy(null);
    }
  }, [artifact, toast]);

  const handlePrint = useCallback(async () => {
    if (!artifact) return;
    setBusy("print");
    try {
      const saved = await api.pdfArtifactPrint({
        file_name: artifact.file_name,
        pdf_base64: artifact.pdf_base64,
      });
      setSavedPath(saved.path);
      toast.success("PDF enviado para impressão.");
    } catch (err) {
      toast.error(errorMessage(err));
    } finally {
      setBusy(null);
    }
  }, [artifact, toast]);

  const totalPages = artifact?.page_count ?? 1;
  const viewerSrc = artifact ? pdfViewerSrc(artifact.pdf_base64, page, zoom, totalPages) : "";

  const footer = (
    <>
      <Button variant="secondary" onClick={onClose} disabled={busy !== null}>
        Fechar
      </Button>
      <Button variant="secondary" loading={busy === "save"} disabled={!artifact || busy !== null} onClick={() => void handleSave()}>
        {busy !== "save" ? <Download className="size-3.5" aria-hidden="true" /> : null}
        Salvar cópia
      </Button>
      <Button loading={busy === "print"} disabled={!artifact || busy !== null} onClick={() => void handlePrint()}>
        {busy !== "print" ? <Printer className="size-3.5" aria-hidden="true" /> : null}
        Imprimir
      </Button>
    </>
  );

  return (
    <Modal
      open={artifact !== null}
      onClose={busy ? () => undefined : onClose}
      title={title}
      description={description}
      size="xl"
      footer={footer}
      bodyClassName="px-5 py-4"
    >
      {artifact ? (
        <div className="space-y-3">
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
          {artifact.pdf_base64 ? (
            <iframe
              key={`${artifact.file_name}-${clampPage(page, totalPages)}-${zoom}`}
              title={`Visualização do PDF - ${title}`}
              src={viewerSrc}
              className="h-[62vh] min-h-[420px] w-full rounded-xl border border-border bg-white"
            />
          ) : (
            <LoadingBlock label="Carregando PDF..." />
          )}
          <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-[11.5px] text-muted">
            <span className="font-medium text-ink-soft">{artifact.file_name}</span>
            <span className="inline-flex items-center gap-1" title={`SHA-256 do PDF: ${artifact.pdf_sha256}`}>
              <FileCheck2 className="size-3.5 text-success" aria-hidden="true" />
              SHA-256:{" "}
              <code className="rounded bg-surface-2 px-1.5 py-0.5 font-mono text-[10.5px]">{artifact.pdf_sha256.slice(0, 16)}.</code>
            </span>
            {savedPath ? <span className="break-all">Cópia salva: {savedPath}</span> : null}
          </div>
        </div>
      ) : (
        <Callout tone="neutral" title="Nenhum PDF selecionado">
          Gere um recibo, fechamento de caixa ou extrato para visualizar aqui.
        </Callout>
      )}
    </Modal>
  );
}
