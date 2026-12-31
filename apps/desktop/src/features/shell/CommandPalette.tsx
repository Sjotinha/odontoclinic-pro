import { AnimatePresence, motion } from "motion/react";
import { CornerDownLeft, Search } from "lucide-react";
import { useEffect, useMemo, useRef, useState, type ComponentType, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { cn } from "../../lib/cn";
import { trapTabKey } from "../../lib/focus";

export interface CommandItem {
  id: string;
  label: string;
  description?: string;
  group: string;
  icon: ComponentType<{ className?: string }>;
  keywords?: string;
  /** Atalho exibido à direita (ex.: "Ctrl+L"). */
  shortcut?: string;
  badge?: ReactNode;
  run: () => void;
}

function normalizeText(value: string): string {
  return value
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase();
}

/** Command palette (Ctrl+K): navegação por módulos e ações rápidas. */
export function CommandPalette({
  open,
  onClose,
  items,
  placeholder = "Buscar módulos e ações...",
}: {
  open: boolean;
  onClose: () => void;
  items: CommandItem[];
  placeholder?: string;
}) {
  const [query, setQuery] = useState("");
  const [activeIndex, setActiveIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const dialogRef = useRef<HTMLDivElement>(null);
  const restoreFocusRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    if (!open) return;
    setQuery("");
    setActiveIndex(0);
    restoreFocusRef.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const t = window.setTimeout(() => inputRef.current?.focus(), 30);
    return () => {
      window.clearTimeout(t);
      const toRestore = restoreFocusRef.current;
      restoreFocusRef.current = null;
      if (toRestore && document.contains(toRestore)) {
        toRestore.focus({ preventScroll: true });
      }
    };
  }, [open]);

  const filtered = useMemo(() => {
    const q = normalizeText(query.trim());
    if (!q) return items;
    const terms = q.split(/\s+/).filter(Boolean);
    return items.filter((item) => {
      const haystack = normalizeText(`${item.label} ${item.description ?? ""} ${item.group} ${item.keywords ?? ""}`);
      return terms.every((term) => haystack.includes(term));
    });
  }, [items, query]);

  useEffect(() => {
    setActiveIndex((idx) => {
      if (filtered.length === 0) return 0;
      return Math.min(idx, filtered.length - 1);
    });
  }, [filtered]);

  useEffect(() => {
    if (!open) return;
    const el = listRef.current?.querySelector<HTMLElement>(`[data-cmd-index="${activeIndex}"]`);
    el?.scrollIntoView({ block: "nearest" });
  }, [activeIndex, open]);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        onClose();
        return;
      }
      if (e.key === "Tab") {
        e.stopPropagation();
        trapTabKey(e, dialogRef.current);
        return;
      }
      if (e.key === "ArrowDown") {
        e.preventDefault();
        setActiveIndex((idx) => (filtered.length === 0 ? 0 : (idx + 1) % filtered.length));
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        setActiveIndex((idx) => (filtered.length === 0 ? 0 : (idx - 1 + filtered.length) % filtered.length));
      } else if (e.key === "Enter") {
        e.preventDefault();
        const item = filtered[activeIndex];
        if (item) {
          onClose();
          item.run();
        }
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [open, filtered, activeIndex, onClose]);

  // Agrupa preservando a ordem dos grupos
  const groups = useMemo(() => {
    const map = new Map<string, { item: CommandItem; index: number }[]>();
    filtered.forEach((item, index) => {
      const arr = map.get(item.group) ?? [];
      arr.push({ item, index });
      map.set(item.group, arr);
    });
    return Array.from(map.entries());
  }, [filtered]);

  return createPortal(
    <AnimatePresence>
      {open ? (
        <div className="fixed inset-0 z-[60] flex items-start justify-center px-4 pt-[12vh]">
          <motion.div
            className="absolute inset-0 bg-slate-950/45 backdrop-blur-[3px]"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            transition={{ duration: 0.14 }}
            onClick={onClose}
          />
          <motion.div
            ref={dialogRef}
            tabIndex={-1}
            role="dialog"
            aria-modal="true"
            aria-label="Paleta de comandos"
            initial={{ opacity: 0, y: -10, scale: 0.98 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: -8, scale: 0.98 }}
            transition={{ type: "spring", stiffness: 520, damping: 38, mass: 0.7 }}
            className="relative flex max-h-[70vh] w-full max-w-xl flex-col overflow-hidden rounded-[var(--radius)] border border-border bg-surface shadow-[var(--shadow-pop)]"
          >
            <div className="flex items-center gap-3 border-b border-border px-4">
              <Search className="size-4 shrink-0 text-muted" aria-hidden="true" />
              <input
                ref={inputRef}
                value={query}
                onChange={(e) => {
                  setQuery(e.target.value);
                  setActiveIndex(0);
                }}
                placeholder={placeholder}
                aria-label="Buscar comandos"
                role="combobox"
                aria-expanded="true"
                aria-controls="command-palette-list"
                aria-activedescendant={filtered[activeIndex] ? `cmd-${filtered[activeIndex].id}` : undefined}
                className="h-12 w-full bg-transparent text-sm text-ink outline-none placeholder:text-muted/70"
                autoComplete="off"
                spellCheck={false}
              />
              <kbd className="hidden shrink-0 rounded-md border border-border bg-surface-2 px-1.5 py-0.5 font-sans text-[10.5px] font-semibold text-muted sm:block">
                Esc
              </kbd>
            </div>

            <div ref={listRef} id="command-palette-list" role="listbox" className="flex-1 overflow-y-auto p-2">
              {filtered.length === 0 ? (
                <div className="px-4 py-10 text-center">
                  <p className="text-[13px] font-medium text-ink">Nada encontrado para “{query.trim()}”</p>
                  <p className="mt-1 text-[12px] text-muted">Tente buscar por paciente, preço, usuário, tema ou configurações.</p>
                </div>
              ) : (
                groups.map(([group, entries]) => (
                  <div key={group} className="mb-1.5 last:mb-0">
                    <div className="px-2.5 pb-1 pt-2 text-[10.5px] font-semibold uppercase tracking-[0.14em] text-muted">{group}</div>
                    <div role="group" aria-label={group} className="space-y-0.5">
                      {entries.map(({ item, index }) => {
                        const Icon = item.icon;
                        const active = index === activeIndex;
                        return (
                          <button
                            key={item.id}
                            id={`cmd-${item.id}`}
                            data-cmd-index={index}
                            type="button"
                            role="option"
                            aria-selected={active}
                            onMouseMove={() => setActiveIndex(index)}
                            onClick={() => {
                              onClose();
                              item.run();
                            }}
                            className={cn(
                              "flex w-full items-center gap-3 rounded-xl px-2.5 py-2 text-left transition-colors",
                              active ? "bg-primary-50 text-ink" : "text-ink-soft hover:bg-surface-2",
                            )}
                          >
                            <span
                              className={cn(
                                "flex size-8 shrink-0 items-center justify-center rounded-lg border",
                                active ? "border-primary/25 bg-surface text-primary-600" : "border-border bg-surface-2 text-muted",
                              )}
                            >
                              <Icon className="size-4" />
                            </span>
                            <span className="min-w-0 flex-1">
                              <span className="flex items-center gap-2">
                                <span className="truncate text-[13px] font-medium text-ink">{item.label}</span>
                                {item.badge}
                              </span>
                              {item.description ? <span className="block truncate text-[11.5px] text-muted">{item.description}</span> : null}
                            </span>
                            {item.shortcut ? (
                              <kbd className="shrink-0 rounded-md border border-border bg-surface-2 px-1.5 py-0.5 font-sans text-[10px] font-semibold text-muted">
                                {item.shortcut}
                              </kbd>
                            ) : active ? (
                              <CornerDownLeft className="size-3.5 shrink-0 text-muted" aria-hidden="true" />
                            ) : null}
                          </button>
                        );
                      })}
                    </div>
                  </div>
                ))
              )}
            </div>

            <div className="flex items-center justify-between gap-3 border-t border-border bg-surface-2/60 px-4 py-2 text-[11px] text-muted">
              <span className="inline-flex items-center gap-3">
                <span>
                  <kbd className="rounded border border-border bg-surface px-1 font-sans">↑</kbd>{" "}
                  <kbd className="rounded border border-border bg-surface px-1 font-sans">↓</kbd> navegar
                </span>
                <span>
                  <kbd className="rounded border border-border bg-surface px-1 font-sans">Enter</kbd> abrir
                </span>
              </span>
              <span className="tnum">{filtered.length} comando(s)</span>
            </div>
          </motion.div>
        </div>
      ) : null}
    </AnimatePresence>,
    document.body,
  );
}
