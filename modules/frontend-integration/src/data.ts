import { ApiFailure } from "./api.ts";

export const menus = [
  "expenses",
  "hpp",
  "invoices",
  "dashboard",
  "stock",
  "cash",
  "campaigns",
] as const;
export type Resource = (typeof menus)[number] | "partners";

// Refresh server data only. Forms and unsaved invoice lines belong to the page.
export const affected = {
  purchase: ["expenses", "stock", "hpp", "cash", "dashboard"],
  expense: ["expenses", "cash", "dashboard"],
  invoice: ["invoices", "stock", "dashboard"],
  payment: ["invoices", "cash", "dashboard"],
  cashSale: ["invoices", "stock", "cash", "dashboard"],
  customer: ["partners", "invoices"],
  material: ["stock", "hpp", "expenses"],
  recipe: ["hpp", "invoices", "campaigns"],
  csvInvoice: ["invoices", "dashboard"],
  historicalExpense: ["expenses"],
  campaign: ["campaigns", "invoices", "hpp"],
  tax: ["invoices"],
} as const satisfies Record<string, readonly Resource[]>;

export type Change = keyof typeof affected;
type Loader = (signal: AbortSignal) => Promise<unknown>;
type Loaders = Partial<Record<Resource, Loader>>;
type Snapshot<T> =
  | { status: "idle" | "loading" }
  | { status: "error"; message: string }
  | { status: "ready" | "empty"; data: T };

const idle = { status: "idle" } as const;

export function createDataStore<L extends Loaders>(loaders: L) {
  const states = new Map<Resource, Snapshot<unknown>>();
  const pending = new Map<Resource, AbortController>();
  const subscribers = new Set<() => void>();
  let disposed = false;

  function publish(name: Resource, state: Snapshot<unknown>) {
    states.set(name, state);
    subscribers.forEach((notify) => notify());
  }

  async function load(name: Resource) {
    if (disposed) return;
    const loader = loaders[name];
    if (!loader) {
      publish(name, { status: "error", message: "API halaman ini belum terhubung." });
      return;
    }
    pending.get(name)?.abort();
    const controller = new AbortController();
    pending.set(name, controller);
    publish(name, { status: "loading" });
    try {
      const data = await loader(controller.signal);
      if (controller.signal.aborted) return;
      const empty = data == null || (Array.isArray(data) && data.length === 0);
      publish(name, { status: empty ? "empty" : "ready", data });
    } catch (error) {
      if (!controller.signal.aborted) {
        publish(name, {
          status: "error",
          message:
            error instanceof ApiFailure ? error.message : "Data gagal dimuat. Coba muat ulang.",
        });
      }
    } finally {
      if (pending.get(name) === controller) pending.delete(name);
    }
  }

  return {
    load,
    read<K extends keyof L & Resource>(name: K) {
      return (states.get(name) ?? idle) as Snapshot<Awaited<ReturnType<Extract<L[K], Loader>>>>;
    },
    subscribe(notify: () => void) {
      subscribers.add(notify);
      return () => {
        subscribers.delete(notify);
      };
    },
    async refresh(change: Change) {
      await Promise.all(affected[change].filter((name) => states.has(name)).map(load));
    },
    dispose() {
      disposed = true;
      pending.forEach((controller) => controller.abort());
      states.clear();
      subscribers.forEach((notify) => notify());
      subscribers.clear();
    },
  };
}
