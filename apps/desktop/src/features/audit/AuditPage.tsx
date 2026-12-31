import { useCallback, useEffect, useMemo, useState } from "react";
import { RefreshCw, Search, ShieldCheck } from "lucide-react";
import { Badge, Button, Callout, Input, Select, Spinner } from "../../components/ui";
import { api, errorMessage } from "../../lib/ipc";
import { auditActionLabel, auditTone, roleLabel } from "../../lib/format";
import type { AuditList } from "../../lib/types";

const LIMIT_OPTIONS = [50, 100, 200, 500];

export function AuditPage() {
  const [limit, setLimit] = useState(100);
  const [data, setData] = useState<AuditList | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [reloadKey, setReloadKey] = useState(0);

  const load = useCallback(async (lim: number) => {
    setLoading(true);
    setError(null);
    try {
      const res = await api.auditList(lim);
      setData(res);
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load(limit);
  }, [load, limit, reloadKey]);

  const events = data?.events ?? [];
  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return events;
    return events.filter((ev) => {
      const haystack = `${ev.summary} ${ev.action} ${auditActionLabel(ev.action)} ${ev.user_role ?? ""} ${roleLabel(ev.user_role)} ${ev.entity}`.toLowerCase();
      return haystack.includes(q);
    });
  }, [events, query]);

  return (
    <div className="space-y-4">
      <div className="card flex flex-wrap items-center gap-3 p-4">
        <div className="relative min-w-[220px] flex-1">
          <Search className="pointer-events-none absolute left-3 top-1/2 size-4 -translate-y-1/2 text-muted" aria-hidden="true" />
          <Input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Filtrar por ação, resumo ou perfil..."
            aria-label="Filtrar registros de auditoria"
            className="h-10 pl-9"
          />
        </div>
        <div className="w-[150px]">
          <Select value={limit} onChange={(e) => setLimit(Number(e.target.value))} aria-label="Quantidade de registros" className="h-10">
            {LIMIT_OPTIONS.map((n) => (
              <option key={n} value={n}>
                Últimos {n}
              </option>
            ))}
          </Select>
        </div>
        <Button variant="secondary" size="md" onClick={() => setReloadKey((k) => k + 1)} loading={loading} className="h-10">
          {!loading ? <RefreshCw className="size-4" aria-hidden="true" /> : null}
          Atualizar
        </Button>
      </div>

      <div className="flex items-start gap-2.5 rounded-2xl border border-border bg-surface px-4 py-3 text-[12.5px] leading-relaxed text-muted">
        <ShieldCheck className="mt-0.5 size-4 shrink-0 text-emerald-600" aria-hidden="true" />
        <p>
          A trilha de auditoria é <span className="font-semibold text-ink-soft">somente inserção</span>: registros não podem ser
          editados nem excluídos (protegidos por gatilhos no banco). Senhas, códigos de recuperação e dados clínicos nunca são
          gravados aqui.
        </p>
      </div>

      {error ? (
        <Callout tone="danger" title="Não foi possível carregar a auditoria">
          {error}
        </Callout>
      ) : (
        <div className="card overflow-hidden">
          <div className="overflow-x-auto">
            <table className="w-full min-w-[760px] border-collapse text-left">
              <thead>
                <tr className="border-b border-border bg-surface-2/70 text-[11px] font-semibold uppercase tracking-[0.12em] text-muted">
                  <th className="px-5 py-3 font-semibold">Data e hora</th>
                  <th className="px-4 py-3 font-semibold">Ação</th>
                  <th className="px-4 py-3 font-semibold">Perfil</th>
                  <th className="px-4 py-3 font-semibold">Detalhes</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-border">
                {loading && !data ? (
                  <tr>
                    <td colSpan={4} className="px-5 py-12 text-center">
                      <span className="inline-flex items-center gap-2 text-[13px] text-muted">
                        <Spinner /> Carregando registros...
                      </span>
                    </td>
                  </tr>
                ) : filtered.length === 0 ? (
                  <tr>
                    <td colSpan={4} className="px-5 py-12 text-center text-[13px] text-muted">
                      {events.length === 0 ? "Nenhum registro de auditoria ainda." : "Nenhum registro corresponde ao filtro."}
                    </td>
                  </tr>
                ) : (
                  filtered.map((ev) => (
                    <tr key={ev.id} className="align-top transition-colors hover:bg-surface-2/60">
                      <td className="tnum whitespace-nowrap px-5 py-3 text-[12.5px] text-ink-soft">{ev.timestamp_br}</td>
                      <td className="whitespace-nowrap px-4 py-3">
                        <Badge tone={auditTone(ev.action)}>{auditActionLabel(ev.action)}</Badge>
                      </td>
                      <td className="whitespace-nowrap px-4 py-3 text-[12.5px] text-ink-soft">
                        {ev.user_role ? roleLabel(ev.user_role) : <span className="text-muted">Sistema</span>}
                      </td>
                      <td className="px-4 py-3">
                        <div className="text-[13px] leading-snug text-ink" data-selectable>
                          {ev.summary}
                        </div>
                        <div className="mt-0.5 font-mono text-[11px] text-muted">
                          {ev.entity}
                          {ev.entity_id ? ` · ${ev.entity_id}` : ""}
                        </div>
                      </td>
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          </div>
          <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border bg-surface-2/50 px-5 py-3 text-[12px] text-muted">
            <span>
              Exibindo {filtered.length} de {events.length} registro(s)
              {data ? ` · limite ${data.limit}` : ""}
            </span>
            {loading && data ? (
              <span className="inline-flex items-center gap-1.5">
                <Spinner className="size-3.5" /> Atualizando...
              </span>
            ) : null}
          </div>
        </div>
      )}
    </div>
  );
}
