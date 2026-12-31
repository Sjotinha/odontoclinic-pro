import { useCallback, useEffect, useRef, useState } from "react";

/**
 * Rascunho local de formulário (sessionStorage).
 *
 * - Sobrevive ao bloqueio automático/manual da tela (o Shell é desmontado e
 *   remontado no mesmo documento), sem gravar dados clínicos em disco.
 * - É apagado ao salvar/descartar e some ao fechar o aplicativo.
 * - Registra formulários "sujos" para aviso de saída (beforeunload e navegação).
 */
const PREFIX = "ocp.draft.v1:";
const dirtyRegistry = new Map<string, string>();

function safeGet(key: string): string | null {
  try {
    return window.sessionStorage.getItem(PREFIX + key);
  } catch {
    return null;
  }
}

function safeSet(key: string, value: string): void {
  try {
    window.sessionStorage.setItem(PREFIX + key, value);
  } catch {
    // Sem armazenamento local: o formulário continua funcionando em memória.
  }
}

function safeRemove(key: string): void {
  try {
    window.sessionStorage.removeItem(PREFIX + key);
  } catch {
    // ignorado
  }
}

/** Remove um rascunho específico (ex.: ao abrir outro registro na mesma tela). */
export function clearDraftKey(key: string): void {
  safeRemove(key);
  dirtyRegistry.delete(key);
}

function readDraft<T>(key: string, fallback: T): { value: T; restored: boolean } {
  const raw = safeGet(key);
  if (!raw) return { value: fallback, restored: false };
  try {
    return { value: JSON.parse(raw) as T, restored: true };
  } catch {
    safeRemove(key);
    return { value: fallback, restored: false };
  }
}

/** Existe algum rascunho não salvo em formulário montado? */
export function hasUnsavedDrafts(): boolean {
  return dirtyRegistry.size > 0;
}

export function unsavedDrafts(): { key: string; label: string }[] {
  return Array.from(dirtyRegistry.entries()).map(([key, label]) => ({ key, label }));
}

/** Quantidade de rascunhos guardados no sessionStorage (inclusive de telas desmontadas pelo bloqueio). */
export function storedDraftCount(): number {
  try {
    let total = 0;
    for (let i = 0; i < window.sessionStorage.length; i += 1) {
      const k = window.sessionStorage.key(i);
      if (k && k.startsWith(PREFIX)) total += 1;
    }
    return total;
  } catch {
    return 0;
  }
}

export interface DraftController<T> {
  value: T;
  setValue: React.Dispatch<React.SetStateAction<T>>;
  /** true quando o valor atual difere do estado inicial do formulário. */
  dirty: boolean;
  /** true quando um rascunho anterior foi recuperado do sessionStorage. */
  restored: boolean;
  /** Volta ao estado inicial e remove o rascunho (usar após salvar ou cancelar). */
  resetDraft: () => void;
}

/**
 * Estado de formulário com rascunho automático.
 * `key` nulo desliga o rascunho (ex.: formulário fechado). Quando a chave muda,
 * o rascunho correspondente é carregado automaticamente.
 */
export function useDraft<T>(key: string | null, initial: T, label = "formulário"): DraftController<T> {
  const initialJson = JSON.stringify(initial);
  const [value, setValue] = useState<T>(() => (key ? readDraft(key, initial).value : initial));
  const [restored, setRestored] = useState<boolean>(() => (key ? safeGet(key) !== null : false));
  const [prevKey, setPrevKey] = useState<string | null>(key);

  if (key !== prevKey) {
    setPrevKey(key);
    const next = key ? readDraft(key, initial) : { value: initial, restored: false };
    setValue(next.value);
    setRestored(next.restored);
  }

  const dirty = key !== null && JSON.stringify(value) !== initialJson;

  useEffect(() => {
    if (!key) return;
    const json = JSON.stringify(value);
    if (json === initialJson) safeRemove(key);
    else safeSet(key, json);
  }, [key, value, initialJson]);

  useEffect(() => {
    if (!key) return;
    if (dirty) dirtyRegistry.set(key, label);
    else dirtyRegistry.delete(key);
    return () => {
      // Se o formulário for desmontado (troca de aba/bloqueio) com rascunho
      // sujo, mantém o registro para o aviso de navegação; o rascunho continua
      // no sessionStorage e é restaurado ao reabrir.
      if (!dirty) dirtyRegistry.delete(key);
    };
  }, [key, dirty, label]);

  useEffect(() => {
    if (!dirty) return;
    const onBeforeUnload = (e: BeforeUnloadEvent) => {
      e.preventDefault();
      e.returnValue = "";
    };
    window.addEventListener("beforeunload", onBeforeUnload);
    return () => window.removeEventListener("beforeunload", onBeforeUnload);
  }, [dirty]);

  const resetDraft = useCallback(() => {
    if (key) safeRemove(key);
    setValue(initial);
    setRestored(false);
    // `initial` é recriado a cada render em alguns formulários; o JSON congelado
    // abaixo garante que o efeito de gravação não regrave o rascunho apagado.
    if (key) safeRemove(key);
  }, [key, initial]);

  return { value, setValue, dirty, restored, resetDraft };
}

/**
 * Versão para formulários com vários `useState`: observa um objeto `value` e,
 * ao abrir a chave, chama `onRestore` com o rascunho salvo (se houver).
 * Retorna controles para descartar o rascunho ou limpá-lo após salvar.
 */
export function useDraftSnapshot<T>(
  key: string | null,
  initial: T,
  value: T,
  onRestore: (draft: T) => void,
  label = "formulário",
): { restored: boolean; discardDraft: () => void; clearDraft: () => void } {
  const initialJson = JSON.stringify(initial);
  const valueJson = JSON.stringify(value);
  const initialJsonRef = useRef(initialJson);
  initialJsonRef.current = initialJson;
  const onRestoreRef = useRef(onRestore);
  onRestoreRef.current = onRestore;
  const [loadedKey, setLoadedKey] = useState<string | null>(null);
  const [restored, setRestored] = useState(false);

  useEffect(() => {
    if (!key) {
      setLoadedKey(null);
      setRestored(false);
      return;
    }
    const raw = safeGet(key);
    let found = false;
    if (raw) {
      try {
        const parsed = JSON.parse(raw) as T;
        onRestoreRef.current(parsed);
        found = true;
      } catch {
        safeRemove(key);
      }
    }
    setRestored(found);
    setLoadedKey(key);
  }, [key]);

  useEffect(() => {
    if (!key || loadedKey !== key) return;
    if (valueJson === initialJson) safeRemove(key);
    else safeSet(key, valueJson);
  }, [key, loadedKey, valueJson, initialJson]);

  const dirty = key !== null && loadedKey === key && valueJson !== initialJson;

  useEffect(() => {
    if (!key) return;
    if (dirty) dirtyRegistry.set(key, label);
    else dirtyRegistry.delete(key);
    return () => {
      // Mantém o aviso de navegação para rascunhos de telas desmontadas.
      if (!dirty) dirtyRegistry.delete(key);
    };
  }, [key, dirty, label]);

  useEffect(() => {
    if (!dirty) return;
    const onBeforeUnload = (e: BeforeUnloadEvent) => {
      e.preventDefault();
      e.returnValue = "";
    };
    window.addEventListener("beforeunload", onBeforeUnload);
    return () => window.removeEventListener("beforeunload", onBeforeUnload);
  }, [dirty]);

  const clearDraft = useCallback(() => {
    if (key) safeRemove(key);
    setRestored(false);
  }, [key]);

  const discardDraft = useCallback(() => {
    if (!key) return;
    safeRemove(key);
    try {
      onRestoreRef.current(JSON.parse(initialJsonRef.current) as T);
    } catch {
      // valor inicial não serializável: ignora restauração
    }
    setRestored(false);
    setLoadedKey(key);
  }, [key]);

  return { restored, discardDraft, clearDraft };
}
