import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Translator } from "../i18n";
import type { IndexStatus } from "../lib/types";

interface Change {
  sequence?: number;
  observed_ms?: number;
  change: "observed" | "updated" | "no_longer_observed";
  entity?: { id: string; path?: string; name: string };
  id?: string;
}

interface Observation {
  observed_ms: number;
  coverage: { truncated: boolean; unreadable: number };
  cursor?: string;
  more?: boolean;
  next_offset?: number | null;
  results: Change[];
}

export function ChangesPanel({ t, query, roots, index, history }: {
  t: Translator;
  query: string;
  roots: number;
  history: boolean;
  index: IndexStatus | null;
}) {
  const [base, setBase] = useState<number | null>(null);
  const [cursor, setCursor] = useState<string>();
  const [delta, setDelta] = useState<Observation | null>(null);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState("");
  async function observe(reset: boolean) {
    const start = reset || base === null;
    setPending(true);
    setError("");
    if (start) setDelta(null);
    try {
      const next = await invoke<Observation>("machine_context", history ? {
        method: "get_project_changes",
        args: { cursor: start ? undefined : cursor, limit: 100, budget_tokens: 65536 },
      } : start ? {
        method: "search", args: { kind: "workspace", limit: 1 },
      } : {
        method: "get_changes_since", args: { since: base, limit: 100, budget_tokens: 65536 },
      });
      if (next.coverage.truncated || next.coverage.unreadable) {
        setError("aura.partial");
        setBase(null);
      } else {
        setCursor(next.cursor);
        if (!start) setDelta(next);
        setBase(next.observed_ms);
      }
    } catch (reason) {
      const expired = reason === "expired-cursor" || reason === "invalid-cursor";
      setError(expired ? "aura.expired" : reason === "incomplete-observation" ? "aura.partial" :
        reason === "observation-conflict" ? "aura.conflict" : history ? "aura.historyError" : "aura.fail");
      if (expired) {
        setBase(null);
        setDelta(null);
      }
    } finally {
      setPending(false);
    }
  }
  const rows = delta?.results.filter(row =>
    (row.entity?.id ?? row.id ?? "").toLowerCase().includes(query.trim().toLowerCase()));
  return <section className="aura-context">
    <div className="aura-line">
      {t("aura.scope", { n: roots })} · {index ? t("aura.resources", {
        entries: index.entries.toLocaleString(), mb: (index.memoryBytes / 1048576).toFixed(1),
      }) : t("aura.unknown")}
      {index && <> · {index.backend} · {t(index.ready ? "aura.ready" : "aura.unbuilt")}</>}
    </div>
    <div className="aura-toolbar">
      <button type="button" className="lce-chip" disabled={pending || !roots}
        onClick={() => void observe(false)}>
        {t(pending ? "aura.busy" : base === null ? "aura.start" : delta?.more ? "aura.more" : "aura.compare")}
      </button>
      {base !== null && <time>{new Date(base).toLocaleTimeString()}</time>}
      {base !== null && <button type="button" className="lce-chip" disabled={pending}
        onClick={() => void observe(true)}>{t("aura.reset")}</button>}
    </div>
    {history && <p className="aura-guide">{t("aura.historical")}</p>}
    <details className="aura-guide" open={!roots}>
      <summary>ⓘ {t("aura.boundaries")}</summary>
      <p>{t(history ? "aura.retention" : "aura.session")}</p>
      <p>{t("aura.connection")} <code>anamaaura-mcp.exe</code></p>
    </details>
    <div role="status">
      {error && <p>{t(error)}</p>}
      {delta && delta.next_offset != null && <p>{t("aura.capped")}</p>}
      {delta && !rows?.length && <p>{t("aura.noChanges")}</p>}
    </div>
    {rows?.map(row => <div className="aura-result" key={row.sequence ?? row.entity?.id ?? row.id}>
      <strong>{t("aura." + row.change)}</strong> {row.observed_ms && <time>{new Date(row.observed_ms).toLocaleString()}</time>}
      <div>{row.entity?.path ?? row.entity?.name ?? row.id}</div>
    </div>)}
  </section>;
}
