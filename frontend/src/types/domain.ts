export type UiMode = "normal" | "loading" | "empty" | "error";
export type PartnerRole = "customer" | "supplier" | "both";
export type InvoiceStatus = "draft" | "unpaid" | "paid" | "cancelled";
export type AuditSource = "MANUAL" | "CSV" | "OCR" | "AI";
export type BaseUnit = "g" | "ml" | "pcs";

export interface Partner {
  id: string;
  code?: string;
  role: PartnerRole;
  name: string;
  phone: string;
  email?: string;
  address?: string;
  city?: string;
  note?: string;
  // Rekening Bank (opsional)
  bankName?: string;
  bankAccountNo?: string;
  bankAccountHolder?: string;
  // Detail Usaha (opsional)
  businessType?: "Perorangan" | "UMKM" | "CV" | "PT";
  taxId?: string;
  billingAddress?: string;
  // Kontak PIC (opsional)
  picName?: string;
  picRole?: string;
  picPhone?: string;
  picEmail?: string;
  // Preferensi Pembayaran (opsional)
  paymentTerm?: "Tunai" | "Net 7" | "Net 14" | "Net 30";
  preferredMethod?: "Transfer Bank" | "Tunai" | "QRIS" | "E-Wallet";
  active: boolean;
  usedInTransaction: boolean;
}

export interface CashAccount {
  id: string;
  name: string;
  type: "cash" | "bank" | "ewallet";
  balanceRp: number;
  active: boolean;
}

export interface CashMovement {
  id: string;
  accountId: string;
  direction: "in" | "out";
  amountRp: number;
  label: string;
  source: AuditSource;
  sourceType?: "opening_balance" | "payment" | "purchase" | "expense" | "adjustment";
  refId: string;
  createdAt: string;
}

export interface PriceHistoryItem {
  id: string;
  ingredientId: string;
  pricePerBaseRp: number;
  supplierName: string;
  source: AuditSource;
  date: string;
}

export interface Ingredient {
  id: string;
  name: string;
  category: "Bahan" | "Kemasan" | "Operasional";
  baseUnit: BaseUnit;
  stockBase: number;
  minimumBase: number;
  baseUnitPriceRp: number;
  latestPurchasePriceRp: number;
  active: boolean;
}

export interface StockMovement {
  id: string;
  ingredientId: string;
  deltaBase: number;
  sourceType: "opening" | "purchase" | "invoice_issue" | "invoice_cancel_restore" | "adjustment";
  refId: string;
  note: string;
  createdAt: string;
}

export interface RecipeLine {
  ingredientId: string;
  qtyBase: number;
}

export interface MenuItem {
  id: string;
  name: string;
  batchPortions: number;
  sellingPriceRp: number;
  packagingCostRp: number;
  recipe: RecipeLine[];
  active: boolean;
}

export interface InvoiceLine {
  menuId: string;
  name: string;
  qty: number;
  unitPriceRp: number;
  campaignDiscountRp: number;
  manualDiscountRp: number;
  discountSource: "none" | "campaign" | "manual";
}

export interface Invoice {
  id: string;
  number: string;
  customerId: string;
  customerName: string;
  date: string;
  dueDate: string;
  lines: InvoiceLine[];
  subtotalRp: number;
  discountTotalRp: number;
  taxPct: number;
  taxRp: number;
  totalRp: number;
  status: InvoiceStatus;
  isHistorical: boolean;
  receiptId?: string;
  cashAccountId?: string;
  createdAt: string;
}

export interface Receipt {
  id: string;
  number: string;
  invoiceId: string;
  invoiceNumber: string;
  customerName: string;
  accountId: string;
  accountName: string;
  amountRp: number;
  paidAt: string;
}

export interface ExpenseRecord {
  id: string;
  kind: "operational" | "purchase";
  title: string;
  date: string;
  amountRp: number;
  accountId: string;
  supplierId?: string;
  ingredientId?: string;
  qtyBase?: number;
  receiptNumber?: string;
  source: AuditSource;
  isHistorical: boolean;
}

export interface Campaign {
  id: string;
  name: string;
  menuId: string;
  discountRp: number;
  startDate: string;
  endDate: string;
  active: boolean;
}

export interface AuditLog {
  id: string;
  actor: string;
  source: AuditSource;
  action: string;
  detail: string;
  createdAt: string;
}

export interface BusinessProfile {
  id: string;
  name: string;
  ownerName: string;
  ownerPhone?: string;
  businessPhone?: string;
  address?: string;
  city?: string;
  taxId?: string;
  invoicePrefix?: string;
  bankName?: string;
  bankAccountNo?: string;
  bankAccountHolder?: string;
  currency: "IDR";
  taxEnabled: boolean;
  taxPct: number;
}

export interface ToastItem {
  id: string;
  kind: "success" | "info" | "warning" | "error";
  title: string;
  detail?: string;
}
