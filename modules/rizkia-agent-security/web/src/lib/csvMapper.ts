import Papa from "papaparse";
import type { CsvDataset } from "../types";

export const CSV_FIELDS: Record<CsvDataset, string[]> = {
  customer: ["Pelanggan", "Telepon"],
  material: ["Bahan", "Kategori", "Satuan", "Stok", "Harga dasar", "Tanggal"],
  recipe: ["Menu", "Porsi", "Harga jual", "Bahan", "Jumlah", "Satuan"],
  invoice: ["Nomor", "Pelanggan", "Tanggal", "Item", "Jumlah", "Harga", "Total", "Status"],
  expense: ["Biaya", "Tanggal", "Total", "Kas"],
};

const ALIASES: Record<string, string[]> = {
  Nomor: ["no", "no invoice", "nomor invoice", "invoice number", "invoice no"],
  Pelanggan: ["customer", "nama pelanggan", "customer name", "nama", "pembeli"],
  Telepon: ["hp", "no hp", "whatsapp", "wa", "telp", "phone"],
  Bahan: ["nama bahan", "ingredient", "ingredient name", "barang", "nama barang", "komponen"],
  Kategori: ["category", "jenis", "tipe"],
  Satuan: ["unit", "uom"],
  Stok: ["stok awal", "stock", "saldo stok"],
  "Harga dasar": ["harga per unit", "harga satuan", "harga", "base price"],
  Tanggal: ["date", "tgl", "tanggal transaksi", "tanggal invoice"],
  Menu: ["nama menu", "menu name", "nama resep", "resep"],
  Porsi: ["hasil", "hasil batch", "portions", "yield"],
  "Harga jual": ["selling price", "harga"],
  Jumlah: ["qty", "quantity", "kuantitas", "banyak"],
  Item: ["produk", "nama item", "barang", "menu"],
  Harga: ["harga satuan", "price", "unit price"],
  Total: ["nominal", "amount", "total rp", "jumlah bayar", "subtotal"],
  Status: ["status pembayaran", "payment status"],
  Biaya: ["pengeluaran", "nama pengeluaran", "keterangan", "nama biaya", "deskripsi"],
  Kas: ["sumber kas", "akun", "tempat kas", "akun kas"],
};

const REQUIRED_FIELDS: Record<CsvDataset, string[]> = {
  customer: ["Pelanggan"],
  material: ["Bahan", "Satuan", "Harga dasar"],
  recipe: ["Menu", "Porsi", "Bahan", "Jumlah", "Satuan"],
  invoice: ["Nomor", "Pelanggan", "Item", "Total", "Status"],
  expense: ["Biaya", "Total"],
};

export interface CsvPreviewRow {
  rowIndex: number;
  values: Record<string, string>;
  status: "valid" | "duplicate" | "error";
  issues: string[];
}

export interface CsvPreviewResult {
  dataset: CsvDataset;
  headers: string[];
  mapping: Record<string, number>;
  mappingSource: "ai" | "local_fallback";
  rows: CsvPreviewRow[];
  summary: { valid: number; duplicate: number; error: number };
}

export type AiMappingSuggester = (input: {
  dataset: CsvDataset;
  headers: string[];
  sample_rows: string[][];
}) => Promise<Record<string, number> | null>;

const norm = (s: string) =>
  s
    .trim()
    .toLowerCase()
    .replace(/[_\s-]+/g, " ");

export function suggestLocalMapping(
  dataset: CsvDataset,
  headers: string[],
): Record<string, number> {
  const result: Record<string, number> = {};
  for (const field of CSV_FIELDS[dataset]) {
    const candidates = [norm(field), ...(ALIASES[field] ?? []).map(norm)];
    const matches = headers.flatMap((h, i) =>
      candidates.includes(norm(h)) ? [i] : [],
    );
    result[field] = matches.length === 1 ? matches[0] : -1;
  }
  return result;
}

export function parseRupiahCell(raw: string): number {
  const clean = raw
    .trim()
    .replace(/^rp\.?\s*/i, "")
    .replace(/,00$/, "");
  return /^(?:\d+|\d{1,3}(?:\.\d{3})+)$/.test(clean)
    ? Number(clean.replaceAll(".", ""))
    : NaN;
}

export async function buildCsvPreview(
  text: string,
  dataset: CsvDataset,
  options?: {
    aiSuggester?: AiMappingSuggester;
    existingKeys?: Set<string>;
    maxRows?: number;
  },
): Promise<CsvPreviewResult> {
  const maxRows = options?.maxRows ?? 100;
  const parsed = Papa.parse<string[]>(text, {
    skipEmptyLines: "greedy",
    delimitersToGuess: [",", ";", "\t"],
  });
  const [headers, ...rawRows] = parsed.data;
  if (
    !headers ||
    !rawRows.length ||
    parsed.errors.length ||
    rawRows.length > maxRows ||
    headers.length > 24
  ) {
    throw new Error(
      `Periksa format CSV (UTF-8, koma/titik koma/tab, maksimal ${maxRows} baris dan 24 kolom).`,
    );
  }

  let mapping: Record<string, number> | null = null;
  let mappingSource: "ai" | "local_fallback" = "local_fallback";
  if (options?.aiSuggester) {
    try {
      const aiMap = await options.aiSuggester({
        dataset,
        headers,
        sample_rows: rawRows.slice(0, 3),
      });
      if (aiMap) {
        mapping = {};
        for (const field of CSV_FIELDS[dataset]) {
          const idx = aiMap[field];
          mapping[field] =
            Number.isInteger(idx) && idx >= 0 && idx < headers.length ? idx : -1;
        }
        mappingSource = "ai";
      }
    } catch {
      mapping = null;
    }
  }
  if (!mapping) {
    mapping = suggestLocalMapping(dataset, headers);
    mappingSource = "local_fallback";
  }

  const seen = new Set<string>(
    [...(options?.existingKeys ?? [])].map((k) => norm(k)),
  );
  const rows: CsvPreviewRow[] = rawRows.map((cells, idx) => {
    const values: Record<string, string> = {};
    for (const field of CSV_FIELDS[dataset]) {
      const col = mapping![field];
      values[field] = col >= 0 ? (cells[col] ?? "").trim() : "";
    }
    const issues: string[] = [];
    for (const req of REQUIRED_FIELDS[dataset]) {
      if (!values[req]) issues.push(`Kolom wajib "${req}" kosong.`);
    }
    for (const numField of ["Total", "Harga", "Harga dasar", "Harga jual"]) {
      if (numField in values && values[numField]) {
        const parsedNum = parseRupiahCell(values[numField]);
        if (!Number.isSafeInteger(parsedNum) || parsedNum <= 0) {
          issues.push(`Nominal "${numField}" tidak valid.`);
        }
      }
    }
    const key =
      dataset === "customer"
        ? `customer:${norm(values.Pelanggan)}`
        : dataset === "material"
          ? `material:${norm(values.Bahan)}`
          : dataset === "invoice"
            ? `invoice:${norm(values.Nomor)}`
            : dataset === "recipe"
              ? `recipe:${norm(values.Menu)}:${norm(values.Bahan)}`
              : `expense:${norm(values.Biaya)}:${norm(values.Tanggal)}:${norm(values.Total)}`;

    let status: CsvPreviewRow["status"] = "valid";
    if (issues.length > 0) {
      status = "error";
    } else if (seen.has(key)) {
      status = "duplicate";
      issues.push("Data duplikat terdeteksi.");
    } else {
      seen.add(key);
    }
    return { rowIndex: idx + 1, values, status, issues };
  });

  const summary = {
    valid: rows.filter((r) => r.status === "valid").length,
    duplicate: rows.filter((r) => r.status === "duplicate").length,
    error: rows.filter((r) => r.status === "error").length,
  };
  return { dataset, headers, mapping, mappingSource, rows, summary };
}
