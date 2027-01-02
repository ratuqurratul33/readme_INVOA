# Kamus data fisik INVOA

[Panduan teknis](technical-handover-raka.md) · [Migrasi 0001](../modules/data-hpp/migrations/0001_initial_schema.sql) · [Peta relasi](diagrams/README.md)

Versi acuan `4143661`. Nama fisik mengikuti PostgreSQL. Label Indonesia dipakai di antarmuka, diagram dan pembahasan produk. Urutan tabel mengikuti migrasi.

PK berarti kunci primer. FK berarti kunci asing. Kolom wajib tidak menerima NULL. Nilai bawaan dapat mengisi kolom yang tidak dikirim. Pada FK gabungan, kedua kolom harus cocok dalam satu baris induk. Lihat migrasi untuk ekspresi CHECK, indeks parsial dan aturan penghapusan.

## Versi migrasi · schema_migrations

| Kolom | Tipe SQL | Wajib | Bawaan | Kunci atau referensi |
|---|---|---|---|---|
| version | TEXT | Ya | – | PK |
| applied_at | TIMESTAMPTZ | Ya | NOW() | – |

## Akun pengguna · users

| Kolom | Tipe SQL | Wajib | Bawaan | Kunci atau referensi |
|---|---|---|---|---|
| id | TEXT | Ya | – | PK |
| email | TEXT | Ya | – | Unik |
| password_hash | TEXT | Jika clerk_user_id NULL | – | – |
| display_name | TEXT | Ya | – | – |
| is_demo | BOOLEAN | Ya | FALSE | – |
| created_at | TIMESTAMPTZ | Ya | NOW() | – |
| updated_at | TIMESTAMPTZ | Ya | NOW() | – |
| clerk_user_id | TEXT | Jika password_hash NULL | – | Unik, peka huruf besar dan kecil |

[Migrasi 0003](../modules/data-hpp/migrations/0003_clerk_identity.sql) mempertahankan ID internal dan relasi pemilik. Server memetakan klaim `sub` yang telah diverifikasi ke `clerk_user_id`. Hindari penautan otomatis berdasarkan email. Akun Clerk dapat dibuat tanpa hash kata sandi.

## Profil usaha · business_profiles

| Kolom | Tipe SQL | Wajib | Bawaan | Kunci atau referensi |
|---|---|---|---|---|
| id | TEXT | Ya | – | PK |
| owner_user_id | TEXT | Ya | – | FK → users.id |
| name | TEXT | Ya | – | – |
| currency | TEXT | Ya | 'IDR' | – |
| default_tax_name | TEXT | Tidak | – | – |
| default_tax_rate_pct | NUMERIC(5,2) | Ya | 0 | – |
| default_tax_enabled | BOOLEAN | Ya | FALSE | Status aktif pajak bawaan, terpisah dari tarif |
| business_phone | TEXT | Tidak | – | Opsional, maksimal 32 byte tanpa karakter kontrol |
| address | TEXT | Tidak | – | Opsional, maksimal 300 byte tanpa karakter kontrol |
| invoice_prefix | TEXT | Ya | 'INV' | Maksimal 16 byte tanpa spasi atau karakter kontrol |
| created_at | TIMESTAMPTZ | Ya | NOW() | – |
| updated_at | TIMESTAMPTZ | Ya | NOW() | – |

[Migrasi 0007](../modules/data-hpp/migrations/0007_master_data_alignment.sql) menambahkan `default_tax_enabled` agar menonaktifkan pajak tidak menghapus tarif tersimpan, serta kolom header profil usaha.

## Mitra · partners

| Kolom | Tipe SQL | Wajib | Bawaan | Kunci atau referensi |
|---|---|---|---|---|
| id | TEXT | Ya | – | PK |
| profile_id | TEXT | Ya | – | FK → business_profiles.id |
| role | TEXT | Ya | – | – |
| name | TEXT | Ya | – | – |
| phone | TEXT | Tidak | – | – |
| email | TEXT | Tidak | – | Opsional, maksimal 254 byte tanpa spasi atau karakter kontrol |
| address | TEXT | Tidak | – | – |
| notes | TEXT | Tidak | – | – |
| is_active | BOOLEAN | Ya | TRUE | – |
| created_at | TIMESTAMPTZ | Ya | NOW() | – |
| updated_at | TIMESTAMPTZ | Ya | NOW() | – |

Kombinasi unik (profile_id, id).

## Tempat kas · cash_accounts

| Kolom | Tipe SQL | Wajib | Bawaan | Kunci atau referensi |
|---|---|---|---|---|
| id | TEXT | Ya | – | PK |
| profile_id | TEXT | Ya | – | FK → business_profiles.id |
| name | TEXT | Ya | – | – |
| account_type | TEXT | Ya | 'cash' | CHECK: 'cash', 'bank', 'ewallet' |
| opening_balance_rp | BIGINT | Ya | 0 | – |
| balance_rp | BIGINT | Ya | 0 | – |
| opening_balance_date | DATE | Ya | CURRENT_DATE | – |
| is_active | BOOLEAN | Ya | TRUE | – |
| created_at | TIMESTAMPTZ | Ya | NOW() | – |
| updated_at | TIMESTAMPTZ | Ya | NOW() | – |

Kombinasi unik (profile_id, id), (profile_id, name).

## Mutasi kas · cash_movements

| Kolom | Tipe SQL | Wajib | Bawaan | Kunci atau referensi |
|---|---|---|---|---|
| id | TEXT | Ya | – | PK |
| profile_id | TEXT | Ya | – | FK → business_profiles.id |
| cash_account_id | TEXT | Ya | – | FK (profile_id, cash_account_id) → cash_accounts(profile_id, id) |
| direction | TEXT | Ya | – | – |
| amount_rp | BIGINT | Ya | – | – |
| source_type | TEXT | Ya | – | Peristiwa bisnis: 'opening_balance', 'payment', 'purchase', 'expense', 'adjustment' |
| source_channel | TEXT | Ya | 'manual' | Kanal input: 'manual', 'csv', 'ocr', 'ai', 'seed' |
| source_id | TEXT | Ya | – | – |
| occurred_at | TIMESTAMPTZ | Ya | NOW() | – |
| notes | TEXT | Tidak | – | – |
| created_at | TIMESTAMPTZ | Ya | NOW() | – |

Kombinasi unik (profile_id, source_type, source_id). Kolom `source_channel` (Migrasi 0007) terpisah dari `source_type` agar kunci keunikan peristiwa bisnis tetap utuh.

## Bahan dan kemasan · ingredients

| Kolom | Tipe SQL | Wajib | Bawaan | Kunci atau referensi |
|---|---|---|---|---|
| id | TEXT | Ya | – | PK |
| profile_id | TEXT | Ya | – | FK → business_profiles.id |
| name | TEXT | Ya | – | – |
| category | TEXT | Ya | – | – |
| base_unit | TEXT | Ya | – | – |
| stock_base | NUMERIC(14,3) | Ya | 0 | – |
| minimum_base | NUMERIC(14,3) | Ya | 0 | – |
| base_unit_price_rp | NUMERIC(14,4) | Ya | – | – |
| latest_purchase_price_rp | NUMERIC(14,4) | Ya | – | – |
| base_price_version | INT | Ya | 1 | Urutan harga dasar yang disetujui |
| price_version | INT | Ya | 1 | Versi untuk persetujuan bahan lintas menu |
| base_price_effective_at | TIMESTAMPTZ | Ya | NOW() | – |
| is_active | BOOLEAN | Ya | TRUE | – |
| created_at | TIMESTAMPTZ | Ya | NOW() | – |
| updated_at | TIMESTAMPTZ | Ya | NOW() | – |

Kombinasi unik (profile_id, id), (profile_id, name). Indeks unik `uq_ingredients_profile_name_norm` (Migrasi 0007) mencegah duplikasi `(profile_id, LOWER(BTRIM(name)))`.

## Riwayat harga bahan · ingredient_price_histories

| Kolom | Tipe SQL | Wajib | Bawaan | Kunci atau referensi |
|---|---|---|---|---|
| id | TEXT | Ya | – | PK |
| profile_id | TEXT | Ya | – | FK → business_profiles.id |
| ingredient_id | TEXT | Ya | – | FK (profile_id, ingredient_id) → ingredients(profile_id, id) |
| price_kind | TEXT | Ya | – | – |
| unit_price_rp | NUMERIC(14,4) | Ya | – | – |
| qty_purchased_base | NUMERIC(14,3) | Tidak | – | – |
| source_channel | TEXT | Ya | – | – |
| source_ref_id | TEXT | Tidak | – | – |
| base_price_version | INT | Tidak | – | – |
| effective_at | TIMESTAMPTZ | Ya | NOW() | – |
| approved_by | TEXT | Tidak | – | FK → users.id |
| created_at | TIMESTAMPTZ | Ya | NOW() | – |

Indeks unik parsial membatasi pasangan (ingredient_id, base_price_version) ketika price_kind bernilai base_hpp dan versi tidak NULL.

## Mutasi stok · stock_movements

| Kolom | Tipe SQL | Wajib | Bawaan | Kunci atau referensi |
|---|---|---|---|---|
| id | TEXT | Ya | – | PK |
| profile_id | TEXT | Ya | – | FK → business_profiles.id |
| ingredient_id | TEXT | Ya | – | FK (profile_id, ingredient_id) → ingredients(profile_id, id) |
| source_type | TEXT | Ya | – | – |
| source_id | TEXT | Ya | – | – |
| qty_delta_base | NUMERIC(14,3) | Ya | – | – |
| occurred_at | TIMESTAMPTZ | Ya | NOW() | – |
| notes | TEXT | Tidak | – | – |
| created_at | TIMESTAMPTZ | Ya | NOW() | – |

Kombinasi unik (profile_id, ingredient_id, source_type, source_id).

## Komponen resep · recipe_components

| Kolom | Tipe SQL | Wajib | Bawaan | Kunci atau referensi |
|---|---|---|---|---|
| id | TEXT | Ya | – | PK |
| profile_id | TEXT | Ya | – | FK → business_profiles.id |
| name | TEXT | Ya | – | – |
| batch_portions | NUMERIC(14,3) | Ya | – | – |
| notes | TEXT | Tidak | – | – |
| is_active | BOOLEAN | Ya | TRUE | – |
| created_at | TIMESTAMPTZ | Ya | NOW() | – |
| updated_at | TIMESTAMPTZ | Ya | NOW() | – |

Kombinasi unik (profile_id, id), (profile_id, name).

## Rincian resep · recipe_lines

| Kolom | Tipe SQL | Wajib | Bawaan | Kunci atau referensi |
|---|---|---|---|---|
| id | TEXT | Ya | – | PK |
| profile_id | TEXT | Ya | – | FK → business_profiles.id |
| recipe_component_id | TEXT | Ya | – | FK (profile_id, recipe_component_id) → recipe_components(profile_id, id) |
| ingredient_id | TEXT | Ya | – | FK (profile_id, ingredient_id) → ingredients(profile_id, id) |
| qty_base | NUMERIC(14,3) | Ya | – | – |
| created_at | TIMESTAMPTZ | Ya | NOW() | – |

Kombinasi unik (recipe_component_id, ingredient_id).

## Menu jual · menu_items

| Kolom | Tipe SQL | Wajib | Bawaan | Kunci atau referensi |
|---|---|---|---|---|
| id | TEXT | Ya | – | PK |
| profile_id | TEXT | Ya | – | FK → business_profiles.id |
| name | TEXT | Ya | – | – |
| selling_price_rp | BIGINT | Ya | – | – |
| packaging_cost_rp | BIGINT | Ya | 0 | – |
| direct_other_cost_rp | BIGINT | Ya | 0 | – |
| price_version | INT | Ya | 1 | – |
| is_available | BOOLEAN | Ya | TRUE | – |
| created_at | TIMESTAMPTZ | Ya | NOW() | – |
| updated_at | TIMESTAMPTZ | Ya | NOW() | – |

Kombinasi unik (profile_id, id), (profile_id, name). Indeks unik `uq_menu_items_profile_name_norm` (Migrasi 0007) mencegah duplikasi `(profile_id, LOWER(BTRIM(name)))`.

## Komposisi menu · menu_compositions

| Kolom | Tipe SQL | Wajib | Bawaan | Kunci atau referensi |
|---|---|---|---|---|
| id | TEXT | Ya | – | PK |
| profile_id | TEXT | Ya | – | FK → business_profiles.id |
| menu_item_id | TEXT | Ya | – | FK (profile_id, menu_item_id) → menu_items(profile_id, id) |
| recipe_component_id | TEXT | Ya | – | FK (profile_id, recipe_component_id) → recipe_components(profile_id, id) |
| portions_per_menu | NUMERIC(14,3) | Ya | 1 | – |
| created_at | TIMESTAMPTZ | Ya | NOW() | – |

Kombinasi unik (menu_item_id, recipe_component_id).

## Riwayat harga jual · menu_price_histories

| Kolom | Tipe SQL | Wajib | Bawaan | Kunci atau referensi |
|---|---|---|---|---|
| id | TEXT | Ya | – | PK |
| profile_id | TEXT | Ya | – | FK → business_profiles.id |
| menu_item_id | TEXT | Ya | – | FK (profile_id, menu_item_id) → menu_items(profile_id, id) |
| old_selling_price_rp | BIGINT | Ya | – | – |
| new_selling_price_rp | BIGINT | Ya | – | – |
| reason | TEXT | Tidak | – | – |
| changed_by | TEXT | Tidak | – | FK → users.id |
| changed_at | TIMESTAMPTZ | Ya | NOW() | – |

## Program promosi · campaigns

| Kolom | Tipe SQL | Wajib | Bawaan | Kunci atau referensi |
|---|---|---|---|---|
| id | TEXT | Ya | – | PK |
| profile_id | TEXT | Ya | – | FK → business_profiles.id |
| name | TEXT | Ya | – | – |
| start_date | DATE | Ya | – | – |
| end_date | DATE | Ya | – | – |
| status | TEXT | Ya | 'active' | – |
| notes | TEXT | Tidak | – | – |
| created_at | TIMESTAMPTZ | Ya | NOW() | – |
| updated_at | TIMESTAMPTZ | Ya | NOW() | – |

Kombinasi unik (profile_id, id).

## Menu peserta promosi · campaign_items

| Kolom | Tipe SQL | Wajib | Bawaan | Kunci atau referensi |
|---|---|---|---|---|
| id | TEXT | Ya | – | PK |
| profile_id | TEXT | Ya | – | FK → business_profiles.id |
| campaign_id | TEXT | Ya | – | FK (profile_id, campaign_id) → campaigns(profile_id, id) |
| menu_item_id | TEXT | Ya | – | FK (profile_id, menu_item_id) → menu_items(profile_id, id) |
| discount_amount_rp | BIGINT | Ya | – | – |

Kombinasi unik (campaign_id, menu_item_id).

## Invoice · invoices

| Kolom | Tipe SQL | Wajib | Bawaan | Kunci atau referensi |
|---|---|---|---|---|
| id | TEXT | Ya | – | PK |
| profile_id | TEXT | Ya | – | FK → business_profiles.id |
| invoice_number | TEXT | Ya | – | – |
| delivered_at | TIMESTAMPTZ | Tidak | – | Waktu penyerahan, mengunci pembatalan |
| customer_id | TEXT | Ya | – | FK (profile_id, customer_id) → partners(profile_id, id) |
| status | TEXT | Ya | – | – |
| issue_date | DATE | Ya | – | – |
| due_date | DATE | Tidak | – | – |
| subtotal_rp | BIGINT | Ya | – | – |
| discount_total_rp | BIGINT | Ya | 0 | – |
| tax_name | TEXT | Tidak | – | – |
| tax_rate_pct | NUMERIC(5,2) | Ya | 0 | – |
| tax_base_rp | BIGINT | Ya | – | – |
| tax_amount_rp | BIGINT | Ya | 0 | – |
| total_rp | BIGINT | Ya | – | – |
| is_historical | BOOLEAN | Ya | FALSE | – |
| source_channel | TEXT | Ya | 'manual' | – |
| notes | TEXT | Tidak | – | – |
| created_at | TIMESTAMPTZ | Ya | NOW() | – |
| updated_at | TIMESTAMPTZ | Ya | NOW() | – |

Kombinasi unik (profile_id, id), (profile_id, invoice_number).

## Rincian invoice · invoice_lines

| Kolom | Tipe SQL | Wajib | Bawaan | Kunci atau referensi |
|---|---|---|---|---|
| id | TEXT | Ya | – | PK |
| profile_id | TEXT | Ya | – | FK → business_profiles.id |
| invoice_id | TEXT | Ya | – | FK (profile_id, invoice_id) → invoices(profile_id, id) |
| menu_item_id | TEXT | Tidak | – | FK (profile_id, menu_item_id) → menu_items(profile_id, id) |
| item_name_snapshot | TEXT | Ya | – | – |
| qty | NUMERIC(14,3) | Ya | – | – |
| unit_price_rp | BIGINT | Ya | – | – |
| line_subtotal_rp | BIGINT | Ya | – | – |
| campaign_id | TEXT | Tidak | – | FK (profile_id, campaign_id) → campaigns(profile_id, id) |
| discount_source | TEXT | Ya | 'none' | – |
| discount_amount_rp | BIGINT | Ya | 0 | – |
| line_total_rp | BIGINT | Ya | – | – |

## Pembayaran · payments

| Kolom | Tipe SQL | Wajib | Bawaan | Kunci atau referensi |
|---|---|---|---|---|
| id | TEXT | Ya | – | PK |
| profile_id | TEXT | Ya | – | FK → business_profiles.id |
| invoice_id | TEXT | Ya | – | FK (profile_id, invoice_id) → invoices(profile_id, id) |
| cash_account_id | TEXT | Ya | – | FK (profile_id, cash_account_id) → cash_accounts(profile_id, id) |
| amount_rp | BIGINT | Ya | – | – |
| payment_method | TEXT | Ya | – | – |
| paid_at | TIMESTAMPTZ | Ya | – | – |
| reference_note | TEXT | Tidak | – | – |
| idempotency_key | TEXT | Tidak | – | – |
| created_at | TIMESTAMPTZ | Ya | NOW() | – |

Kombinasi unik (profile_id, id), (invoice_id), (profile_id, idempotency_key).

## Kwitansi · receipts

| Kolom | Tipe SQL | Wajib | Bawaan | Kunci atau referensi |
|---|---|---|---|---|
| id | TEXT | Ya | – | PK |
| profile_id | TEXT | Ya | – | FK → business_profiles.id |
| payment_id | TEXT | Ya | – | FK (profile_id, payment_id) → payments(profile_id, id) |
| receipt_number | TEXT | Ya | – | – |
| issued_at | TIMESTAMPTZ | Ya | NOW() | – |
| pdf_object_key | TEXT | Tidak | – | – |

Kombinasi unik (payment_id), (profile_id, receipt_number).

## Pembelian · purchases

| Kolom | Tipe SQL | Wajib | Bawaan | Kunci atau referensi |
|---|---|---|---|---|
| id | TEXT | Ya | – | PK |
| profile_id | TEXT | Ya | – | FK → business_profiles.id |
| supplier_id | TEXT | Tidak | – | FK (profile_id, supplier_id) → partners(profile_id, id) |
| cash_account_id | TEXT | Ya | – | FK (profile_id, cash_account_id) → cash_accounts(profile_id, id) |
| purchase_date | DATE | Ya | – | – |
| total_rp | BIGINT | Ya | – | – |
| is_historical | BOOLEAN | Ya | FALSE | – |
| source_channel | TEXT | Ya | 'manual' | – |
| notes | TEXT | Tidak | – | – |
| idempotency_key | TEXT | Tidak | – | – |
| created_at | TIMESTAMPTZ | Ya | NOW() | – |

Kombinasi unik (profile_id, id), (profile_id, idempotency_key).

## Rincian pembelian · purchase_lines

| Kolom | Tipe SQL | Wajib | Bawaan | Kunci atau referensi |
|---|---|---|---|---|
| id | TEXT | Ya | – | PK |
| profile_id | TEXT | Ya | – | FK → business_profiles.id |
| purchase_id | TEXT | Ya | – | FK (profile_id, purchase_id) → purchases(profile_id, id) |
| ingredient_id | TEXT | Ya | – | FK (profile_id, ingredient_id) → ingredients(profile_id, id) |
| qty_base | NUMERIC(14,3) | Ya | – | – |
| total_price_rp | BIGINT | Ya | – | – |
| unit_price_rp | NUMERIC(14,4) | Ya | – | – |

## Biaya operasional · expenses

| Kolom | Tipe SQL | Wajib | Bawaan | Kunci atau referensi |
|---|---|---|---|---|
| id | TEXT | Ya | – | PK |
| profile_id | TEXT | Ya | – | FK → business_profiles.id |
| cash_account_id | TEXT | Ya | – | FK (profile_id, cash_account_id) → cash_accounts(profile_id, id) |
| category | TEXT | Ya | 'Operasional' | – |
| title | TEXT | Ya | – | – |
| amount_rp | BIGINT | Ya | – | – |
| expense_date | DATE | Ya | – | – |
| is_historical | BOOLEAN | Ya | FALSE | – |
| source_channel | TEXT | Ya | 'manual' | – |
| notes | TEXT | Tidak | – | – |
| idempotency_key | TEXT | Tidak | – | – |
| created_at | TIMESTAMPTZ | Ya | NOW() | – |

Kombinasi unik (profile_id, idempotency_key).

## Batch impor · import_batches

| Kolom | Tipe SQL | Wajib | Bawaan | Kunci atau referensi |
|---|---|---|---|---|
| id | TEXT | Ya | – | PK |
| profile_id | TEXT | Ya | – | FK → business_profiles.id |
| dataset_type | TEXT | Ya | – | – |
| filename | TEXT | Ya | – | – |
| content_fingerprint | TEXT | Ya | – | – |
| column_mapping_json | JSONB | Ya | – | – |
| mapping_source | TEXT | Ya | – | – |
| valid_count | INT | Ya | 0 | – |
| duplicate_count | INT | Ya | 0 | – |
| error_count | INT | Ya | 0 | – |
| status | TEXT | Ya | – | – |
| confirmed_by | TEXT | Tidak | – | FK → users.id |
| confirmed_at | TIMESTAMPTZ | Tidak | – | – |
| created_at | TIMESTAMPTZ | Ya | NOW() | – |

Kombinasi unik (profile_id, id), (profile_id, dataset_type, content_fingerprint).

## Baris impor · import_rows

| Kolom | Tipe SQL | Wajib | Bawaan | Kunci atau referensi |
|---|---|---|---|---|
| id | TEXT | Ya | – | PK |
| profile_id | TEXT | Ya | – | FK → business_profiles.id |
| batch_id | TEXT | Ya | – | FK (profile_id, batch_id) → import_batches(profile_id, id) |
| row_index | INT | Ya | – | – |
| row_status | TEXT | Ya | – | – |
| duplicate_fingerprint | TEXT | Tidak | – | – |
| payload_json | JSONB | Ya | – | – |
| issues_json | JSONB | Ya | '[]'::jsonb | – |

Kombinasi unik (batch_id, row_index).

## Draf bon OCR · ocr_drafts

| Kolom | Tipe SQL | Wajib | Bawaan | Kunci atau referensi |
|---|---|---|---|---|
| id | TEXT | Ya | – | PK |
| profile_id | TEXT | Ya | – | FK → business_profiles.id |
| object_key | TEXT | Tidak | – | – |
| raw_extraction_json | JSONB | Ya | – | – |
| corrected_payload_json | JSONB | Tidak | – | – |
| status | TEXT | Ya | – | – |
| confidence_notes | TEXT | Tidak | – | – |
| created_at | TIMESTAMPTZ | Ya | NOW() | – |
| updated_at | TIMESTAMPTZ | Ya | NOW() | – |

## Rencana tindakan agen · agent_plans

| Kolom | Tipe SQL | Wajib | Bawaan | Kunci atau referensi |
|---|---|---|---|---|
| id | TEXT | Ya | – | PK |
| profile_id | TEXT | Ya | – | FK → business_profiles.id |
| version | INT | Ya | 1 | – |
| action | TEXT | Ya | – | – |
| summary | TEXT | Ya | – | – |
| payload_json | JSONB | Ya | – | – |
| impact_json | JSONB | Ya | – | – |
| steps_json | JSONB | Ya | '[]'::jsonb | – |
| status | TEXT | Ya | – | – |
| idempotency_key | TEXT | Tidak | – | – |
| expires_at | TIMESTAMPTZ | Tidak | – | – |
| resolved_at | TIMESTAMPTZ | Tidak | – | – |
| resolved_by | TEXT | Tidak | – | FK → users.id |
| created_at | TIMESTAMPTZ | Ya | NOW() | – |
| updated_at | TIMESTAMPTZ | Ya | NOW() | – |

Kombinasi unik (profile_id, idempotency_key).

## Hasil permintaan · api_idempotency

| Kolom | Tipe SQL | Keterangan |
|---|---|---|
| profile_id | TEXT | FK ke business_profiles.id, bagian PK |
| operation | TEXT | Nama operasi server, bagian PK |
| idempotency_key | TEXT | Kunci aksi, bagian PK |
| request_fingerprint | BYTEA | SHA-256 target dan payload JSONB |
| response_status | INTEGER | Status HTTP sukses |
| response_body | JSONB | Hasil bisnis untuk percobaan ulang |
| created_at | TIMESTAMPTZ | Waktu klaim |

[Protokol transaksi dan integrasi](issue-33.md). Hasil wajib tersedia saat commit.

## Jejak audit · audit_logs

| Kolom | Tipe SQL | Wajib | Bawaan | Kunci atau referensi |
|---|---|---|---|---|
| id | TEXT | Ya | – | PK |
| profile_id | TEXT | Ya | – | FK → business_profiles.id |
| actor_user_id | TEXT | Tidak | – | FK → users.id |
| source_channel | TEXT | Ya | – | – |
| action | TEXT | Ya | – | – |
| entity_type | TEXT | Ya | – | – |
| entity_id | TEXT | Tidak | – | – |
| plan_version | INT | Tidak | – | – |
| before_json | JSONB | Tidak | – | – |
| after_json | JSONB | Tidak | – | – |
| outcome | TEXT | Ya | – | – |
| reason | TEXT | Tidak | – | – |
| trace_id | TEXT | Tidak | – | – |
| created_at | TIMESTAMPTZ | Ya | NOW() | – |
