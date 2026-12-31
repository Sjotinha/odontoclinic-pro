import { useCallback, useEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import { Eraser, PenLine } from "lucide-react";
import { Button } from "../../components/ui";

const WIDTH = 640;
const HEIGHT = 200;

function clearCanvas(canvas: HTMLCanvasElement) {
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  ctx.fillStyle = "#ffffff";
  ctx.fillRect(0, 0, canvas.width, canvas.height);
  ctx.lineWidth = 2.6;
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  ctx.strokeStyle = "#0f172a";
}

/**
 * Campo de assinatura manuscrita (canvas → PNG data URL).
 * O backend valida o PNG e o limite de tamanho; aqui só desenhamos e exportamos.
 */
export function SignaturePad({
  value,
  onChange,
  disabled = false,
  error,
}: {
  value: string;
  onChange: (dataUrl: string) => void;
  disabled?: boolean;
  error?: string | null;
}) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const drawingRef = useRef(false);
  const lastPointRef = useRef<{ x: number; y: number } | null>(null);
  const hasInkRef = useRef(false);
  const [hasInk, setHasInk] = useState(false);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    clearCanvas(canvas);
  }, []);

  // Limpeza externa (ex.: depois de salvar ou ao trocar a forma de assinatura).
  useEffect(() => {
    if (value === "" && hasInkRef.current) {
      const canvas = canvasRef.current;
      if (canvas) clearCanvas(canvas);
      hasInkRef.current = false;
      setHasInk(false);
    }
  }, [value]);

  const pointFromEvent = (e: ReactPointerEvent<HTMLCanvasElement>) => {
    const canvas = canvasRef.current;
    if (!canvas) return { x: 0, y: 0 };
    const rect = canvas.getBoundingClientRect();
    const x = ((e.clientX - rect.left) / rect.width) * canvas.width;
    const y = ((e.clientY - rect.top) / rect.height) * canvas.height;
    return { x, y };
  };

  const handlePointerDown = (e: ReactPointerEvent<HTMLCanvasElement>) => {
    if (disabled) return;
    const canvas = canvasRef.current;
    const ctx = canvas?.getContext("2d");
    if (!canvas || !ctx) return;
    e.preventDefault();
    canvas.setPointerCapture(e.pointerId);
    drawingRef.current = true;
    const p = pointFromEvent(e);
    lastPointRef.current = p;
    ctx.beginPath();
    ctx.arc(p.x, p.y, 1.3, 0, Math.PI * 2);
    ctx.fillStyle = "#0f172a";
    ctx.fill();
    hasInkRef.current = true;
    setHasInk(true);
  };

  const handlePointerMove = (e: ReactPointerEvent<HTMLCanvasElement>) => {
    if (!drawingRef.current || disabled) return;
    const canvas = canvasRef.current;
    const ctx = canvas?.getContext("2d");
    if (!canvas || !ctx) return;
    e.preventDefault();
    const p = pointFromEvent(e);
    const last = lastPointRef.current ?? p;
    ctx.beginPath();
    ctx.moveTo(last.x, last.y);
    ctx.lineTo(p.x, p.y);
    ctx.stroke();
    lastPointRef.current = p;
  };

  const finishStroke = useCallback(
    (e: ReactPointerEvent<HTMLCanvasElement>) => {
      if (!drawingRef.current) return;
      drawingRef.current = false;
      lastPointRef.current = null;
      const canvas = canvasRef.current;
      if (!canvas) return;
      try {
        if (canvas.hasPointerCapture(e.pointerId)) canvas.releasePointerCapture(e.pointerId);
      } catch {
        // ignore
      }
      if (hasInkRef.current) onChange(canvas.toDataURL("image/png"));
    },
    [onChange],
  );

  const handleClear = () => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    clearCanvas(canvas);
    hasInkRef.current = false;
    setHasInk(false);
    onChange("");
  };

  return (
    <div className="space-y-2">
      <div
        className={`relative overflow-hidden rounded-[var(--radius-control)] border bg-white ${
          error ? "border-danger" : "border-border"
        } ${disabled ? "opacity-60" : ""}`}
      >
        <canvas
          ref={canvasRef}
          width={WIDTH}
          height={HEIGHT}
          onPointerDown={handlePointerDown}
          onPointerMove={handlePointerMove}
          onPointerUp={finishStroke}
          onPointerCancel={finishStroke}
          onPointerLeave={(e) => {
            if (drawingRef.current) finishStroke(e);
          }}
          className="block h-[170px] w-full touch-none select-none"
          style={{ cursor: disabled ? "not-allowed" : "crosshair" }}
          aria-label="Área de assinatura manuscrita"
          role="img"
        />
        {!hasInk && !disabled ? (
          <div className="pointer-events-none absolute inset-0 flex flex-col items-center justify-center gap-1 text-muted">
            <PenLine className="size-5" aria-hidden="true" />
            <span className="text-[12px] font-medium">Assine aqui usando o mouse ou a tela sensível ao toque</span>
          </div>
        ) : null}
      </div>
      <div className="flex items-center justify-between gap-2">
        <p className={`text-xs ${error ? "font-medium text-danger" : "text-muted"}`} role={error ? "alert" : undefined}>
          {error ?? "A assinatura fica vinculada ao registro imutável e não poderá ser alterada depois."}
        </p>
        <Button variant="ghost" size="sm" onClick={handleClear} disabled={disabled || !hasInk}>
          <Eraser className="size-3.5" aria-hidden="true" />
          Limpar
        </Button>
      </div>
    </div>
  );
}
